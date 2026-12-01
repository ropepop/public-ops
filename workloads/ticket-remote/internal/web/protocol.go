package web

import (
	"encoding/binary"
	"encoding/json"
	"math"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/exampleowner/ops/workloads/ticket-remote/internal/phone"
)

const frameHeader = 93
const frameMax = 2*1024*1024 + frameHeader
const frameMaxAgeUS = int64(3_000_000)
const protocolMax = uint64(9_007_199_254_740_991)

type Frame struct {
	data                                      []byte
	keyframe                                  bool
	epoch, sequence, attempt, codecGeneration uint64
	stages                                    [5]uint64
	calibration, uncertainty                  uint64
}

func parseFrame(raw []byte) *Frame {
	if len(raw) < frameHeader || string(raw[:4]) != "TSF3" {
		return nil
	}
	field := func(i int) uint64 { return binary.BigEndian.Uint64(raw[5+i*8 : 13+i*8]) }
	return &Frame{
		data: raw, keyframe: raw[4]&1 == 1, epoch: field(0), sequence: field(1),
		attempt: field(2), codecGeneration: field(3),
		stages:      [5]uint64{field(4), field(5), field(6), field(7), field(8)},
		calibration: field(9), uncertainty: field(10),
	}
}
func (f *Frame) validStages() bool {
	if f.attempt == 0 || f.codecGeneration == 0 || f.stages[0] == 0 {
		return false
	}
	for i := 1; i < 5; i++ {
		if f.stages[i-1] > f.stages[i] {
			return false
		}
	}
	return true
}
func (f *Frame) visualAge(now int64) (int64, bool) {
	if f.stages[0] < 1_000_000_000_000_000 || f.uncertainty > 2_000_000 || f.stages[0] > math.MaxInt64 {
		return 0, false
	}
	age := now - int64(f.stages[0])
	if age < -250_000 {
		return 0, false
	}
	age = max(0, age) + int64(f.uncertainty)
	return age, age <= frameMaxAgeUS
}

type Hub struct {
	config                                                                     map[string]any
	configRaw                                                                  []byte
	valid                                                                      bool
	epoch                                                                      uint64
	lastUptimeMS, clockOffset, clockAt                                         int64
	clockBounded                                                               bool
	clockGeneration, uncertainty                                               uint64
	lastFrame                                                                  *Frame
	lastSliderMark                                                             sliderFrameMark
	sliderFrameVersion                                                         int64
	receivedAt, frameAt, sourceAt                                              int64
	lastEpoch, sequence                                                        uint64
	observedAgeMS                                                              int64
	frameUncertainty, admittedEpoch, admittedSequence, sourceFrames, forwarded uint64
	dropped                                                                    map[string]uint64
	configMismatches, regressedConfigs, rejectedClocks                         uint64
	activeClients                                                              int
	videoConnections, phoneReconnects                                          uint64
	lastConfigAt, lastClientAt                                                 int64
	startTimeouts                                                              uint64
	startError                                                                 string
	startErrorAt                                                               int64
}

