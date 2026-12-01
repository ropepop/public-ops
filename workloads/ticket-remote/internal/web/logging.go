package web

import (
	"context"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"encoding/json"
	"math"
	"net/http"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

var redactionPatterns = []*regexp.Regexp{
	regexp.MustCompile(`(?i)https?://[^\s"']+|\b(?:bearer|token|password|secret|cookie|authorization|prompt)\b|\b\d{2,}\b`),
	regexp.MustCompile(`[A-Za-z0-9+/=_-]{32,}`), regexp.MustCompile(`(?i)[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}`), regexp.MustCompile(`\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b`), regexp.MustCompile(`(?i)(?:/Users/|/home/|/root/|[A-Z]:\\Users\\)[^\s"']*`),
}

func redact(v string) string {
	v = strings.Join(strings.Fields(v), " ")
	if len(v) > 240 {
		end := 240
		for !utf8.RuneStart(v[end]) {
			end--
		}
		v = v[:end]
	}
	for _, pattern := range redactionPatterns {
		v = pattern.ReplaceAllString(v, "[redacted]")
	}
	return v
}
func clean(value, fallback string) string {
	value = strings.TrimSpace(value)
	if value == "" {
		value = strings.TrimSpace(fallback)
	}
	if value == "" {
		return "unknown"
	}
	runes := []rune(value)
	if len(runes) > 180 {
		runes = runes[:180]
	}
	for i, c := range runes {
		if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || strings.ContainsRune("_-:.", c)) {
			runes[i] = '_'
		}
	}
	return string(runes)
}
func traceID(prefix, value string) string {
	if strings.TrimSpace(value) == "" {
		return ""
	}
	h := sha256.Sum256([]byte(value))
	return clean(prefix, "trace") + "_" + hex.EncodeToString(h[:4])
}
func boundedRun(value string) string {
	value = strings.TrimSpace(value)
	if len(value) != 47 || !strings.HasPrefix(value, "ticket.startup.") {
		return ""
	}
	for _, b := range []byte(value[15:]) {
		if !(b >= '0' && b <= '9' || b >= 'a' && b <= 'f') {
			return ""
		}
	}
	return value
}
func safeDetail(value any) map[string]any {
	in := object(value)
	out := map[string]any{}
	keys := []string{}
	for k := range in {
		keys = append(keys, k)
	}
	slices.Sort(keys)
	for _, inputKey := range keys {
		if len(out) == 32 {
			break
		}
		key := clean(inputKey, "field")
		runes := []rune(key)
		if len(runes) > 64 {
			runes = runes[:64]
		}
		for i, c := range runes {
			if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || c == '_' || c == '-') {
				runes[i] = '_'
			}
		}
		key = string(runes)
		normalized := strings.NewReplacer("_", "", "-", "").Replace(strings.ToLower(key))
		denied := slices.Contains([]string{"code", "value", "image", "payload", "raw", "detailjson", "row"}, normalized)
		for _, part := range []string{"token", "password", "secret", "authorization", "cookie", "digits", "controlcode", "imagebase64", "payloadjson", "prompt", "telegram", "userid", "chatid", "email", "session", "jwt", "credential", "privatekey", "apikey", "resulttext", "ocr", "rawpayload"} {
			denied = denied || strings.Contains(normalized, part)
		}
		if denied {
			continue
		}
		v := in[inputKey]
		switch v := v.(type) {
		case nil, bool, json.Number, float64, int, int64, uint64:
			out[key] = v
		case string:
			metric := false
			for _, suffix := range []string{"age", "agemillis", "bytes", "clients", "count", "duration", "durationmillis", "epoch", "frames", "height", "length", "millis", "restarts", "sequence", "timestamp", "timestampmillis", "width"} {
				metric = metric || strings.HasSuffix(normalized, suffix)
			}
			if n, err := strconv.ParseInt(v, 10, 64); metric && v != "" && len(v) <= 16 && err == nil && n >= 0 && n <= 9_999_999_999_999_999 {
				out[key] = n
			} else {
				out[key] = redact(v)
			}
		default:
			out[key] = "present"
		}
	}
	return out
}
func failed(event, level string) bool {
	if level == "warn" || level == "failed" || level == "error" {
		return true
	}
	return strings.Contains(event, "failed") || strings.Contains(event, "timeout") || strings.Contains(event, "error")
}
func compact(event, level string) string {
	switch event {
	case "video_socket_open", "video_socket_opened", "relay_viewer_added":
		return "stream_opened"
	case "video_socket_closed", "video_socket_closed_intentional", "relay_viewer_removed", "viewer_idle_disconnected", "stream_desired_state_idle_released":
		return "stream_closed"
	case "keyframe_request", "stream_keyframe_command_queued", "keyframe_while_phone_disconnected", "h264_first_frame_nudge":
		return "keyframe_requested"
	case "stream_desired_state_publish_ok":
		return "stream_changed"
	}
	if strings.Contains(event, "keyframe") {
		if failed(event, level) {
			return "keyframe_failed"
		}
		return "keyframe_requested"
	}
	if strings.Contains(event, "recover") {
		if failed(event, level) {
			return "stream_failed"
		}
		return "stream_recovery_requested"
	}
	return event
}
func errorKind(value string) string {
	v := strings.ToLower(value)
	for _, row := range []struct {
		markers []string
		kind    string
	}{{[]string{"cancelled", "canceled"}, "cancelled"}, {[]string{"timeout", "timed out", "deadline"}, "timeout"}, {[]string{"rate limit", "too many requests"}, "rate_limited"}, {[]string{"unauthorized", "forbidden", "permission denied", "authentication"}, "authorization_failed"}, {[]string{"not found"}, "not_found"}, {[]string{"conflict", "already exists"}, "conflict"}, {[]string{"invalid", "bad request", "validation"}, "invalid_request"}, {[]string{"connection refused", "no such host", "unreachable", "tls", "x509"}, "network_error"}} {
		for _, marker := range row.markers {
			if strings.Contains(v, marker) {
				return row.kind
			}
		}
	}
	return "operation_failed"
}
func (a *App) spawn(fn func(context.Context)) {
	a.backgroundMu.Lock()
	defer a.backgroundMu.Unlock()
	if a.closing {
		return
	}
	a.background.Add(1)
	go func() { defer a.background.Done(); fn(a.ctx) }()
}
func (a *App) writeLog(ctx context.Context, source, level, event, id string, detail any, budget time.Duration) {
	source = clean(source, "ticket_remote")
	level = clean(level, "info")
	event = compact(clean(event, "runtime_event"), level)
	now := time.Now().UTC()
	body, _ := json.Marshal(safeDetail(detail))
	if len(body) > 1024 {
		body = []byte(`{"truncated":true}`)
	}
	ctx, cancel := context.WithTimeout(ctx, budget)
	defer cancel()
	_, _ = a.store.Reducer(ctx, "append-safe-operational-log", map[string]any{"id": "log_" + strconv.FormatInt(now.UnixNano(), 10) + "_" + randomID()[:12], "ticketId": a.cfg.TicketID, "source": source, "level": level, "event": event, "correlationId": clean(id, ""), "detailJson": string(body), "nowArg": now})
}
func (a *App) logRuntime(source, level, event, id string, detail any) {
	detail = safeDetail(detail)
	a.spawn(func(ctx context.Context) { a.writeLog(ctx, source, level, event, id, detail, 2*time.Second) })
}
func (a *App) logError(event, id, reason string, detail any) {
	data := object(detail)
	data["error"] = errorKind(reason)
	a.logRuntime("ticket_remote", "warn", event, id, data)
}
func (a *App) audit(actor, event string, detail any) {
	id := traceID("actor", strings.ToLower(strings.TrimSpace(actor)))
	detail = safeDetail(detail)
	a.spawn(func(ctx context.Context) {
		a.writeLog(ctx, "ticket_remote_audit", "info", event, id, detail, 750*time.Millisecond)
	})
}

