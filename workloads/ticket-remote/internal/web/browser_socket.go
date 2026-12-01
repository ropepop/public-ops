package web

import (
	"context"
	"encoding/json"
	"net/http"
	"net/url"
	"strings"
	"sync/atomic"
	"time"
	"unicode/utf8"

	"github.com/coder/websocket"
)

func (a *App) originAllowed(raw string) bool {
	raw = strings.TrimSpace(raw)
	_, host, ok := strings.Cut(raw, "://")
	if raw == "" || raw == "null" || !ok || strings.ContainsAny(host, "/?#") {
		return false
	}
	origin, err := url.Parse(raw)
	public, e := url.Parse(strings.TrimSpace(a.cfg.PublicBaseURL))
	if err != nil || e != nil || origin.Scheme != "http" && origin.Scheme != "https" || origin.User != nil || origin.RawQuery != "" || origin.Fragment != "" || origin.Path != "" && origin.Path != "/" {
		return false
	}
	port := func(u *url.URL) string {
		if p := u.Port(); p != "" {
			return p
		}
		if u.Scheme == "https" {
			return "443"
		}
		return "80"
	}
	return strings.EqualFold(origin.Scheme, public.Scheme) && strings.EqualFold(origin.Hostname(), public.Hostname()) && port(origin) == port(public)
}
func startupRun(req *requestContext) string {
	video, invalid := false, false
	var runs []string
	for _, header := range req.r.Header.Values("Sec-WebSocket-Protocol") {
		for _, v := range strings.Split(header, ",") {
			v = strings.TrimSpace(v)
			if v == "ticket.video.v1" {
				video = true
			} else if run := boundedRun(v); run != "" {
				runs = append(runs, run)
			} else if v != "" {
				invalid = true
			}
		}
	}
	if video && len(runs) == 1 && !invalid {
		return runs[0]
	}
	return ""
}
func (a *App) upgrade(w http.ResponseWriter, req *requestContext) {
	handlerStarted := time.Now()
	deny := func(out *Response) { req.finish(w, out) }
	if !a.originAllowed(req.r.Header.Get("Origin")) {
		deny(apiError(403, "bad_origin", "WebSocket origin is not allowed."))
		return
	}
	a.authorityMu.Lock()
	generation := a.authority.generation
	a.authorityMu.Unlock()
	membershipStarted := time.Now()
	m, denied := a.member(req, memberOptions{requireFresh: true, snapshotProjection: "membership"})
	membershipMillis := min(max(time.Since(membershipStarted).Milliseconds(), 0), 120000)
	email, session := "", ""
	var trial *TrialMeter
	admitted := false
	defer func() {
		if admitted {
			<-a.trialAdmission
		}
	}()
	if denied == nil {
		email, session = m.identity.Email, m.sessionID
		if session == "" {
			session = a.sessionID(req)
		}
		a.authorityMu.Lock()
		available, changed := a.authority.available, a.authority.generation != generation || !a.authority.members[email]
		a.authorityMu.Unlock()
		if !available {
			deny(apiError(503, "membership_unavailable", ""))
			return
		}
		if changed {
			deny(apiError(403, "membership_changed", ""))
			return
		}
	} else {
		missing := apiError(401, "trial_or_member_required", "")
		if denied.Status == http.StatusServiceUnavailable {
			missing = apiError(503, "membership_unavailable", "")
		}
		guest, err := a.auth.ValidateGuestSession(req.cookie(trialCookie), time.Now())
		if err != nil {
			deny(missing)
			return
		}
		invite, err := a.trialStatus(req.r.Context(), guest)
		until, _ := intValue(invite["resultDeliveryUntilMs"])
		if err != nil || ended(invite) || text(invite, "activeSessionId") != guest.SessionID || invite["status"] != "trial_active" && until <= time.Now().UnixMilli() {
			deny(trialLookupFailure(err, missing))
			return
		}
		select {
		case a.trialAdmission <- struct{}{}:
			admitted = true
		case <-req.r.Context().Done():
			return
		case <-a.ctx.Done():
			return
		}
		invite, err = a.trialStatus(req.r.Context(), guest)
		if err != nil || text(invite, "activeSessionId") != guest.SessionID || ended(invite) {
			deny(trialLookupFailure(err, apiError(403, "trial_unavailable", "")))
			return
		}
		page := req.q("trial_page")
		if len(page) != 32 {
			deny(apiError(400, "trial_page_required", ""))
			return
		}
		for _, c := range a.clientList() {
			if c.trial != nil && c.trial.invitationID == guest.InvitationID && c.trialPage != page {
				deny(response(409, map[string]any{"ok": false, "needsTakeover": true}))
				return
			}
		}
		a.closeTrialClients(guest.InvitationID)
		invite, err = a.trialStatus(req.r.Context(), guest)
		if err != nil {
			deny(trialLookupFailure(err, apiError(403, "trial_unavailable", "")))
			return
		}
		trial = newTrialMeter(a, guest, invite)
		email, session = guest.ActorID(), guest.SessionID
	}
	r := a.stream
	if r == nil {
		deny(apiError(503, "stream_unavailable", ""))
		return
	}
	a.hubMu.Lock()
	opening := "cold"
	if a.hub.reusable(a.relay.Snapshot()) {
		opening = "warm"
	} else if a.hub.epoch != 0 {
		opening = "recovery"
	}
	a.hubMu.Unlock()
	trace := r.joinOpening(session, startupRun(req))
	visibility := req.q("visibility")
	if visibility != "visible" && visibility != "hidden" {
		visibility = ""
	}
	queue := newVideoQueue()
	queue.visibility = visibility
	for _, cookie := range req.cookies {
		w.Header().Add("Set-Cookie", cookie)
	}
	handlerToAcceptMillis := min(max(time.Since(handlerStarted).Milliseconds(), 0), 120000)
	socket, err := websocket.Accept(w, req.r, &websocket.AcceptOptions{Subprotocols: []string{"ticket.video.v1"}, InsecureSkipVerify: true, CompressionMode: websocket.CompressionDisabled})
	if err != nil {
		return
	}
	socket.SetReadLimit(32768)
	c := &Client{id: randomID(), email: email, sessionID: session, trialPage: req.q("trial_page"), trial: trial, video: queue, wake: make(chan struct{}, 1), done: make(chan struct{}), startupTrace: trace, socket: socket, writer: make(chan struct{}, 1)}
	a.authorityMu.Lock()
	a.clientsMu.Lock()
	identities, sessions := 0, 0
	for _, client := range a.clients {
		if asciiEqual(strings.TrimSpace(client.email), strings.TrimSpace(email)) {
			identities++
		}
		if strings.TrimSpace(client.sessionID) == strings.TrimSpace(session) {
			sessions++
		}
	}
	accepted := (trial != nil || a.authority.available && a.authority.generation == generation && a.authority.members[email]) && len(a.clients) < 64 && identities < 8 && sessions < 4
	if accepted {
		// Queue the opening clock sample before phone events can enqueue configuration or pictures.
		raw, _ := json.Marshal(map[string]any{
			"type": "opening", "openingClass": opening,
			"serverReceiveUnixMicros": handlerStarted.UnixMicro(), "serverSendUnixMicros": nowUS(),
		})
		c.text(raw)
		a.clients[c.id] = c
	}
	a.clientsMu.Unlock()
	a.authorityMu.Unlock()
	if admitted {
		<-a.trialAdmission
		admitted = false
	}
	if !accepted {
		closeSocket(socket, websocket.StatusPolicyViolation, "connection limit reached", 2*time.Second)
		return
	}
	a.runSocket(r, c, membershipMillis, handlerToAcceptMillis)
}
func closeSocket(socket *websocket.Conn, code websocket.StatusCode, reason string, budget time.Duration) {
	done := make(chan struct{})
	go func() { defer close(done); _ = socket.Close(code, reason) }()
	timer := time.NewTimer(budget)
	defer timer.Stop()
	select {
	case <-done:
		return
	case <-timer.C:
		_ = socket.CloseNow()
		<-done
	}
}
func streamCloseReason(reason string) string {
	switch reason {
	case "access_removed", "membership_unavailable", "result_authority_removed", "cold_restart", "server_closed",
		"handoff_config_changed", "receipt_timeout", "queue_closed", "trial_ended", "write_timeout", "write_failed", "socket_closed":
		return reason
	}
	return "unknown"
}
func (a *App) runSocket(r *Runtime, c *Client, membershipMillis, handlerToAcceptMillis int64) {
	generation := r.addViewer(c.sessionID)
	if c.trial == nil {
		r.retainOpening(c.sessionID, 30*time.Second, "public_open_grace", c.startupTrace)
	}
	a.hubMu.Lock()
	a.hub.activeClients++
	a.hub.videoConnections++
	a.hub.lastClientAt = nowUS()
	config, frame, sliderMark := a.hub.warmStart(a.hub.lastClientAt)
	c.seedVideo(config, frame, sliderMark)
	a.hubMu.Unlock()
	detail := map[string]any{"video": true, "version": ServerVersion, "visibility": c.video.visibility, "handlerToAcceptMillis": handlerToAcceptMillis}
	if c.trial == nil {
		detail["membershipMillis"] = membershipMillis
	}
	a.logRuntime("ticket_remote_relay", "info", "video_socket_open", traceID("browser", c.sessionID), detail)
	r.requestCapture()
	r.report("video_socket_open")
	ctx, cancel := context.WithCancel(a.ctx)
	stop := context.AfterFunc(ctx, func() { c.close("socket_closed") })
	defer stop()
	writerDone := make(chan struct{})
	go func() { defer close(writerDone); a.writeSocket(ctx, r, c) }()
	last := atomic.Int64{}
	last.Store(time.Now().UnixNano())
	pingDone := make(chan struct{})
	go func() {
		defer close(pingDone)
		timer := time.NewTimer(4 * time.Second)
		defer timer.Stop()
		for {
			select {
			case <-ctx.Done():
				return
			case <-c.done:
				c.videoMu.Lock()
				revoked := c.video.closeReason == "access_removed"
				c.videoMu.Unlock()
				code, reason := websocket.StatusNormalClosure, "closed"
				if revoked {
					code, reason = websocket.StatusPolicyViolation, "access_removed"
				}
				// Cancelling Read closes this library's transport before its close frame.
				closeSocket(c.socket, code, reason, 100*time.Millisecond)
				cancel()
				return
			case <-timer.C:
			}
			idle := time.Since(time.Unix(0, last.Load()))
			if idle < 4*time.Second {
				timer.Reset(4*time.Second - idle)
				continue
			}
			ping, stop := context.WithTimeout(ctx, 3*time.Second)
			err := c.socket.Ping(ping)
			stop()
			if err != nil {
				cancel()
				return
			}
			last.Store(time.Now().UnixNano())
			timer.Reset(4 * time.Second)
		}
	}()
	peerCloseCode := websocket.StatusCode(0)
	for {
		kind, raw, err := c.socket.Read(ctx)
		if err != nil {
			peerCloseCode = websocket.CloseStatus(err)
			break
		}
		last.Store(time.Now().UnixNano())
		if kind != websocket.MessageText {
			continue
		}
		if !utf8.Valid(raw) {
			closeSocket(c.socket, websocket.StatusInvalidFramePayloadData, "invalid UTF-8", 100*time.Millisecond)
			break
		}
		value, err := decodeJSON(raw)
		if err != nil {
			continue
		}
		v := object(value)
		switch text(v, "type") {
		case "control_code_arm", "control_code_disarm":
			version, ok := uintValue(v["version"])
			if !ok || version != 1 {
				continue
			}
			a.authorityMu.Lock()
			c.videoMu.Lock()
			request := text(v, "requestId")
			generation, _ := uintValue(v["configGeneration"])
			wake := false
			if v["type"] == "control_code_disarm" {
				if c.video.generation == generation && c.video.armed(request) {
					c.video.disarm()
				}
			} else if a.authority.available {
				wake = c.video.armRequest(request, generation)
			}
			c.videoMu.Unlock()
			a.authorityMu.Unlock()
			if wake {
				c.signal()
			}
		case "stream_feedback":
			c.videoMu.Lock()
			outcome := c.video.feedback(raw)
			hidden := c.video.visibility != "visible"
			c.videoMu.Unlock()
			if c.trial != nil && hidden {
				c.trial.pause(false)
			}
			if outcome.released {
				c.signal()
			}
			if outcome.released || outcome.becameVisible {
				r.requestCapture()
			}
			if outcome.presented && !c.presented.Swap(true) {
				r.releaseOpening(c.sessionID, c.startupTrace, true)
			}
		case "clock_probe":
			c.videoMu.Lock()
			out := c.video.clockResponse(raw, nowUS(), time.Now())
			c.videoMu.Unlock()
			if out != nil {
				c.text(out)
			}
		case "client_log":
			event, detail := browserLog(raw)
			if event == "" {
				continue
			}
			opening := event == "ticket_opening"
			if opening && c.openingLogged.Swap(true) {
				continue
			}
			c.logMu.Lock()
			local := c.logRate.allow()
			c.logMu.Unlock()
			a.browserLogMu.Lock()
			global := a.browserLogRate.allow()
			a.browserLogMu.Unlock()
			if local && global {
				level := "warn"
				if opening {
					level = "info"
				}
				a.logRuntime("ticket_remote_browser", level, event, traceID("browser", c.sessionID), detail)
			}
		}
	}
	c.close("socket_closed")
	cancel()
	<-writerDone
	<-pingDone
	if c.trial != nil {
		c.trial.pause(true)
	}
	a.clientsMu.Lock()
	delete(a.clients, c.id)
	a.clientsMu.Unlock()
	a.hubMu.Lock()
	a.hub.activeClients = max(0, a.hub.activeClients-1)
	a.hubMu.Unlock()
	if !c.presented.Load() && c.trial == nil {
		r.retainOpening(c.sessionID, 30*time.Second, "public_open_grace", c.startupTrace)
	}
	c.videoMu.Lock()
	detail = map[string]any{"video": true, "closeReason": streamCloseReason(c.video.closeReason)}
	c.videoMu.Unlock()
	if peerCloseCode >= 1000 && peerCloseCode <= 4999 {
		detail["peerCloseCode"] = int(peerCloseCode)
	}
	a.logRuntime("ticket_remote_relay", "info", "video_socket_closed", traceID("browser", c.sessionID), detail)
	r.report("video_socket_closed")
	r.scheduleIdle("relay_no_video_clients")
	r.removeViewer(c.sessionID, generation)
	c.videoMu.Lock()
	revoked := c.video.closeReason == "access_removed"
	c.videoMu.Unlock()
	code, reason := websocket.StatusNormalClosure, "closed"
	if revoked {
		code, reason = websocket.StatusPolicyViolation, "access_removed"
	}
	closeSocket(c.socket, code, reason, 100*time.Millisecond)
}
func (a *App) writeSocket(ctx context.Context, r *Runtime, c *Client) {
	for {
		c.videoMu.Lock()
		c.video.expireReceipt(time.Now())
		item, deadline, closed := c.video.nextItem(), c.video.receiptDeadline, c.video.closed
		c.videoMu.Unlock()
		if closed {
			c.close("queue_closed")
			return
		}
		if item == nil {
			wait := time.Hour * 24
			if !deadline.IsZero() {
				wait = max(0, time.Until(deadline))
			}
			timer := time.NewTimer(wait)
			select {
			case <-ctx.Done():
				timer.Stop()
				return
			case <-c.done:
				timer.Stop()
				return
			case <-c.wake:
				timer.Stop()
			case <-timer.C:
			}
			continue
		}
		deadline = time.Now().Add(2 * time.Second)
		kind := websocket.MessageText
		var data []byte
		if item.control != nil {
			data = item.control.data
		}
		frame := item.frame
		if frame != nil {
			if c.trial != nil {
				c.videoMu.Lock()
				visible := c.video.visibility == "visible"
				c.videoMu.Unlock()
				if !visible {
					c.videoMu.Lock()
					c.video.clearInflight(frame)
					c.videoMu.Unlock()
					c.trial.pause(false)
					continue
				}
				if c.trial.admit() != nil {
					c.close("trial_ended")
					closeSocket(c.socket, websocket.StatusPolicyViolation, "trial unavailable", 2*time.Second)
					return
				}
				if frame.expired(time.Now()) {
					c.videoMu.Lock()
					c.video.clearInflight(frame)
					c.videoMu.Unlock()
					c.trial.pause(false)
					continue
				}
			}
			deadline = minTime(frame.expiresAt(), time.Now().Add(3*time.Second))
			kind, data = websocket.MessageBinary, frame.data
		}
		write, cancel := context.WithDeadline(ctx, deadline)
		if c.trial != nil && frame != nil {
			cancel()
			write, cancel = c.trial.writeContext(ctx, deadline)
		}
		select {
		case c.writer <- struct{}{}:
		case <-write.Done():
			cancel()
			c.close("write_timeout")
			return
		case <-c.done:
			cancel()
			return
		}
		err := error(nil)
		if frame != nil && frame.candidate != nil {
			if !r.candidateAllowed(c, frame.candidate, frame.generation) {
				err = context.Canceled
			} else {
				err = c.socket.Write(write, websocket.MessageText, frame.candidate.announcement(frame.generation))
				if err == nil && !r.candidateAllowed(c, frame.candidate, frame.generation) {
					err = context.Canceled
				}
			}
		}
		if err == nil && frame != nil && frame.sliderMark.context != "" {
			err = c.socket.Write(write, websocket.MessageText, frame.sliderAnnouncement())
		}
		if err == nil {
			err = c.socket.Write(write, kind, data)
		}
		<-c.writer
		timed := write.Err() != nil
		cancel()
		if err != nil {
			reason := "write_failed"
			if timed {
				reason = "write_timeout"
			}
			c.close(reason)
			return
		}
		c.videoMu.Lock()
		if frame != nil {
			c.video.frameWritten(frame, time.Now())
		} else {
			current := c.video.configWritten(item.control)
			c.videoMu.Unlock()
			if current {
				r.requestCapture()
			}
			continue
		}
		c.videoMu.Unlock()
		if c.trial != nil {
			c.trial.written(frame)
		}
	}
}
func minTime(a, b time.Time) time.Time {
	if a.Before(b) {
		return a
	}
	return b
}