func canonicalConfig(epoch uint64, uptime int64) map[string]any {
	return map[string]any{"type": "config", "codec": "avc1.42C028", "transport": "hardware-h264-annexb", "captureMode": "display_hardware_h264", "captureSource": "display_surface_capture", "captureMethod": "app_process_mediacodec_surface_display_capture", "displayCapture": true,
		"width": int64(994), "height": int64(2046), "sourceWidth": int64(1080), "sourceHeight": int64(2424), "sourceLeftCrop": int64(4), "sourceTopCrop": int64(200), "sourceRightCrop": int64(3), "sourceBottomCrop": int64(3), "sourceVisibleWidth": int64(1073), "sourceVisibleHeight": int64(2221), "bitrate": int64(8_000_000),
		"qualityProfile": "hardware_h264_crisp_all_intra_1fps", "colorCorrection": "red_blue_swap_high_brightness_sdr_gpu_paint_r1.08_g1.05_b1.03", "colorStandard": "bt709_limited_sdr", "frameDependencyMode": "all_intra", "fps": int64(1), "sourceFps": int64(1), "keyframeIntervalFrames": int64(1), "frameEnvelope": "tsf3", "streamEpoch": epoch, "phoneUptimeMillis": uptime}
}
func asciiEqual(a, b string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range len(a) {
		x, y := a[i], b[i]
		if x >= 'A' && x <= 'Z' {
			x += 32
		}
		if y >= 'A' && y <= 'Z' {
			y += 32
		}
		if x != y {
			return false
		}
	}
	return true
}
func intValue(v any) (int64, bool) {
	switch n := v.(type) {
	case json.Number:
		x, e := strconv.ParseInt(string(n), 10, 64)
		return x, e == nil
	case int64:
		return n, true
	case int:
		return int64(n), true
	case uint64:
		if n <= math.MaxInt64 {
			return int64(n), true
		}
	}
	return 0, false
}
func uintValue(v any) (uint64, bool) {
	switch n := v.(type) {
	case json.Number:
		x, e := strconv.ParseUint(string(n), 10, 64)
		return x, e == nil
	case uint64:
		return n, true
	case int64:
		if n >= 0 {
			return uint64(n), true
		}
	case int:
		if n >= 0 {
			return uint64(n), true
		}
	}
	return 0, false
}
func (h *Hub) setConfig(raw []byte, now int64) bool {
	v, err := decodeJSON(raw)
	if err != nil {
		return false
	}
	input, ok := v.(map[string]any)
	if !ok {
		return false
	}
	keys := make([]string, 0, len(input))
	for k := range input {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	decoded := map[string]any{}
	for field, want := range canonicalConfig(0, 0) {
		var supplied any
		for _, key := range keys {
			if asciiEqual(key, field) {
				supplied = input[key]
				break
			}
		}
		switch want.(type) {
		case string:
			if supplied == nil {
				decoded[field] = ""
			} else if s, ok := supplied.(string); ok {
				decoded[field] = s
			} else {
				return false
			}
		case bool:
			if supplied == nil {
				decoded[field] = false
			} else if b, ok := supplied.(bool); ok {
				decoded[field] = b
			} else {
				return false
			}
		case uint64:
			if supplied == nil {
				decoded[field] = uint64(0)
			} else if n, ok := uintValue(supplied); ok {
				decoded[field] = n
			} else {
				return false
			}
		default:
			if supplied == nil {
				decoded[field] = int64(0)
			} else if n, ok := intValue(supplied); ok {
				decoded[field] = n
			} else {
				return false
			}
		}
	}
	if decoded["type"] != "config" {
		return false
	}
	epoch, _ := uintValue(decoded["streamEpoch"])
	uptime, _ := intValue(decoded["phoneUptimeMillis"])
	restarted := uptime > 0 && h.lastUptimeMS > 0 && uptime < h.lastUptimeMS
	if h.epoch != 0 && epoch != 0 && epoch < h.epoch && !restarted {
		h.regressedConfigs++
		return false
	}
	oldEpoch, oldEnvelope := h.epoch, h.config["frameEnvelope"]
	for _, f := range []string{"frameDependencyMode", "frameEnvelope"} {
		decoded[f] = strings.ToLower(strings.TrimSpace(text(decoded, f)))
	}
	h.valid = epoch != 0
	for k, want := range canonicalConfig(epoch, uptime) {
		if k != "phoneUptimeMillis" && decoded[k] != want {
			h.valid = false
		}
	}
	h.epoch = epoch
	h.lastConfigAt = now
	h.recordUptime(uptime, now)
	h.config = decoded
	if !h.valid {
		h.configMismatches++
		h.configRaw = nil
		h.clearFrame()
		return false
	}
	if oldEpoch != 0 && (epoch != oldEpoch || oldEnvelope != h.config["frameEnvelope"]) {
		h.clearFrame()
	}
	h.configRaw = append([]byte(nil), raw...)
	return true
}
func (h *Hub) clearFrame() {
	h.lastFrame = nil
	h.lastSliderMark = sliderFrameMark{}
	h.receivedAt = 0
	h.frameAt = 0
	h.sourceAt = 0
	h.lastEpoch = 0
	h.sequence = 0
	h.observedAgeMS = 0
	h.frameUncertainty = 0
}
func (h *Hub) recordUptime(uptime, now int64) {
	if uptime <= 0 || uptime > math.MaxInt64/1000 || uptime*1000 >= now {
		return
	}
	if h.lastUptimeMS > 0 && uptime < h.lastUptimeMS {
		h.clockBounded = false
		h.clockAt = 0
	}
	h.lastUptimeMS = uptime
}
func clockMapping(t0, t1, t2, t3 int64) (int64, uint64, bool) {
	if t0 <= 0 || t3 < t0 || t1 <= 0 || t2 < t1 {
		return 0, 0, false
	}
	lower, upper := t0-t1, t3-t2
	if lower <= 0 || upper < lower {
		return 0, 0, false
	}
	width := uint64(upper - lower)
	return lower + int64(width/2), (width + 1) / 2, true
}
func (h *Hub) calibrate(t0, t1, t2, t3 int64) bool {
	offset, uncertainty, ok := clockMapping(t0, t1, t2, t3)
	if !ok || uncertainty > 2_000_000 || t2/1000 <= 0 || t2 > math.MaxInt64-offset {
		h.rejectedClocks++
		return false
	}
	h.clockOffset = offset
	h.uncertainty = uncertainty
	h.clockAt = t3
	h.clockBounded = true
	h.lastUptimeMS = t2 / 1000
	h.clockGeneration++
	return true
}
func (h *Hub) calibrated(now int64) bool {
	return h.clockBounded && h.clockAt > 0 && now >= h.clockAt && now-h.clockAt <= 5_000_000
}

// The private socket gives this hub ownership of each message. Once admitted,
// its calibrated header and encoded picture are immutable for every viewer.
func (h *Hub) forward(raw []byte, now int64) *Frame {
	if len(raw) == 0 {
		return nil
	}
	h.sourceFrames++
	out, reason := h.admit(raw, now)
	if reason != "" {
		if h.dropped == nil {
			h.dropped = map[string]uint64{}
		}
		h.dropped[reason]++
		return nil
	}
	return out
}
func (h *Hub) admit(raw []byte, now int64) (*Frame, string) {
	f := parseFrame(raw)
	if f == nil {
		return nil, "invalid"
	}
	if len(raw) > frameMax {
		return nil, "oversize"
	}
	if h.epoch != 0 && h.epoch != f.epoch {
		return nil, "wrong_epoch"
	}
	if !h.valid {
		return nil, "all_intra_config_mismatch"
	}
	if f.epoch == 0 || f.sequence == 0 || len(raw) <= frameHeader {
		return nil, "invalid"
	}
	if !f.keyframe {
		return nil, "unexpected_delta"
	}
	if h.admittedEpoch == f.epoch && f.sequence <= h.admittedSequence {
		return nil, "non_monotonic"
	}
	if !f.validStages() {
		return nil, "timestamp"
	}
	if !h.calibrated(now) {
		return nil, "uncalibrated"
	}
	var stages [5]uint64
	for i, v := range f.stages {
		if v > math.MaxInt64 || int64(v) > math.MaxInt64-h.clockOffset {
			return nil, "timestamp"
		}
		wall := int64(v) + h.clockOffset
		if wall <= 0 {
			return nil, "timestamp"
		}
		stages[i] = uint64(wall)
	}
	if now-int64(stages[4]) < -(250_000 + int64(h.uncertainty)) {
		return nil, "future_clock"
	}
	ageMS := (max(0, now-int64(stages[0])) + int64(h.uncertainty)) / 1000
	if ageMS > 3000 {
		return nil, "forward_age"
	}
	f.stages, f.calibration, f.uncertainty = stages, h.clockGeneration, h.uncertainty
	for i, v := range stages {
		binary.BigEndian.PutUint64(raw[37+8*i:], v)
	}
	binary.BigEndian.PutUint64(raw[77:85], f.calibration)
	binary.BigEndian.PutUint64(raw[85:93], f.uncertainty)
	h.forwarded++
	h.receivedAt = now
	h.sourceAt = int64(stages[0])
	h.frameAt = h.sourceAt - int64(h.uncertainty)
	h.lastEpoch = f.epoch
	h.sequence = f.sequence
	h.admittedEpoch = f.epoch
	h.admittedSequence = f.sequence
	h.observedAgeMS = ageMS
	h.frameUncertainty = h.uncertainty
	h.lastFrame = f
	return f, ""
}
func (h *Hub) visualAgeMS(now int64) (int64, bool) {
	if h.receivedAt == 0 {
		return 0, false
	}
	return h.observedAgeMS + max(0, (now-h.receivedAt)/1000), true
}
func (h *Hub) warmStart(now int64) ([]byte, *Frame, sliderFrameMark) {
	if h.epoch == 0 || len(h.configRaw) == 0 {
		return nil, nil, sliderFrameMark{}
	}
	age, ok := h.visualAgeMS(now)
	if h.lastEpoch == h.epoch && h.lastFrame != nil && h.receivedAt > 0 && now-h.receivedAt <= frameMaxAgeUS && ok && age <= 3000 {
		return append([]byte(nil), h.configRaw...), h.lastFrame, h.lastSliderMark
	}
	return append([]byte(nil), h.configRaw...), nil, sliderFrameMark{}
}
func (h *Hub) reusable(health phone.Health) bool {
	return health.Desired && health.Connected && health.StreamState == "streaming" && h.epoch != 0 && h.lastEpoch == h.epoch && len(h.configRaw) > 0
}
func (h *Hub) status(now int64, health phone.Health) map[string]any {
	age, known := h.visualAgeMS(now)
	fresh := known && age >= 0 && age <= 3000
	visual := h.epoch != 0 && h.lastEpoch == h.epoch && known && age <= 3000
	verdict := "waiting_keyframe"
	switch {
	case !h.valid:
		verdict = "invalid_source_config"
	case h.activeClients == 0 && visual && health.Desired && health.Connected && health.StreamState == "streaming":
		verdict = "live"
	case h.activeClients == 0:
		verdict = "idle"
	case !health.Desired || !health.Connected:
		verdict = "preparing_phone"
	case visual:
		verdict = "live"
	case h.receivedAt > 0 && !known:
		verdict = "timing_uncertain"
	case known && age > 3000:
		verdict = "stale_recovering"
	}
	continuity := verdict == "live" && fresh
	live := continuity && h.config["frameEnvelope"] == "tsf3" && h.calibrated(now)
	if verdict == "live" && !live {
		verdict = "stale_recovering"
	}
	if !known {
		age = -1
	}
	ago := int64(-1)
	if h.frameAt != 0 {
		ago = (now - h.frameAt) / 1000
	}
	drops := map[string]uint64{}
	for k, v := range h.dropped {
		drops[k] = v
	}
	v := map[string]any{"mode": "live_latest_all_intra", "allIntraConfigAdvertised": h.config["frameDependencyMode"] == "all_intra", "allIntraConfigValid": h.valid, "allIntraConfigMismatchCount": h.configMismatches, "regressedConfigDropCount": h.regressedConfigs, "streamVerdict": verdict, "freshnessState": "STALE", "live": live, "continuity": continuity, "liveFrameMaxAgeMillis": 3000, "liveFreshMaxAgeMillis": 3000, "bridgeForwardFrameMaxAgeMillis": 3000, "phoneClockCalibrated": h.calibrated(now), "phoneClockBoundedCalibrated": h.calibrated(now), "phoneClockCalibrationGeneration": h.clockGeneration, "phoneClockUncertaintyMillis": h.uncertainty / 1000, "phoneClockFutureToleranceMillis": 250, "framesForwarded": h.forwarded, "sourceFramesReceived": h.sourceFrames, "dropReasons": drops, "lastFrameAt": iso(h.frameAt), "lastFrameReceivedAt": iso(h.receivedAt), "lastFrameSourceEstimateAt": iso(h.sourceAt), "lastFrameUncertaintyMillis": h.frameUncertainty / 1000, "lastFrameAgoMillis": ago, "lastFrameVisualAgeKnown": known, "lastFrameVisualAgeMillis": age, "lastFrameSequence": h.sequence, "activeVideoClients": h.activeClients, "streamEpoch": h.epoch, "phoneConnected": health.Connected, "phoneDesired": health.Desired, "phoneStreamState": health.StreamState, "phoneViewers": health.Viewers, "phoneLastError": health.LastError, "phoneStartTimeouts": h.startTimeouts, "phoneStartError": h.startError}
	if fresh {
		v["freshnessState"] = "LIVE_FRESH"
	}
	for _, key := range []string{"frameDependencyMode", "fps", "sourceFps", "keyframeIntervalFrames", "frameEnvelope"} {
		if value, ok := h.config[key]; ok {
			v[key] = value
		} else if key == "frameDependencyMode" || key == "frameEnvelope" {
			v[key] = ""
		} else {
			v[key] = 0
		}
	}
	return v
}
func (h *Hub) snapshot(now int64, health phone.Health) map[string]any {
	v := h.status(now, health)
	for k, item := range map[string]any{"path": "https_websocket_h264", "warmStartFrameMaxAgeMillis": 3000, "phoneClockCalibrationMaxAgeMillis": 5000, "phoneClockBounded": h.clockBounded, "phoneClockProbeRejections": h.rejectedClocks, "lastPhoneUptimeMillis": h.lastUptimeMS, "videoConnections": h.videoConnections, "phoneReconnects": h.phoneReconnects, "lastRelayEvent": map[string]any{"event": "", "at": ""}, "recentRelayEvents": nil} {
		v[k] = item
	}
	for _, key := range []string{"codec", "transport", "captureMode", "width", "height", "displayCapture"} {
		if value, ok := h.config[key]; ok {
			v[key] = value
		} else if key == "width" || key == "height" {
			v[key] = 0
		} else if key == "displayCapture" {
			v[key] = false
		} else {
			v[key] = ""
		}
	}
	for key, at := range map[string]int64{"lastBoundedPhoneClockAt": h.clockAt, "lastConfigAt": h.lastConfigAt, "lastFrameAt": h.frameAt, "lastFrameReceivedAt": h.receivedAt, "lastFrameSourceEstimateAt": h.sourceAt, "lastVideoClientAt": h.lastClientAt, "phoneStartErrorAt": h.startErrorAt} {
		v[key] = iso(at)
		ago := int64(-1)
		if at != 0 {
			ago = (now - at) / 1000
		}
		v[key+"AgoMillis"] = ago
	}
	return v
}
func iso(micros int64) string {
	if micros == 0 {
		return ""
	}
	return time.UnixMicro(micros).UTC().Format(time.RFC3339Nano)
}
func nowUS() int64 { return time.Now().UnixMicro() }
