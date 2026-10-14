package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	tg "github.com/ropepop/ops/workloads/shared-go/telegramweb"
	"net/http"
	"net/url"
	"os"
	"sync"
	"time"
)

type Call struct {
	Key    string
	Now    time.Time
	Remote string
	CF     string
	Token  string
	Nonce  string
}
type Q struct {
	Operation string
	Secret    string
	Raw       string
	Bot       string
	Token     string
	Now       time.Time
	TTL       time.Duration
	MaxAge    time.Duration
	Auth      struct {
		QueryID  string `json:"query_id"`
		AuthDate int64  `json:"auth_date"`
		User     tg.User
	}
	Limit     int
	Window    time.Duration
	Calls     []Call
	ClientID  string
	URL       string
	TimeoutMS int
	Skew      time.Duration
	Parallel  bool
	Path      string
	Config    struct {
		Origin, Issuer string
		ClientID       string `json:"client_id"`
		PeerOrigin     string `json:"peer_origin"`
		PeerIssuer     string `json:"peer_issuer"`
		PeerClientID   string `json:"peer_client_id"`
		PeerJWKSURL    string `json:"peer_jwks_url"`
	}
	Request                                 json.RawMessage
	ReturnPath                              string `json:"return_path"`
	ExpiresAt                               int64  `json:"expires_at"`
	Cookie, State, Code, Nonce, Error, CSRF string
	UserID                                  *int64 `json:"user_id"`
	Claims                                  map[string]any
}

