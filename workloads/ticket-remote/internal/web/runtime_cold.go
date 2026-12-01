package web

import (
	"bufio"
	"bytes"
	"context"
	"time"
)

func blocks(value map[string]any) bool {
	switch text(value, "phase") {
	case "quiescing", "stopping", "confirmed", "failed":
		return true
	}
	return false
}
func (r *Runtime) quiesce() {
	r.life.Lock()
	defer r.life.Unlock()
	r.mu.Lock()
	defer r.mu.Unlock()
	r.cancelIdleLocked()
	r.clearCaptureLocked()
	r.capture.epoch = 0
	r.sliderFrame = sliderFrame{}
	if r.desired != nil && r.desired.result != nil {
		r.desired.result <- false
	}
	r.desired = nil
	for _, l := range r.leases {
		l.timer.Stop()
	}
	clear(r.leases)
	clear(r.refs)
	r.viewerGeneration++
	r.app.relay.Close()
	r.app.hubMu.Lock()
	r.app.hub.clearFrame()
	r.app.hub.configRaw = nil
	r.app.hub.epoch = 0
	r.app.hub.valid = false
	r.app.hubMu.Unlock()
	for _, client := range r.app.clientList() {
		client.close("cold_restart")
	}
	r.reportLocked("cold_restart_quiesced")
}
func (r *Runtime) advance(value map[string]any, phase string) {
	ctx, cancel := context.WithTimeout(r.ctx, 3*time.Second)
	defer cancel()
	_, err := r.app.store.Reducer(ctx, "advance-cold-restart", map[string]any{"ticketId": r.app.cfg.TicketID, "backendId": r.app.activeBackend().ID, "operationId": text(value, "operationId"), "phase": phase})
	if err != nil {
		r.app.logError("cold_restart_progress_failed", text(value, "operationId"), err.Error(), map[string]any{"phase": phase})
	}
}
func (r *Runtime) applyCold(value map[string]any, quiesced *string, hadViewers *bool) time.Time {
	blocked := blocks(value)
	r.mu.Lock()
	r.cold = value
	r.blocked = blocked
	r.mu.Unlock()
	var deadline time.Time
	if blocked && text(value, "phase") != "failed" {
		started := date(text(value, "startedAt"))
		remaining := time.Until(started.Add(15 * time.Second))
		if started.IsZero() || remaining < 0 {
			r.advance(value, "failed")
			return time.Time{}
		}
		deadline = time.Now().Add(remaining)
	}
	if blocked && *quiesced != text(value, "operationId") {
		*hadViewers = len(r.app.clientList()) > 0
		r.quiesce()
		*quiesced = text(value, "operationId")
	}
	switch text(value, "phase") {
	case "quiescing":
		r.advance(value, "stopping")
	case "confirmed":
		r.quiesce()
		health := r.app.relay.Snapshot()
		r.app.hubMu.Lock()
		config, frame, _ := r.app.hub.warmStart(nowUS())
		r.app.hubMu.Unlock()
		phase := "asleep"
		if health.Desired || health.Connected || health.Viewers != 0 || len(config) > 0 || frame != nil {
			phase = "failed"
		} else if *hadViewers {
			phase = "reloading"
		}
		r.advance(value, phase)
	}
	return deadline
}
func (r *Runtime) coldLoop(initial map[string]any) {
	quiesced := ""
	hadViewers := false
	deadline := r.applyCold(initial, &quiesced, &hadViewers)
	updates := make(chan map[string]any, 1)
	r.task(func() { r.watchCold(updates) })
	for {
		var timer *time.Timer
		var expired <-chan time.Time
		if !deadline.IsZero() {
			timer = time.NewTimer(max(0, time.Until(deadline)))
			expired = timer.C
		}
		var value map[string]any
		select {
		case <-r.ctx.Done():
			if timer != nil {
				timer.Stop()
			}
			return
		case value = <-updates:
			if timer != nil {
				timer.Stop()
			}
		case <-expired:
			deadline = time.Time{}
			r.advance(r.coldState(), "failed")
			continue
		}
		current := r.coldState()
		if text(value, "operationId") == text(current, "operationId") && text(value, "phase") == text(current, "phase") {
			continue
		}
		deadline = r.applyCold(value, &quiesced, &hadViewers)
	}
}
func (r *Runtime) watchCold(updates chan<- map[string]any) {
	for r.ctx.Err() == nil {
		ctx, cancel := context.WithCancel(r.ctx)
		response, err := r.app.store.Events(ctx, "/internal/v1/stream-control/events")
		if err == nil {
			deadline := time.AfterFunc(15*time.Second, cancel)
			scanner := bufio.NewScanner(response.Body)
			scanner.Buffer(make([]byte, 4096), 1024*1024)
			scanner.Split(func(data []byte, atEOF bool) (int, []byte, error) {
				if end := bytes.IndexByte(data, '\n'); end >= 0 {
					return end + 1, data[:end], nil
				}
				if atEOF {
					return len(data), nil, nil
				}
				return 0, nil, nil
			})
			for scanner.Scan() {
				line := scanner.Bytes()
				if len(line) >= 1024*1024 {
					break
				}
				deadline.Reset(15 * time.Second)
				if len(bytes.TrimSpace(line)) == 0 {
					continue
				}
				v, err := decodeJSON(line)
				if err != nil {
					break
				}
				value := object(v)
				if r.app.applyAuthority(value) != nil {
					break
				}
				r.advertiseHandoff()
				cold := map[string]any{"operationId": text(value, "operationId"), "phase": text(value, "phase"), "startedAt": text(value, "startedAt"), "updatedAt": text(value, "updatedAt"), "error": text(value, "error")}
				current := r.coldState()
				if text(cold, "operationId") != text(current, "operationId") || text(cold, "phase") != text(current, "phase") {
					select {
					case <-r.ctx.Done():
						deadline.Stop()
						cancel()
						response.Body.Close()
						return
					case updates <- cold:
					}
				}
			}
			deadline.Stop()
			response.Body.Close()
		}
		cancel()
		if r.ctx.Err() != nil {
			return
		}
		r.app.invalidateAuthority()
		r.advertiseHandoff()
		timer := time.NewTimer(time.Second)
		select {
		case <-r.ctx.Done():
			timer.Stop()
			return
		case <-timer.C:
		}
	}
}
