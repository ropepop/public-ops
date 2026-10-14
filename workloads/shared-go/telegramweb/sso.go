package telegramweb

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"sync"
	"time"
)

const (
	FlowTTLSeconds  int64 = 300
	CodeTTLSeconds  int64 = 60
	LoginPurpose          = "session_sso"
	LogoutPurpose         = "session_logout"
	ssoPendingLimit       = 4096
)

type SSOConfig struct{ Origin, Issuer, ClientID, PeerOrigin, PeerIssuer, PeerClientID, PeerJWKSURL string }
type AuthorizeRequest struct {
	ResponseType        string `json:"response_type"`
	ClientID            string `json:"client_id"`
	RedirectURI         string `json:"redirect_uri"`
	CodeChallengeMethod string `json:"code_challenge_method"`
	CodeChallenge       string `json:"code_challenge"`
	State               string `json:"state"`
	Nonce               string `json:"nonce"`
	Prompt              string `json:"prompt"`
}
type TokenRequest struct {
	GrantType    string `json:"grant_type"`
	ClientID     string `json:"client_id"`
	RedirectURI  string `json:"redirect_uri"`
	Code         string `json:"code"`
	CodeVerifier string `json:"code_verifier"`
	Purpose      string `json:"purpose"`
}
type TokenResponse struct {
	Assertion string `json:"assertion"`
}
type SSOStart struct{ Cookie, AuthorizeURL string }
type SSOIdentity struct {
	Auth       Auth
	ExpiresAt  int64
	ReturnPath string
}
type SSOReturn struct{ ReturnPath string }
type LogoutConfirmation struct{ Cookie, CSRF string }
type ssoCode struct {
	auth                       Auth
	sourceExpiresAt, expiresAt int64
	nonce, challenge, purpose  string
}
type ssoPending struct {
	expiresAt int64
	purpose   string
}
type ssoFlow struct {
	State      string `json:"state"`
	Nonce      string `json:"nonce"`
	Verifier   string `json:"verifier"`
	ReturnPath string `json:"return_path"`
	Purpose    string `json:"purpose"`
	IssuedAt   int64  `json:"issued_at"`
	ExpiresAt  int64  `json:"expires_at"`
	UserID     *int64 `json:"user_id"`
}
type ssoWireAuth struct {
	QueryID  string `json:"query_id"`
	AuthDate int64  `json:"auth_date"`
	User     User   `json:"user"`
}

func wireSSOAuth(auth Auth) ssoWireAuth {
	return ssoWireAuth{auth.QueryID, auth.AuthDate.Unix(), auth.User}
}

type SSO struct {
	config           SSOConfig
	issuer           *Issuer
	secret           []byte
	local, peer      *url.URL
	client           *http.Client
	keys             *LoginVerifier
	codesMu, flowsMu sync.Mutex
	codes            map[string]ssoCode
	flows            map[string]ssoPending
}

