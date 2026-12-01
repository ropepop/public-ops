package web

import (
	"bytes"
	"encoding/json"
	"errors"
	"github.com/exampleowner/ops/workloads/shared-go/telegramweb"
	"net/http"
	"net/url"
	"satiksmebot/internal/model"
	"time"
)

type ssoStringFields map[string]*string

func (fields ssoStringFields) UnmarshalJSON(raw []byte) error {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	token, err := decoder.Token()
	if err != nil {
		return err
	}
	if token == nil {
		return nil
	}
	if token != json.Delim('{') {
		return errors.New("expected JSON object")
	}
	for decoder.More() {
		key, err := decoder.Token()
		if err != nil {
			return err
		}
		var value json.RawMessage
		if err := decoder.Decode(&value); err != nil {
			return err
		}
		name := []byte(key.(string))
		for i, c := range name {
			if c >= 'A' && c <= 'Z' {
				name[i] = c + ('a' - 'A')
			}
		}
		if destination := fields[string(name)]; destination != nil {
			if bytes.Equal(value, []byte("null")) {
				return errors.New("null OAuth field")
			}
			if err := json.Unmarshal(value, destination); err != nil {
				return err
			}
		}
	}
	_, err = decoder.Token()
	return err
}

const hostSessionCookieName = "__Host-satiksme_app_session"
const ssoFlowCookieName = "__Host-satiksme_sso_flow"
const ssoLogoutCookieName = "__Host-satiksme_sso_logout"

