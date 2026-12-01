package web

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"html/template"
	"io"
	"net/http"
	"net/url"
	"os"
	"strings"
	"sync"
	"time"

	"github.com/exampleowner/ops/workloads/ticket-remote/internal/auth"
	"github.com/exampleowner/ops/workloads/ticket-remote/internal/config"
	"github.com/exampleowner/ops/workloads/ticket-remote/internal/phone"
)

const ServerVersion = "ticket-remote-2026-10-14-typescript-database-v237"

type App struct {
	cfg               config.Config
	auth              *auth.Validator
	store             *Store
	templates         *template.Template
	backendMu         sync.RWMutex
	backend           config.PhoneBackend
	relay             *phone.Relay
	clientsMu         sync.Mutex
	clients           map[string]*Client
	authorityMu       sync.Mutex
	authority         Authority
	invitationMu      sync.Mutex
	invitationLimiter Limiter
	hubMu             sync.Mutex
	hub               Hub
	stream            *Runtime
	push              *Push
	browserLogMu      sync.Mutex
	browserLogRate    Rate
	trialAdmission    chan struct{}
	cacheMu           sync.Mutex
	cache             Snapshot
	cacheAt           time.Time
	ctx               context.Context
	cancel            context.CancelFunc
	background        sync.WaitGroup
	backgroundMu      sync.Mutex
	closing           bool
}

func New(cfg config.Config) (*App, error) {
	store, err := NewStore(cfg.State.SpacetimeClientURL, cfg.State.SpacetimeSidecarWriteTokenFile, cfg.TicketID, cfg.State.HTTPTimeout)
	if err != nil {
		return nil, err
	}
	templates, err := newTemplates()
	if err != nil {
		store.Close()
		return nil, err
	}
	push, err := loadPush(cfg.WebPushKeyFile)
	if err != nil {
		store.Close()
		return nil, err
	}
	ctx, cancel := context.WithCancel(context.Background())
	return &App{cfg: cfg, auth: auth.NewValidator(cfg.Access), store: store, templates: templates,
		backend: config.PhoneBackend{ID: cfg.Phone.BackendID, AttachName: cfg.Phone.AttachName, BaseURL: cfg.Phone.BaseURL},
		relay: phone.NewRelay(phone.RelayConfig{BackendID: cfg.Phone.BackendID, AttachName: cfg.Phone.AttachName, BaseURL: cfg.Phone.BaseURL,
			RequestTimeout: cfg.Phone.RequestTimeout, ReconnectMinDelay: cfg.Phone.ReconnectMinDelay, ReconnectMaxDelay: cfg.Phone.ReconnectMaxDelay, NoViewerStopDelay: cfg.Phone.NoViewerStopDelay}),
		clients: make(map[string]*Client), trialAdmission: make(chan struct{}, 1), push: push, ctx: ctx, cancel: cancel}, nil
}
func (a *App) Bootstrap(ctx context.Context) error {
	b := a.activeBackend()
	_, err := a.store.Reducer(ctx, "service-bootstrap", map[string]any{"ticketId": a.cfg.TicketID, "displayName": a.cfg.TicketDisplayName, "adminEmail": a.cfg.BootstrapAdminEmail,
		"phoneBackendId": b.ID, "phoneBaseUrl": b.BaseURL, "phoneAttachName": b.AttachName, "authIssuer": a.cfg.Access.OIDCIssuer, "authAudience": a.cfg.Access.OIDCClientID})
	return err
}
func (a *App) activeBackend() config.PhoneBackend {
	a.backendMu.RLock()
	defer a.backendMu.RUnlock()
	return a.backend
}
func (a *App) withActiveBackend(s Snapshot) Snapshot {
	// Callers own their snapshot; cache reads and writes already copy it.
	b := a.activeBackend()
	h := a.relay.Snapshot()
	if b.ID == "" {
		return s
	}
	p := object(s["phone"])
	if text(p, "id") != b.ID {
		p = map[string]any{"id": b.ID}
	}
	desired := h.StreamState
	if desired == "" {
		desired = "idle"
	}
	for k, v := range map[string]string{"attachName": b.AttachName, "baseUrl": b.BaseURL, "desiredState": desired, "lastError": h.LastError, "lastSeenAt": h.LastSeenAt} {
		if text(p, k) == "" && v != "" {
			p[k] = v
		}
	}
	s["phone"] = p
	return s
}
func cloneSnapshot(s Snapshot) Snapshot {
	raw, _ := json.Marshal(s)
	v, _ := decodeJSON(raw)
	return Snapshot(object(v))
}
func (a *App) cacheMembership(s Snapshot) {
	if _, ok := s["members"].([]any); !ok && text(object(s["ticket"]), "id") == "" {
		return
	}
	a.clientsMu.Lock()
	for _, c := range a.clients {
		if c.trial == nil && s.Member(c.email) == nil {
			c.close("access_removed")
		}
	}
	a.clientsMu.Unlock()
	a.cacheMu.Lock()
	a.cache, a.cacheAt = cloneSnapshot(Snapshot{"members": s["members"]}), time.Now()
	a.cacheMu.Unlock()
}
func (a *App) cachedMembership() Snapshot {
	a.cacheMu.Lock()
	defer a.cacheMu.Unlock()
	if a.cache == nil || time.Since(a.cacheAt) > 30*time.Second {
		return nil
	}
	return cloneSnapshot(a.cache)
}
func (a *App) freshSnapshot(ctx context.Context) (Snapshot, error) {
	s, err := a.store.Snapshot(ctx)
	if err != nil {
		return nil, err
	}
	s = a.withActiveBackend(s)
	a.cacheMembership(s)
	return s, nil
}

