package main

import (
	"bufio"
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
	scanner := bufio.NewScanner(os.Stdin)
	scanner.Buffer(make([]byte, 4096), 4<<20)
	for scanner.Scan() {
		var q Q
		if err := json.Unmarshal(scanner.Bytes(), &q); err != nil {
			panic(err)
		}
		var out any
		var err error
		switch q.Operation {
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
