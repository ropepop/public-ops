package web

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"

	"github.com/exampleowner/ops/workloads/ticket-remote/internal/config"
	"github.com/exampleowner/ops/workloads/ticket-remote/internal/phone"
)

func form(req *requestContext) bool {
	return strings.HasPrefix(strings.ToLower(req.r.Header.Get("Content-Type")), "application/x-www-form-urlencoded")
}
func formRedirect(req *requestContext) *Response {
	if !form(req) {
		return nil
	}
	tab := map[string]string{"/api/v1/admin/members": "?tab=members", "/api/v1/admin/phone/backend": "?tab=settings", "/api/v1/admin/ticket/reselect-latest/schedule": "?tab=tickets"}[req.r.URL.Path]
	return redirect(303, "/admin"+tab)
}
func input(req *requestContext, limit int64, names []string) (map[string]any, error) {
	out := map[string]any{}
	if form(req) {
		raw, err := req.bytes(min(limit, 10*1024*1024))
		if err != nil {
			return nil, err
		}
		for _, item := range strings.Split(string(raw), "&") {
			k, v, _ := strings.Cut(item, "=")
			k, v = decodeForm(k), decodeForm(v)
			if _, ok := out[k]; !ok {
				out[k] = v
			}
		}
		for k, v := range req.query {
			if _, ok := out[k]; !ok && len(v) > 0 {
				out[k] = v[0]
			}
		}
		return out, nil
	}
	strict := names != nil
	if names == nil {
		names = []string{"action", "email", "role", "message", "backendId", "operationId"}
	}
	raw, err := req.prefixBytes(limit)
	if err != nil {
		return nil, err
	}
	d := json.NewDecoder(bytes.NewReader(raw))
	t, err := d.Token()
	if err != nil {
		return nil, err
	}
	if t == nil {
		return out, nil
	}
	if t != json.Delim('{') {
		return nil, errors.New("expected JSON object")
	}
	for d.More() {
		key, err := d.Token()
		if err != nil {
			return nil, err
		}
		name := ""
		for _, n := range names {
			if strings.EqualFold(key.(string), n) {
				name = n
				break
			}
		}
		var value json.RawMessage
		if err = d.Decode(&value); err != nil {
			return nil, err
		}
		if name == "" {
			if strict {
				return nil, fmt.Errorf("json: unknown field %q", key)
			}
			continue
		}
		var v *string
		if err = decodeCurrentJSON(value, &v); err != nil {
			return nil, err
		}
		if v != nil {
			out[name] = *v
		}
	}
	_, err = d.Token()
	return out, err
}
func (a *App) admin(req *requestContext, path string) *Response {
	switch path {
	case "/api/v1/health", "/api/v1/admin/statistics", "/api/v1/admin/state", "/api/v1/admin/members", "/api/v1/admin/phone/backends", "/api/v1/admin/phone/backend", "/api/v1/admin/stream/cold-restart", "/api/v1/admin/ticket/reselect-latest/schedule", "/owner/hdr-diagnostic", "/owner/hdr-diagnostic/app.js":
	default:
		return nil
	}
	var m *Member
	var out *Response
	if path == "/api/v1/admin/stream/cold-restart" || strings.HasPrefix(path, "/owner/") {
		m, out = a.requireOwner(req)
	} else {
		m, out = a.requireAdmin(req)
	}
	if out != nil {
		return out
	}
	switch path {
	case "/api/v1/health":
		return a.health(m.snapshot)
	case "/api/v1/admin/statistics":
		if req.r.Method != http.MethodGet {
			out = empty(405)
			out.Header.Set("Allow", "GET")
			return out
		}
		return response(200, statistics(m.snapshot))
	case "/api/v1/admin/state":
		s := a.withActiveBackend(m.snapshot)
		b := a.activeBackend()
		if b.ID != "" && strings.TrimSpace(b.BaseURL) != "" {
			raw, err := phoneHealth(req.r.Context(), b)
			if err == nil {
				p := object(s["phone"])
				p["healthJson"], p["lastError"], p["lastSeenAt"] = raw, "", time.Now().UTC().Format(time.RFC3339)
			} else {
				a.logError("admin_phone_health_refresh_failed", b.ID, err.Error(), map[string]any{"backendId": b.ID})
			}
		}
		h := a.relay.Snapshot()
		return response(200, apiResponse(true, redactStatistics(s), &h))
	case "/api/v1/admin/members":
		return a.members(req, m)
	case "/api/v1/admin/phone/backends":
		return a.backends(req)
	case "/api/v1/admin/phone/backend":
		return a.switchBackend(req, m)
	case "/api/v1/admin/stream/cold-restart":
		return a.coldRestart(req, m)
	case "/api/v1/admin/ticket/reselect-latest/schedule":
		return a.cancelSchedule(req, m)
	default:
		if req.r.Method != http.MethodGet {
			return empty(405)
		}
		return a.diagnostic(strings.HasSuffix(path, "app.js"))
	}
}
func (a *App) health(s Snapshot) *Response {
	s = redactStatistics(a.withActiveBackend(s))
	delete(s, "memberHDRBoosts")
	delete(s, "memberHDRPreferences")
	valid := text(object(s["ticket"]), "id") != ""
	reasons := []string{}
	if s["stateBackend"] == "memory" {
		reasons = append(reasons, "state backend is memory; configure SpacetimeDB for production")
	}
	h := a.relay.Snapshot()
	a.hubMu.Lock()
	stream := a.hub.snapshot(nowUS(), h)
	a.hubMu.Unlock()
	warm := map[string]any{"retainedSessions": 0, "expiresAt": ""}
	if a.stream != nil {
		stream = a.stream.streamStatus(true)
		warm = a.stream.pageWarm()
	}
	out := response(200, map[string]any{"ok": valid, "serverVersion": ServerVersion, "reasons": reasons, "stateBackendFresh": valid, "stateBackendWarning": "", "state": s, "phone": h, "activePhoneBackend": a.activeBackend(), "directStream": stream, "pageOpenWarm": warm, "experimentalMedia": map[string]any{"enabled": true, "browserOnly": true, "pipelineVersion": "webgpu-mainthread-edr-v2"}})
	releaseHeaders(out.Header)
	return out
}
func redactHealth(value any) {
	switch v := value.(type) {
	case map[string]any:
		for k, fields := range map[string][]string{"controlCodeRequest": {"requestId", "value", "digits", "totalDurationMillis", "phases", "imageBase64", "imageMime"}, "ticketStateEvent": {"requestId", "value", "totalDurationMillis", "phases"}} {
			if row, ok := v[k].(map[string]any); ok {
				for _, field := range fields {
					delete(row, field)
				}
			}
		}
		for _, child := range v {
			redactHealth(child)
		}
	case []any:
		for _, child := range v {
			redactHealth(child)
		}
	}
}
func (a *App) members(req *requestContext, m *Member) *Response {
	reducer, email, role, pauseMessage := "", "", "", ""
	switch req.r.Method {
	case http.MethodPost:
		value, err := input(req, 1<<63-1, nil)
		if err != nil {
			return apiError(400, "bad_request", err.Error())
		}
		email = normalizeEmail(text(value, "email"))
		switch strings.ToLower(strings.TrimSpace(text(value, "action"))) {
		case "remove":
			reducer = "pause-member-with-message"
			pauseMessage = text(value, "message")
		case "delete":
			reducer = "delete-member"
		default:
			role = strings.ToLower(strings.TrimSpace(text(value, "role")))
			if role != "member" && role != "admin" && role != "owner" {
				return apiError(400, "bad_role", "invalid_role")
			}
			reducer = "upsert-member"
		}
	case http.MethodDelete:
		reducer, email = "remove-member", normalizeEmail(req.q("email"))
	default:
		return empty(405)
	}
	event := "member_upsert"
	if reducer == "remove-member" || reducer == "pause-member-with-message" {
		event = "member_remove"
	} else if reducer == "delete-member" {
		event = "member_delete"
	}
	value := map[string]any{"ticketId": a.cfg.TicketID, "actorEmail": normalizeEmail(m.identity.Email), "email": email, "nowArg": time.Now().UTC()}
	if reducer == "pause-member-with-message" {
		value["message"] = pauseMessage
	}
	if reducer == "upsert-member" {
		value["role"] = role
	}
	_, err := a.store.Reducer(req.r.Context(), reducer, value)
	var s Snapshot
	if err == nil {
		if reducer == "remove-member" || reducer == "pause-member-with-message" || reducer == "delete-member" {
			a.revokeMemberStreams(email)
		}
		s, err = a.store.Snapshot(req.r.Context())
	}
	if err != nil {
		a.logError("state_mutation_failed", event, err.Error(), map[string]any{"event": event})
		code, status := "error", 409
		var failure *StoreError
		if errors.As(err, &failure) {
			switch failure.Code() {
			case "forbidden", "not_member":
				code, status = failure.Code(), 403
			case "invalid_role":
				code, status = "bad_role", 400
			case "owner_protected", "pause_required":
				code = failure.Code()
			}
		}
		return apiError(status, code, err.Error())
	}
	s = a.withActiveBackend(s)
	a.cacheMembership(s)
	a.audit(m.identity.Email, event, nil)
	if out := formRedirect(req); out != nil {
		return out
	}
	h := a.relay.Snapshot()
	return response(200, apiResponse(true, redactStatistics(s), &h))
}
func (a *App) coldRestart(req *requestContext, m *Member) *Response {
	if req.r.Method != http.MethodPost {
		return empty(405)
	}
	value, err := input(req, 1024, nil)
	id := text(value, "operationId")
	if err != nil || id == "" || len(id) > 100 {
		return apiError(400, "invalid_cold_restart_id", "")
	}
	_, err = a.store.Reducer(req.r.Context(), "begin-cold-restart", map[string]any{"ticketId": a.cfg.TicketID, "backendId": a.activeBackend().ID, "operationId": id, "actorEmail": m.identity.Email})
	if err != nil {
		return apiError(409, "cold_restart_rejected", err.Error())
	}
	return response(202, map[string]any{"ok": true})
}
func (a *App) backends(req *requestContext) *Response {
	if req.r.Method != http.MethodGet {
		return empty(405)
	}
	active := a.activeBackend()
	items := []any{}
	for _, b := range a.cfg.Phone.Backends {
		h := phone.Health{}
		if b.ID == active.ID {
			h = a.relay.Snapshot()
		}
		item := map[string]any{"id": b.ID, "attachName": b.AttachName, "baseUrl": b.BaseURL, "active": b.ID == active.ID, "relay": h, "healthOk": false}
		status, _, err := limitedGet(req.r.Context(), strings.TrimRight(strings.TrimSpace(b.BaseURL), "/")+"/api/v1/health", 1024)
		if strings.TrimSpace(b.BaseURL) == "" {
			err = errors.New("base URL is empty")
		}
		if err != nil {
			item["error"] = err.Error()
		} else {
			item["statusCode"], item["healthOk"] = status, status >= 200 && status < 300
			if status < 200 || status >= 300 {
				item["error"] = fmt.Sprintf("health returned %d", status)
			}
		}
		items = append(items, item)
	}
	return response(200, map[string]any{"ok": true, "activeBackendId": active.ID, "backends": items})
}
func (a *App) switchBackend(req *requestContext, m *Member) *Response {
	if req.r.Method != http.MethodPost {
		return empty(405)
	}
	value, err := input(req, 1<<63-1, nil)
	if err != nil {
		return apiError(400, "bad_request", err.Error())
	}
	b, ok := config.FindPhoneBackend(a.cfg.Phone.Backends, text(value, "backendId"))
	if !ok {
		return apiError(400, "unknown_backend", "Unknown phone backend.")
	}
	old := a.activeBackend()
	if err = config.WriteActivePhoneBackendID(a.cfg.Phone.ActiveBackendFile, b.ID); err != nil {
		return apiError(500, "persist_backend", err.Error())
	}
	a.backendMu.Lock()
	a.backend = b
	a.backendMu.Unlock()
	a.relay.SwitchBackend(phone.Backend{ID: b.ID, AttachName: b.AttachName, BaseURL: b.BaseURL})
	h := a.relay.Snapshot()
	_, err = a.store.Reducer(req.r.Context(), "update-phone", map[string]any{"ticketId": a.cfg.TicketID, "backendId": b.ID, "attachName": b.AttachName, "baseUrl": b.BaseURL, "desiredState": h.StreamState, "healthJson": "", "lastError": h.LastError, "nowArg": time.Now().UTC()})
	var s Snapshot
	if err == nil {
		s, err = a.store.Snapshot(req.r.Context())
	}
	if err != nil {
		a.logError("backend_switch_phone_state_update_failed", b.ID, err.Error(), map[string]any{"backendId": b.ID})
		s = Snapshot(object(apiResponse(false, nil, nil)["state"]))
	}
	s = a.withActiveBackend(s)
	a.cacheMembership(s)
	a.audit(m.identity.Email, "phone_backend_switched", map[string]any{"from": old.ID, "to": b.ID})
	if out := formRedirect(req); out != nil {
		return out
	}
	return response(200, map[string]any{"ok": true, "state": redactStatistics(s), "phone": h, "activePhoneBackend": b})
}
func limitedGet(ctx context.Context, endpoint string, limit int64) (int, []byte, error) {
	ctx, cancel := context.WithTimeout(ctx, 2*time.Second)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, endpoint, nil)
	if err != nil {
		return 0, nil, err
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return 0, nil, err
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, limit))
	return resp.StatusCode, raw, err
}
func phoneHealth(ctx context.Context, b config.PhoneBackend) (string, error) {
	base := strings.TrimRight(strings.TrimSpace(b.BaseURL), "/")
	last := errors.New("base URL is empty")
	if base != "" {
		for _, path := range []string{"/api/v1/upstream/health", "/api/v1/health"} {
			status, raw, err := limitedGet(ctx, base+path, 256*1024)
			if err == nil && (status < 200 || status >= 300) {
				err = fmt.Errorf("health returned %d", status)
			}
			if err == nil {
				if _, e := decodeJSON(raw); e != nil {
					err = errors.New("health returned invalid JSON")
				}
			}
			if err == nil {
				return strings.ToValidUTF8(string(raw), "�"), nil
			}
			last = err
		}
	}
	return "", last
}
