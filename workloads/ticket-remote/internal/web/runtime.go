package web

import (
	"context"
	"encoding/json"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/ropepop/ops/workloads/ticket-remote/internal/phone"
)

type lease struct {
	session, owner, kind string
	sequence             uint64
	until                time.Time
	timer                *time.Timer
}
type opening struct {
	id, session, run string
	at               time.Time
	complete         bool
}

func (o *opening) active() bool {
	return o != nil && !o.complete && time.Since(o.at) <= 120*time.Second
}

type desired struct {
	active         bool
	viewers        int
	reason, source string
	result         chan bool
}
type capture struct {
	epoch, connection, fence uint64
	sending                  context.CancelFunc
	frameObserved            time.Time
	receipt                  *phone.CaptureDemandReceipt
	expiry                   *time.Timer
}
type Runtime struct {
	app                                           *App
	mu                                            sync.Mutex
	closed, blocked                               bool
	cold                                          map[string]any
	leases                                        map[string]*lease
	refs                                          map[string]int
	viewerGeneration, leaseSequence, idleSequence uint64
	idleTimer                                     *time.Timer
	opening                                       *opening
	desired                                       *desired
	reportReason                                  string
	startInflight                                 bool
	lastStart                                     time.Time
	capture                                       capture
	lastVerdict                                   string
	lastDropTotal                                 uint64
	handoffConnection, handoffEpoch               uint64
	candidate                                     *Candidate
	life                                          sync.RWMutex
	desiredWake, reportWake                       chan struct{}
	ctx                                           context.Context
	cancel                                        context.CancelFunc
	taskMu                                        sync.Mutex
	taskClosed                                    bool
	tasks                                         sync.WaitGroup
}