func (s *Server) Close() {
	s.requestMu.Lock()
	s.closing = true
	s.requestMu.Unlock()
	if s.requestCancel != nil {
		s.requestCancel()
	}
	s.requests.Wait()
	if s.sso != nil {
		s.sso.Close()
	}
	if s.telegramLogin != nil {
		s.telegramLogin.Close()
	}
}
func nativeSessionCookie(r *http.Request, legacy bool) (string, error) {
	return telegramweb.ChooseSessionCookie(r.Header.Values("Cookie"), hostSessionCookieName, sessionCookieName, legacy)
}
func (s *Server) clearSessionCookies(w http.ResponseWriter, r *http.Request) {
	if s.sso != nil || hasCookie(r, hostSessionCookieName) {
		http.SetCookie(w, expiredCookie(hostSessionCookieName, "/"))
	}
	http.SetCookie(w, clearSessionCookie(s.cookiePath()))
	if s.cookiePath() != "/" {
		http.SetCookie(w, clearSessionCookie("/"))
	}
	if s.sso != nil {
		paths := []string{"/", "/auth/sso/authorize"}
		if s.cookiePath() != "/" {
			paths = append(paths, s.cookiePath())
		}
		for _, path := range paths {
			cookie := clearSessionCookie(path)
			cookie.Domain = "kontrole.info"
			http.SetCookie(w, cookie)
		}
	}
}
func hasCookie(r *http.Request, name string) bool { _, err := r.Cookie(name); return err == nil }
func ssoAuth(claims sessionClaims) telegramAuth {
	return telegramAuth{AuthDate: time.Unix(claims.IssuedAt, 0).UTC(), User: telegramUser{ID: claims.UserID, FirstName: model.GenericNickname(claims.UserID), LanguageCode: claims.Language}}
}
func ssoCookie(name, value, path string, seconds int64) *http.Cookie {
	return &http.Cookie{Name: name, Value: value, Path: path, Secure: true, HttpOnly: true, SameSite: http.SameSiteLaxMode, MaxAge: int(seconds)}
}
func (s *Server) ssoRedirect(w http.ResponseWriter, location string) {
	s.setNoStoreHeaders(w)
	w.Header().Set("Referrer-Policy", "no-referrer")
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.Header().Set("Location", location)
	w.WriteHeader(http.StatusSeeOther)
}
func ssoReturnStatus(path, status string) (string, error) {
	u, err := url.Parse("https://sso.invalid" + path)
	if err != nil {
		return "", err
	}
	if u.RawQuery != "" {
		u.RawQuery += "&"
	}
	u.RawQuery += "sso=" + url.QueryEscape(status)
	return u.RequestURI() + fragment(u), nil
}
func fragment(u *url.URL) string {
	if u.Fragment == "" {
		return ""
	}
	return "#" + u.EscapedFragment()
}
func (s *Server) ssoRate(w http.ResponseWriter, r *http.Request, now time.Time) bool {
	if ok, retry := s.authConfigRate.Allow(telegramweb.RateLimitKey(r), now); !ok {
		telegramweb.SetRetryAfter(w, retry)
		writeError(w, 429, "too many login requests")
		return false
	}
	return true
}
func (s *Server) ownSSOOrigin(w http.ResponseWriter, r *http.Request) bool {
	if r.Header.Get("Origin") != "https://example.invalid" || r.Header.Get("Sec-Fetch-Site") == "same-site" || r.Header.Get("Sec-Fetch-Site") == "cross-site" {
		writeError(w, 403, "cross-site request forbidden")
		return false
	}
	return true
}
func (s *Server) handleSSO(w http.ResponseWriter, r *http.Request, path string, now time.Time) {
	if s.sso == nil {
		writeError(w, 503, "Cross-site sign-in is unavailable")
		return
	}
	method := http.MethodGet
	if path == "/token" || path == "/logout/complete" {
		method = http.MethodPost
	}
	if !allowMethods(w, r, method) {
		return
	}
	query := r.URL.Query()
	for _, values := range query {
		if len(values) != 1 {
			writeError(w, 400, "Repeated sign-in parameters")
			return
		}
	}
	if _, err := nativeSessionCookie(r, true); err != nil {
		writeError(w, 401, "Ambiguous session cookies")
		return
	}
	s.setNoStoreHeaders(w)
	w.Header().Set("Referrer-Policy", "no-referrer")
	switch path {
	case "/start":
		if !s.ssoRate(w, r, now) {
			return
		}
		destination := query.Get("return")
		if destination == "" {
			destination = "/"
		}
		start, err := s.sso.Start(destination, now)
		if err != nil {
			writeError(w, 400, "Invalid sign-in destination")
			return
		}
		http.SetCookie(w, ssoCookie(ssoFlowCookieName, start.Cookie, s.cookiePath(), 300))
		s.ssoRedirect(w, start.AuthorizeURL)
	case "/authorize":
		if !s.ssoRate(w, r, now) {
			return
		}
		request := telegramweb.AuthorizeRequest{ResponseType: query.Get("response_type"), ClientID: query.Get("client_id"), RedirectURI: query.Get("redirect_uri"), CodeChallengeMethod: query.Get("code_challenge_method"), CodeChallenge: query.Get("code_challenge"), State: query.Get("state"), Nonce: query.Get("nonce"), Prompt: query.Get("prompt")}
		if s.sso.ValidateAuthorize(request) != nil {
			writeError(w, 400, "Invalid sign-in request")
			return
		}
		raw, _ := nativeSessionCookie(r, false)
		claims, err := parseSession(s.sessionSecret, raw, now)
		var location string
		if err != nil || claims.ExpiresAt <= now.Unix() {
			location, err = s.sso.AuthorizeErrorURL(request, "login_required")
		} else {
			location, err = s.sso.Authorize(request, ssoAuth(claims), claims.ExpiresAt, now)
		}
		if err != nil {
			writeError(w, 500, err.Error())
			return
		}
		s.ssoRedirect(w, location)
	case "/token":
		var request telegramweb.TokenRequest
		r.Body = http.MaxBytesReader(w, r.Body, 8192)
		if !requireJSONContentType(w, r) || !decodeJSON(w, r, &ssoStringFields{"grant_type": &request.GrantType, "client_id": &request.ClientID, "redirect_uri": &request.RedirectURI, "code": &request.Code, "code_verifier": &request.CodeVerifier, "purpose": &request.Purpose}) {
			return
		}
		result, err := s.sso.Token(request, now)
		if err != nil {
			writeError(w, 401, "Invalid or expired sign-in code")
			return
		}
		writeJSON(w, 200, map[string]any{"assertion": result.Assertion})
	case "/callback":
		flow, err := r.Cookie(ssoFlowCookieName)
		if err != nil {
			writeError(w, 401, "Missing sign-in state")
			return
		}
		var location string
		if failure := query.Get("error"); failure != "" {
			result, err := s.sso.CallbackError(flow.Value, query.Get("state"), failure, now)
			if err != nil {
				writeError(w, 401, "Invalid sign-in state")
				return
			}
			location, err = ssoReturnStatus(result.ReturnPath, failure)
			if err != nil {
				writeError(w, 500, err.Error())
				return
			}
		} else {
			identity, err := s.sso.Callback(s.requestContext, flow.Value, query.Get("state"), query.Get("code"), now)
			if err != nil {
				writeError(w, 401, "Cross-site sign-in failed; please sign in again")
				return
			}
			if current, ok := s.optionalSession(r, now); ok && current.UserID != identity.Auth.User.ID {
				location, err = ssoReturnStatus(identity.ReturnPath, "account_conflict")
				if err != nil {
					writeError(w, 500, err.Error())
					return
				}
			} else {
				ttl := identity.ExpiresAt - now.Unix()
				if ttl > 30*86400 {
					ttl = 30 * 86400
				}
				if ttl <= 0 {
					writeError(w, 401, "Source sign-in has expired")
					return
				}
				auth := identity.Auth
				auth.User.LanguageCode = sessionLanguageCode(auth.User.LanguageCode)
				cookie, err := telegramweb.IssueSessionCookie(s.sessionSecret, telegramweb.SessionConfig{CookieName: hostSessionCookieName, SessionTTL: time.Duration(ttl) * time.Second, SameSite: http.SameSiteLaxMode}, auth, now)
				if err != nil {
					writeError(w, 500, err.Error())
					return
				}
				cookie.Path = "/"
				http.SetCookie(w, cookie)
				location = identity.ReturnPath
			}
		}
		http.SetCookie(w, expiredCookie(ssoFlowCookieName, s.cookiePath()))
		s.ssoRedirect(w, location)
	case "/logout":
		if !s.ssoRate(w, r, now) {
			return
		}
		result, err := s.sso.AcceptLogout(s.requestContext, query.Get("code"), query.Get("nonce"), now)
		if err != nil {
			writeError(w, 401, "Cross-site sign-out expired; please sign out again")
			return
		}
		http.SetCookie(w, ssoCookie(ssoLogoutCookieName, result.Cookie, s.cookiePath(), 300))
		s.ssoLogoutPage(w, &result.CSRF, nil)
	case "/logout/complete":
		if !s.ownSSOOrigin(w, r) {
			return
		}
		var body struct {
			CSRF string `json:"csrf"`
		}
		r.Body = http.MaxBytesReader(w, r.Body, 8192)
		if !requireJSONContentType(w, r) || !decodeJSON(w, r, &ssoStringFields{"csrf": &body.CSRF}) {
			return
		}
		flow, err := r.Cookie(ssoLogoutCookieName)
		if err != nil {
			writeError(w, 401, "Missing sign-out state")
			return
		}
		var current *int64
		if claims, ok := s.optionalSession(r, now); ok {
			current = &claims.UserID
		}
		destination, err := s.sso.ConfirmLogout(flow.Value, body.CSRF, current, now)
		if err != nil {
			writeError(w, 409, "The other site uses a different account or this sign-out expired. Its account was kept signed in.")
			return
		}
		s.clearSessionCookies(w, r)
		http.SetCookie(w, clearLoginStateCookie(s.cookiePath()))
		http.SetCookie(w, clearLoginNonceCookie(s.cookiePath()))
		http.SetCookie(w, expiredCookie(ssoLogoutCookieName, s.cookiePath()))
		writeJSON(w, 200, map[string]any{"ok": true, "redirect": destination})
	case "/logout/done":
		destination := "/"
		s.ssoLogoutPage(w, nil, &destination)
	default:
		http.NotFound(w, r)
	}
}
func (s *Server) handleLogoutBoth(w http.ResponseWriter, r *http.Request, now time.Time) {
	if !allowMethods(w, r, http.MethodPost) || !s.ownSSOOrigin(w, r) {
		return
	}
	if s.sso == nil {
		writeError(w, 503, "Cross-site sign-out is unavailable")
		return
	}
	claims, ok := s.requireSession(w, r, now)
	if !ok {
		return
	}
	destination, err := s.sso.BeginLogout(ssoAuth(claims), claims.ExpiresAt, now)
	if err != nil {
		writeError(w, 500, err.Error())
		return
	}
	s.clearSessionCookies(w, r)
	http.SetCookie(w, clearLoginStateCookie(s.cookiePath()))
	http.SetCookie(w, clearLoginNonceCookie(s.cookiePath()))
	http.SetCookie(w, expiredCookie(ssoFlowCookieName, s.cookiePath()))
	writeJSON(w, 200, map[string]any{"ok": true, "redirect": destination})
}
func (s *Server) ssoLogoutPage(w http.ResponseWriter, csrf, destination *string) {
	body, csp, err := telegramweb.LogoutHTML(s.release.AssetURL(s.pathPrefix, "transit.js"), s.release.AssetURL(s.pathPrefix, "transit.css"), s.pathPrefix+"/auth/sso/logout/complete", csrf, destination)
	if err != nil {
		writeError(w, 500, err.Error())
		return
	}
	s.setNoStoreHeaders(w)
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Content-Security-Policy", csp)
	w.Header().Set("Referrer-Policy", "no-referrer")
	w.WriteHeader(200)
	_, _ = w.Write([]byte(body))
}
