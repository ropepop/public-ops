package web

import (
	"context"
	"encoding/json"
	"fmt"
	"math"
	"slices"
	"strings"
	"time"
)

func (r *Runtime) desiredLoop() {
	for {
		select {
		case <-r.ctx.Done():
			return
		case <-r.desiredWake:
		}
		for {
			r.mu.Lock()
			update := r.desired
			r.desired = nil
			r.mu.Unlock()
			if update == nil {
				break
			}
			r.life.RLock()
			r.mu.Lock()
			fenced := r.blocked || r.closed
			r.mu.Unlock()
			written := true
			if !fenced && update.active == r.demand() {
				b := r.app.activeBackend()
				rev := revision()
				ctx, cancel := context.WithTimeout(r.ctx, 2*time.Second)
				_, err := r.app.store.Reducer(ctx, "set-stream-desired-state", map[string]any{"ticketId": r.app.cfg.TicketID, "backendId": b.ID, "desiredActive": update.active, "viewerCount": min(uint64(max(0, update.viewers)), uint64(math.MaxUint32)), "reason": update.reason, "revision": rev, "updatedBy": update.source, "nowArg": time.Now().UTC()})
				cancel()
				written = err == nil
				if written {
					r.app.logRuntime(update.source, "info", "stream_desired_state_publish_ok", rev, map[string]any{"desiredActive": update.active, "viewerCount": update.viewers, "backendId": b.ID, "reason": update.reason, "revision": rev})
				} else if r.ctx.Err() == nil {
					r.app.logError("stream_desired_state_publish_failed", update.source, err.Error(), map[string]any{"reason": update.reason, "active": update.active, "viewerCount": update.viewers})
					if update.result != nil {
						r.app.logError("stream_desired_state_idle_release_failed", update.reason, err.Error(), map[string]any{"reason": update.reason})
					}
				}
			}
			r.life.RUnlock()
			if update.result != nil {
				update.result <- written
			}
			if r.ctx.Err() != nil {
				return
			}
		}
	}
}
func (r *Runtime) reportLoop() {
	heartbeat := time.NewTicker(3 * time.Second)
	defer heartbeat.Stop()
	for {
		var reason string
		select {
		case <-r.ctx.Done():
			return
		case <-r.reportWake:
			timer := time.NewTimer(75 * time.Millisecond)
			select {
			case <-r.ctx.Done():
				timer.Stop()
				return
			case <-timer.C:
			}
			r.mu.Lock()
			reason = r.reportReason
			r.reportReason = ""
			r.mu.Unlock()
			if reason == "" {
				reason = "relay_state_changed"
			}
		case <-heartbeat.C:
			if !r.demand() {
				continue
			}
			reason = "video_socket_heartbeat"
		}
		if err := r.publishReport(reason); err != nil && r.ctx.Err() == nil {
			r.app.logError("relay_report_publish_failed", reason, err.Error(), map[string]any{"reason": reason})
		}
	}
}
func (r *Runtime) streamStatus(full bool) map[string]any {
	now := nowUS()
	health := r.app.relay.Snapshot()
	r.app.hubMu.Lock()
	var value map[string]any
	if full {
		value = r.app.hub.snapshot(now, health)
	} else {
		value = r.app.hub.status(now, health)
	}
	r.app.hubMu.Unlock()
	if !full {
		value["type"] = "stream_status"
		value["serverTime"] = time.Now().UTC()
	}
	return value
}
func (r *Runtime) publishReport(reason string) error {
	status := r.streamStatus(false)
	status["pageOpenWarm"] = r.pageWarm()
	status["reportReason"] = clean(reason, "relay_report")
	r.noteProductState(status, reason)
	for key := range status {
		if key == "startupTrace" || strings.HasSuffix(key, "AgoMillis") {
			delete(status, key)
		}
	}
	count, _ := uintValue(status["activeVideoClients"])
	frames, _ := json.Marshal(status["framesForwarded"])
	body, _ := json.Marshal(status)
	ctx, cancel := context.WithTimeout(r.ctx, 2*time.Second)
	defer cancel()
	_, err := r.app.store.Reducer(ctx, "update-relay-current-report", map[string]any{"ticketId": r.app.cfg.TicketID, "backendId": r.app.activeBackend().ID, "videoClients": min(count, uint64(math.MaxUint32)), "streamVerdict": clean(text(status, "streamVerdict"), "unknown"), "lastFrameAt": text(status, "lastFrameAt"), "framesForwarded": string(frames), "statusJson": string(body), "nowArg": time.Now().UTC()})
	return err
}
func (r *Runtime) noteProductState(status map[string]any, reason string) {
	verdict := clean(text(status, "streamVerdict"), "unknown")
	drops := uint64(0)
	switch values := status["dropReasons"].(type) {
	case map[string]uint64:
		for _, v := range values {
			drops += v
		}
	case map[string]any:
		for _, v := range values {
			n, _ := uintValue(v)
			drops += n
		}
	}
	r.mu.Lock()
	previous, old := r.lastVerdict, r.lastDropTotal
	r.lastVerdict = verdict
	r.lastDropTotal = max(old, drops)
	r.mu.Unlock()
	age, _ := uintValue(status["lastFrameAgoMillis"])
	if previous != "" && previous != verdict {
		r.app.logRuntime("ticket_remote_relay", "info", "stream_verdict_changed", "", map[string]any{"category": "stream", "action": "verdict_changed", "status": verdict, "reason": redact(reason), "backendId": r.app.activeBackend().ID, "count": 0, "state_previousVerdict": previous, "state_videoClients": status["activeVideoClients"], "state_lastFrameAgoMillis": min(age, uint64(math.MaxUint32)), "state_framesForwarded": status["framesForwarded"], "state_reportedAt": time.Now().UTC().Format(time.RFC3339)})
	}
	if drops > old && (old == 0 || drops-old >= 20) {
		r.app.logRuntime("ticket_remote_relay", "warn", "stream_frame_drop_threshold", "", map[string]any{"category": "stream", "action": "frame_drop_threshold", "status": "warn", "reason": redact(reason), "backendId": r.app.activeBackend().ID, "count": drops - old, "state_dropTotal": drops, "state_dropReasons": fmt.Sprintf("%v", status["dropReasons"]), "state_lastFrameAgoMillis": min(age, uint64(math.MaxUint32)), "state_framesForwarded": status["framesForwarded"]})
	}
}
func (r *Runtime) streamingLoop() {
	timer := time.NewTimer(0)
	defer timer.Stop()
	var pending chan bool
	var logged time.Time
	initialized := false
	for {
		select {
		case <-r.ctx.Done():
			return
		case <-timer.C:
			timer.Reset(time.Second)
		}
		if pending != nil {
			select {
			case success := <-pending:
				pending = nil
				initialized = initialized || success
				if !success && (logged.IsZero() || time.Since(logged) >= 30*time.Second) {
					r.app.logError("streaming_statistics_save_failed", "", "streaming save failed", map[string]any{})
					logged = time.Now()
				}
			default:
				continue
			}
		}
		now := time.Now()
		set := map[string]bool{}
		for _, client := range r.app.clientList() {
			select {
			case <-client.done:
				continue
			default:
			}
			client.videoMu.Lock()
			written := !client.video.closed && !client.video.streamingUntil.IsZero() && !now.After(client.video.streamingUntil)
			client.videoMu.Unlock()
			if written {
				set[asciiLower(strings.TrimSpace(client.email))] = true
			}
		}
		if initialized && len(set) == 0 {
			continue
		}
		emails := make([]string, 0, len(set))
		for email := range set {
			emails = append(emails, email)
		}
		slices.Sort(emails)
		second := time.Now().Unix()
		result := make(chan bool, 1)
		pending = result
		r.task(func() {
			ctx, cancel := context.WithTimeout(r.ctx, 2*time.Second)
			defer cancel()
			_, err := r.app.store.Reducer(ctx, "record-streaming-second", map[string]any{"ticketId": r.app.cfg.TicketID, "second": second, "emails": emails})
			result <- err == nil
		})
	}
}
func asciiLower(value string) string {
	b := []byte(value)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 32
		}
	}
	return string(b)
}