func wrap(v any, e error) map[string]any {
	if e != nil {
		return map[string]any{"error": e.Error()}
	}
	return map[string]any{"ok": v}
}
func auth(a tg.Auth) any {
	return map[string]any{"query_id": a.QueryID, "auth_date": a.AuthDate.Unix(), "user": a.User}
}
func claims(a tg.LoginClaims) any {
	return map[string]any{"issuer": a.Issuer, "subject": a.Subject, "audience": a.Audience, "issued_at": a.IssuedAt.Unix(), "expires_at": a.ExpiresAt.Unix(), "auth_date": a.AuthDate.Unix(), "nonce": a.Nonce, "telegram_id": a.TelegramID, "name": a.Name, "preferred_username": a.PreferredUsername, "picture_url": a.PictureURL, "phone_number": a.PhoneNumber}
}
func main() {
	var verifier *tg.LoginVerifier
	var sso *tg.SSO
	defer func() {
		if verifier != nil {
			verifier.Close()
		}
		if sso != nil {
			sso.Close()
		}
	}()
	scanner := bufio.NewScanner(os.Stdin)
	scanner.Buffer(make([]byte, 4096), 4<<20)
	for scanner.Scan() {
		var q Q
		decoder := json.NewDecoder(bytes.NewReader(scanner.Bytes()))
		decoder.UseNumber()
		if err := decoder.Decode(&q); err != nil {
			panic(err)
		}
		var out any
		var err error
		switch q.Operation {
		case "sso_configure":
			var issuer *tg.Issuer
			issuer, err = tg.NewIssuer(tg.IssuerConfig{Issuer: q.Config.Issuer, Audience: "fixture", PrivateKeyFile: q.Path}, "SSO fixture")
			if err == nil {
				var next *tg.SSO
				next, err = tg.NewSSO(tg.SSOConfig{Origin: q.Config.Origin, Issuer: q.Config.Issuer, ClientID: q.Config.ClientID, PeerOrigin: q.Config.PeerOrigin, PeerIssuer: q.Config.PeerIssuer, PeerClientID: q.Config.PeerClientID, PeerJWKSURL: q.Config.PeerJWKSURL}, issuer, []byte(q.Secret))
				if err == nil {
					if sso != nil {
						sso.Close()
					}
					sso = next
				}
			}
			out = true
		case "sso_start":
			var start tg.SSOStart
			start, err = sso.Start(q.ReturnPath, q.Now)
			out = map[string]any{"cookie": start.Cookie, "authorize_url": start.AuthorizeURL}
		case "sso_authorize", "sso_authorize_error":
			var request tg.AuthorizeRequest
			err = json.Unmarshal(q.Request, &request)
			if err == nil {
				if q.Operation == "sso_authorize" {
					out, err = sso.Authorize(request, tg.Auth{QueryID: q.Auth.QueryID, AuthDate: time.Unix(q.Auth.AuthDate, 0), User: q.Auth.User}, q.ExpiresAt, q.Now)
				} else {
					out, err = sso.AuthorizeErrorURL(request, q.Error)
				}
			}
		case "sso_token":
			var request tg.TokenRequest
			err = json.Unmarshal(q.Request, &request)
			if err == nil {
				out, err = sso.Token(request, q.Now)
			}
		case "sso_callback":
			var identity tg.SSOIdentity
			identity, err = sso.Callback(context.Background(), q.Cookie, q.State, q.Code, q.Now)
			out = map[string]any{"auth": auth(identity.Auth), "expires_at": identity.ExpiresAt, "return_path": identity.ReturnPath}
		case "sso_callback_error":
			var result tg.SSOReturn
			result, err = sso.CallbackError(q.Cookie, q.State, q.Error, q.Now)
			out = result.ReturnPath
		case "sso_begin_logout":
			out, err = sso.BeginLogout(tg.Auth{QueryID: q.Auth.QueryID, AuthDate: time.Unix(q.Auth.AuthDate, 0), User: q.Auth.User}, q.ExpiresAt, q.Now)
		case "sso_accept_logout":
			var confirmation tg.LogoutConfirmation
			confirmation, err = sso.AcceptLogout(context.Background(), q.Code, q.Nonce, q.Now)
			out = map[string]any{"cookie": confirmation.Cookie, "csrf": confirmation.CSRF}
		case "sso_confirm_logout":
			out, err = sso.ConfirmLogout(q.Cookie, q.CSRF, q.UserID, q.Now)
		case "jwks", "sign":
			var issuer *tg.Issuer
			issuer, err = tg.NewIssuer(tg.IssuerConfig{Issuer: "https://fixture.example/oidc", Audience: "fixture", PrivateKeyFile: q.Path}, "fixture")
			if err == nil {
				if q.Operation == "jwks" {
					out = issuer.JWKS()
				} else {
					out, err = issuer.SignClaims(q.Claims)
				}
			}
		case "issue":
			var cookie *http.Cookie
			cookie, err = tg.IssueSessionCookie([]byte(q.Secret), tg.SessionConfig{SessionTTL: q.TTL}, tg.Auth{QueryID: q.Auth.QueryID, AuthDate: time.Unix(q.Auth.AuthDate, 0), User: q.Auth.User}, q.Now)
			if cookie != nil {
				out = cookie.Value
			}
		case "parse":
			out, err = tg.ParseSession([]byte(q.Secret), q.Token, q.Now)
		case "init":
			var a tg.Auth
			a, err = tg.ValidateInitData(q.Raw, q.Bot, q.MaxAge, q.Now)
			out = auth(a)
		case "widget":
			var v url.Values
			v, err = url.ParseQuery(q.Raw)
			if err == nil {
				var a tg.Auth
				a, err = tg.ValidateLoginWidget(v, q.Bot, q.MaxAge, q.Now)
				out = auth(a)
			}
		case "ip":
			v := []string{}
			for _, c := range q.Calls {
				r := &http.Request{RemoteAddr: c.Remote, Header: make(http.Header)}
				r.Header.Set("CF-Connecting-IP", c.CF)
				v = append(v, tg.RateLimitKey(r))
			}
			out = v
		case "rate":
			l := tg.NewClientRateLimiter(q.Limit, q.Window)
			v := []any{}
			for _, c := range q.Calls {
				allow, retry := l.Allow(c.Key, c.Now)
				header := int64((retry + time.Second - 1) / time.Second)
				if header < 1 {
					header = 1
				}
				v = append(v, map[string]any{"allow": allow, "retry": int64(retry), "header": header})
			}
			out = v
		case "configure":
			if verifier != nil {
				verifier.Close()
			}
			verifier, err = tg.NewLoginVerifier(tg.LoginVerifierConfig{ClientID: q.ClientID, JWKSURL: q.URL, HTTPClient: &http.Client{Timeout: time.Duration(q.TimeoutMS) * time.Millisecond}, AllowedSkew: q.Skew})
			out = true
		case "login":
			v := make([]any, len(q.Calls))
			var wg sync.WaitGroup
			for i, c := range q.Calls {
				run := func(i int, c Call) {
					a, e := verifier.VerifyIDToken(context.Background(), c.Token, c.Nonce, c.Now)
					v[i] = wrap(claims(a), e)
				}
				if q.Parallel {
					wg.Add(1)
					go func(i int, c Call) { defer wg.Done(); run(i, c) }(i, c)
				} else {
					run(i, c)
				}
			}
			wg.Wait()
			out = v
		}
		body, _ := json.Marshal(wrap(out, err))
		fmt.Println(string(body))
	}
}
