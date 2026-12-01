package web

import (
	"net"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"
)

func (req *requestContext) finish(w http.ResponseWriter, out *Response) {
	for k, values := range out.Header {
		for _, v := range values {
			w.Header().Add(k, v)
		}
	}
	for _, v := range req.cookies {
		if !strings.ContainsAny(v, "\r\n") {
			w.Header().Add("Set-Cookie", v)
		}
	}
	w.WriteHeader(out.Status)
	if req.r.Method != http.MethodHead {
		_, _ = w.Write(out.Body)
	}
}
func (a *App) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	req := newRequestContext(r)
	if out := a.httpsRedirect(req); out != nil {
		req.finish(w, out)
		return
	}
	raw := strings.ToValidUTF8(r.URL.Path, "�")
	path := strings.TrimRight(raw, "/")
	if path == "" {
		path = "/"
	}
	if r.Method != http.MethodGet && r.Method != http.MethodHead && r.Method != http.MethodOptions && strings.TrimSpace(r.Header.Get("Origin")) != "" && !a.originAllowed(r.Header.Get("Origin")) {
		req.finish(w, apiError(403, "bad_origin", "Request origin is not allowed."))
		return
	}
	if path == "/api/v1/stream" {
		a.upgrade(w, req)
		return
	}
	req.finish(w, a.dispatch(req, raw, path))
}
func (a *App) dispatch(req *requestContext, raw, path string) *Response {
	if path == "/" {
		if _, ok := req.query["invite"]; ok {
			return a.invitationLanding(req)
		}
	}
	if out := a.invitationRoute(req, path); out != nil {
		return out
	}
	if out := a.monitoringRoute(req, path); out != nil {
		return out
	}
	if key, mime := publicAsset(raw); key != "" {
		if req.r.Method != http.MethodGet && req.r.Method != http.MethodHead {
			out := empty(405)
			out.Header.Set("Allow", "GET, HEAD")
			return out
		}
		data, err := assets.ReadFile(key)
		if err != nil {
			return notFound()
		}
		out := newResponse(200, data)
		out.Header.Set("Content-Type", mime)
		security(out.Header, "", nil)
		out.Header.Set("Cache-Control", "public, max-age=3600")
		return out
	}
	if out := a.authRoute(req, path); out != nil {
		return out
	}
	if out := a.admin(req, path); out != nil {
		return out
	}
	if retiredPath(path) {
		return retired()
	}
	switch path {
	case "/api/v1/livez":
		out := response(200, map[string]any{"ok": true, "serverVersion": ServerVersion, "assetVersion": assetVersion()})
		releaseHeaders(out.Header)
		return out
	case "/api/v1/stream/prewarm":
		if _, _, err := a.guestFromRequest(req); err == nil {
			return response(200, map[string]any{"ok": true})
		}
		m, out := a.requireMember(req)
		if out != nil {
			return out
		}
		if req.r.Method != http.MethodPost {
			return empty(405)
		}
		_, _ = req.bytes(1024)
		if a.stream != nil {
			a.stream.prewarm(m.sessionID)
		}
		return response(202, map[string]any{"ok": true, "prewarmMs": 30000, "streamMode": "display_hardware_h264"})
	case "/api/v1/internal/service-events":
		return a.serviceEvent(req)
	case "/api/v1/activity":
		return a.activity(req)
	case "/":
		return a.index(req)
	case "/admin":
		return a.adminPage(req)
	default:
		if strings.HasPrefix(path, "/static/") {
			if _, out := a.member(req, memberOptions{requireFresh: true, writeSession: true, snapshotProjection: "membership"}); out != nil && !a.guestAssetAllowed(req) {
				return out
			}
			return staticAsset(req, raw)
		}
		return notFound()
	}
}
func retired() *Response {
	return apiError(410, "route_retired", "This retired Ticket route has been replaced by the direct Spacetime flow.")
}
func origin(u *url.URL) string {
	port := u.Port()
	if port == "" {
		switch strings.ToLower(u.Scheme) {
		case "https":
			port = "443"
		case "http":
			port = "80"
		}
	}
	return strings.ToLower(u.Scheme) + "://" + net.JoinHostPort(strings.ToLower(u.Hostname()), port)
}
func publicAsset(path string) (string, string) {
	switch path {
	case "/manifest.webmanifest":
		return "pwa/manifest.webmanifest", "application/manifest+json"
	case "/pwa/icon-192.png", "/pwa/icon-512.png", "/pwa/icon-maskable.png", "/pwa/apple-touch-icon.png":
		return strings.TrimPrefix(path, "/"), "image/png"
	case "/pwa/welcome.js":
		return "pwa/welcome.js", "text/javascript; charset=utf-8"
	case "/pwa/install-guide.css":
		return "pwa/install-guide.css", "text/css; charset=utf-8"
	case "/pwa/install-apple.png", "/pwa/install-firefox.png", "/pwa/install-chrome-choice.png", "/pwa/install-chrome-confirm.png":
		return "static/" + strings.TrimPrefix(path, "/pwa/"), "image/png"
	case "/pwa/install-safari-steps.jpg", "/pwa/install-safari-add.jpg":
		return "static/" + strings.TrimPrefix(path, "/pwa/"), "image/jpeg"
	}
	return "", ""
}
func staticAsset(req *requestContext, path string) *Response {
	parts := []string{}
	for _, part := range strings.Split(strings.TrimPrefix(path, "/static/"), "/") {
		switch part {
		case "", ".":
		case "..":
			if len(parts) > 0 {
				parts = parts[:len(parts)-1]
			}
		default:
			parts = append(parts, part)
		}
	}
	key := "static/" + strings.Join(parts, "/")
	data, err := assets.ReadFile(key)
	if err != nil {
		return notFound()
	}
	mime := "application/octet-stream"
	suffix := key[strings.LastIndex(key, ".")+1:]
	switch suffix {
	case "js", "mjs":
		mime = "text/javascript; charset=utf-8"
	case "css":
		mime = "text/css; charset=utf-8"
	case "html", "tmpl":
		mime = "text/html; charset=utf-8"
	case "svg":
		mime = "image/svg+xml"
	case "png":
		mime = "image/png"
	case "jpg", "jpeg":
		mime = "image/jpeg"
	case "woff2":
		mime = "font/woff2"
	case "json":
		mime = "application/json"
	}
	status, contentRange := 200, ""
	if raw, ok := strings.CutPrefix(req.r.Header.Get("Range"), "bytes="); ok {
		if a, b, ok := strings.Cut(raw, "-"); ok {
			start, end, valid := uint64(0), uint64(len(data)), true
			if a == "" {
				n, err := strconv.ParseUint(b, 10, 64)
				valid = err == nil && n > 0
				if n < uint64(len(data)) {
					start = uint64(len(data)) - n
				}
			} else {
				var err error
				start, err = strconv.ParseUint(a, 10, 64)
				valid = err == nil
				if b != "" {
					n, err := strconv.ParseUint(b, 10, 64)
					valid = valid && err == nil && n < ^uint64(0)
					if valid {
						end = min(uint64(len(data)), n+1)
					}
				}
			}
			if !valid || start >= end || start >= uint64(len(data)) {
				out := newResponse(416, []byte("invalid range: failed to overlap\n"))
				out.Header.Set("Content-Type", "text/plain; charset=utf-8")
				out.Header.Set("Content-Range", "bytes */"+strconv.Itoa(len(data)))
				return out
			}
			contentRange = "bytes " + strconv.FormatUint(start, 10) + "-" + strconv.FormatUint(end-1, 10) + "/" + strconv.Itoa(len(data))
			data = data[start:end]
			status = 206
		}
	}
	out := newResponse(status, data)
	out.Header.Set("Content-Type", mime)
	out.Header.Set("Accept-Ranges", "bytes")
	noStore(out.Header)
	// The fixed fallback version cannot identify immutable release bytes.
	if current := assetVersion(); current != ServerVersion && req.q("v") == current && len(req.cookies) == 0 {
		switch key {
		case "static/app.js", "static/app.css", "static/spacetime-client.js", "static/page-activity.js", "static/ticket-slider-light.woff2", "static/ticket-slider-semibold.woff2":
			out.Header.Set("Cache-Control", "private, max-age=3600, immutable")
			out.Header.Del("Pragma")
			out.Header.Del("Expires")
		}
	}
	out.Header.Set("Content-Length", strconv.Itoa(len(data)))
	if contentRange != "" {
		out.Header.Set("Content-Range", contentRange)
	}
	return out
}
func retiredPath(path string) bool {
	switch path {
	case "/api/v1/session", "/api/v1/me", "/api/v1/state", "/api/v1/client-log", "/api/v1/control-code/request", "/api/v1/control-code/prepare", "/api/v1/control-code/capture", "/api/v1/control-code/close", "/api/v1/control/claim", "/api/v1/control/extend", "/api/v1/control/release", "/api/v1/admin/control/revoke", "/api/v1/admin/ticket/reselect-latest":
		return true
	}
	return false
}
func normalizedHost(raw string) string {
	raw = strings.TrimSpace(raw)
	if host, _, err := net.SplitHostPort(raw); err == nil {
		return strings.ToLower(strings.Trim(host, "[]"))
	}
	return strings.ToLower(strings.Trim(raw, "[]"))
}
func (a *App) httpsRedirect(req *requestContext) *Response {
	public, err := url.Parse(a.cfg.PublicBaseURL)
	if err != nil || public.Scheme != "https" || public.Hostname() == "" {
		return nil
	}
	actual := normalizedHost(req.r.Host)
	if actual == "localhost" || actual == "127.0.0.1" || actual == "::1" {
		return nil
	}
	target := strings.ToLower(public.Hostname())
	if actual != target && normalizedHost(req.r.Header.Get("X-Forwarded-Host")) != target {
		return nil
	}
	proto := strings.TrimSpace(req.r.Header.Get("X-Forwarded-Proto"))
	if proto == "" {
		proto = req.r.URL.Scheme
	}
	if strings.EqualFold(proto, "https") {
		return nil
	}
	return redirect(308, public.Scheme+"://"+public.Host+req.r.URL.RequestURI())
}
func (a *App) activity(req *requestContext) *Response {
	var out *Response
	if req.r.Method != http.MethodPost {
		out = empty(405)
		out.Header.Set("Allow", "POST")
	} else if !a.originAllowed(req.r.Header.Get("Origin")) {
		out = empty(403)
	} else {
		id, err := a.auth.IdentityFromRequest(req.r.Context(), req.r)
		if err != nil {
			out = empty(401)
		} else {
			out = response(200, map[string]any{"accountScopeId": accountScope(id.Email), "serverVersion": ServerVersion, "serverTime": time.Now().UTC()})
		}
	}
	noStore(out.Header)
	return out
}
