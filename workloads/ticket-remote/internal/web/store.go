package web

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"os"
	"strings"
	"time"
	"unicode/utf8"

	"golang.org/x/text/cases"
	"golang.org/x/text/language"
)

const requestMax = 64 * 1024
const responseMax = 1024 * 1024

type StoreError struct {
	Status int
	Detail string
	retry  bool
}

func (e *StoreError) Error() string { return e.Detail }
func (e *StoreError) Code() string {
	detail := strings.ToLower(e.Detail)
	for _, row := range []struct {
		needles []string
		code    string
	}{
		{[]string{"invitation_token_reused"}, "invitation_token_reused"},
		{[]string{"invitation_unavailable", "invitation_invalid"}, "invitation_unavailable"},
		{[]string{"invitation_takeover_required", "invitation_session_changed", "invitation_continue_here_required"}, "invitation_takeover_required"},
		{[]string{"invitation_trial_ended", "invitation_registration_required", "invitation_result_expired"}, "invitation_trial_ended"},
		{[]string{"not_member", "member_not_active"}, "not_member"},
		{[]string{"invalid_role"}, "invalid_role"}, {[]string{"owner_protected"}, "owner_protected"}, {[]string{"pause_required"}, "pause_required"},
		{[]string{"forbidden"}, "forbidden"},
	} {
		for _, needle := range row.needles {
			if strings.Contains(detail, needle) {
				return row.code
			}
		}
	}
	return "state_unavailable"
}

// The existing sidecar owns SDK connections, durable state and action admission.
type Store struct {
	client, streamClient *http.Client
	base, token, ticket  string
}

func NewStore(base, tokenFile, ticket string, timeout time.Duration) (*Store, error) {
	if strings.TrimSpace(base) == "" {
		return nil, localError("Spacetime sidecar client URL is required")
	}
	info, err := os.Lstat(tokenFile)
	if err != nil {
		return nil, localError("read Spacetime sidecar write-token metadata")
	}
	if !info.Mode().IsRegular() || info.Mode().Perm()&0077 != 0 {
		return nil, localError("Spacetime sidecar write-token must be a private regular file")
	}
	raw, err := os.ReadFile(tokenFile)
	if err != nil || !utf8.Valid(raw) {
		return nil, localError("read Spacetime sidecar write-token")
	}
	token := strings.TrimSpace(string(raw))
	if len(token) < 32 || len(token) > 4096 {
		return nil, localError("Spacetime sidecar token must contain 32 to 4096 bytes")
	}
	transport := http.DefaultTransport.(*http.Transport).Clone()
	streamTransport := http.DefaultTransport.(*http.Transport).Clone()
	streamTransport.ResponseHeaderTimeout = 10 * time.Second
	return &Store{
		client:       &http.Client{Timeout: timeout, Transport: transport},
		streamClient: &http.Client{Transport: streamTransport},
		base:         strings.TrimRight(strings.TrimSpace(base), "/"), token: token, ticket: ticket,
	}, nil
}