type memberOptions struct {
	requireFresh, writeSession, allowPaused bool
	snapshotProjection                      string
}
type Member struct {
	identity  auth.Identity
	sessionID string
	snapshot  Snapshot
}

func (a *App) member(req *requestContext, opts memberOptions) (*Member, *Response) {
	id, err := a.auth.IdentityFromRequest(req.r.Context(), req.r)
	if err != nil {
		return nil, errorPage(401, "SpacetimeAuth login is required.")
	}
	session := strings.TrimSpace(req.cookie(a.cfg.CookieName))
	if opts.writeSession {
		session = a.sessionID(req)
	}
	ctx, cancel := context.WithTimeout(req.r.Context(), 1200*time.Millisecond)
	defer cancel()
	var s Snapshot
	if opts.snapshotProjection == "" {
		s, err = a.freshSnapshot(ctx)
	} else {
		s, err = a.store.fetchSnapshot(ctx, opts.snapshotProjection)
		if err == nil && opts.snapshotProjection == "viewer" {
			a.cacheMembership(s)
		}
	}
	if err != nil {
		a.logError("ticket_state_lookup_failed", session, err.Error(), nil)
		if opts.requireFresh {
			return nil, errorPage(503, "Ticket state is unavailable.")
		}
		s = a.cachedMembership()
		if s == nil {
			return nil, errorPage(503, "Ticket state is unavailable.")
		}
	}
	if s.Member(id.Email) == nil {
		if !opts.allowPaused || s.MemberRecord(id.Email) == nil {
			return nil, errorPage(403, notMember(id.Email))
		}
		return &Member{id, session, s}, nil
	}
	a.refreshCookie(req, id, opts)
	return &Member{id, session, s}, nil
}
func (a *App) requireMember(req *requestContext) (*Member, *Response) {
	return a.member(req, memberOptions{requireFresh: true, writeSession: true})
}
func (a *App) requireAdmin(req *requestContext) (*Member, *Response) {
	m, out := a.requireMember(req)
	if out != nil {
		return nil, out
	}
	if !m.snapshot.Admin(m.identity.Email) {
		return nil, errorPage(403, "Admin access is required.")
	}
	return m, nil
}
func (a *App) requireOwner(req *requestContext) (*Member, *Response) {
	m, out := a.requireMember(req)
	if out != nil {
		return nil, out
	}
	if !m.snapshot.Owner(m.identity.Email) {
		return nil, notFound()
	}
	return m, nil
}
func (a *App) cookieTTL() time.Duration {
	if a.cfg.CookieTTL <= 0 {
		return auth.DefaultServerSessionTTL
	}
	return a.cfg.CookieTTL
}
func (a *App) cookieMaxAge() int { return int(a.cookieTTL() / time.Second) }
func (a *App) authCookieName() string {
	name := strings.TrimSpace(a.cfg.Access.AuthCookieName)
	if name == "" {
		return "ticket_remote_auth"
	}
	return name
}
func (a *App) refreshCookie(req *requestContext, id auth.Identity, opts memberOptions) {
	if !opts.writeSession {
		return
	}
	token := strings.TrimSpace(req.cookie(a.authCookieName()))
	if !auth.IsServerSessionToken(token) {
		return
	}
	now := time.Now()
	_, info, err := a.auth.ValidateServerSessionWithInfo(token, now)
	if err != nil {
		return
	}
	if !info.Legacy && !info.ExpiresAt.IsZero() && now.Before(info.ExpiresAt.Add(-a.cookieTTL()/2)) {
		return
	}
	if token, _, err := a.auth.IssueServerSession(id, a.cookieTTL(), now); err == nil {
		a.setAuthCookie(req, token, a.cookieMaxAge())
	}
}
func (a *App) sessionID(req *requestContext) string {
	if value := strings.TrimSpace(req.cookie(a.cfg.CookieName)); value != "" {
		return value
	}
	id := randomID()
	a.setCookie(req, a.cfg.CookieName, id, a.cookieMaxAge())
	return id
}
func (a *App) setAuthCookie(req *requestContext, value string, age int) {
	a.setCookie(req, a.authCookieName(), value, age)
}
func (a *App) setCookie(req *requestContext, name, value string, age int) {
	if strings.TrimSpace(name) == "" {
		return
	}
	cookie := (&http.Cookie{Name: strings.TrimSpace(name), Value: value, Path: "/", MaxAge: age, HttpOnly: true, Secure: strings.HasPrefix(a.cfg.PublicBaseURL, "https://"), SameSite: http.SameSiteLaxMode}).String()
	if cookie != "" {
		req.cookies = append(req.cookies, cookie)
	}
}
func (a *App) usesSpacetimeAuth() bool {
	switch strings.ToLower(strings.TrimSpace(a.cfg.Access.Mode)) {
	case "", "spacetime", "spacetimeauth", "oidc":
		return true
	}
	return false
}
func (a *App) publicAuthMode() string {
	switch m := strings.ToLower(strings.TrimSpace(a.cfg.Access.Mode)); m {
	case "cloudflare", "cloudflare-access", "cf-access":
		return "cloudflare"
	case "dev", "development", "none":
		return m
	}
	return "spacetime"
}
func (a *App) browserConfig(id auth.Identity, session string, s Snapshot, authenticated bool) map[string]any {
	issuer := strings.TrimRight(a.cfg.Access.OIDCIssuer, "/")
	scope := ""
	if authenticated && strings.TrimSpace(id.Email) != "" {
		scope = accountScope(id.Email)
	}
	return map[string]any{"publicBaseUrl": a.cfg.PublicBaseURL, "authenticated": authenticated, "email": id.Email, "accountScopeId": scope, "sessionId": session, "stateBackend": text(s, "stateBackend"), "ticketId": a.cfg.TicketID, "backendId": a.activeBackend().ID, "pageVersion": ServerVersion, "serverTime": time.Now().UTC().Format(time.RFC3339Nano), "assetVersion": assetVersion(),
		"auth":      map[string]any{"mode": a.publicAuthMode(), "issuer": issuer, "clientId": a.cfg.Access.OIDCClientID, "scope": strings.TrimSpace(a.cfg.Access.OIDCScope), "redirectUrl": a.cfg.Access.OIDCRedirect, "authorizeUrl": issuer + "/auth", "tokenUrl": issuer + "/token", "logoutUrl": issuer + "/session/end", "authCookieName": a.cfg.Access.AuthCookieName},
		"spacetime": map[string]any{"host": a.cfg.State.SpacetimeHost, "database": a.cfg.State.SpacetimeDatabase}}
}
func (a *App) directSession(ctx context.Context, email string) map[string]any {
	out := map[string]any{"host": a.cfg.State.SpacetimeHost, "database": a.cfg.State.SpacetimeDatabase}
	if strings.TrimSpace(a.cfg.State.SpacetimeDatabase) == "" {
		return out
	}
	if value, err := a.store.Post(ctx, "/internal/v1/member-token", map[string]any{"ticketId": a.cfg.TicketID, "email": normalizeEmail(email)}); err == nil {
		row := object(value)
		if token := strings.TrimSpace(text(row, "token")); token != "" {
			out["token"] = token
			out["expiresAt"] = strings.TrimSpace(text(row, "expiresAt"))
		}
	}
	return out
}
func (a *App) html(name string, data map[string]any) *Response {
	nonce := randomID()
	data["Nonce"] = nonce
	data["AssetVersion"] = assetVersion()
	var b strings.Builder
	if err := a.templates.ExecuteTemplate(&b, name, data); err != nil {
		return errorPage(500, "Ticket page could not be rendered.")
	}
	out := newResponse(200, []byte(b.String()))
	out.Header.Set("Content-Type", "text/html; charset=utf-8")
	noStore(out.Header)
	security(out.Header, nonce, a.connectSources())
	return out
}
func (a *App) connectSources() []string {
	out := []string{}
	seen := map[string]bool{}
	for _, item := range []struct {
		raw string
		ws  bool
	}{{a.cfg.State.SpacetimeHost, true}, {a.cfg.Access.OIDCIssuer, false}} {
		u, err := url.Parse(strings.TrimSpace(item.raw))
		if err != nil || u.Host == "" || (u.Scheme != "http" && u.Scheme != "https") {
			continue
		}
		origin := u.Scheme + "://" + u.Host
		values := []string{origin}
		if item.ws {
			scheme := "ws"
			if u.Scheme == "https" {
				scheme = "wss"
			}
			values = append(values, scheme+"://"+u.Host)
		}
		for _, v := range values {
			if !seen[v] {
				seen[v] = true
				out = append(out, v)
			}
		}
	}
	return out
}
func assetVersion() string {
	if v := strings.TrimSpace(os.Getenv("ARBUZAS_RELEASE_ID")); v != "" {
		return v
	}
	return ServerVersion
}
func randomID() string {
	b := make([]byte, 16)
	if _, err := rand.Read(b); err != nil {
		panic(err)
	}
	return hex.EncodeToString(b)
}
func accountScope(email string) string {
	b := []byte(strings.TrimSpace(email))
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 32
		}
	}
	h := sha256.Sum256(b)
	return hex.EncodeToString(h[:])
}
func notMember(email string) string {
	return fmt.Sprintf("No ticket has been assigned to your account (%s). Ask the ticket owner or an administrator to give you access.", email)
}

