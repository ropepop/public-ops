package web

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"math"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

type Candidate struct {
	requestID       string
	epoch, sequence uint64
	ackDeadlineMS   int64
}

func (c *Candidate) announcement(generation uint64) []byte {
	raw, _ := json.Marshal(map[string]any{"type": "control_code_candidate", "version": 1, "requestId": c.requestID, "streamEpoch": strconv.FormatUint(c.epoch, 10), "frameSequence": strconv.FormatUint(c.sequence, 10), "configGeneration": generation, "ackDeadlineUnixMillis": c.ackDeadlineMS})
	return raw
}

type arm struct {
	requestID     string
	until         time.Time
	ackDeadlineMS int64
	authorized    bool
}
type QueuedFrame struct {
	data       []byte
	meta       Frame
	queuedAt   time.Time
	visualAge  time.Duration
	generation uint64
	candidate  *Candidate
}

func (f *QueuedFrame) expiresAt() time.Time       { return f.queuedAt.Add(max(0, 3*time.Second-f.visualAge)) }
func (f *QueuedFrame) expired(now time.Time) bool { return now.After(f.expiresAt()) }

type Control struct {
	data              []byte
	config            bool
	epoch, generation uint64
}
type VideoItem struct {
	control *Control
	frame   *QueuedFrame
}
type FeedbackOutcome struct{ presented, released, becameVisible bool }
type VideoQueue struct {
	closed                                                                          bool
	closeReason                                                                     string
	ready                                                                           bool
	epoch, generation, configWrittenEpoch, configWrittenGeneration, writtenSequence uint64
	inflight, pending                                                               *QueuedFrame
	receiptSequence                                                                 uint64
	receiptDeadline                                                                 time.Time
	visibility                                                                      string
	streamingUntil                                                                  time.Time
	controls                                                                        []Control
	controlBytes                                                                    int
	evidence                                                                        []uint64
	received, decoded, rendered, presented                                          uint64
	lastProbe                                                                       time.Time
	probesDropped                                                                   uint64
	handoff                                                                         bool
	arm                                                                             *arm
}