func (s *Store) Close()                    { s.client.CloseIdleConnections(); s.streamClient.CloseIdleConnections() }
func localError(detail string) *StoreError { return &StoreError{Detail: detail} }
func storeCode(err error) string {
	var failure *StoreError
	if errors.As(err, &failure) {
		return failure.Code()
	}
	return "state_unavailable"
}
func failureStatus(err error) int {
	var failure *StoreError
	if errors.As(err, &failure) {
		return failure.Status
	}
	return 0
}
func toValue(value any) any { raw, _ := json.Marshal(value); v, _ := decodeJSON(raw); return v }
func (s *Store) Get(ctx context.Context, path string, query url.Values) (any, error) {
	return s.request(ctx, http.MethodGet, path, query, nil)
}
func (s *Store) Post(ctx context.Context, path string, value any) (any, error) {
	body, err := json.Marshal(value)
	if err != nil {
		return nil, err
	}
	return s.request(ctx, http.MethodPost, path, nil, body)
}
func (s *Store) Reducer(ctx context.Context, name string, value any) (any, error) {
	switch name {
	case "record-streaming-second", "service-bootstrap", "upsert-member", "remove-member", "pause-member-with-message", "delete-member", "update-phone",
		"set-stream-desired-state", "begin-cold-restart", "advance-cold-restart",
		"update-relay-current-report", "append-safe-operational-log", "cancel-latest-ticket-reselect":
		return s.Post(ctx, "/internal/v1/reducers/"+name, value)
	}
	return nil, localError("unsupported Spacetime sidecar reducer")
}
func (s *Store) Snapshot(ctx context.Context) (Snapshot, error) {
	row, err := s.fetchSnapshot(ctx, "")
	if err != nil {
		return nil, err
	}
	ticket := object(row["ticket"])
	if strings.TrimSpace(text(ticket, "id")) == "" {
		ticket["id"] = s.ticket
	}
	if strings.TrimSpace(text(ticket, "displayName")) == "" {
		ticket["displayName"] = "ViVi timed ticket"
	}
	row["ticket"] = ticket
	return row, nil
}
func (s *Store) fetchSnapshot(ctx context.Context, projection string) (Snapshot, error) {
	query := url.Values{"ticketId": {s.ticket}}
	if projection != "" {
		query.Set("projection", projection)
	}
	value, err := s.Get(ctx, "/snapshot", query)
	if err != nil {
		return nil, err
	}
	row := object(value)
	if strings.TrimSpace(text(row, "stateBackend")) == "" {
		row["stateBackend"] = "spacetime"
	}
	return Snapshot(row), nil
}
func (s *Store) request(ctx context.Context, method, path string, query url.Values, body []byte) (any, error) {
	if len(body) > requestMax {
		return nil, localError("Spacetime sidecar request exceeded 65536 bytes")
	}
	for attempt := 0; ; attempt++ {
		value, err := s.once(ctx, method, path, query, body)
		var failure *StoreError
		if err == nil || attempt == 3 || path == "/internal/v1/reducers/record-streaming-second" ||
			ctx.Err() != nil || !errors.As(err, &failure) || !failure.retry {
			return value, err
		}
		timer := time.NewTimer(time.Duration(attempt+1) * 100 * time.Millisecond)
		select {
		case <-ctx.Done():
			timer.Stop()
			return nil, ctx.Err()
		case <-timer.C:
		}
	}
}
func (s *Store) once(ctx context.Context, method, path string, query url.Values, body []byte) (any, error) {
	endpoint := s.base + path
	if len(query) != 0 {
		endpoint += "?" + query.Encode()
	}
	req, err := http.NewRequestWithContext(ctx, method, endpoint, bytes.NewReader(body))
	if err != nil {
		return nil, localError("call Spacetime sidecar failed")
	}
	req.Header.Set("Authorization", "Bearer "+s.token)
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := s.client.Do(req)
	if err != nil {
		var timed net.Error
		return nil, &StoreError{Detail: "call Spacetime sidecar failed", retry: !(errors.As(err, &timed) && timed.Timeout())}
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, responseMax+1))
	if err != nil {
		return nil, localError("read Spacetime sidecar response")
	}
	if len(raw) > responseMax {
		return nil, localError("Spacetime sidecar response exceeded 1048576 bytes")
	}
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		detail := strings.Join(strings.Fields(strings.SplitN(strings.ToValidUTF8(string(raw), "�"), "Stack backtrace:", 2)[0]), " ")
		retry := resp.StatusCode == 429 || resp.StatusCode >= 500 || resp.StatusCode == 401 && strings.Contains(detail, "Error fetching public key")
		if len(detail) > 240 {
			end := 240
			for !utf8.RuneStart(detail[end]) {
				end--
			}
			detail = strings.TrimSpace(detail[:end]) + "..."
		}
		return nil, &StoreError{Status: resp.StatusCode, Detail: detail, retry: retry}
	}
	if len(bytes.TrimSpace(raw)) == 0 {
		return nil, nil
	}
	value, err := decodeJSON(raw)
	if err != nil {
		return nil, localError("decode Spacetime sidecar response")
	}
	return value, nil
}
func (s *Store) Events(ctx context.Context, path string) (*http.Response, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, s.base+path, nil)
	if err != nil {
		return nil, localError("sidecar subscription unavailable")
	}
	req.Header.Set("Authorization", "Bearer "+s.token)
	resp, err := s.streamClient.Do(req)
	if err != nil {
		return nil, localError("sidecar subscription unavailable")
	}
	if resp.StatusCode != 200 {
		resp.Body.Close()
		return nil, localError(fmt.Sprintf("sidecar subscription HTTP %d", resp.StatusCode))
	}
	return resp, nil
}

type Snapshot map[string]any

func (s Snapshot) MemberRecord(email string) map[string]any {
	for _, item := range array(s["members"]) {
		row := object(item)
		if normalizeEmail(text(row, "email")) == normalizeEmail(email) {
			return row
		}
	}
	return nil
}
func (s Snapshot) Member(email string) map[string]any {
	row := s.MemberRecord(email)
	if row["active"] == true {
		return row
	}
	return nil
}
func (s Snapshot) Admin(email string) bool {
	m := s.Member(email)
	role := text(m, "role")
	return m != nil && (role == "admin" || role == "owner")
}
func (s Snapshot) Owner(email string) bool {
	m := s.Member(email)
	return m != nil && text(m, "role") == "owner"
}
func (s Snapshot) Public(email string) map[string]any {
	result := map[string]any{"ticket": s["ticket"], "serverTime": text(s, "serverTime"), "stateBackend": text(s, "stateBackend")}
	if s.Admin(email) {
		viewers := []any{}
		for _, v := range array(s["viewers"]) {
			row := object(v)
			if row["connected"] == true {
				viewers = append(viewers, map[string]any{"label": normalizeEmail(text(row, "email"))})
			}
		}
		result["viewerCount"] = len(viewers)
		if len(viewers) != 0 {
			result["viewerPresence"] = viewers
		}
	}
	if phone, ok := s["phone"]; ok && phone != nil {
		p := object(phone)
		out := map[string]any{"id": text(p, "id"), "attachName": text(p, "attachName"), "desiredState": text(p, "desiredState")}
		if text(p, "lastSeenAt") != "" {
			out["lastSeenAt"] = p["lastSeenAt"]
		}
		result["phone"] = out
	}
	return result
}
func normalizeEmail(value string) string {
	return cases.Lower(language.Und).String(strings.TrimSpace(value))
}
func object(value any) map[string]any {
	switch v := value.(type) {
	case map[string]any:
		return v
	case Snapshot:
		return map[string]any(v)
	}
	return map[string]any{}
}
func array(value any) []any                        { v, _ := value.([]any); return v }
func text(value map[string]any, key string) string { v, _ := value[key].(string); return v }
func decodeJSON(raw []byte) (any, error) {
	var value any
	if err := decodeCurrentJSON(raw, &value); err != nil {
		return nil, err
	}
	return value, nil
}
