package main

import (
	"fmt"
	"os"
	"strings"
	"time"
)

func (p *probe) common() {
	r := p.status("/", "GET", 200, nil, nil)
	store("/", r)
	index("/", r)
	security("/", r)
	internal("/", r, p.workload)
	head := p.status("/", "HEAD", 200, nil, nil)
	store("/ HEAD", head)
	index("/ HEAD", head)
	security("/ HEAD", head)
	if p.workload == "satiksme" {
		internal("/ HEAD", head, p.workload)
	}
	shellContent("/", r, p.workload)
	b := body(r)
	for _, marker := range []string{"telegram-login.js", "telegram-web-app.js"} {
		require(!strings.Contains(b, marker), "root shell contains unexpected public script")
	}
	p.assets(b)
	stale := []string{"a08517707053599dc09d4d2acf472823e8004ff9974ba9cb1c05c22adc5cefeb", "34d419df4452e674611f7b6e1e0edad66a4b80b15411604f8ef4defa54505809", "0fc720290bcf0817a48baf95a8b555b15c730399b5e0439fac0b2f00c352ccd0"}
	if p.workload == "satiksme" {
		stale = []string{"69ddc87459d415b408883c0c3bb7ff7b3f2e22908ac22d49eb63afdde4610130", "f3a074c862bb6b3615a67b892e4de1d2c8cec5875bba505c082afb8ed19160ad", "ab16173027320d77bea9d20493eb2184ba371c1cee5e52110a580802589ac1e2"}
	}
	for i, asset := range []string{"app.js", "app.css"} {
		hash := p.hash(asset)
		changed := "0" + hash[1:]
		if strings.HasPrefix(hash, "0") {
			changed = "1" + hash[1:]
		}
		saved := stale[:2]
		if i == 1 {
			saved = stale[2:]
		}
		for _, old := range append([]string{changed}, saved...) {
			if old == hash {
				continue
			}
			path := "/assets/" + asset + "?v=" + old
			r := p.get(path)
			if r.status == 200 && strings.EqualFold(h(r, "cf-cache-status"), "hit") {
				continue
			}
			require(r.status == 404 || r.status == 410, "stale query-versioned asset remained public")
			store(path, r)
			index(path, r)
		}
	}
	robots := p.status("/robots.txt", "GET", 200, nil, nil)
	head = p.status("/robots.txt", "HEAD", 200, nil, nil)
	lower := strings.ToLower(body(robots))
	if strings.Contains(lower, "begin cloudflare managed content") {
		for _, marker := range []string{"user-agent:", "content-signal:", "ai-train=no"} {
			require(strings.Contains(lower, marker), "Cloudflare-managed robots.txt missing expected signals")
		}
	} else {
		store("/robots.txt", robots)
		index("/robots.txt", robots)
		store("/robots.txt HEAD", head)
		index("/robots.txt HEAD", head)
		require(strings.Contains(lower, "user-agent:") && strings.Contains(lower, "disallow: /"), "robots.txt does not deny indexing")
	}
	config := p.status("/api/v1/auth/telegram/config", "GET", 200, nil, nil)
	require(h(config, "strict-transport-security") == "max-age=31536000", "auth config unexpected HSTS")
	cookies := h(config, "set-cookie")
	login := strings.SplitN(cookies, ";", 2)[0]
	if p.workload == "satiksme" {
		login = ""
		for _, line := range strings.Split(cookies, "\n") {
			cookie := strings.SplitN(line, ";", 2)[0]
			if strings.HasPrefix(cookie, "satiksme_login_nonce=") {
				login = cookie
				break
			}
		}
	}
	if login != "" {
		r := p.status("/api/v1/auth/telegram/complete", "POST", 401, pointer(`{"idToken":"not.a.jwt"}`), [][2]string{{"Cookie", login}})
		b := body(r)
		require(strings.Contains(b, "invalid Telegram login"), "malformed Telegram login missing generic error")
		for _, marker := range []string{"decode", "base64", "issuer", "audience", "signature", "nonce", "id_token"} {
			require(!strings.Contains(b, marker), "malformed Telegram login leaks validation detail")
		}
	}
	count := 1
	if p.workload == "train" {
		count = 3
	}
	for i := 0; i < count; i++ {
		r := p.status("/api/v1/auth/telegram", "POST", 410, pointer(`{"initData":"invalid"}`), nil)
		b := body(r)
		if p.workload == "train" {
			store("retired Telegram login", r)
			require(strings.Contains(b, "/api/v1/auth/telegram/config"), "legacy login missing config replacement flow")
		}
		require(strings.Contains(b, "/api/v1/auth/telegram/complete"), "legacy login missing complete replacement flow")
		for _, marker := range []string{"invalid Telegram login", "too many login attempts", "missing hash", "initData"} {
			require(!strings.Contains(b, marker), "legacy malformed login leaks detail")
		}
	}
	me := p.status("/api/v1/me", "OPTIONS", 405, nil, nil)
	require(h(me, "allow") == "GET", "OPTIONS /api/v1/me unexpected Allow header")
	store("/api/v1/me OPTIONS", me)
	require(!strings.Contains(body(me), "missing session"), "OPTIONS /api/v1/me reached auth before method handling")
	for _, path := range []string{"/", "/assets/app.js"} {
		r := p.status(path, "POST", 405, pointer(""), nil)
		store(path, r)
	}
	for _, path := range []string{"/oidc/.well-known/openid-configuration", "/oidc/jwks.json"} {
		p.methods(path, "", false, true)
	}
	for _, c := range []struct {
		path   string
		data   *string
		header [2]string
	}{{"/api/v1/auth/logout", nil, [2]string{"Origin", "https://evil.example"}}, {"/api/v1/auth/telegram/complete", pointer(`{"initData":"invalid"}`), [2]string{"Origin", "https://evil.example"}}, {"/api/v1/auth/logout", nil, [2]string{"Origin", "https://example.test"}}, {"/api/v1/auth/logout", nil, [2]string{"Sec-Fetch-Site", "same-site"}}} {
		r := p.status(c.path, "POST", 403, c.data, [][2]string{c.header})
		store(c.path, r)
	}
	app := p.status("/assets/app.js", "GET", 200, nil, nil)
	b = body(app)
	forbidden := []string{"__test__", `"__" + "test__"`, "test_ticket", "/auth/test", "stripTestTicketFromLocation"}
	if p.workload == "satiksme" {
		forbidden = []string{"__test__", `"__" + "test__"`, "resetStateForTest"}
	}
	for _, marker := range forbidden {
		require(!strings.Contains(b, marker), "production bundle exposes test harness marker")
	}
	js := []string{"/assets/app.js", "/assets/external-feed.js", "/assets/vendor/leaflet.js"}
	if p.workload == "satiksme" {
		js = []string{"/assets/app.js", "/assets/live-client.js", "/assets/leaflet/leaflet.js"}
	}
	for _, path := range js {
		r := p.get(path)
		if r.status == 200 {
			if p.workload == "train" {
				internal(path, r, p.workload)
			}
			require(!strings.Contains(body(r), "sourceMappingURL="), "production JavaScript references unserved source map")
		}
	}
	unsafeAPI := "feed"
	if p.workload == "satiksme" {
		unsafeAPI = "catalog"
	}
	for _, path := range []string{"/assets/%2e%2e/app.js", "/assets//app.js", "/assets%5capp.js", "/api%2fv1%2fpublic%2f" + unsafeAPI, "/api%5cv1%5cpublic%5c" + unsafeAPI} {
		p.status(path, "GET", 400, nil, nil)
	}
}

