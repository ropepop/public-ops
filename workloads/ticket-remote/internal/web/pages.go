package web

import (
	"net/http"
	"net/url"
	"slices"
	"strings"
	"time"
)

func (a *App) index(req *requestContext) *Response {
	if req.q("enterInvite") == "1" {
		return a.welcome(req)
	}
	run, opened := "ticket.startup."+randomID(), time.Now()
	member, out := a.member(req, memberOptions{requireFresh: true, writeSession: true, allowPaused: true, snapshotProjection: "viewer"})
	if out != nil {
		if out.Status == 503 {
			if id, err := a.auth.IdentityFromRequest(req.r.Context(), req.r); err == nil {
				config := a.browserConfig(id, "", Snapshot{}, true)
				config["accessUnavailable"] = true
				return a.html("static/index.html.tmpl", map[string]any{"ConfigJSON": scriptJSON(config), "IsAdmin": false, "ManifestURL": "/manifest.webmanifest"})
			}
		}
		if a.usesSpacetimeAuth() {
			if guest := a.guestIndex(req); guest != nil {
				return guest
			}
		}
		if out.Status == 403 {
			if id, err := a.auth.IdentityFromRequest(req.r.Context(), req.r); err == nil {
				config := a.browserConfig(id, "", Snapshot{}, true)
				config["accessRemoved"] = true
				return a.html("static/index.html.tmpl", map[string]any{"ConfigJSON": scriptJSON(config), "IsAdmin": false, "ManifestURL": "/manifest.webmanifest"})
			}
		}
		if !a.usesSpacetimeAuth() {
			return out
		}
		if invitationToken(req.cookie(invitationCookie)) != "" {
			return a.invitationLanding(req)
		}
		return a.welcome(req)
	}
	if member.snapshot.Member(member.identity.Email) == nil {
		config := a.browserConfig(member.identity, "", Snapshot{}, true)
		config["accessPaused"] = true
		config["pauseMessage"] = text(member.snapshot.MemberRecord(member.identity.Email), "pauseMessage")
		return a.html("static/index.html.tmpl", map[string]any{"ConfigJSON": scriptJSON(config), "IsAdmin": false, "ManifestURL": "/manifest.webmanifest"})
	}
	if r := a.stream; r != nil {
		r.openPage(member.sessionID, run, opened)
	}
	config := a.browserConfig(member.identity, member.sessionID, member.snapshot, true)
	config["registrationComplete"] = req.q("registered") == "1"
	scope := text(config, "accountScopeId")
	var preference map[string]any
	for _, v := range array(member.snapshot["memberHDRPreferences"]) {
		row := object(v)
		if text(row, "accountScopeId") == scope {
			preference = row
			break
		}
	}
	boost := uint64(4)
	for _, v := range array(member.snapshot["memberHDRBoosts"]) {
		row := object(v)
		if asciiEqual(strings.TrimSpace(text(row, "accountScopeId")), scope) {
			if b, ok := uintValue(row["selectedDisplayBoost"]); ok && b >= 2 && b <= 6 {
				boost = b
			}
			break
		}
	}
	config["experimentalMediaBootstrap"] = map[string]any{
		"enabled":         preference != nil && preference["enabled"] == true,
		"preferenceKnown": preference != nil,
		"capability":      map[string]any{"selectedDisplayBoost": boost},
	}
	config["startupRunOrigin"] = run
	return a.html("static/index.html.tmpl", map[string]any{"ConfigJSON": scriptJSON(config), "IsAdmin": member.snapshot.Admin(member.identity.Email), "ManifestURL": "/manifest.webmanifest"})
}
func unauthorized(req *requestContext) *Response {
	out := redirect(302, "/api/v1/auth/start?returnTo="+url.QueryEscape(safeReturnPath(req.r.URL.RequestURI())))
	noStore(out.Header)
	return out
}
func (a *App) welcome(req *requestContext) *Response {
	if req.r.Method != http.MethodGet && req.r.Method != http.MethodHead {
		out := empty(405)
		out.Header.Set("Allow", "GET, HEAD")
		return out
	}
	out := a.html("welcome/index.html.tmpl", map[string]any{"AuthURL": "/api/v1/auth/start?returnTo=" + url.QueryEscape(safeReturnPath(req.r.URL.RequestURI())), "ManifestURL": "/manifest.webmanifest", "InvitationEntry": req.q("enterInvite") == "1"})
	security(out.Header, cspNonce(out.Header.Get("Content-Security-Policy")), nil)
	return out
}
func cspNonce(csp string) string {
	_, tail, ok := strings.Cut(csp, "'nonce-")
	if !ok {
		return ""
	}
	nonce, _, _ := strings.Cut(tail, "'")
	return nonce
}
func (a *App) adminPage(req *requestContext) *Response {
	m, out := a.requireAdmin(req)
	if out != nil {
		if out.Status == http.StatusUnauthorized && a.usesSpacetimeAuth() {
			return unauthorized(req)
		}
		return out
	}
	return a.renderAdmin(req, m)
}
func statistics(s Snapshot) map[string]any {
	s = cloneSnapshot(s)
	for _, v := range array(s["members"]) {
		row := object(v)
		if strings.TrimSpace(text(row, "accountScopeId")) == "" && strings.TrimSpace(text(row, "email")) != "" {
			row["accountScopeId"] = accountScope(text(row, "email"))
		}
	}
	guests := []any{}
	for _, v := range array(s["guestTrials"]) {
		row := object(v)
		guests = append(guests, map[string]any{"accountScopeId": text(row, "accountScopeId"), "label": text(row, "label"), "createdAt": text(row, "createdAt")})
	}
	return map[string]any{"members": s["members"], "guestTrials": guests, "pageActivityDaily": s["pageActivityDaily"], "actionActivityDaily": s["actionActivityDaily"], "actionStatisticsStartedAt": text(s, "actionStatisticsStartedAt"), "streamingStatisticsStartedAt": text(s, "streamingStatisticsStartedAt"), "serverTime": text(s, "serverTime"), "timeZone": "Europe/Riga", "days": 30, "secondsPerTick": 5}
}
func (a *App) renderAdmin(req *requestContext, m *Member) *Response {
	s, owner := m.snapshot, m.snapshot.Owner(m.identity.Email)
	tab, title := "overview", "Overview"
	switch strings.ToLower(strings.TrimSpace(req.q("tab"))) {
	case "tickets":
		tab, title = "tickets", "Tickets"
	case "members":
		tab, title = "members", "Members"
	case "statistics":
		tab, title = "statistics", "Statistics"
	case "settings":
		tab, title = "settings", "Settings"
	case "account":
		if owner {
			tab, title = "account", "ViVi account"
		}
	}
	data := map[string]any{"Email": m.identity.Email, "IsOwner": owner, "Tab": tab, "PageTitle": title, "IsStatistics": tab == "statistics"}
	if tab == "overview" {
		zone, _ := time.LoadLocation("Europe/Riga")
		data["PageOpenedAt"] = time.Now().In(zone).Format("15:04 MST")
	}
	if tab == "statistics" {
		data["StatisticsJSON"] = scriptJSON(statistics(s))
		return a.html("static/admin.html.tmpl", data)
	}
	owners := ownerCount(s)
	members := []map[string]any{}
	for _, v := range array(s["members"]) {
		row := object(v)
		active := row["active"] == true
		if !active && tab != "members" {
			continue
		}
		item := templateFields(row)
		manage := owner || row["role"] == "member"
		lastOwner := active && row["role"] == "owner" && owners <= 1
		item["CanRemove"] = active && manage && !lastOwner
		item["CanResume"] = !active && manage
		item["CanDelete"] = manage && !lastOwner
		members = append(members, item)
	}
	if tab == "members" {
		slices.SortStableFunc(members, func(a, b map[string]any) int { return date(text(b, "UpdatedAt")).Compare(date(text(a, "UpdatedAt"))) })
	}
	data["Members"] = members
	if tab == "members" {
		return a.html("static/admin.html.tmpl", data)
	}
	backend := a.activeBackend()
	if tab == "tickets" || tab == "settings" || tab == "account" {
		data["AdminConfigJSON"] = scriptJSON(map[string]any{"ticketId": a.cfg.TicketID, "backendId": backend.ID, "isOwner": owner})
	}
	if tab == "tickets" {
		for k, v := range a.schedulePageData(s) {
			data[k] = v
		}
	}
	if tab == "overview" || tab == "settings" {
		health := a.relay.Snapshot()
		data["Phone"] = templateFields(object(toValue(health)))
		data["ActiveBackend"] = backend.ID
		count := 0
		for _, v := range array(s["viewers"]) {
			if object(v)["connected"] == true {
				count++
			}
		}
		data["ViewerCount"] = count
		if tab == "settings" {
			backends := []any{}
			for _, b := range a.cfg.Phone.Backends {
				backends = append(backends, templateFields(object(toValue(b))))
			}
			data["Backends"] = backends
			data["RawState"] = scriptJSON(map[string]any{"state": redactStatistics(s), "phone": health})
		}
	}
	return a.html("static/admin.html.tmpl", data)
}
func ownerCount(s Snapshot) int {
	n := 0
	for _, v := range array(s["members"]) {
		row := object(v)
		if row["active"] == true && row["role"] == "owner" {
			n++
		}
	}
	return n
}
func date(v string) time.Time { t, _ := time.Parse(time.RFC3339Nano, v); return t.UTC() }
func templateFields(value map[string]any) map[string]any {
	out := map[string]any{}
	for k, v := range value {
		key := k
		if k == "id" {
			key = "ID"
		} else if k == "baseUrl" {
			key = "BaseURL"
		} else if len(k) > 0 {
			key = strings.ToUpper(k[:1]) + k[1:]
		}
		out[key] = v
	}
	return out
}
func redactStatistics(s Snapshot) Snapshot {
	s = cloneSnapshot(s)
	for _, k := range []string{"streamingStatisticsStartedAt", "pageActivityDaily", "actionActivityDaily", "actionStatisticsStartedAt", "guestTrials"} {
		delete(s, k)
	}
	for _, v := range array(s["members"]) {
		delete(object(v), "accountScopeId")
	}
	p := object(s["phone"])
	if raw := strings.TrimSpace(text(p, "healthJson")); raw != "" {
		delete(p, "healthJson")
		if value, err := decodeJSON([]byte(raw)); err == nil {
			if health, ok := value.(map[string]any); ok {
				redactHealth(health)
				p["healthJson"] = string(scriptJSON(health))
			}
		}
	}
	return s
}
func (a *App) diagnostic(script bool) *Response {
	if script {
		raw, _ := assets.ReadFile("diagnostic/hdr-diagnostic.js")
		out := newResponse(200, raw)
		out.Header.Set("Content-Type", "text/javascript; charset=utf-8")
		noStore(out.Header)
		return out
	}
	out := a.html("diagnostic/hdr-diagnostic.html.tmpl", map[string]any{"AssetVersion": assetVersion()})
	out.Header.Set("Content-Security-Policy", strings.Replace(out.Header.Get("Content-Security-Policy"), "img-src 'self' data: blob:", "img-src 'self' data: blob: https://example.invalid", 1))
	return out
}