type requestContext struct {
	r       *http.Request
	query   url.Values
	cookies []string
}

func newRequestContext(r *http.Request) *requestContext {
	query := url.Values{}
	// The accepted form-decoding contract retains semicolons and first duplicate values.
	for _, item := range strings.Split(r.URL.RawQuery, "&") {
		if item == "" {
			continue
		}
		k, v, _ := strings.Cut(item, "=")
		k = decodeForm(k)
		v = decodeForm(v)
		if _, ok := query[k]; !ok {
			query[k] = []string{v}
		}
	}
	return &requestContext{r: r, query: query}
}
func decodeForm(v string) string {
	value, err := url.QueryUnescape(v)
	if err != nil {
		return strings.ToValidUTF8(strings.ReplaceAll(v, "+", " "), "�")
	}
	return strings.ToValidUTF8(value, "�")
}
func (r *requestContext) q(name string) string { return r.query.Get(name) }
func (r *requestContext) cookie(name string) string {
	c, err := r.r.Cookie(name)
	if err != nil {
		return ""
	}
	return strings.TrimSpace(c.Value)
}
func (r *requestContext) bytes(limit int64) ([]byte, error) {
	raw, err := io.ReadAll(io.LimitReader(r.r.Body, limit+1))
	if err != nil {
		return nil, err
	}
	if int64(len(raw)) > limit {
		return nil, fmt.Errorf("request body exceeded limit")
	}
	return raw, nil
}
func (r *requestContext) prefixBytes(limit int64) ([]byte, error) {
	decoder := json.NewDecoder(io.LimitReader(r.r.Body, limit))
	var raw json.RawMessage
	if err := decoder.Decode(&raw); err != nil {
		return nil, err
	}
	return raw, nil
}