func satiksmeJSON(path string, v any) {
	var walk func(any)
	walk = func(v any) {
		switch v := v.(type) {
		case map[string]any:
			for k, c := range v {
				require(!member(k, "liveId", "nearbyStopIds", "liveRowId", "scopeKey") || empty(c), path+" exposes internal compatibility field "+k)
				if member(k, "updatedAt", "generatedAt", "createdAt", "reportedAt", "lastReportAt", "publishedAt") {
					if s, ok := c.(string); ok {
						require(!matches(`T[\p{Nd}\x{10d40}-\x{10d49}\x{116d0}-\x{116e3}\x{11bf0}-\x{11bf9}\x{16130}-\x{16139}\x{16d70}-\x{16d79}\x{1ccf0}-\x{1ccf9}\x{1e5f1}-\x{1e5fa}]{2}:[\p{Nd}\x{10d40}-\x{10d49}\x{116d0}-\x{116e3}\x{11bf0}-\x{11bf9}\x{16130}-\x{16139}\x{16d70}-\x{16d79}\x{1ccf0}-\x{1ccf9}\x{1e5f1}-\x{1e5fa}]{2}:[\p{Nd}\x{10d40}-\x{10d49}\x{116d0}-\x{116e3}\x{11bf0}-\x{11bf9}\x{16130}-\x{16139}\x{16d70}-\x{16d79}\x{1ccf0}-\x{1ccf9}\x{1e5f1}-\x{1e5fa}]{2}\.[\p{Nd}\x{10d40}-\x{10d49}\x{116d0}-\x{116e3}\x{11bf0}-\x{11bf9}\x{16130}-\x{16139}\x{16d70}-\x{16d79}\x{1ccf0}-\x{1ccf9}\x{1e5f1}-\x{1e5fa}]+`, s), path+" exposes subsecond timestamp")
					}
				}
				walk(c)
			}
		case []any:
			for _, c := range v {
				walk(c)
			}
		}
	}
	walk(v)
	if vehicles, ok := array(get(v, "liveVehicles")); ok {
		for _, vehicle := range vehicles {
			if object(vehicle) {
				require(strings.Count(field(vehicle, "id"), ":") < 2, path+" live vehicle id looks like raw feed id")
			}
		}
	}
}
func health(p *probe) {
	r := p.status("/api/v1/health", "GET", 200, nil, nil)
	v := parse(r.body, "health")
	m, ok := v.(map[string]any)
	require(ok, "health payload is malformed")
	if p.workload == "train" {
		require(len(m) == 1 && get(v, "ok") == true, "health payload is not minimal")
	} else {
		for _, key := range []string{"runtime", "assets", "catalog", "telegram", "reportDump", "db", "web", "bundle", "liveSnapshot", "version"} {
			require(!has(v, key), "health payload leaks diagnostics")
		}
		require(has(v, "ok"), "health payload missing ok")
	}
}
func trainReadiness(p *probe) bool {
	ready := true
	for _, check := range []struct{ label, method, path string }{
		{"train public health", "GET", "/api/v1/health"},
		{"train current timetable is ready", "GET", "/api/v1/ready"},
		{"train Telegram Mini App embeds in Telegram Web", "HEAD", "/app"},
		{"train public dashboard feed", "GET", "/api/v1/public/dashboard?limit=3"},
	} {
		fmt.Println("Validate: " + check.label)
		deadline := time.Now().Add(90 * time.Second)
		for {
			result, err := p.s.fetch(check.path, check.method, nil, nil, false)
			passed := err == nil && result.status < 400
			if check.path == "/app" {
				_, blocked := result.headers["x-frame-options"]
				passed = passed && !blocked && strings.Contains(h(result, "content-security-policy"), "frame-ancestors https://web.telegram.org")
			}
			if passed {
				break
			}
			if !time.Now().Before(deadline) {
				fmt.Fprintln(os.Stderr, "Validation failed: "+check.label)
				ready = false
				break
			}
			time.Sleep(5 * time.Second)
		}
	}
	return ready
}