func NewSSO(config SSOConfig, issuer *Issuer, secret []byte) (*SSO, error) {
	local, err := ssoOrigin(config.Origin)
	if err != nil {
		return nil, err
	}
	peer, err := ssoOrigin(config.PeerOrigin)
	if err != nil {
		return nil, err
	}
	if local.String() == peer.String() || config.ClientID == "" || config.PeerClientID == "" || config.ClientID == config.PeerClientID || len(secret) < 16 || issuer == nil {
		return nil, errors.New("invalid SSO configuration")
	}
	for _, raw := range []string{config.Issuer, config.PeerIssuer, config.PeerJWKSURL} {
		if _, err := ssoEndpoint(raw); err != nil {
			return nil, err
		}
	}
	jwks, _ := ssoEndpoint(config.PeerJWKSURL)
	if jwks.Scheme != peer.Scheme || jwks.Host != peer.Host {
		return nil, errors.New("SSO JWKS must belong to the configured peer")
	}
	client := &http.Client{Timeout: 10 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	keys, err := NewLoginVerifier(LoginVerifierConfig{ClientID: config.PeerClientID, JWKSURL: config.PeerJWKSURL, HTTPClient: client})
	if err != nil {
		return nil, err
	}
	keys.userAgent = "Kontrole-SSO/1.0"
	return &SSO{config: config, issuer: issuer, secret: append([]byte(nil), secret...), local: local, peer: peer, client: client, keys: keys, codes: make(map[string]ssoCode), flows: make(map[string]ssoPending)}, nil
}

func (s *SSO) Close() {
	if s != nil {
		s.keys.Close()
	}
}
func (s *SSO) localURL(path string) string {
	return example.invalid.ResolveReference(&url.URL{Path: path}).String()
}
func (s *SSO) peerURL(path string) string {
	return s.peer.ResolveReference(&url.URL{Path: path}).String()
}

func (s *SSO) Start(returnPath string, now time.Time) (SSOStart, error) {
	if err := validateSSOReturnPath(returnPath); err != nil {
		return SSOStart{}, err
	}
	state, err := randomSSOToken(32)
	if err != nil {
		return SSOStart{}, err
	}
	nonce, err := randomSSOToken(32)
	if err != nil {
		return SSOStart{}, err
	}
	verifier, err := randomSSOToken(32)
	if err != nil {
		return SSOStart{}, err
	}
	flow := ssoFlow{State: state, Nonce: nonce, Verifier: verifier, ReturnPath: returnPath, Purpose: LoginPurpose, IssuedAt: now.Unix(), ExpiresAt: now.Unix() + FlowTTLSeconds}
	cookie, err := s.storeFlow(flow, now)
	if err != nil {
		return SSOStart{}, err
	}
	u, _ := url.Parse(s.peerURL("/auth/sso/authorize"))
	u.RawQuery = url.Values{"response_type": {"code"}, "client_id": {s.config.ClientID}, "redirect_uri": {s.localURL("/auth/sso/callback")}, "code_challenge_method": {"S256"}, "code_challenge": {PKCEChallengeS256(verifier)}, "state": {state}, "nonce": {nonce}, "prompt": {"none"}}.Encode()
	return SSOStart{cookie, u.String()}, nil
}
func (s *SSO) ValidateAuthorize(request AuthorizeRequest) error {
	if request.ResponseType != "code" || request.ClientID != s.config.PeerClientID || request.RedirectURI != s.peerURL("/auth/sso/callback") || request.CodeChallengeMethod != "S256" || !opaqueSSO(request.CodeChallenge) || !opaqueSSO(request.State) || !opaqueSSO(request.Nonce) || request.Prompt != "none" {
		return errors.New("invalid SSO authorization request")
	}
	return nil
}
func (s *SSO) Authorize(request AuthorizeRequest, auth Auth, sourceExpiresAt int64, now time.Time) (string, error) {
	if err := s.ValidateAuthorize(request); err != nil {
		return "", err
	}
	code, err := s.issueCode(auth, sourceExpiresAt, request.Nonce, request.CodeChallenge, LoginPurpose, now)
	if err != nil {
		return "", err
	}
	u, _ := url.Parse(s.peerURL("/auth/sso/callback"))
	u.RawQuery = url.Values{"state": {request.State}, "code": {code}}.Encode()
	return u.String(), nil
}
func (s *SSO) AuthorizeErrorURL(request AuthorizeRequest, failure string) (string, error) {
	if err := s.ValidateAuthorize(request); err != nil {
		return "", err
	}
	if err := validateSSOError(failure); err != nil {
		return "", err
	}
	u, _ := url.Parse(s.peerURL("/auth/sso/callback"))
	u.RawQuery = url.Values{"state": {request.State}, "error": {failure}}.Encode()
	return u.String(), nil
}
func (s *SSO) Token(request TokenRequest, now time.Time) (TokenResponse, error) {
	path := "/auth/sso/callback"
	if request.Purpose == LogoutPurpose {
		path = "/auth/sso/logout"
	}
	if request.GrantType != "authorization_code" || request.ClientID != s.config.PeerClientID || !opaqueSSO(request.Code) || (request.Purpose != LoginPurpose && request.Purpose != LogoutPurpose) || request.RedirectURI != s.peerURL(path) {
		return TokenResponse{}, errors.New("invalid SSO token request")
	}
	s.codesMu.Lock()
	code, ok := s.codes[request.Code]
	if !ok {
		s.codesMu.Unlock()
		return TokenResponse{}, errors.New("unknown or consumed SSO code")
	}
	if code.purpose != request.Purpose || code.expiresAt <= now.Unix() || code.sourceExpiresAt <= now.Unix() || (request.Purpose == LoginPurpose && (!opaqueSSO(request.CodeVerifier) || PKCEChallengeS256(request.CodeVerifier) != code.challenge)) || (request.Purpose == LogoutPurpose && request.CodeVerifier != "") {
		s.codesMu.Unlock()
		return TokenResponse{}, errors.New("invalid or expired SSO code")
	}
	delete(s.codes, request.Code)
	s.codesMu.Unlock()
	assertion, err := s.issuer.SignClaims(map[string]any{"iss": s.config.Issuer, "sub": fmt.Sprintf("telegram:%d", code.auth.User.ID), "aud": s.config.PeerClientID, "purpose": code.purpose, "nonce": code.nonce, "iat": now.Unix(), "exp": min(now.Unix()+CodeTTLSeconds, code.sourceExpiresAt), "session_exp": code.sourceExpiresAt, "telegram_user_id": code.auth.User.ID, "auth": wireSSOAuth(code.auth)})
	return TokenResponse{assertion}, err
}
func (s *SSO) Callback(ctx context.Context, cookie, state, code string, now time.Time) (SSOIdentity, error) {
	flow, err := s.takeFlow(cookie, state, LoginPurpose, now)
	if err != nil {
		return SSOIdentity{}, err
	}
	auth, expiry, err := s.exchange(ctx, code, flow.Verifier, flow.Nonce, LoginPurpose, now)
	if err != nil {
		return SSOIdentity{}, err
	}
	return SSOIdentity{auth, expiry, flow.ReturnPath}, nil
}
func (s *SSO) CallbackError(cookie, state, failure string, now time.Time) (SSOReturn, error) {
	if err := validateSSOError(failure); err != nil {
		return SSOReturn{}, err
	}
	flow, err := s.takeFlow(cookie, state, LoginPurpose, now)
	return SSOReturn{flow.ReturnPath}, err
}
func (s *SSO) BeginLogout(auth Auth, sourceExpiresAt int64, now time.Time) (string, error) {
	nonce, err := randomSSOToken(32)
	if err != nil {
		return "", err
	}
	code, err := s.issueCode(auth, sourceExpiresAt, nonce, "", LogoutPurpose, now)
	if err != nil {
		return "", err
	}
	u, _ := url.Parse(s.peerURL("/auth/sso/logout"))
	u.RawQuery = url.Values{"code": {code}, "nonce": {nonce}}.Encode()
	return u.String(), nil
}
func (s *SSO) AcceptLogout(ctx context.Context, code, nonce string, now time.Time) (LogoutConfirmation, error) {
	auth, expiry, err := s.exchange(ctx, code, "", nonce, LogoutPurpose, now)
	if err != nil {
		return LogoutConfirmation{}, err
	}
	state, err := randomSSOToken(32)
	if err != nil {
		return LogoutConfirmation{}, err
	}
	flow := ssoFlow{State: state, Nonce: nonce, Purpose: LogoutPurpose, IssuedAt: now.Unix(), ExpiresAt: min(now.Unix()+FlowTTLSeconds, expiry), UserID: &auth.User.ID}
	cookie, err := s.storeFlow(flow, now)
	return LogoutConfirmation{cookie, state}, err
}
func (s *SSO) ConfirmLogout(cookie, csrf string, currentUser *int64, now time.Time) (string, error) {
	flow, err := s.readFlow(cookie, csrf, LogoutPurpose, now)
	if err != nil {
		return "", err
	}
	if currentUser != nil && (flow.UserID == nil || *currentUser != *flow.UserID) {
		return "", errors.New("SSO logout account conflict")
	}
	if _, err := s.takeFlow(cookie, csrf, LogoutPurpose, now); err != nil {
		return "", err
	}
	return s.peerURL("/auth/sso/logout/done"), nil
}
func (s *SSO) issueCode(auth Auth, expiry int64, nonce, challenge, purpose string, now time.Time) (string, error) {
	raw, err := ssoJSON(wireSSOAuth(auth))
	if err != nil {
		return "", err
	}
	size := len(raw)
	// serde writes these separators as UTF-8; Go's encoder always escapes them.
	for _, text := range []string{auth.QueryID, auth.User.FirstName, auth.User.LastName, auth.User.Username, auth.User.PhotoURL, auth.User.LanguageCode} {
		size -= 3 * (strings.Count(text, "\u2028") + strings.Count(text, "\u2029"))
	}
	if auth.User.ID <= 0 || expiry <= now.Unix() || size > 4096 {
		return "", errors.New("invalid SSO source session")
	}
	s.codesMu.Lock()
	defer s.codesMu.Unlock()
	for key, code := range s.codes {
		if code.expiresAt <= now.Unix() {
			delete(s.codes, key)
		}
	}
	if len(s.codes) >= ssoPendingLimit {
		return "", errors.New("too many pending SSO codes")
	}
	code, err := randomSSOToken(32)
	if err != nil {
		return "", err
	}
	s.codes[code] = ssoCode{auth, expiry, min(now.Unix()+CodeTTLSeconds, expiry), nonce, challenge, purpose}
	return code, nil
}
func (s *SSO) exchange(ctx context.Context, code, verifier, nonce, purpose string, now time.Time) (Auth, int64, error) {
	started := time.Now()
	if !opaqueSSO(code) || !opaqueSSO(nonce) {
		return Auth{}, 0, errors.New("invalid SSO exchange")
	}
	path := "/auth/sso/callback"
	if purpose == LogoutPurpose {
		path = "/auth/sso/logout"
	}
	body, err := json.Marshal(TokenRequest{"authorization_code", s.config.ClientID, s.localURL(path), code, verifier, purpose})
	if err != nil {
		return Auth{}, 0, err
	}
	requestContext, cancel := context.WithCancel(ctx)
	defer cancel()
	stop := context.AfterFunc(s.keys.ownerContext, cancel)
	defer stop()
	request, err := http.NewRequestWithContext(requestContext, http.MethodPost, s.peerURL("/auth/sso/token"), bytes.NewReader(body))
	if err != nil {
		return Auth{}, 0, err
	}
	request.Header.Set("Content-Type", "application/json")
	request.Header.Set("User-Agent", "Kontrole-SSO/1.0")
	response, err := s.client.Do(request)
	if err != nil {
		return Auth{}, 0, err
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return Auth{}, 0, errors.New("SSO code exchange failed")
	}
	raw, err := boundedAuthBody(response, 24576)
	if err != nil {
		return Auth{}, 0, err
	}
	token, err := authObjectFields(raw, "assertion")
	if err != nil {
		return Auth{}, 0, err
	}
	assertion, err := authStringField(token["assertion"])
	if err != nil {
		return Auth{}, 0, err
	}
	payload, err := s.keys.verifyToken(requestContext, assertion)
	if err != nil {
		return Auth{}, 0, err
	}
	return s.validateAssertion(payload, nonce, purpose, now.Add(time.Since(started)))
}
func (s *SSO) validateAssertion(payload map[string]any, nonce, purpose string, now time.Time) (Auth, int64, error) {
	bad := errors.New("invalid SSO assertion")
	text := func(name string) (string, bool) { v, ok := payload[name].(string); return v, ok }
	integer := func(name string) (int64, bool) {
		v, ok := payload[name].(json.Number)
		if !ok || v.String() == "-0" {
			return 0, false
		}
		n, err := v.Int64()
		return n, err == nil
	}
	iss, a := text("iss")
	aud, b := text("aud")
	p, c := text("purpose")
	n, d := text("nonce")
	sub, e := text("sub")
	iat, f := integer("iat")
	exp, g := integer("exp")
	expiry, h := integer("session_exp")
	id, j := integer("telegram_user_id")
	auth, err := parseSSOAuth(payload["auth"])
	if !(a && b && c && d && e && f && g && h && j) || err != nil || iss != s.config.PeerIssuer || aud != s.config.ClientID || p != purpose || n != nonce || !opaqueSSO(nonce) || id <= 0 || auth.User.ID != id || sub != fmt.Sprintf("telegram:%d", id) || iat > now.Unix() || iat <= 0 || exp <= now.Unix() || exp <= iat || exp-iat > CodeTTLSeconds || exp > expiry {
		return Auth{}, 0, bad
	}
	return auth, expiry, nil
}
func parseSSOAuth(value any) (Auth, error) {
	bad := errors.New("invalid SSO auth")
	m, ok := value.(map[string]any)
	if !ok {
		return Auth{}, bad
	}
	query, ok := m["query_id"].(string)
	if !ok {
		return Auth{}, bad
	}
	number, ok := m["auth_date"].(json.Number)
	if !ok || number.String() == "-0" {
		return Auth{}, bad
	}
	date, err := number.Int64()
	if err != nil {
		return Auth{}, bad
	}
	user, ok := m["user"].(map[string]any)
	if !ok {
		return Auth{}, bad
	}
	var parsed User
	if user["id"] != nil {
		n, ok := user["id"].(json.Number)
		if !ok {
			return Auth{}, bad
		}
		parsed.ID, err = n.Int64()
		if err != nil {
			return Auth{}, bad
		}
	}
	for name, target := range map[string]*string{"first_name": &parsed.FirstName, "last_name": &parsed.LastName, "username": &parsed.Username, "photo_url": &parsed.PhotoURL, "language_code": &parsed.LanguageCode} {
		if user[name] != nil {
			v, ok := user[name].(string)
			if !ok {
				return Auth{}, bad
			}
			*target = v
		}
	}
	return Auth{query, time.Unix(date, 0).UTC(), parsed}, nil
}
func (s *SSO) storeFlow(flow ssoFlow, now time.Time) (string, error) {
	payload, err := ssoJSON(flow)
	if err != nil {
		return "", err
	}
	cookie := base64.RawURLEncoding.EncodeToString(payload) + "." + base64.RawURLEncoding.EncodeToString(hmacSHA256(s.secret, payload))
	if len(cookie) > 3800 {
		return "", errors.New("SSO flow cookie is too large")
	}
	s.flowsMu.Lock()
	defer s.flowsMu.Unlock()
	for state, pending := range s.flows {
		if pending.expiresAt <= now.Unix() {
			delete(s.flows, state)
		}
	}
	if len(s.flows) >= ssoPendingLimit {
		return "", errors.New("too many pending SSO flows")
	}
	s.flows[flow.State] = ssoPending{flow.ExpiresAt, flow.Purpose}
	return cookie, nil
}
func (s *SSO) readFlow(cookie, state, purpose string, now time.Time) (ssoFlow, error) {
	var flow ssoFlow
	if len(cookie) > 3800 || !opaqueSSO(state) {
		return flow, errors.New("invalid SSO flow")
	}
	payload, signature, found := strings.Cut(cookie, ".")
	if !found {
		return flow, errors.New("invalid SSO flow cookie")
	}
	raw, err := base64.RawURLEncoding.DecodeString(payload)
	if err != nil {
		return flow, err
	}
	sig, err := base64.RawURLEncoding.DecodeString(signature)
	if err != nil {
		return flow, err
	}
	if !hmac.Equal(hmacSHA256(s.secret, raw), sig) {
		return flow, errors.New("invalid SSO flow signature")
	}
	if err := decodeAuthJSON(raw, &flow); err != nil {
		return flow, err
	}
	if flow.State != state || flow.Purpose != purpose || !opaqueSSO(flow.Nonce) || flow.ExpiresAt <= now.Unix() || flow.IssuedAt > now.Unix() || flow.ExpiresAt-flow.IssuedAt > FlowTTLSeconds {
		return flow, errors.New("expired or invalid SSO flow")
	}
	s.flowsMu.Lock()
	defer s.flowsMu.Unlock()
	pending, ok := s.flows[state]
	if !ok {
		return flow, errors.New("unknown or consumed SSO flow")
	}
	if pending.expiresAt != flow.ExpiresAt || pending.purpose != purpose {
		return flow, errors.New("invalid SSO flow state")
	}
	return flow, nil
}
func (s *SSO) takeFlow(cookie, state, purpose string, now time.Time) (ssoFlow, error) {
	flow, err := s.readFlow(cookie, state, purpose, now)
	if err != nil {
		return flow, err
	}
	s.flowsMu.Lock()
	defer s.flowsMu.Unlock()
	if _, ok := s.flows[state]; !ok {
		return flow, errors.New("consumed SSO flow")
	}
	delete(s.flows, state)
	return flow, nil
}
func ssoJSON(value any) ([]byte, error) {
	var b bytes.Buffer
	encoder := json.NewEncoder(&b)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(value); err != nil {
		return nil, err
	}
	return bytes.TrimSuffix(b.Bytes(), []byte{'\n'}), nil
}
func randomSSOToken(size int) (string, error) {
	raw := make([]byte, size)
	if _, err := rand.Read(raw); err != nil {
		return "", err
	}
	return base64.RawURLEncoding.EncodeToString(raw), nil
}
func opaqueSSO(value string) bool {
	if len(value) != 43 {
		return false
	}
	for i := 0; i < len(value); i++ {
		b := value[i]
		if !(b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= '0' && b <= '9' || b == '-' || b == '_') {
			return false
		}
	}
	return true
}
func validateSSOError(value string) error {
	if value != "login_required" && value != "access_denied" && value != "account_conflict" {
		return errors.New("invalid SSO callback error")
	}
	return nil
}
func validateSSOReturnPath(path string) error {
	if !strings.HasPrefix(path, "/") || strings.HasPrefix(path, "//") || len(path) > 1024 || strings.HasPrefix(strings.SplitN(path, "?", 2)[0], "/auth/sso/") {
		return errors.New("invalid SSO return path")
	}
	for i := 0; i < len(path); i++ {
		if path[i] < 32 || path[i] == 127 || path[i] == '\\' {
			return errors.New("invalid SSO return path")
		}
	}
	return nil
}
func ssoOrigin(raw string) (*url.URL, error) {
	u, err := ssoEndpoint(raw)
	if err != nil {
		return nil, err
	}
	if u.Path != "" && u.Path != "/" {
		return nil, errors.New("SSO origin must not contain a path")
	}
	u.Path = "/"
	return u, nil
}
func ssoEndpoint(raw string) (*url.URL, error) {
	u, err := url.Parse(raw)
	if err != nil {
		return nil, err
	}
	host := strings.ToLower(u.Hostname())
	ip := net.ParseIP(host)
	loopback := host == "localhost" || ip != nil && ip.IsLoopback()
	if !(u.Scheme == "https" || u.Scheme == "http" && loopback) || host == "" || u.User != nil || u.ForceQuery || u.RawQuery != "" || strings.Contains(raw, "#") {
		return nil, errors.New("SSO endpoints require HTTPS (HTTP is only allowed on loopback)")
	}
	port := u.Port()
	if port != "" {
		n, err := strconv.ParseUint(port, 10, 16)
		if err != nil {
			return nil, err
		}
		port = strconv.FormatUint(n, 10)
	}
	if u.Scheme == "http" && port == "80" || u.Scheme == "https" && port == "443" {
		port = ""
	}
	if ip != nil {
		host = ip.String()
	}
	if port != "" {
		u.Host = net.JoinHostPort(host, port)
	} else if strings.Contains(host, ":") {
		u.Host = "[" + host + "]"
	} else {
		u.Host = host
	}
	return u, nil
}

func LogoutHTML(transitScript, transitStyle, completeURL string, csrf, destination *string) (string, string, error) {
	nonce, err := randomSSOToken(16)
	if err != nil {
		return "", "", err
	}
	csrfJSON, err := json.Marshal(csrf)
	if err != nil {
		return "", "", err
	}
	destinationJSON, err := json.Marshal(destination)
	if err != nil {
		return "", "", err
	}
	endpointJSON, err := json.Marshal(completeURL)
	if err != nil {
		return "", "", err
	}
	script := fmt.Sprintf(`
const csrf=%s,destination=%s;
const clear=()=>window.TransitUI.clearSessionTokens();
const message=document.querySelector("p");
if(destination){clear();location.replace(destination);}
else{fetch(%s,{method:"POST",credentials:"same-origin",headers:{"Content-Type":"application/json"},body:JSON.stringify({csrf})})
.then(async response=>{const result=await response.json();if(!response.ok){const failure=new Error("Sign-out failed");failure.status=response.status;throw failure;}clear();location.replace(result.redirect);})
.catch(failure=>{const english=document.documentElement.lang==="en";message.textContent=failure.status===409?(english?"This sign-out expired or this site uses a different account. Return to the site to continue.":"Izrakstīšanās pieprasījums beidzās vai šeit ir pieslēgts cits konts. Atgriezieties vietnē, lai turpinātu."):(english?"Sign-out could not finish. Return to the site and try again.":"Izrakstīšanos neizdevās pabeigt. Atgriezieties vietnē un mēģiniet vēlreiz.");});}
`, csrfJSON, destinationJSON, endpointJSON)
	escape := strings.NewReplacer("&", "&amp;", "\"", "&quot;", "<", "&lt;", ">", "&gt;")
	body := fmt.Sprintf(`<!doctype html><html lang="lv"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="darkreader-lock"><meta name="color-scheme" content="light dark"><title>Kontrole · Vilciens</title><script data-cfasync="false" src="%s"></script><link rel="stylesheet" href="%s"></head><body><main><p>Izrakstīšanās…</p><a href="/">Atgriezties / Return</a></main><script data-cfasync="false" nonce="%s">%s</script></body></html>`, escape.Replace(transitScript), escape.Replace(transitStyle), nonce, script)
	csp := fmt.Sprintf("default-src 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; form-action 'self'; script-src 'self' 'nonce-%s'; style-src 'self'; connect-src 'self'", nonce)
	return body, csp, nil
}