func newVideoQueue() VideoQueue { return VideoQueue{visibility: "visible"} }
func (q *VideoQueue) close(reason string) {
	q.disarm()
	q.streamingUntil = time.Time{}
	q.closed = true
	q.closeReason = reason
	q.inflight = nil
	q.pending = nil
	q.receiptSequence = 0
	q.receiptDeadline = time.Time{}
}
func (q *VideoQueue) expireReceipt(now time.Time) bool {
	if !q.receiptDeadline.IsZero() && !now.Before(q.receiptDeadline) {
		q.close("receipt_timeout")
		return true
	}
	return false
}
func (q *VideoQueue) useful(epoch uint64) bool {
	return !q.closed && q.visibility != "hidden" && epoch != 0 && q.epoch == epoch && q.generation > 0 && q.configWrittenEpoch == epoch && q.configWrittenGeneration == q.generation && q.receiptSequence == 0 && (q.inflight == nil || q.received == q.inflight.meta.sequence) && q.pending == nil
}
func (q *VideoQueue) enqueueText(raw []byte) bool {
	v, _ := decodeJSON(raw)
	payload := object(v)
	epoch, _ := uintValue(payload["streamEpoch"])
	config := payload["type"] == "config"
	accepted := q.control(Control{data: append([]byte(nil), raw...), config: config, epoch: epoch})
	if accepted && config {
		q.ready = true
	}
	return accepted
}
func (q *VideoQueue) enqueueConfig(raw, frame []byte, expected *uint64) bool {
	if expected != nil && *expected != q.generation {
		return false
	}
	v, err := decodeJSON(raw)
	if err != nil {
		return false
	}
	value := object(v)
	if value["type"] != "config" {
		return false
	}
	epoch, _ := uintValue(value["streamEpoch"])
	if !q.control(Control{data: append([]byte(nil), raw...), config: true, epoch: epoch}) {
		return false
	}
	q.ready = true
	if len(frame) > 0 && len(frame) <= frameMax {
		if meta := parseFrame(frame); meta != nil && meta.keyframe && meta.epoch == epoch {
			if age, ok := meta.visualAge(nowUS()); ok {
				q.pending = &QueuedFrame{append([]byte(nil), frame...), *meta, time.Now(), time.Duration(age) * time.Microsecond, q.generation, nil}
			}
		}
	}
	return true
}
func (q *VideoQueue) control(message Control) bool {
	if q.closed {
		return false
	}
	if message.config {
		q.disarm()
		v, err := decodeJSON(message.data)
		if err != nil {
			return false
		}
		value := object(v)
		h, _ := intValue(value["controlCodeHandoffVersion"])
		q.handoff = h == 1
		if q.generation == math.MaxUint64 || value["type"] != "config" {
			return false
		}
		value["feedbackVersion"] = 2
		value["feedbackConfigGeneration"] = q.generation + 1
		message.data, _ = json.Marshal(value)
	}
	if len(message.data) == 0 || len(message.data) > 64*1024 {
		return false
	}
	if message.config {
		q.lastProbe = time.Time{}
		q.streamingUntil = time.Time{}
		q.inflight = nil
		controls := q.controls[:0]
		for _, item := range q.controls {
			if !item.config {
				controls = append(controls, item)
			}
		}
		q.controls = controls
		q.controlBytes = 0
		for _, item := range controls {
			q.controlBytes += len(item.data)
		}
		q.pending = nil
		q.epoch = message.epoch
		q.generation++
		message.generation = q.generation
		q.configWrittenEpoch = 0
		q.configWrittenGeneration = 0
		q.writtenSequence = 0
		q.evidence = nil
		q.received = 0
		q.decoded = 0
		q.rendered = 0
		q.presented = 0
		q.receiptSequence = 0
		q.receiptDeadline = time.Time{}
	}
	for len(q.controls) >= 16 || q.controlBytes+len(message.data) > 64*1024 {
		index := -1
		for i, item := range q.controls {
			if !item.config {
				index = i
				break
			}
		}
		if index < 0 {
			if !message.config {
				return false
			}
			index = 0
		}
		q.controlBytes -= len(q.controls[index].data)
		q.controls = append(q.controls[:index], q.controls[index+1:]...)
	}
	q.controlBytes += len(message.data)
	q.controls = append(q.controls, message)
	return true
}
func (q *VideoQueue) enqueueFrame(raw []byte) bool { return q.enqueuePicture(raw, nil) }
func (q *VideoQueue) enqueueCandidate(raw []byte, candidate Candidate) bool {
	if !q.armed(candidate.requestID) || (q.inflight != nil && q.inflight.candidate != nil) {
		return false
	}
	deadline := candidate.ackDeadlineMS
	if q.arm.ackDeadlineMS != 0 {
		deadline = min(deadline, q.arm.ackDeadlineMS)
	}
	if deadline <= time.Now().UnixMilli() {
		return false
	}
	candidate.ackDeadlineMS = deadline
	if !q.enqueuePicture(raw, &candidate) {
		return false
	}
	q.arm.ackDeadlineMS = deadline
	q.arm.authorized = true
	return true
}
func (q *VideoQueue) enqueuePicture(raw []byte, candidate *Candidate) bool {
	if len(raw) > frameMax {
		return false
	}
	meta := parseFrame(raw)
	if meta == nil || !meta.keyframe {
		return false
	}
	age, ok := meta.visualAge(nowUS())
	if !ok || q.closed || q.generation == 0 || meta.epoch != q.epoch {
		return false
	}
	if candidate != nil && (candidate.epoch != meta.epoch || candidate.sequence != meta.sequence) || candidate == nil && q.pending != nil && q.pending.candidate != nil && !q.pending.expired(time.Now()) {
		return false
	}
	newest := q.writtenSequence
	if q.inflight != nil {
		newest = max(newest, q.inflight.meta.sequence)
	}
	if q.pending != nil {
		newest = max(newest, q.pending.meta.sequence)
	}
	if meta.sequence <= newest {
		return false
	}
	q.pending = &QueuedFrame{append([]byte(nil), raw...), *meta, time.Now(), time.Duration(age) * time.Microsecond, q.generation, candidate}
	return true
}
func (q *VideoQueue) armRequest(request string, generation uint64) bool {
	if q.closed || !q.handoff || q.visibility != "visible" || generation != q.generation || q.configWrittenGeneration != generation || !validRequestID(request) {
		return false
	}
	if q.arm != nil && q.arm.requestID == request && (!time.Now().Before(q.arm.until) || q.arm.ackDeadlineMS != 0 && time.Now().UnixMilli() >= q.arm.ackDeadlineMS) {
		return false
	}
	if q.arm == nil || q.arm.requestID != request {
		q.disarm()
		q.arm = &arm{requestID: request, until: time.Now().Add(300 * time.Second)}
	}
	raw, _ := json.Marshal(map[string]any{"type": "control_code_armed", "version": 1, "requestId": request, "configGeneration": generation})
	return q.enqueueText(raw)
}
func validRequestID(v string) bool {
	if len(v) == 0 || len(v) > 160 {
		return false
	}
	for _, b := range []byte(v) {
		if !(b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= '0' && b <= '9' || strings.ContainsRune("._:-", rune(b))) {
			return false
		}
	}
	return true
}
func (q *VideoQueue) armed(request string) bool {
	return !q.closed && q.handoff && q.visibility == "visible" && q.arm != nil && q.arm.requestID == request && time.Now().Before(q.arm.until) && (q.arm.ackDeadlineMS == 0 || time.Now().UnixMilli() < q.arm.ackDeadlineMS)
}
func (q *VideoQueue) authorizedRequest() string {
	if q.arm != nil && q.arm.authorized {
		return q.arm.requestID
	}
	return ""
}
func (q *VideoQueue) handoffInflight() bool { return q.inflight != nil && q.inflight.candidate != nil }
func (q *VideoQueue) disarm() {
	q.arm = nil
	if q.pending != nil && q.pending.candidate != nil {
		q.pending = nil
	}
}
func (q *VideoQueue) nextItem() *VideoItem {
	if q.closed {
		return nil
	}
	if len(q.controls) > 0 {
		item := q.controls[0]
		q.controls = q.controls[1:]
		q.controlBytes -= len(item.data)
		return &VideoItem{control: &item}
	}
	if q.receiptSequence != 0 {
		return nil
	}
	item := q.pending
	q.pending = nil
	if item == nil || item.expired(time.Now()) {
		return nil
	}
	q.inflight = item
	return &VideoItem{frame: item}
}
func (q *VideoQueue) clearInflight(frame *QueuedFrame) {
	if q.inflight == frame {
		q.inflight = nil
	}
}
func (q *VideoQueue) frameWritten(frame *QueuedFrame, now time.Time) {
	q.clearInflight(frame)
	if q.closed || frame.generation != q.generation {
		return
	}
	q.streamingUntil = frame.expiresAt()
	q.epoch = frame.meta.epoch
	q.writtenSequence = frame.meta.sequence
	q.evidence = append(q.evidence, frame.meta.sequence)
	if len(q.evidence) > 128 {
		q.evidence = q.evidence[len(q.evidence)-128:]
	}
	if q.received < frame.meta.sequence {
		q.receiptSequence = frame.meta.sequence
		q.receiptDeadline = now.Add(3 * time.Second)
	}
}
func (q *VideoQueue) configWritten(message *Control) bool {
	if !message.config || message.epoch == 0 || message.generation == 0 || q.closed || message.epoch != q.epoch || message.generation != q.generation {
		return false
	}
	q.configWrittenEpoch = message.epoch
	q.configWrittenGeneration = message.generation
	return true
}