func newRuntime(a *App) (*Runtime, error) {
	ctx, cancel := context.WithTimeout(a.ctx, 1200*time.Millisecond)
	initial, err := a.store.Snapshot(ctx)
	cancel()
	if err != nil {
		return nil, localError("read initial stream control: " + err.Error())
	}
	ctx, cancel = context.WithCancel(a.ctx)
	cold := object(initial["coldRestart"])
	r := &Runtime{app: a, cold: cold, blocked: blocks(cold), leases: map[string]*lease{}, refs: map[string]int{}, desiredWake: make(chan struct{}, 1), reportWake: make(chan struct{}, 1), ctx: ctx, cancel: cancel}
	a.stream = r
	a.relay.SetHandlers(r.phoneEvent, func(err error) { r.phoneDisconnect(err) })
	r.task(r.desiredLoop)
	r.task(r.reportLoop)
	r.task(r.streamingLoop)
	r.task(func() { r.coldLoop(cold) })
	return r, nil
}
func (r *Runtime) task(fn func()) {
	r.taskMu.Lock()
	defer r.taskMu.Unlock()
	if r.taskClosed {
		return
	}
	r.tasks.Add(1)
	go func() { defer r.tasks.Done(); fn() }()
}
func (r *Runtime) close() {
	r.mu.Lock()
	r.closed = true
	r.clearCaptureLocked()
	if r.desired != nil && r.desired.result != nil {
		r.desired.result <- false
	}
	r.desired = nil
	r.reportReason = ""
	r.cancelIdleLocked()
	for _, l := range r.leases {
		l.timer.Stop()
	}
	clear(r.leases)
	clear(r.refs)
	r.mu.Unlock()
	// Drain the already-admitted lifecycle writer before releasing media ownership.
	r.life.Lock()
	for _, c := range r.app.clientList() {
		c.close("server_closed")
	}
	r.app.relay.Close()
	r.life.Unlock()
	r.cancel()
	r.taskMu.Lock()
	r.taskClosed = true
	r.taskMu.Unlock()
	r.tasks.Wait()
}
func (a *App) clientList() []*Client {
	a.clientsMu.Lock()
	defer a.clientsMu.Unlock()
	clients := make([]*Client, 0, len(a.clients))
	for _, c := range a.clients {
		clients = append(clients, c)
	}
	slices.SortFunc(clients, func(a, b *Client) int { return strings.Compare(a.id, b.id) })
	return clients
}
func (r *Runtime) demand() bool {
	r.app.clientsMu.Lock()
	active := len(r.app.clients) > 0
	r.app.clientsMu.Unlock()
	return active || r.app.relay.Snapshot().Viewers > 0
}
func (r *Runtime) isBlocked() bool { r.mu.Lock(); defer r.mu.Unlock(); return r.blocked }
func (r *Runtime) coldState() map[string]any {
	r.mu.Lock()
	defer r.mu.Unlock()
	raw, _ := json.Marshal(r.cold)
	v, _ := decodeJSON(raw)
	return object(v)
}
func (r *Runtime) pageWarm() map[string]any {
	now := time.Now()
	r.mu.Lock()
	defer r.mu.Unlock()
	count := 0
	var last time.Time
	for _, l := range r.leases {
		if l.kind == "page_open_warm" && l.until.After(now) {
			count++
			if l.until.After(last) {
				last = l.until
			}
		}
	}
	expires := ""
	if !last.IsZero() {
		expires = last.UTC().Format(time.RFC3339Nano)
	}
	return map[string]any{"retainedSessions": count, "expiresAt": expires}
}
func (r *Runtime) startOpening(session, run string) string {
	r.mu.Lock()
	defer r.mu.Unlock()
	id := "stream:" + time.Now().UTC().Format("20060102T150405.000000000Z") + ":" + randomID()
	r.opening = &opening{id, traceID("session", session), boundedRun(run), time.Now(), false}
	return id
}
func (r *Runtime) joinOpening(session, run string) string {
	r.mu.Lock()
	defer r.mu.Unlock()
	session = traceID("session", session)
	run = boundedRun(run)
	if session != "" && run != "" && r.opening.active() && r.opening.session == session && r.opening.run == run {
		return r.opening.id
	}
	return ""
}
func (r *Runtime) addLocked(session string) {
	if r.blocked || r.closed {
		return
	}
	if session != "" {
		r.refs[session]++
		if r.refs[session] > 1 {
			return
		}
	}
	r.app.relay.AddViewer()
	r.cancelIdleLocked()
	count := r.app.relay.Snapshot().Viewers
	r.queueDesiredLocked(true, count, "relay_viewer_added", "ticket_remote_relay", nil)
	r.reportLocked("relay_viewer_added")
}
func (r *Runtime) addViewer(session string) uint64 {
	r.life.RLock()
	defer r.life.RUnlock()
	r.mu.Lock()
	defer r.mu.Unlock()
	r.addLocked(strings.TrimSpace(session))
	return r.viewerGeneration
}
func (r *Runtime) removeLocked(session string) {
	remove := session == ""
	if session != "" {
		switch count := r.refs[session]; {
		case count > 1:
			r.refs[session]--
			return
		case count == 1:
			delete(r.refs, session)
			remove = true
		default:
			return
		}
	}
	if !remove {
		return
	}
	r.app.relay.RemoveViewer()
	count := r.app.relay.Snapshot().Viewers
	if count > 0 {
		r.queueDesiredLocked(true, count, "relay_viewer_removed", "ticket_remote_relay", nil)
	} else {
		r.scheduleIdleLocked("relay_viewer_removed")
	}
	r.reportLocked("relay_viewer_removed")
}
func (r *Runtime) removeViewer(session string, generation uint64) {
	r.life.RLock()
	defer r.life.RUnlock()
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.viewerGeneration == generation {
		r.removeLocked(strings.TrimSpace(session))
	}
}
func (r *Runtime) retainOpening(session string, hold time.Duration, kind, owner string) {
	r.life.RLock()
	defer r.life.RUnlock()
	r.mu.Lock()
	defer r.mu.Unlock()
	if strings.TrimSpace(session) == "" || hold <= 0 || r.blocked || r.closed {
		return
	}
	allowed := !r.opening.active() || r.opening.session != traceID("session", session)
	if owner != "" {
		allowed = r.opening.active() && r.opening.id == owner
	}
	if allowed {
		r.retainLocked(session, session, hold, kind, owner)
	}
}
func (r *Runtime) retainLocked(key, session string, hold time.Duration, kind, owner string) {
	existing := r.leases[key]
	if existing != nil && existing.owner != owner && owner == "" {
		return
	}
	if existing != nil {
		existing.timer.Stop()
	}
	r.leaseSequence++
	sequence := r.leaseSequence
	l := &lease{session: session, owner: owner, kind: kind, sequence: sequence, until: time.Now().Add(hold)}
	l.timer = time.AfterFunc(hold, func() {
		r.life.RLock()
		defer r.life.RUnlock()
		r.mu.Lock()
		defer r.mu.Unlock()
		if current := r.leases[key]; current != nil && current.sequence == sequence {
			delete(r.leases, key)
			r.removeLocked(current.session)
		}
	})
	r.leases[key] = l
	if existing == nil {
		r.addLocked(session)
	}
}
func (r *Runtime) retainPage(session string, opened time.Time) {
	r.life.RLock()
	defer r.life.RUnlock()
	r.mu.Lock()
	defer r.mu.Unlock()
	until := opened.Add(30 * time.Minute)
	if strings.TrimSpace(session) == "" || !until.After(time.Now()) || r.closed || r.blocked {
		return
	}
	key := "page_open_warm:" + session
	if existing := r.leases[key]; existing != nil && !existing.until.Before(until) {
		return
	}
	if hold := time.Until(until); hold > 0 {
		r.retainLocked(key, session, hold, "page_open_warm", "")
	}
}
func (r *Runtime) releaseOpening(session, owner string, complete bool) {
	r.life.RLock()
	defer r.life.RUnlock()
	r.mu.Lock()
	defer r.mu.Unlock()
	if complete && owner != "" && r.opening != nil && r.opening.id == owner {
		r.opening.complete = true
	}
	if owner == "" && r.opening.active() && r.opening.session == traceID("session", session) {
		return
	}
	if l := r.leases[session]; l != nil && l.owner == owner {
		delete(r.leases, session)
		l.timer.Stop()
		r.removeLocked(l.session)
	}
}
func (r *Runtime) prewarm(session, reason string, trace *string) {
	session = strings.TrimSpace(session)
	if session == "" {
		session = randomID()
	}
	owner := ""
	r.mu.Lock()
	if trace != nil {
		if *trace != "" && (!r.opening.active() || r.opening.id != *trace) {
			if r.opening.active() && r.opening.session == traceID("session", session) {
				r.mu.Unlock()
				return
			}
		} else {
			owner = *trace
		}
	} else if r.opening.active() && (r.opening.session == "" || r.opening.session == traceID("session", session)) {
		owner = r.opening.id
	} else {
		owner = "stream:" + time.Now().UTC().Format("20060102T150405.000000000Z") + ":" + randomID()
		r.opening = &opening{owner, traceID("session", session), "", time.Now(), false}
	}
	r.mu.Unlock()
	r.retainOpening(session, 30*time.Second, "prewarm", owner)
	r.ensureStarted(reason)
}
func revision() string { return strconv.FormatInt(time.Now().UnixNano(), 10) + "-" + randomID() }
func (r *Runtime) ensureStarted(reason string) {
	health := r.app.relay.Snapshot()
	if health.Viewers == 0 {
		return
	}
	r.app.hubMu.Lock()
	reusable := r.app.hub.reusable(health)
	r.app.hubMu.Unlock()
	if reusable {
		r.requestCapture()
		return
	}
	r.mu.Lock()
	if r.blocked || r.closed || r.startInflight || !r.lastStart.IsZero() && time.Since(r.lastStart) < 2*time.Second {
		r.mu.Unlock()
		return
	}
	r.startInflight = true
	r.lastStart = time.Now()
	r.mu.Unlock()
	reason = clean(reason, "stream_command")
	r.task(func() {
		r.life.RLock()
		defer r.life.RUnlock()
		r.mu.Lock()
		admitted := !r.blocked && !r.closed
		r.mu.Unlock()
		if admitted && r.demand() {
			b := r.app.activeBackend()
			rev := revision()
			id := clean(r.app.cfg.TicketID, "ticket") + ":" + clean(b.ID, "pixel") + ":" + rev + ":start"
			ctx, cancel := context.WithTimeout(r.ctx, 2*time.Second)
			_, err := r.app.store.Reducer(ctx, "append-stream-command", map[string]any{"ticketId": r.app.cfg.TicketID, "backendId": b.ID, "commandId": id, "commandType": "start", "revision": rev, "reason": reason, "payloadJson": "{\"source\":\"ticket_remote\"}", "ttlMillis": 120000, "nowArg": time.Now().UTC()})
			cancel()
			if err != nil {
				r.app.logError("stream_command_publish_failed", "start", err.Error(), map[string]any{"reason": reason})
			}
		}
		r.mu.Lock()
		r.startInflight = false
		r.mu.Unlock()
	})
}
func signal(wake chan struct{}) {
	select {
	case wake <- struct{}{}:
	default:
	}
}
func (r *Runtime) queueDesiredLocked(active bool, viewers int, reason, source string, result chan bool) {
	if r.blocked || r.closed {
		return
	}
	if r.desired != nil && r.desired.result != nil {
		r.desired.result <- false
	}
	r.desired = &desired{active, viewers, clean(reason, "stream_state"), clean(source, "ticket_remote"), result}
	signal(r.desiredWake)
}
func (r *Runtime) reportLocked(reason string) {
	if r.reportReason == "" {
		r.reportReason = clean(reason, "relay_state_changed")
		signal(r.reportWake)
	}
}
func (r *Runtime) report(reason string) { r.mu.Lock(); r.reportLocked(reason); r.mu.Unlock() }
func (r *Runtime) cancelIdleLocked() {
	r.idleSequence++
	if r.idleTimer != nil {
		r.idleTimer.Stop()
		r.idleTimer = nil
	}
}
func (r *Runtime) scheduleIdleLocked(reason string) {
	if r.closed || r.blocked {
		return
	}
	if r.demand() {
		r.cancelIdleLocked()
		return
	}
	r.cancelIdleLocked()
	sequence := r.idleSequence
	reason = clean(reason, "relay_no_video_clients")
	r.idleTimer = time.AfterFunc(60*time.Second, func() {
		r.mu.Lock()
		applies := r.idleSequence == sequence
		if applies {
			r.idleTimer = nil
		}
		r.mu.Unlock()
		if applies {
			r.task(func() { r.releaseIdle(reason) })
		}
	})
}
func (r *Runtime) scheduleIdle(reason string) {
	r.mu.Lock()
	r.scheduleIdleLocked(reason)
	r.mu.Unlock()
}
func (r *Runtime) releaseIdle(reason string) {
	result := make(chan bool, 1)
	r.life.RLock()
	r.mu.Lock()
	if r.closed || r.blocked || r.demand() {
		r.mu.Unlock()
		r.life.RUnlock()
		return
	}
	r.queueDesiredLocked(false, 0, reason, "ticket_remote_relay", result)
	r.mu.Unlock()
	r.life.RUnlock()
	select {
	case written := <-result:
		if written {
			r.app.logRuntime("ticket_remote_relay", "info", "stream_desired_state_idle_released", reason, map[string]any{"reason": reason})
			if err := r.publishReport(reason); err != nil {
				r.app.logError("relay_report_idle_release_failed", reason, err.Error(), map[string]any{"reason": reason})
			}
		}
	case <-r.ctx.Done():
	}
}