func trainHardening(p *probe) {
	ready := trainReadiness(p)
	p.common()
	for _, c := range []struct {
		path, mode string
		telegram   bool
	}{{"/app", "mini-app", true}, {"/stations", "public-stations", false}, {"/incidents", "public-incidents", false}, {"/events", "public-incidents", false}, {"/map", "public-network-map", false}, {"/feed", "public-dashboard", false}, {"/departures", "public-dashboard", false}} {
		p.shell(c.path, c.mode, true, c.telegram)
	}
	r := p.status("/api/v1/public/dashboard?limit=1", "GET", 200, nil, nil)
	seed := parse(r.body, "train-shell seed")
	if trains, ok := array(get(seed, "trains")); ok && len(trains) > 0 {
		id := field(get(trains[0], "train"), "id")
		require(id != "", "public dashboard first train missing id")
		path := "/t/" + quote(id)
		p.shell(path, "public-train", true, false)
		p.shell(path+"/map", "public-map", true, false)
	}
	for _, path := range []string{"/t/__outside-audit-fake-train", "/t/__outside-audit-fake-train/map", "/t/811", "/t/811/map"} {
		p.missing(path, 404, true)
		r := p.status(path, "HEAD", 404, nil, nil)
		store(path, r)
		index(path, r)
	}
	for _, path := range []string{"/pixel-stack/train", "/pixel-stack/train/api/v1/health"} {
		p.missing(path, 404, false)
	}
	health(p)
	r = p.status("/api/v1/ready", "GET", 200, nil, nil)
	store("/api/v1/ready", r)
	v := parse(r.body, "ready")
	m, ok := v.(map[string]any)
	require(ok && len(m) == 2 && get(v, "ok") == true && get(v, "ready") == true, "ready payload is not minimal")
	head := p.status("/api/v1/ready", "HEAD", 200, nil, nil)
	store("/api/v1/ready HEAD", head)
	r = p.status("/api/v1/ready", "OPTIONS", 405, nil, nil)
	require(h(r, "allow") == "GET, HEAD", "OPTIONS /api/v1/ready unexpected Allow")
	cors("/api/v1/ready", r)
	for _, path := range []string{"/api/v1/public/dashboard?limit=2001", "/api/v1/public/incidents?limit=2001", "/api/v1/public/dashboard?limit=1&limit=999", "/api/v1/public/incidents?limit=1&limit=999", "/api/v1/public/service-day-trains?debug=1", "/api/v1/public/dashboard?debug=1", "/api/v1/public/dashboard?CacheVersion=bogus", "/api/v1/public/map?cache=split", "/api/v1/messages?lang=lv&lang=en", "/api/v1/messages?lang=zz", "/api/v1/messages?lang=..%2Flv", "/api/v1/public/stations?q=ri&q=riga", "/api/v1/public/dashboard?cv=one&cv=two", "/api/v1/public/incidents?cv=one&cv=two"} {
		r := p.status(path, "GET", 400, nil, nil)
		store(path, r)
		internal(path, r, "train")
	}
	for _, path := range []string{"/assets/app.test.js", "/assets/app.js.map", "/assets/live-client.test.js", "/assets/live-client.js"} {
		require(p.get(path).status != 200, "test-only or unused asset is public")
	}
	hash := p.hash("app.js")
	for _, path := range []string{"/assets/app.js?v=" + hash + "&debug=1", "/assets/app.js?v=" + hash + "&v=" + hash} {
		p.missing(path, 404, true)
	}
	for _, path := range []string{"/assets/app.js?v=wrong", "/__outside-audit-404", "/.well-known/security.txt", "/sitemap.xml", "/favicon.ico", "/site.webmanifest", "/apple-touch-icon.png", "/apple-touch-icon-precomposed.png", "/assets/app.js/", "/assets/bundles/active.json/", "/assets/bundles/outside-audit-missing.json", "/service-worker.js", "/manifest.json", "/spacetimedb/dist/bundle.js", "/deploy-validation-missing-path"} {
		p.missing(path, 404, true)
	}
	active := p.get("/assets/bundles/active.json")
	if active.status == 200 {
		store("active bundle", active)
		index("active bundle", active)
		require(!strings.Contains(body(active), "sourceVersion"), "train active bundle pointer exposes sourceVersion")
		v := parse(active.body, "active bundle")
		manifest := field(v, "manifestPath")
		require(manifest == "" || strings.HasPrefix(manifest, "bundles/"), "train active bundle manifest path is unexpected")
		if manifest != "" {
			path := "/assets/" + manifest
			r := p.status(path, "GET", 200, nil, nil)
			internal(path, r, "train")
			index(path, r)
			immutable(path, r)
			require(!strings.Contains(body(r), "sourceVersion"), "train bundle manifest exposes sourceVersion")
			p.missing(path+"/", 404, true)
			v := parse(r.body, "bundle manifest")
			for _, name := range []string{"stations", "trains", "stops", "stationPasses", "trainGraph"} {
				slice := field(get(v, "slices"), name)
				if slice == "" {
					continue
				}
				path := "/assets/" + manifestDir(manifest) + "/" + slice
				r := p.status(path, "HEAD", 200, nil, nil)
				internal(path, r, "train")
				index(path, r)
				immutable(path, r)
			}
		}
	} else if active.status == 404 {
		store("active bundle", active)
	} else {
		require(false, "train active bundle pointer status is not 200 or 404")
	}
	r = p.status("/api/v1/stations/riga/sightings", "POST", 403, pointer("{}"), [][2]string{{"Origin", "https://evil.example"}})
	store("cross-site protected mutation", r)
	r = p.status("/api/v1/me", "GET", 401, nil, [][2]string{{"Cookie", "train_app_session=header.%%%%.signature"}})
	b := body(r)
	require(strings.Contains(b, "invalid session"), "invalid session response missing generic error")
	for _, marker := range []string{"invalid session format", "base64", "decode"} {
		require(!strings.Contains(b, marker), "invalid session response leaks parser detail")
	}
	for _, method := range []string{"GET", "HEAD", "OPTIONS", "POST"} {
		var data *string
		if method == "POST" {
			data = pointer("")
		}
		r := p.status("/api/v1/auth/test", method, 404, data, nil)
		require(h(r, "set-cookie") == "", "auth test route set a cookie")
	}
	for _, path := range []string{"/api/v1/messages?lang=lv", "/api/v1/public/dashboard?limit=1", "/api/v1/public/service-day-trains", "/api/v1/public/map", "/api/v1/public/stations?q=riga", "/api/v1/public/stations/riga/departures", "/api/v1/public/trains/deploy-validation-train", "/api/v1/public/trains/deploy-validation-train/stops", "/api/v1/public/incidents?limit=1", "/api/v1/public/route-checkin-routes"} {
		r := p.request(path, "HEAD", nil, nil, true)
		require(r.status == 200 || r.status == 404, "HEAD "+path+" status not 200 or 404")
		if r.status == 200 {
			index(path, r)
		}
		r = p.get(path)
		require(r.status == 200 || r.status == 404, "GET "+path+" status not 200 or 404")
		if r.status == 200 {
			index(path, r)
			jsonCache(path, r)
		}
		r = p.status(path, "OPTIONS", 405, nil, nil)
		require(h(r, "allow") == "GET, HEAD", "OPTIONS "+path+" unexpected Allow")
		cors(path, r)
	}
	for _, path := range []string{"/api/v1/public/service-day-trains", "/api/v1/public/dashboard?limit=3", "/api/v1/public/feed?limit=1"} {
		r := p.status(path, "GET", 200, nil, nil)
		internal(path, r, "train")
		index(path, r)
		jsonCache(path, r)
		b := body(r)
		require(!strings.Contains(b, `"sourceVersion"`) && !strings.Contains(b, `"signal"`), "public train data exposes internal sourceVersion or signal")
	}
	path := "/api/v1/public/dashboard?limit=1"
	r = p.request(path, "GET", nil, nil, false)
	internal(path, r, "train")
	if r.status == 301 || r.status == 302 || r.status == 307 || r.status == 308 {
		store(path, r)
		index(path, r)
		location := h(r, "location")
		require(location != "", "public dashboard cache redirect missing Location")
		location = strings.TrimPrefix(location, p.root)
		require(strings.HasPrefix(location, "/"), "public dashboard cache redirect unexpected Location")
		head := p.request(path, "HEAD", nil, nil, false)
		require(head.status == r.status, "dashboard HEAD cache redirect status differs")
		store(path, head)
		index(path, head)
		require(strings.TrimPrefix(h(head, "location"), p.root) == location, "dashboard HEAD cache redirect Location differs")
		r = p.status(location, "GET", 200, nil, nil)
		internal(location, r, "train")
		index(location, r)
		jsonCache(location, r)
	} else {
		require(r.status == 200, "public dashboard returned neither 200 nor redirect")
		index(path, r)
		jsonCache(path, r)
	}
	require(ready, "train public readiness failed")
}
func manifestDir(manifest string) string {
	dir := manifest
	if i := strings.LastIndexByte(manifest, '/'); i >= 0 {
		dir = manifest[:i]
	}
	return strings.Trim(dir, "/")
}
func sightingIDs(path string, v any) {
	require(object(v), path+" sightings payload malformed")
	sightings := v
	if object(get(v, "sightings")) {
		sightings = get(v, "sightings")
	}
	for _, c := range []struct {
		key, prefix string
		optional    bool
	}{{"stopSightings", "stop-report:pub-", false}, {"vehicleSightings", "vehicle-report:pub-", false}, {"areaReports", "area-report:pub-", true}} {
		var rows []any
		if !c.optional || has(sightings, c.key) {
			var ok bool
			rows, ok = array(get(sightings, c.key))
			require(ok, path+" missing sighting collection "+c.key)
		}
		for _, row := range rows {
			require(object(row) && opaque(get(row, "id"), c.prefix), path+" non-opaque sighting id")
		}
	}
}
func areaIDs(path string, v any, isMap bool) {
	require(object(v), path+" area payload malformed")
	sightings := v
	if isMap {
		sightings = get(v, "sightings")
	}
	require(object(sightings), path+" missing area collections")
	var areas []any
	if has(sightings, "areaReports") {
		var ok bool
		areas, ok = array(get(sightings, "areaReports"))
		require(ok, path+" missing area report list")
	}
	require(len(areas) < 500, path+" reached area validation limit")
	for _, row := range areas {
		require(object(row) && opaque(get(row, "incidentId"), "area:pub-"), path+" non-opaque area sighting incident id")
	}
	if isMap {
		var incidents []any
		if has(v, "areaIncidents") {
			var ok bool
			incidents, ok = array(get(v, "areaIncidents"))
			require(ok, path+" missing area incidents")
		}
		for _, row := range incidents {
			require(object(row) && opaque(get(row, "id"), "area:pub-"), path+" non-opaque area incident id")
		}
	}
}
func incidentID(row any) string {
	require(object(row), "public incident row malformed")
	id := field(row, "id")
	require(id != "", "public incident row missing id")
	scope := field(row, "scope")
	for _, kind := range []string{"area", "vehicle"} {
		if scope == kind || strings.HasPrefix(id, kind+":") {
			require(opaque(id, kind+":pub-"), "public incident id is not opaque")
		}
	}
	return id
}
func satiksmeHardening(p *probe) {
	p.common()
	for _, c := range []struct {
		path, mode        string
		leaflet, telegram bool
	}{{"/app", "public", true, true}, {"/app?view=incidents", "public-incidents", false, true}, {"/incidents", "public-incidents", false, false}, {"/-incidents", "public-incidents", false, false}} {
		p.shell(c.path, c.mode, c.leaflet, c.telegram)
	}
	health(p)
	for _, c := range []struct {
		path, method string
		data         *string
	}{{"/api/v1/me", "GET", nil}, {"/api/v1/incidents/stop%3A3033/votes", "POST", pointer("{}")}} {
		r := p.status(c.path, c.method, 401, c.data, nil)
		store(c.path, r)
	}
	r := p.get("/api/v1/public/live-viewer")
	store("live-viewer GET", r)
	if r.status == 404 {
		index("live-viewer GET", r)
	} else if r.status == 405 {
		require(h(r, "allow") == "POST", "live-viewer GET unexpected Allow")
		r = p.status("/api/v1/public/live-viewer", "POST", 200, pointer(`{"sessionId":"deploy-validation","page":"public","visible":false}`), nil)
		store("live-viewer POST", r)
		require(strings.Contains(body(r), `"ok":true`), "live-viewer POST missing ok response")
		r = p.status("/api/v1/public/live-viewer", "OPTIONS", 405, nil, nil)
		store("live-viewer OPTIONS", r)
		require(h(r, "allow") == "POST", "live-viewer OPTIONS unexpected Allow")
	} else {
		require(false, "live-viewer GET route is neither disabled404 nor enabled405")
	}
	r = p.status("/oidc/.well-known/openid-configuration", "GET", 200, nil, nil)
	store("OIDC discovery", r)
	internal("OIDC discovery", r, "satiksme")
	discovery := parse(r.body, "OIDC discovery")
	if claims, ok := array(get(discovery, "claims_supported")); ok {
		for _, v := range claims {
			s, is := v.(string)
			require(!is || s != "smoke", "OIDC discovery exposes internal smoke claim")
		}
	}
	for _, path := range []string{"/assets/app.test.js", "/assets/app.js.map", "/assets/live-client.js"} {
		r := p.get(path)
		require(r.status != 200, "test-only or browser-direct asset is public")
		if r.status == 404 || r.status == 410 {
			store(path, r)
			index(path, r)
		}
	}
	for _, path := range []string{"/.well-known/security.txt", "/sitemap.xml", "/service-worker.js", "/manifest.json", "/favicon.ico", "/site.webmanifest", "/apple-touch-icon.png", "/apple-touch-icon-precomposed.png", "/assets/app.js/", "/bundles/active.json/", "/transport/live/active.json/", "/__outside-audit-404", "/deploy-validation-missing-path", "/bundles/no-such-version/manifest.json"} {
		p.missing(path, 404, true)
	}
	p.json("/api/v1/public/catalog")
	for _, path := range []string{"/api/v1/public/live-vehicles?limit=1", "/api/v1/public/map-live?limit=500", "/api/v1/public/map?limit=500"} {
		v := p.json(path)
		if strings.Contains(path, "/public/map") {
			areaIDs(path, v, true)
			sightingIDs(path, v)
		}
	}
	path := "/api/v1/public/sightings?limit=500"
	v := p.json(path)
	sightingIDs(path, v)
	areaIDs(path, v, false)
	v = p.json("/api/v1/public/incidents")
	incidents, ok := array(get(v, "incidents"))
	require(ok, "public incidents missing incident list")
	ids := []string{}
	for _, row := range incidents {
		ids = append(ids, incidentID(row))
	}
	for i, id := range ids {
		path := "/api/v1/public/incidents/" + quote(id)
		detail := p.json(path)
		require(incidentID(get(detail, "summary")) == id, "public incident detail id does not match list id")
		if events, ok := array(get(detail, "events")); ok {
			for _, event := range events {
				if !object(event) {
					continue
				}
				id := field(event, "id")
				require(id == "" || opaque(id, "incident-event:pub-"), "public detail event id is not opaque")
				for _, marker := range []string{"channel:", "stop:", "vehicle:", "area:", "liveRowId", "scopeKey"} {
					require(!strings.Contains(id, marker), "public detail event id exposes raw marker")
				}
			}
		}
		if comments, ok := array(get(detail, "comments")); ok {
			for _, c := range comments {
				require(object(c) && opaque(get(c, "id"), "incident-comment:pub-"), "public detail comment id is not opaque")
				require(field(c, "nickname") == "anonīmi", "public detail comment exposes reporter identity")
			}
		}
		if i == 0 {
			p.methods(path, "GET, HEAD", true, false)
		}
	}
	path = "/bundles/active.json"
	r = p.status(path, "GET", 200, nil, nil)
	store(path, r)
	internal(path, r, "satiksme")
	index(path, r)
	active := parse(r.body, path)
	version := field(active, "version")
	manifest := strings.TrimLeft(field(active, "manifestPath"), "/")
	require(version != "" && strings.HasPrefix(manifest, "bundles/"), "active public bundle invalid version/path")
	p.missing("/bundles/active.json?cache=split", 404, false)
	path = "/" + manifest
	r = p.status(path, "GET", 200, nil, nil)
	internal(path, r, "satiksme")
	index(path, r)
	immutable(path, r)
	p.missing(path+"/", 404, true)
	v = parse(r.body, "bundle manifest")
	require(field(v, "version") == version, "active bundle manifest version mismatch")
	dir := manifestDir(manifest)
	for _, name := range []string{"stops", "routes"} {
		slice := field(get(v, "slices"), name)
		require(slice != "", "bundle manifest missing required slice")
		path := "/" + dir + "/" + slice
		r := p.status(path, "HEAD", 200, nil, nil)
		internal(path, r, "satiksme")
		index(path, r)
		immutable(path, r)
	}
	p.missing("/"+dir+"/", 404, true)
	path = "/transport/live/active.json"
	r = p.status(path, "GET", 200, nil, nil)
	store(path, r)
	internal(path, r, "satiksme")
	index(path, r)
	active = parse(r.body, path)
	for _, key := range []string{"hash", "publishedAt", "vehicleCount", "lastSuccessAt", "lastAttemptAt", "status", "consecutiveFailures"} {
		require(!has(active, key), "live snapshot active exposes diagnostic field")
	}
	path = strings.TrimLeft(field(active, "path"), "/")
	require(strings.HasPrefix(path, "transport/live/"), "live snapshot path is outside transport/live")
	path = "/" + path
	r = p.status(path, "GET", 200, nil, nil)
	store(path, r)
	internal(path, r, "satiksme")
	index(path, r)
	require(strings.TrimSpace(strings.SplitN(strings.ToLower(h(r, "content-type")), ";", 2)[0]) == "application/json", "live snapshot unexpected content type")
	satiksmeJSON(path, parse(r.body, path))
	p.missing(path+"/", 404, true)
	p.missing(path+"?cache=split", 404, true)
	for _, path := range []string{"/api/v1/public/catalog", "/api/v1/public/sightings?limit=1", "/api/v1/public/incidents?limit=1", "/api/v1/public/map?limit=1", "/api/v1/public/map-live?limit=1", "/api/v1/public/live-vehicles?limit=1"} {
		p.methods(path, "GET, HEAD", true, true)
	}
	for _, query := range []string{"limit=abc", "limit=-1", "limit=2001", "limit=", "limit=1&limit=999", "limit=&limit=1"} {
		path := "/api/v1/public/incidents?" + query
		r := p.status(path, "GET", 400, nil, nil)
		store(path, r)
		internal(path, r, "satiksme")
	}
	for _, path := range []string{"/api/v1/public/sightings", "/api/v1/public/map", "/api/v1/public/map-live", "/api/v1/public/live-vehicles"} {
		for _, query := range []string{"limit=abc", "limit=-1", "limit=0", "limit=501", "limit=1&limit=2"} {
			path := path + "?" + query
			r := p.status(path, "GET", 400, nil, nil)
			store(path, r)
			internal(path, r, "satiksme")
		}
	}
	for _, path := range []string{"/api/v1/public/catalog?cv=bogus", "/api/v1/public/catalog?debug=1", "/api/v1/public/catalog?CacheVersion=bogus", "/api/v1/public/incidents?limit=1&cv=bogus", "/api/v1/public/incidents?limit=1&debug=1", "/api/v1/public/incidents/stop:3012?debug=1", "/api/v1/public/sightings?stopId=3012&stopId=3013", "/api/v1/public/sightings?stopId=3012&cacheVersion=bogus", "/api/v1/public/map?limit=1&date=2026-05-10", "/api/v1/public/map-live?limit=1&date=2026-05-10&cv=bogus", "/api/v1/public/live-vehicles?limit=1&cacheVersion=bogus"} {
		r := p.status(path, "GET", 400, nil, nil)
		store(path, r)
		internal(path, r, "satiksme")
	}
}