type Feedback struct {
	Type                     string `json:"type"`
	Version                  uint32 `json:"version"`
	Epoch                    uint64 `json:"epoch"`
	ConfigGeneration         uint64 `json:"configGeneration"`
	ReceivedSequence         uint64 `json:"receivedSequence"`
	DecodedSequence          uint64 `json:"decodedSequence"`
	RenderedSequence         uint64 `json:"renderedSequence"`
	PresentedSequence        uint64 `json:"presentedSequence"`
	RenderedKeyframeSequence uint64 `json:"renderedKeyframeSequence"`
	DecoderQueueSize         int64  `json:"decoderQueueSize"`
	RenderedVisualAgeMillis  int64  `json:"renderedVisualAgeMillis"`
	AgeKnown                 bool   `json:"ageKnown"`
	Visibility               string `json:"visibility"`
}

func parseFeedback(raw []byte) *Feedback {
	fields, err := strictFields(raw, []string{"type", "version", "epoch", "configGeneration", "receivedSequence", "decodedSequence", "renderedSequence", "presentedSequence", "renderedKeyframeSequence", "decoderQueueSize", "renderedVisualAgeMillis", "ageKnown", "visibility"}, []string{"type", "version", "epoch", "configGeneration"})
	if err != nil {
		return nil
	}
	var f Feedback
	body, _ := json.Marshal(fields)
	if json.Unmarshal(body, &f) != nil || f.Type != "stream_feedback" || f.Version != 2 || f.ConfigGeneration == 0 || (f.Visibility != "" && f.Visibility != "visible" && f.Visibility != "hidden") {
		return nil
	}
	return &f
}
func (q *VideoQueue) feedback(raw []byte) FeedbackOutcome {
	out := FeedbackOutcome{}
	v := parseFeedback(raw)
	if v == nil || q.closed || v.Epoch != q.epoch || v.ConfigGeneration != q.generation {
		return out
	}
	early := v.ReceivedSequence > q.writtenSequence && q.inflight != nil && q.inflight.generation == v.ConfigGeneration && q.inflight.meta.epoch == v.Epoch && q.inflight.meta.sequence == v.ReceivedSequence
	if v.DecodedSequence > v.ReceivedSequence || v.RenderedSequence > v.DecodedSequence || v.PresentedSequence > v.RenderedSequence || v.RenderedKeyframeSequence > v.ReceivedSequence || (v.ReceivedSequence > q.writtenSequence && !early) || v.ReceivedSequence < q.received || v.DecodedSequence < q.decoded || v.RenderedSequence < q.rendered || v.PresentedSequence < q.presented {
		return out
	}
	q.received, q.decoded, q.rendered, q.presented = v.ReceivedSequence, v.DecodedSequence, v.RenderedSequence, v.PresentedSequence
	previous := q.visibility
	if v.Visibility != "" {
		q.visibility = v.Visibility
	}
	if q.visibility == "hidden" {
		q.disarm()
	}
	out.becameVisible = previous == "hidden" && q.visibility == "visible"
	out.released = early
	if q.receiptSequence != 0 && v.ReceivedSequence == q.receiptSequence {
		q.receiptSequence = 0
		q.receiptDeadline = time.Time{}
		out.released = true
	}
	if v.PresentedSequence > 0 && v.Visibility == "visible" {
		for _, s := range q.evidence {
			if s == v.PresentedSequence {
				out.presented = true
				break
			}
		}
	}
	return out
}
func (q *VideoQueue) clockResponse(raw []byte, receivedUS int64, at time.Time) []byte {
	fields, err := strictFields(raw, []string{"type", "version", "probeId", "configGeneration", "clientSendUnixMicros"}, []string{"type", "version", "probeId", "configGeneration", "clientSendUnixMicros"})
	if err != nil {
		return nil
	}
	var v struct {
		Type                 string `json:"type"`
		Version              uint32 `json:"version"`
		ProbeID              string `json:"probeId"`
		ConfigGeneration     uint64 `json:"configGeneration"`
		ClientSendUnixMicros int64  `json:"clientSendUnixMicros"`
	}
	body, _ := json.Marshal(fields)
	if json.Unmarshal(body, &v) != nil || v.Type != "clock_probe" || v.Version != 1 || !validProbeID(v.ProbeID) || v.ConfigGeneration == 0 || v.ClientSendUnixMicros <= 0 || v.ClientSendUnixMicros > int64(protocolMax) || receivedUS <= 0 || receivedUS > int64(protocolMax) {
		return nil
	}
	if v.ConfigGeneration != q.generation || !q.lastProbe.IsZero() && (at.Before(q.lastProbe) || at.Sub(q.lastProbe) < 250*time.Millisecond) {
		q.probesDropped++
		return nil
	}
	q.lastProbe = at
	sent := nowUS()
	if sent < receivedUS || sent > int64(protocolMax) {
		sent = receivedUS
	}
	raw, _ = json.Marshal(map[string]any{"type": "clock_probe_result", "version": 1, "probeId": v.ProbeID, "configGeneration": q.generation, "clientSendUnixMicros": v.ClientSendUnixMicros, "serverReceiveUnixMicros": receivedUS, "serverSendUnixMicros": sent})
	return raw
}
func validProbeID(value string) bool { return len(value) <= 64 && validRequestID(value) }