type Rate struct {
	at    time.Time
	count int
}

func (r *Rate) allow() bool {
	now := time.Now()
	if r.at.IsZero() || now.Sub(r.at) >= 60*time.Second {
		r.at = now
		r.count = 0
	}
	if r.count >= 60 {
		return false
	}
	r.count++
	return true
}
func browserLog(raw []byte) (string, map[string]any) {
	if len(raw) == 0 || len(raw) > 4096 {
		return "", nil
	}
	fields, err := strictFields(raw, []string{"type", "event", "detail"}, []string{"type", "event", "detail"})
	if err != nil {
		return "", nil
	}
	var input struct{ Type, Event, Detail string }
	body, _ := json.Marshal(fields)
	if json.Unmarshal(body, &input) != nil || input.Type != "client_log" || len(input.Detail) > 1024 {
		return "", nil
	}
	event := strings.TrimSpace(input.Event)
	if event != "ticket_v2_failure" && event != "ticket_opening" {
		return "", nil
	}
	value, err := decodeJSON([]byte(input.Detail))
	if err != nil {
		return "", nil
	}
	if value != nil {
		if _, ok := value.(map[string]any); !ok {
			return "", nil
		}
	}
	v, out := object(value), map[string]any{}
	if event == "ticket_opening" {
		for _, key := range []string{"firstReceivedMillis", "firstDecodedMillis", "firstDecodeDurationMillis", "firstPresentedMillis", "tenPresentedMillis", "presentedFrames", "reconnects"} {
			if n, ok := floatValue(v[key]); ok && n >= 0 && n <= 120000 {
				out[key] = v[key]
			}
		}
		if slices.Contains([]string{"warm", "cold", "recovery", "unknown"}, text(v, "openingClass")) {
			out["openingClass"] = v["openingClass"]
		}
	} else {
		for _, key := range []string{"reason", "errorKind", "pageVersion"} {
			if s, ok := v[key].(string); ok {
				out[key] = redact(s)
			}
		}
		for key, allowed := range map[string][]string{
			"hdrStage":          {"capability", "initialize", "render", "present", "device", "unknown"},
			"hdrReason":         {"unsupported", "initialization_failed", "initialization_timeout", "render_failed", "present_failed", "device_lost", "gpu_error", "display_timeout", "unknown"},
			"browserFamily":     {"safari", "chromium", "firefox", "other"},
			"visibility":        {"visible", "hidden"},
			"presentationState": {"LIVE_FRESH", "STALE", "WAITING", "RESULT"},
		} {
			if s, ok := v[key].(string); ok && slices.Contains(allowed, s) {
				out[key] = s
			}
		}
		for _, row := range []struct {
			key      string
			min, max float64
		}{{"hdrBoost", 2, 6}, {"mediaAgeMillis", 0, 120000}, {"receiptSilenceMillis", 0, 120000}} {
			if n, ok := floatValue(v[row.key]); ok && n >= row.min && n <= row.max && math.Trunc(n) == n {
				out[row.key] = v[row.key]
			}
		}
		for _, key := range []string{"hdrRecovering", "mediaFailed", "hasPicture", "hasClock"} {
			if b, ok := v[key].(bool); ok {
				out[key] = b
			}
		}
	}
	return event, out
}
func floatValue(v any) (float64, bool) {
	switch n := v.(type) {
	case json.Number:
		f, err := n.Float64()
		return f, err == nil
	case float64:
		return n, true
	case int:
		return float64(n), true
	case int64:
		return float64(n), true
	case uint64:
		return float64(n), true
	}
	return 0, false
}
func (a *App) serviceEvent(req *requestContext) *Response {
	if req.r.Method != http.MethodPost {
		return empty(405)
	}
	expected := strings.TrimSpace(a.cfg.ServiceEvents.Token)
	provided := strings.TrimSpace(strings.TrimPrefix(req.r.Header.Get("Authorization"), "Bearer "))
	if expected == "" {
		return apiError(404, "service_events_disabled", "")
	}
	if len(expected) != len(provided) || subtle.ConstantTimeCompare([]byte(expected), []byte(provided)) != 1 {
		_, _ = req.bytes(16 * 1024)
		return apiError(403, "forbidden", "")
	}
	raw, err := req.prefixBytes(16 * 1024)
	if err != nil {
		return apiError(400, "bad_request", "")
	}
	var value struct {
		Source, Category, Action, Status, Reason, CommandID, BackendID, CorrelationID string
		SafeState                                                                     map[string]any
		Count                                                                         int64
	}
	if decodeCurrentJSON(raw, &value) != nil {
		return apiError(400, "bad_request", "")
	}
	if strings.TrimSpace(value.Source) == "" || strings.TrimSpace(value.Category) == "" || strings.TrimSpace(value.Action) == "" {
		return apiError(400, "bad_request", "")
	}
	category, action, status := clean(value.Category, "runtime"), clean(value.Action, "event"), clean(value.Status, "ok")
	detail := map[string]any{"category": category, "action": action, "status": status, "reason": redact(value.Reason), "backendId": clean(value.BackendID, ""), "count": value.Count}
	for k, v := range value.SafeState {
		detail["state_"+clean(k, "field")] = v
	}
	id := strings.TrimSpace(value.CorrelationID)
	if id == "" {
		id = strings.TrimSpace(value.CommandID)
	}
	level := "info"
	if failed(action, status) {
		level = "warn"
	}
	a.writeLog(req.r.Context(), clean(value.Source, "ticket_remote"), level, category+"_"+action, id, detail, 2*time.Second)
	return response(202, map[string]any{"ok": true})
}
