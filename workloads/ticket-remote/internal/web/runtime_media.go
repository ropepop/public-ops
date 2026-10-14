package web

import (
	"context"
	"encoding/json"
	"math"
	"strconv"
	"strings"
	"time"

	"github.com/ropepop/ops/workloads/ticket-remote/internal/phone"
)

func (r *Runtime) clearCaptureLocked() {
	r.capture.frameObserved = time.Time{}
	if r.capture.sending != nil {
		r.capture.sending()
		r.capture.sending = nil
	}
	if r.capture.expiry != nil {
		r.capture.expiry.Stop()
		r.capture.expiry = nil
	}
	r.capture.receipt = nil
	r.capture.fence++
}
func (r *Runtime) phoneDisconnect(err error) {
	r.mu.Lock()
	if r.blocked || r.closed {
		r.mu.Unlock()
		return
	}
	r.handoffConnection, r.handoffEpoch = 0, 0
	r.candidate = nil
	if err != nil {
		r.app.logError("phone_stream_disconnected", "", err.Error(), nil)
	}
	r.clearCaptureLocked()
	r.capture.epoch = 0
	r.app.hubMu.Lock()
	r.app.hub.phoneReconnects++
	r.app.hubMu.Unlock()
	r.reportLocked("phone_stream_disconnected")
	r.app.clientsMu.Lock()
	count := len(r.app.clients)
	r.app.clientsMu.Unlock()
	if count == 0 {
		r.mu.Unlock()
		r.task(func() { r.releaseIdle("phone_stream_disconnected") })
	} else {
		r.scheduleIdleLocked("phone_stream_disconnected")
		r.mu.Unlock()
	}
}
func (r *Runtime) phoneEvent(event phone.Message) {
	observed := time.Now()
	r.mu.Lock()
	if r.blocked || r.closed {
		r.mu.Unlock()
		return
	}
	generation := event.ConnectionGeneration
	if generation != 0 {
		if r.capture.connection != 0 && r.capture.connection != generation {
			r.clearCaptureLocked()
			r.handoffConnection, r.handoffEpoch = 0, 0
			r.candidate = nil
		}
		r.capture.connection = generation
	}
	if event.ClockProbe != nil {
		c := event.ClockProbe
		r.app.hubMu.Lock()
		r.app.hub.calibrate(c.ServerSendUnixMicros, c.PhoneReceiveUptimeMicros, c.PhoneSendUptimeMicros, c.ServerReceiveUnixMicros)
		r.app.hubMu.Unlock()
		r.mu.Unlock()
		return
	}
	if event.Binary != nil {
		if r.capture.sending != nil {
			r.capture.frameObserved = observed
		}
		if r.capture.expiry != nil {
			r.capture.expiry.Stop()
			r.capture.expiry = nil
		}
		r.capture.receipt = nil
		r.app.hubMu.Lock()
		output := r.app.hub.forward(event.Binary, nowUS())
		r.app.hubMu.Unlock()
		candidate := r.candidate
		r.candidate = nil
		if candidate != nil {
			frame := parseFrame(event.Binary)
			if frame == nil || frame.epoch != candidate.epoch || frame.sequence != candidate.sequence {
				candidate = nil
			}
		}
		r.mu.Unlock()
		if output != nil {
			for _, client := range r.app.clientList() {
				r.app.authorityMu.Lock()
				selected := candidate != nil && r.app.authority.permits(client, candidate.requestID, time.Now().UnixMilli())
				if selected {
					client.videoMu.Lock()
					if client.video.armed(candidate.requestID) {
						ok := client.video.enqueueCandidate(output, *candidate)
						client.videoMu.Unlock()
						r.app.authorityMu.Unlock()
						if ok {
							client.signal()
						}
						continue
					}
					client.videoMu.Unlock()
				}
				r.app.authorityMu.Unlock()
				client.frame(output)
			}
		}
		r.requestCapture()
		return
	}
	raw := event.Text
	v, err := decodeJSON(raw)
	if err == nil {
		value := object(v)
		kind := text(value, "type")
		if kind != "config" {
			if uptime, ok := intValue(value["phoneUptimeMillis"]); ok {
				r.app.hubMu.Lock()
				r.app.hub.recordUptime(uptime, nowUS())
				r.app.hubMu.Unlock()
			}
		}
		version, _ := intValue(value["version"])
		switch kind {
		case "control_code_handoff_ready":
			epoch, _ := strconv.ParseUint(text(value, "streamEpoch"), 10, 64)
			r.app.hubMu.Lock()
			hub := &r.app.hub
			config, _ := decodeJSON(hub.configRaw)
			capable, _ := intValue(object(config)["controlCodeCandidateVersion"])
			allowed := version == 1 && generation != 0 && epoch != 0 && epoch == hub.epoch && len(hub.configRaw) > 0 && capable == 1
			r.app.hubMu.Unlock()
			if !allowed {
				r.mu.Unlock()
				return
			}
			r.handoffConnection, r.handoffEpoch = generation, epoch
			r.mu.Unlock()
			r.advertiseHandoff()
			return
		case "control_code_candidate":
			r.candidate = nil
			epoch, _ := strconv.ParseUint(text(value, "streamEpoch"), 10, 64)
			sequence, _ := strconv.ParseUint(text(value, "frameSequence"), 10, 64)
			request := text(value, "requestId")
			deadline, parseErr := strconv.ParseInt(text(value, "ackDeadlinePhoneUptimeMillis"), 10, 64)
			r.app.hubMu.Lock()
			hub := &r.app.hub
			now := nowUS()
			allowed := version == 1 && r.handoffConnection == generation && r.handoffEpoch == epoch && hub.calibrated(now) && sequence >= 1 && sequence <= protocolMax && request != "" && len(request) <= 160 && parseErr == nil
			if allowed {
				if deadline < math.MinInt64/1000 || deadline > math.MaxInt64/1000 {
					allowed = false
				} else {
					deadline *= 1000
					if deadline > math.MaxInt64-hub.clockOffset {
						allowed = false
					} else {
						deadline += hub.clockOffset
						if deadline < math.MinInt64+int64(hub.uncertainty) {
							allowed = false
						} else {
							deadline -= int64(hub.uncertainty)
							allowed = deadline > now && deadline <= now+20_000_000
						}
					}
				}
			}
			r.app.hubMu.Unlock()
			if allowed {
				r.candidate = &Candidate{request, epoch, sequence, deadline / 1000}
			}
			r.mu.Unlock()
			return
		case "ticket_state_event":
			r.mu.Unlock()
			return
		case "health":
			if uptime, ok := intValue(object(value["data"])["phoneUptimeMillis"]); ok {
				r.app.hubMu.Lock()
				r.app.hub.recordUptime(uptime, nowUS())
				r.app.hubMu.Unlock()
			}
			r.mu.Unlock()
			return
		case "config":
			r.handoffConnection, r.handoffEpoch = 0, 0
			r.candidate = nil
			value["controlCodeHandoffVersion"] = 0
			value["serverVersion"] = ServerVersion
			value["assetVersion"] = assetVersion()
			value["feedbackVersion"] = 2
			if asciiEqual(strings.TrimSpace(text(value, "frameDependencyMode")), "all_intra") {
				value["frameDependencyMode"] = "all_intra"
			}
			raw, _ = json.Marshal(value)
			r.app.hubMu.Lock()
			previous := r.app.hub.epoch
			if !r.app.hub.setConfig(raw, nowUS()) {
				r.app.hubMu.Unlock()
				r.mu.Unlock()
				return
			}
			epoch := r.app.hub.epoch
			if epoch != previous {
				r.clearCaptureLocked()
				r.capture.epoch = epoch
			}
			_, frame := r.app.hub.warmStart(nowUS())
			r.app.hubMu.Unlock()
			capable, _ := intValue(value["controlCodeCandidateVersion"])
			r.mu.Unlock()
			for _, client := range r.app.clientList() {
				client.config(raw, frame, nil)
			}
			if capable == 1 {
				r.task(func() { _ = r.app.relay.ControlCodeHandoff(r.ctx, epoch, generation) })
			}
			return
		}
	}
	r.mu.Unlock()
	for _, client := range r.app.clientList() {
		client.text(raw)
	}
}
func (r *Runtime) advertiseHandoff() {
	r.mu.Lock()
	r.app.hubMu.Lock()
	v, err := decodeJSON(r.app.hub.configRaw)
	if err != nil {
		r.app.hubMu.Unlock()
		r.mu.Unlock()
		return
	}
	config := object(v)
	r.app.authorityMu.Lock()
	available := r.handoffConnection == r.capture.connection && r.handoffEpoch == r.app.hub.epoch && r.handoffConnection != 0 && r.app.authority.available
	r.app.authorityMu.Unlock()
	want := int64(0)
	if available {
		want = 1
	}
	current, _ := intValue(config["controlCodeHandoffVersion"])
	if current == want {
		r.app.hubMu.Unlock()
		r.mu.Unlock()
		return
	}
	config["controlCodeHandoffVersion"] = want
	raw, _ := json.Marshal(config)
	r.app.hub.configRaw = append([]byte(nil), raw...)
	r.app.hubMu.Unlock()
	r.mu.Unlock()
	for _, client := range r.app.clientList() {
		client.config(raw, nil, nil)
	}
}
func (r *Runtime) candidateAllowed(client *Client, candidate *Candidate, generation uint64) bool {
	r.app.authorityMu.Lock()
	defer r.app.authorityMu.Unlock()
	client.videoMu.Lock()
	defer client.videoMu.Unlock()
	now := time.Now().UnixMilli()
	return now < candidate.ackDeadlineMS && client.video.generation == generation && client.video.armed(candidate.requestID) && r.app.authority.permits(client, candidate.requestID, now)
}
func (r *Runtime) useful(epoch uint64) bool {
	for _, client := range r.app.clientList() {
		client.videoMu.Lock()
		useful := client.video.useful(epoch)
		client.videoMu.Unlock()
		if useful {
			return true
		}
	}
	return false
}
func (r *Runtime) requestCapture() {
	r.app.hubMu.Lock()
	epoch := r.app.hub.epoch
	r.app.hubMu.Unlock()
	if epoch == 0 || !r.useful(epoch) {
		return
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.closed || r.blocked {
		return
	}
	if r.capture.epoch != 0 && r.capture.epoch != epoch {
		r.clearCaptureLocked()
	}
	r.capture.epoch = epoch
	if receipt := r.capture.receipt; receipt != nil && time.Now().Before(receipt.ExpiresAt) {
		return
	}
	if r.capture.receipt != nil {
		r.capture.receipt = nil
		if r.capture.expiry != nil {
			r.capture.expiry.Stop()
			r.capture.expiry = nil
		}
	}
	if r.capture.sending != nil {
		return
	}
	r.capture.fence++
	fence := r.capture.fence
	r.capture.frameObserved = time.Time{}
	ctx, cancel := context.WithCancel(r.ctx)
	r.capture.sending = cancel
	r.task(func() {
		defer cancel()
		if !r.useful(epoch) {
			r.finishCapture(fence, epoch, phone.CaptureDemandReceipt{}, localError("no useful viewer"))
			return
		}
		receipt, err := r.app.relay.SendCaptureDemand(ctx, epoch)
		r.finishCapture(fence, epoch, receipt, err)
	})
}
func (r *Runtime) finishCapture(fence, epoch uint64, receipt phone.CaptureDemandReceipt, err error) {
	r.mu.Lock()
	if r.closed || r.capture.fence != fence || r.capture.epoch != epoch || r.capture.sending == nil {
		r.mu.Unlock()
		return
	}
	r.capture.sending = nil
	observed := r.capture.frameObserved
	r.capture.frameObserved = time.Time{}
	if err != nil || receipt.StreamEpoch != epoch || receipt.Generation == 0 || receipt.ConnectionGeneration == 0 || r.capture.connection != 0 && r.capture.connection != receipt.ConnectionGeneration {
		r.mu.Unlock()
		return
	}
	if !observed.IsZero() && !observed.Before(receipt.SentAt) {
		r.mu.Unlock()
		r.requestCapture()
		return
	}
	r.capture.receipt = &receipt
	r.capture.expiry = time.AfterFunc(max(0, time.Until(receipt.ExpiresAt)), func() {
		r.mu.Lock()
		current := r.capture.receipt
		applies := !r.closed && current != nil && current.StreamEpoch == receipt.StreamEpoch && current.Generation == receipt.Generation && current.ConnectionGeneration == receipt.ConnectionGeneration
		if applies {
			r.capture.receipt = nil
			r.capture.expiry = nil
		}
		r.mu.Unlock()
		if applies {
			r.requestCapture()
		}
	})
	r.mu.Unlock()
}