// Current media structs deny unknown fields, aliases, duplicates and nulls.
func strictFields(raw []byte, names, required []string) (map[string]json.RawMessage, error) {
	if !utf8.Valid(raw) {
		return nil, errors.New("invalid UTF-8")
	}
	if err := decodeCurrentJSON(raw, new(any)); err != nil {
		return nil, err
	}
	d := json.NewDecoder(bytes.NewReader(raw))
	token, err := d.Token()
	if err != nil || token != json.Delim('{') {
		return nil, errors.New("invalid media object")
	}
	fields := map[string]json.RawMessage{}
	for d.More() {
		key, err := d.Token()
		if err != nil {
			return nil, err
		}
		name, ok := key.(string)
		if !ok {
			return nil, errors.New("invalid field")
		}
		allowed := false
		for _, n := range names {
			if n == name {
				allowed = true
				break
			}
		}
		if _, exists := fields[name]; !allowed || exists {
			return nil, errors.New("unknown or duplicate field")
		}
		var value json.RawMessage
		if err := d.Decode(&value); err != nil {
			return nil, err
		}
		if bytes.Equal(bytes.TrimSpace(value), []byte("null")) {
			return nil, errors.New("null media field")
		}
		fields[name] = value
	}
	if _, err = d.Token(); err != nil {
		return nil, err
	}
	var extra any
	if d.Decode(&extra) != io.EOF {
		return nil, errors.New("invalid media tail")
	}
	for _, name := range required {
		if _, ok := fields[name]; !ok {
			return nil, errors.New("missing media field")
		}
	}
	return fields, nil
}