type Response struct {
	Status int
	Header http.Header
	Body   []byte
}

func newResponse(status int, body []byte) *Response {
	return &Response{status, make(http.Header), body}
}
func response(status int, value any) *Response {
	body, _ := json.Marshal(value)
	out := newResponse(status, append(body, '\n'))
	out.Header.Set("Content-Type", "application/json; charset=utf-8")
	noStore(out.Header)
	return out
}
func empty(status int) *Response { return newResponse(status, nil) }
func notFound() *Response {
	out := newResponse(404, []byte("404 page not found\n"))
	out.Header.Set("Content-Type", "text/plain; charset=utf-8")
	out.Header.Set("X-Content-Type-Options", "nosniff")
	return out
}
func redirect(status int, target string) *Response {
	out := empty(status)
	if !strings.ContainsAny(target, "\r\n") {
		out.Header.Set("Location", target)
	}
	return out
}
func apiResponse(ok bool, state any, health *phone.Health) map[string]any {
	if state == nil {
		state = map[string]any{"coldRestart": map[string]any{"operationId": "", "phase": "", "startedAt": "", "updatedAt": "", "error": ""}, "ticket": map[string]any{"id": "", "displayName": "", "updatedAt": ""}, "members": nil, "viewers": nil, "serverTime": "", "stateBackend": ""}
	}
	if health == nil {
		health = &phone.Health{}
	}
	return map[string]any{"ok": ok, "state": state, "phone": health}
}
func apiError(status int, code, message string) *Response {
	value := apiResponse(false, nil, nil)
	if code != "" {
		value["error"] = code
	}
	if message != "" {
		value["message"] = message
	}
	return response(status, value)
}
