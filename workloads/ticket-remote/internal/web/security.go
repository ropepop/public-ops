package web

import (
	"html/template"
	"net/http"
	"strconv"
	"strings"

	"github.com/exampleowner/ops/workloads/ticket-remote/internal/version"
)

func noStore(h http.Header) {
	security(h, "", nil)
	for k, v := range map[string]string{"Cache-Control": "no-store, no-cache, must-revalidate, max-age=0", "Pragma": "no-cache", "Expires": "0", "Surrogate-Control": "no-store", "CDN-Cache-Control": "no-store", "Cloudflare-CDN-Cache-Control": "no-store"} {
		h.Set(k, v)
	}
}
func security(h http.Header, nonce string, sources []string) {
	for k, v := range map[string]string{"Strict-Transport-Security": "max-age=31536000; includeSubDomains; preload", "X-Content-Type-Options": "nosniff", "X-Frame-Options": "DENY", "Referrer-Policy": "same-origin", "Permissions-Policy": "camera=(), microphone=(), geolocation=(), payment=(), usb=(), serial=()"} {
		h.Set(k, v)
	}
	n := ""
	if strings.TrimSpace(nonce) != "" {
		n = " 'nonce-" + strings.TrimSpace(nonce) + "'"
	}
	connects := ""
	if len(sources) > 0 {
		connects = " " + strings.Join(sources, " ")
	}
	h.Set("Content-Security-Policy", "default-src 'self'; script-src 'self'"+n+"; worker-src 'self'; style-src 'self'"+n+"; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'"+connects+"; media-src 'self' blob:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'")
}
func errorPage(status int, message string) *Response {
	title, action := "Ticket could not complete this request", ""
	switch status {
	case 401:
		title = "Sign-in needs to restart"
		action = `<a href="/api/v1/auth/start">Start sign-in again</a>`
	case 403:
		if message == "Admin access is required." {
			title = "Admin access required"
			action = `<a href="/">Back to Ticket</a>`
		} else {
			title = "Ticket access required"
		}
	case 503:
		title = "Ticket is temporarily unavailable"
		action = `<a href="/">Try Ticket again</a>`
	case 500:
		title = "Ticket could not finish signing in"
		action = `<a href="/api/v1/auth/start">Start sign-in again</a>`
	}
	nonce := randomID()
	source, _ := assets.ReadFile("error.html")
	body := strings.NewReplacer("{{NONCE}}", nonce, "{{STATUS}}", strconv.Itoa(status), "{{TITLE}}", template.HTMLEscapeString(title), "{{MESSAGE}}", template.HTMLEscapeString(message), "{{ACTION}}", action).Replace(string(source))
	out := newResponse(status, []byte(body))
	out.Header.Set("Content-Type", "text/html; charset=utf-8")
	noStore(out.Header)
	security(out.Header, nonce, nil)
	return out
}
func releaseHeaders(h http.Header) {
	for k, v := range map[string]string{"X-Release-Commit": version.Commit, "X-Release-Build-Time": version.BuildTime, "X-Release-Dirty": version.Dirty, "X-Release-Id": version.ReleaseID, "X-Release-Source-Sha256": version.SourceSHA256} {
		if !strings.ContainsAny(v, "\r\n") {
			h.Set(k, v)
		}
	}
}
