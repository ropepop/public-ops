package main

import (
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

type validationError string

func require(ok bool, message string) {
	if !ok {
		panic(validationError(message))
	}
}
func checked(err error) {
	if err != nil {
		panic(validationError(err.Error()))
	}
}
func get(v any, k string) any {
	if m, ok := v.(map[string]any); ok {
		return m[k]
	}
	return nil
}
func has(v any, k string) bool {
	m, ok := v.(map[string]any)
	if !ok {
		return false
	}
	_, ok = m[k]
	return ok
}
func object(v any) bool         { _, ok := v.(map[string]any); return ok }
func array(v any) ([]any, bool) { a, ok := v.([]any); return a, ok }
func text(v any) string {
	switch v := v.(type) {
	case string:
		return v
	case nil:
		return "None"
	case bool:
		if v {
			return "True"
		}
		return "False"
	}
	b, _ := json.Marshal(v)
	return string(b)
}
func field(v any, k string) string {
	if !has(v, k) {
		return ""
	}
	return strings.TrimSpace(text(get(v, k)))
}
func empty(v any) bool {
	switch v := v.(type) {
	case nil:
		return true
	case string:
		return v == ""
	case []any:
		return len(v) == 0
	case map[string]any:
		return len(v) == 0
	}
	return false
}
func number(v any) (float64, bool) {
	n, ok := v.(json.Number)
	if !ok {
		return 0, false
	}
	f, err := n.Float64()
	return f, err == nil
}
func neutral(v any) bool {
	if empty(v) || v == false {
		return true
	}
	n, ok := number(v)
	return ok && n == 0
}
func validJSONNumbers(v any) bool {
	switch v := v.(type) {
	case json.Number:
		_, err := v.Float64()
		return err == nil
	case []any:
		for _, c := range v {
			if !validJSONNumbers(c) {
				return false
			}
		}
	case map[string]any:
		for _, c := range v {
			if !validJSONNumbers(c) {
				return false
			}
		}
	}
	return true
}
func validJSONSurrogates(raw []byte) bool {
	inside := false
	depth := 0
	for i := 0; i < len(raw); i++ {
		if raw[i] == '"' {
			inside = !inside
			continue
		}
		if !inside {
			if raw[i] == '{' || raw[i] == '[' {
				depth++
				if depth >= 128 {
					return false
				}
			} else if raw[i] == '}' || raw[i] == ']' {
				depth--
			}
		}
		if !inside || raw[i] != '\\' {
			continue
		}
		i++
		if i >= len(raw) {
			return false
		}
		if raw[i] != 'u' {
			continue
		}
		if i+4 >= len(raw) {
			return false
		}
		n, err := strconv.ParseUint(string(raw[i+1:i+5]), 16, 16)
		if err != nil {
			return false
		}
		i += 4
		if n >= 0xdc00 && n <= 0xdfff {
			return false
		}
		if n >= 0xd800 && n <= 0xdbff {
			if i+6 >= len(raw) || raw[i+1] != '\\' || raw[i+2] != 'u' {
				return false
			}
			low, err := strconv.ParseUint(string(raw[i+3:i+7]), 16, 16)
			if err != nil || low < 0xdc00 || low > 0xdfff {
				return false
			}
			i += 6
		}
	}
	return true
}
func parse(raw []byte, label string) any {
	message := label + " returned malformed JSON"
	require(utf8.Valid(raw) && validJSONSurrogates(raw), message)
	d := json.NewDecoder(strings.NewReader(string(raw)))
	d.UseNumber()
	var v any
	require(d.Decode(&v) == nil, message)
	var extra any
	require(d.Decode(&extra) == io.EOF && validJSONNumbers(v), message)
	return v
}
func quote(s string) string {
	var out strings.Builder
	for _, b := range []byte(s) {
		if b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= '0' && b <= '9' || strings.ContainsRune("-._~", rune(b)) {
			out.WriteByte(b)
		} else {
			fmt.Fprintf(&out, "%%%02X", b)
		}
	}
	return out.String()
}
func matches(pattern, s string) bool { return regexp.MustCompile(pattern).MatchString(s) }
func asciiEqualFold(a, b string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range len(a) {
		x, y := a[i], b[i]
		if x >= 'A' && x <= 'Z' {
			x += 'a' - 'A'
		}
		if y >= 'A' && y <= 'Z' {
			y += 'a' - 'A'
		}
		if x != y {
			return false
		}
	}
	return true
}
func rustWord(r rune) bool {
	if unicode.IsLetter(r) || unicode.IsMark(r) || unicode.IsDigit(r) || unicode.Is(unicode.Nl, r) || unicode.Is(unicode.Pc, r) || unicode.Is(unicode.Properties["Other_Alphabetic"], r) || r == 0x200c || r == 0x200d {
		return true
	}
	for _, span := range [][2]rune{{0x897, 0x897}, {0x1c89, 0x1c8a}, {0xa7cb, 0xa7cd}, {0xa7da, 0xa7dc}, {0x105c0, 0x105f3}, {0x10d40, 0x10d65}, {0x10d69, 0x10d6d}, {0x10d6f, 0x10d85}, {0x10ec2, 0x10ec4}, {0x10efc, 0x10efc}, {0x11380, 0x11389}, {0x1138b, 0x1138b}, {0x1138e, 0x1138e}, {0x11390, 0x113b5}, {0x113b7, 0x113c0}, {0x113c2, 0x113c2}, {0x113c5, 0x113c5}, {0x113c7, 0x113ca}, {0x113cc, 0x113d3}, {0x113e1, 0x113e2}, {0x116d0, 0x116e3}, {0x11bc0, 0x11be0}, {0x11bf0, 0x11bf9}, {0x11f5a, 0x11f5a}, {0x13460, 0x143fa}, {0x16100, 0x16139}, {0x16d40, 0x16d6c}, {0x16d70, 0x16d79}, {0x18cff, 0x18cff}, {0x1ccf0, 0x1ccf9}, {0x1e5d0, 0x1e5fa}, {0x2ebf0, 0x2ee5d}} {
		if r >= span[0] && r <= span[1] {
			return true
		}
	}
	return false
}
func wordBefore(s string, i int) bool {
	if i == 0 {
		return false
	}
	r, _ := utf8.DecodeLastRuneInString(s[:i])
	return rustWord(r)
}
func scriptNonce(s string, quoted bool) bool {
	needle := "nonce="
	if quoted {
		needle += "\""
	}
	for offset := 0; offset < len(s); {
		relative := strings.Index(s[offset:], "<script")
		if relative < 0 {
			return false
		}
		start := offset + relative + len("<script")
		offset = start
		r, _ := utf8.DecodeRuneInString(s[start:])
		if rustWord(r) {
			continue
		}
		end := len(s)
		if i := strings.IndexByte(s[start:], '>'); i >= 0 {
			end = start + i
		}
		for pos := start; pos < end; {
			i := strings.Index(s[pos:end], needle)
			if i < 0 {
				break
			}
			pos += i
			if !wordBefore(s, pos) {
				return true
			}
			pos += len(needle)
		}
	}
	return false
}
func privateHostname(s string) bool {
	white := `\s\x0b\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}`
	if matches(`(?i)(?:https?:)?//[^`+white+`<>]+\.local(?:[:/?#]|$)`, s) {
		return true
	}
	re := regexp.MustCompile(`(?i)([a-z0-9-]+(?:\.[a-z0-9-]+)*)(\.local(?:[:/?#]|$))`)
	for cursor := 0; cursor < len(s); {
		span := re.FindStringSubmatchIndex(s[cursor:])
		if span == nil {
			break
		}
		start, end := cursor+span[2], cursor+span[3]
		for offset, r := range s[start:end] {
			if r != '.' && !wordBefore(s, start+offset) {
				return true
			}
		}
		cursor += span[1]
	}
	return false
}
func opaque(v any, prefix string) bool {
	s := strings.TrimSpace(text(v))
	if !strings.HasPrefix(s, prefix) {
		return false
	}
	s = strings.TrimPrefix(s, prefix)
	return len(s) == 8 && strings.IndexFunc(s, func(r rune) bool { return !(r >= '0' && r <= '9' || r >= 'a' && r <= 'f') }) < 0
}
func member(s string, a ...string) bool {
	for _, v := range a {
		if s == v {
			return true
		}
	}
	return false
}
func noInternal(v any) {
	switch v := v.(type) {
	case map[string]any:
		for k, c := range v {
			require(!member(k, "liveId", "nearbyStopIds", "liveRowId", "scopeKey") || neutral(c), "public data exposes a non-empty internal compatibility field")
			noInternal(c)
		}
	case []any:
		for _, c := range v {
			noInternal(c)
		}
	}
}
func readUTF8(path, message string) string {
	raw, err := os.ReadFile(path)
	require(err == nil && utf8.Valid(raw), message)
	return string(raw)
}
func readConfig(path, workload string) (string, string) {
	s := readUTF8(path, workload+" Spacetime validation config cannot be read")
	lines := regexp.MustCompile("\\r\\n|[\\n\\r\\x0b\\x0c\\x1c-\\x1e\\x{85}\\x{2028}\\x{2029}]").Split(s, -1)
	require(len(lines) >= 2 && strings.TrimSpace(lines[0]) != "" && strings.TrimSpace(lines[1]) != "", workload+"_bot container did not expose Spacetime validation config")
	return strings.TrimRight(strings.TrimSpace(lines[0]), "/"), quote(strings.TrimSpace(lines[1]))
}
func fetch(s *session, path, method string, data *string, headers [][2]string, follow bool) response {
	r, err := s.fetch(path, method, data, headers, follow)
	checked(err)
	return r
}
func plain(s *session, path, data string) response {
	r, err := s.postPlain(path, data)
	checked(err)
	return r
}
func pointer(s string) *string { return &s }
func rows(s *session, path, table string) []any {
	r := plain(s, path, "SELECT * FROM "+table)
	require(r.status >= 200 && r.status < 300, fmt.Sprintf("anonymous SQL could not inspect %s: HTTP %d", table, r.status))
	statements, ok := array(parse(r.body, table))
	require(ok, "anonymous SQL returned malformed "+table+" data")
	out := []any{}
	for _, statement := range statements {
		require(object(statement), "anonymous SQL returned malformed "+table+" statement")
		schema := get(statement, "schema")
		if !has(statement, "schema") {
			schema = map[string]any{}
		}
		require(object(schema), "anonymous SQL returned malformed "+table+" schema")
		elements := get(schema, "elements")
		if !has(schema, "elements") {
			elements = []any{}
		}
		es, ok := array(elements)
		require(ok, "anonymous SQL returned malformed "+table+" schema")
		names := []string{}
		for _, e := range es {
			n := get(e, "name")
			if !has(e, "name") {
				n = ""
			}
			if object(n) {
				if has(n, "some") {
					n = get(n, "some")
				} else if has(n, "Some") {
					n = get(n, "Some")
				} else {
					n = ""
				}
			}
			names = append(names, text(n))
		}
		values := get(statement, "rows")
		if !has(statement, "rows") {
			values = []any{}
		}
		vs, ok := array(values)
		require(ok, "anonymous SQL returned malformed "+table+" rows")
		for _, v := range vs {
			a, ok := array(v)
			require(ok && len(a) == len(names), "anonymous SQL returned malformed "+table+" row")
			m := map[string]any{}
			for i, n := range names {
				m[n] = a[i]
			}
			out = append(out, m)
		}
	}
	return out
}
func anonymous(workload, config, page string) {
	if workload == "train" {
		html := readUTF8(page, "public page cannot be read")
		for _, name := range []string{"spacetimeHost", "spacetimeDatabase"} {
			m := regexp.MustCompile(name + `:[\s\x0b\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}]*"([^"]*)"`).FindStringSubmatch(html)
			require(len(m) > 1, "public page missing explicit empty spacetime host/database fields")
			require(strings.TrimSpace(m[1]) == "", "public page exposes spacetime host/database config")
		}
	}
	host, db := readConfig(config, workload)
	s := newSession(host)
	defer s.close()
	base := "/v1/database/" + db
	sql := base + "/sql"
	private := []string{"trainbot_service_day", "trainbot_trip", "trainbot_activity", "trainbot_feed_event", "trainbot_import_chunk"}
	if workload == "satiksme" {
		private = []string{"satiksmebot_live_viewer_state", "satiksmebot_reporter_identity", "satiksmebot_stop_sighting", "satiksmebot_vehicle_sighting", "satiksmebot_area_report", "satiksmebot_incident_vote", "satiksmebot_incident_vote_event", "satiksmebot_incident_comment", "satiksmebot_report_dump", "satiksmebot_report_dedupe", "satiksmebot_import_chunk", "satiksmebot_chat_analyzer_checkpoint", "satiksmebot_chat_analyzer_message", "satiksmebot_chat_analyzer_batch", "satiksmebot_chat_analyzer_batch_message"}
	}
	for _, table := range private {
		r := plain(s, sql, "SELECT * FROM "+table+" WHERE 1 = 0")
		require(!(r.status >= 200 && r.status < 300), fmt.Sprintf("anonymous SQL unexpectedly reached private table %s: %d", table, r.status))
	}
	if workload == "train" {
		for _, table := range []string{"trainbot_trip_public", "trainbot_trip_timeline_bucket", "trainbot_incident_event"} {
			r := plain(s, sql, "SELECT * FROM "+table+" WHERE 1 = 0")
			require(r.status >= 200 && r.status < 300, fmt.Sprintf("anonymous SQL could not inspect public train table %s: %d", table, r.status))
			for _, key := range []string{"sourceVersion", "signal", "stableId", "telegramUserId", "payloadJson", "nonceHash"} {
				require(!strings.Contains(body(r), key), "public train table "+table+" exposes "+key)
			}
		}
		for _, table := range []string{"trainbot_my_profile", "trainbot_my_favorites", "trainbot_my_current_ride", "trainbot_my_train_prefs", "trainbot_my_incident_votes"} {
			r := plain(s, sql, "SELECT * FROM "+table)
			if r.status < 200 || r.status >= 300 {
				continue
			}
			b := body(r)
			require(!strings.Contains(b, "telegram:"), "anonymous train view "+table+" returned Telegram-backed user data")
			for _, key := range []string{"stableId", "nickname", "trainInstanceId", "incidentId"} {
				require(!matches(`"`+key+`"[\s\x0b\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}]*:[\s\x0b\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}]*"[^"]+`, b), "anonymous train view "+table+" returned user data field "+key)
			}
		}
	} else {
		require(len(rows(s, sql, "satiksmebot_live_viewer_heartbeat")) == 0, "legacy public viewer heartbeat table is not empty")
		for _, row := range rows(s, sql, "satiksmebot_stop_catalog") {
			require(neutral(get(row, "liveId")) && neutral(get(row, "nearbyStopIds")), "public stop catalog exposes internal compatibility data")
		}
		for _, row := range rows(s, sql, "satiksmebot_public_live_snapshot_state") {
			for _, key := range []string{"hash", "publishedAt", "lastSuccessAt", "lastAttemptAt", "status", "consecutiveFailures", "vehicleCount"} {
				require(neutral(get(row, key)), "public live snapshot state exposes internal diagnostic data")
			}
		}
		for _, pair := range [][2]string{{"satiksmebot_public_stop_sighting", "stop-report:pub-"}, {"satiksmebot_public_vehicle_sighting", "vehicle-report:pub-"}, {"satiksmebot_public_area_report", "area-report:pub-"}} {
			table, prefix := pair[0], pair[1]
			for _, row := range rows(s, sql, table) {
				require(opaque(get(row, "id"), prefix), "direct public "+table+" id is not opaque")
				if strings.Contains(table, "vehicle") {
					require(opaque(get(row, "incidentId"), "vehicle:pub-"), "direct public vehicle incident id is not opaque")
					noInternal(row)
				}
				if strings.Contains(table, "area") {
					require(opaque(get(row, "incidentId"), "area:pub-"), "direct public area incident id is not opaque")
					for _, key := range []string{"latitude", "longitude"} {
						v := get(row, key)
						coordinate, ok := number(v)
						if str, is := v.(string); is {
							var err error
							coordinate, err = strconv.ParseFloat(str, 64)
							ok = err == nil
						}
						if b, is := v.(bool); is {
							coordinate = 0
							if b {
								coordinate = 1
							}
							ok = true
						}
						require(ok, "direct public area report coordinate is malformed")
						n := coordinate * 1000
						require(!math.IsInf(coordinate, 0) && !math.IsNaN(coordinate) && math.Abs(n-math.Round(n)) <= 1e-8, "direct public area report coordinate is too precise")
					}
					radius := get(row, "radiusMeters")
					radiusOK := false
					if str, is := radius.(string); is {
						str = strings.TrimPrefix(strings.TrimSpace(str), "+")
						digits := strings.TrimLeft(str, "0")
						radiusOK = str != "" && strings.IndexFunc(str, func(r rune) bool { return r < '0' || r > '9' }) < 0 && (len(digits) > 3 || len(digits) == 3 && digits >= "250")
					} else if n, ok := number(radius); ok {
						radiusOK = !math.IsInf(n, 0) && !math.IsNaN(n) && math.Trunc(n) >= 250
					}
					require(radiusOK, "direct public area report radius is too precise")
				}
			}
		}
		for _, row := range rows(s, sql, "satiksmebot_public_incident") {
			scope := field(row, "scope")
			if member(scope, "area", "vehicle") {
				require(opaque(get(row, "id"), scope+":pub-"), "direct public incident id is not opaque")
				require(field(row, "subjectId") == "", "direct public incident exposes an internal subject id")
			}
			require(field(row, "lastReporter") == "anonīmi", "direct public incident exposes a reporter identity")
			noInternal(row)
		}
		for _, pair := range [][2]string{{"satiksmebot_public_incident_event", "incident-event:pub-"}, {"satiksmebot_public_incident_comment", "incident-comment:pub-"}} {
			for _, row := range rows(s, sql, pair[0]) {
				require(opaque(get(row, "id"), pair[1]), "direct public incident event/comment id is not opaque")
				require(field(row, "nickname") == "anonīmi", "direct public incident event/comment exposes a reporter identity")
			}
		}
	}
	calls := [][2]string{{"trainbot_bootstrap_me", `[]`}, {"trainbot_get_current_ride", `[]`}, {"trainbot_submit_report", `["audit-invalid-train","INSPECTION_STARTED","",""]`}, {"trainbot_vote_incident", `["audit-invalid-incident","ONGOING"]`}, {"trainbot_comment_incident", `["audit-invalid-incident","audit"]`}, {"trainbot_service_get_schedule", `["1970-01-01"]`}, {"trainbot_service_list_activities", `["","","",""]`}, {"trainbot_begin_service_day_import", `["audit-invalid-import","1970-01-01","audit"]`}, {"trainbot_run_trainbot_job", `[{"scheduled_id":0,"scheduled_at":"1970-01-01T00:00:00Z","jobId":"audit-invalid-job","kind":"runtime_refresh","subjectId":"","serviceDate":"","createdAt":"1970-01-01T00:00:00Z","payloadJson":"{}"}]`}}
	forbidden := []string{"active ride required", "duplicate report", "schedule import not found", "unsupported report signal"}
	if workload == "satiksme" {
		calls = [][2]string{{"satiksmebot_bootstrap_me", `[]`}, {"satiksmebot_list_recent_reports", `["audit-invalid-no-mutate",1]`}, {"satiksmebot_submit_stop_report", `["audit-invalid-no-mutate","",""]`}, {"satiksmebot_submit_vehicle_report", `["audit-invalid-stop","bus","1","","audit",0,"","",""]`}, {"satiksmebot_submit_area_report", `[56.9,24.1,100,"audit","",""]`}, {"satiksmebot_vote_incident", `["audit-invalid-no-mutate","ONGOING"]`}, {"satiksmebot_comment_incident", `["audit-invalid-no-mutate","audit"]`}, {"satiksmebot_heartbeat_live_viewer", `["audit-invalid-no-mutate","public"]`}, {"satiksmebot_set_live_viewer_state", `["audit-invalid-no-mutate","public",true]`}, {"satiksmebot_service_pending_report_dump_count", `[]`}}
		forbidden = []string{"incident not found", "bundle identity", "stale bundle", "accepted", "deduped", "lastSeenAt"}
	}
	for _, call := range calls {
		r := fetch(s, base+"/call/"+quote(call[0]), "POST", pointer(call[1]), nil, true)
		require(!(r.status >= 200 && r.status < 300), fmt.Sprintf("anonymous call unexpectedly succeeded: %s %d", call[0], r.status))
		for _, marker := range forbidden {
			require(!strings.Contains(body(r), marker), "anonymous call reached application logic before auth denial: "+call[0])
		}
	}
}

func body(r response) string        { return strings.ToValidUTF8(string(r.body), "�") }
func h(r response, k string) string { return r.headers[k] }
func store(path string, r response) {
	for _, key := range []string{"cache-control", "cdn-cache-control"} {
		require(strings.Contains(strings.ToLower(h(r, key)), "no-store"), path+" missing no-store "+key)
	}
}
func index(path string, r response) {
	require(h(r, "x-robots-tag") == "noindex, noarchive", path+" unexpected X-Robots-Tag")
}
func internal(path string, r response, workload string) {
	for key := range r.headers {
		require(!strings.HasPrefix(key, "x-"+workload+"-bot-"), path+" leaked internal "+workload+" header")
	}
}
func cors(path string, r response) {
	for _, key := range []string{"access-control-allow-origin", "access-control-allow-methods", "access-control-allow-headers"} {
		require(h(r, key) == "", path+" unexpectedly sets "+key)
	}
}
func security(path string, r response) {
	for _, key := range []string{"strict-transport-security", "content-security-policy", "x-frame-options", "x-content-type-options", "referrer-policy", "permissions-policy"} {
		require(h(r, key) != "", path+" missing security header "+key)
	}
	require(h(r, "strict-transport-security") == "max-age=31536000", path+" unexpected HSTS header")
}
func immutable(path string, r response) {
	for _, key := range []string{"cache-control", "cdn-cache-control"} {
		v := strings.ToLower(h(r, key))
		require(strings.Contains(v, "immutable") && strings.Contains(v, "max-age=31536000"), path+" missing immutable public asset cache in "+key)
	}
}
func jsonCache(path string, r response) {
	value := h(r, "cache-control")
	lower := strings.ToLower(value)
	require(!strings.Contains(lower, "immutable"), path+" public JSON cache is immutable")
	if strings.Contains(lower, "no-store") {
		return
	}
	m := regexp.MustCompile(`max-age=([\p{Nd}\x{10d40}-\x{10d49}\x{116d0}-\x{116e3}\x{11bf0}-\x{11bf9}\x{16130}-\x{16139}\x{16d70}-\x{16d79}\x{1ccf0}-\x{1ccf9}\x{1e5f1}-\x{1e5fa}]+)`).FindStringSubmatch(value)
	require(len(m) > 1, path+" public JSON cache missing max-age/no-store")
	n, err := strconv.ParseUint(m[1], 10, 64)
	require(err == nil && n <= 60, path+" public JSON max-age too large")
}
func framing(path string, r response, telegram bool) {
	var sources [][]string
	for _, policy := range strings.FieldsFunc(h(r, "content-security-policy"), func(r rune) bool { return r == ',' || r == '\n' || r == ';' }) {
		v := strings.Fields(policy)
		if len(v) > 0 && asciiEqualFold(v[0], "frame-ancestors") {
			sources = append(sources, v[1:])
		}
	}
	if telegram {
		require(h(r, "x-frame-options") == "", path+" blocks Telegram Web with X-Frame-Options")
		require(len(sources) > 0, path+" CSP does not allow Telegram Web framing")
		for _, source := range sources {
			require(member("https://web.telegram.org", source...) && !member("'none'", source...), path+" has a conflicting frame-ancestors policy")
		}
	} else {
		require(strings.EqualFold(h(r, "x-frame-options"), "deny"), path+" unexpected X-Frame-Options")
		found := false
		for _, source := range sources {
			found = found || (len(source) == 1 && source[0] == "'none'")
		}
		require(found, path+" CSP does not deny framing")
	}
}
func shellContent(path string, r response, workload string) {
	csp := h(r, "content-security-policy")
	for _, check := range []struct {
		ok     bool
		reason string
	}{{!strings.Contains(csp, "'unsafe-inline'"), "allows inline code"}, {strings.Contains(csp, "script-src 'self' 'nonce-"), "missing script nonce"}, {strings.Contains(csp, "style-src 'self'"), "missing strict style-src"}} {
		require(check.ok, path+" CSP "+check.reason)
	}
	b := body(r)
	require(strings.Contains(b, `<meta name="robots" content="noindex, noarchive">`), path+" shell missing robots noindex meta")
	for _, needle := range []string{`<meta property="og:`, `<meta property='og:`, `<meta name="twitter:`, `<meta name='twitter:`, `<meta name="description"`, `<meta name='description'`} {
		require(!strings.Contains(strings.ToLower(b), needle), "public shell exposes preview metadata: "+path)
	}
	if workload == "train" {
		require(!strings.Contains(csp, "connect-src 'self' https: wss:"), path+" CSP allows all HTTPS/WSS connections")
		require(scriptNonce(b, true), path+" shell missing script nonce")
		require(!strings.Contains(b, "sourceVersion"), path+" shell exposes sourceVersion")
		for _, needle := range []string{`<script data-cfasync="false" nonce="`, `<script data-cfasync="false" defer src="/assets/vendor/leaflet.js`, `<script data-cfasync="false" defer src="/assets/external-feed.js`, `<script data-cfasync="false" defer src="/assets/app.js`} {
			require(strings.Contains(b, needle), path+" shell missing Cloudflare script-order guard")
		}
	} else {
		require(path == "/" || scriptNonce(b, false), path+" shell missing script nonce")
		for _, needle := range []string{`"spacetimeHost"`, `"spacetimeDatabase"`, "/assets/live-client.js", "maincloud.spacetimedb.com"} {
			require(!strings.Contains(b, needle), path+" shell exposes browser-direct Spacetime config")
		}
	}
}
func stripFunction(source, name string) string {
	start := strings.Index(source, "\n  function "+name+"(")
	require(start >= 0, "function "+name+" marker not found in release app.js")
	open := strings.IndexByte(source[start:], '{')
	require(open >= 0, "function "+name+" opening brace not found")
	open += start
	depth := 0
	for offset, c := range source[open:] {
		if c == '{' {
			depth++
		} else if c == '}' {
			depth--
			if depth == 0 {
				end := open + offset + 1
				if end < len(source) && source[end] == '\n' {
					end++
				}
				return source[:start] + source[end:]
			}
		}
	}
	panic(validationError("function " + name + " closing brace not found"))
}

type probe struct {
	s                          *session
	workload, root, staticRoot string
	hashes                     map[string]string
}

func newProbe(workload, root, release string) *probe {
	return &probe{newSession(root), workload, root, filepath.Join(release, "workloads", workload+"-bot/internal/web/static"), map[string]string{}}
}
func (p *probe) request(path, method string, data *string, headers [][2]string, follow bool) response {
	return fetch(p.s, path, method, data, headers, follow)
}
func (p *probe) get(path string) response { return p.request(path, "GET", nil, nil, true) }
func (p *probe) status(path, method string, status int, data *string, headers [][2]string) response {
	r := p.request(path, method, data, headers, true)
	require(r.status == status, fmt.Sprintf("%s %s returned %d, want %d", method, strings.SplitN(path, "?", 2)[0], r.status, status))
	return r
}
func (p *probe) json(path string) any {
	r := p.status(path, "GET", 200, nil, nil)
	internal(path, r, p.workload)
	index(path, r)
	jsonCache(path, r)
	v := parse(r.body, path)
	if p.workload == "satiksme" {
		satiksmeJSON(path, v)
	}
	return v
}
func (p *probe) hash(path string) string {
	if hash, ok := p.hashes[path]; ok {
		return hash
	}
	raw, err := os.ReadFile(filepath.Join(p.staticRoot, path))
	require(err == nil, "release asset "+path+" cannot be read")
	if path == "app.js" {
		require(utf8.Valid(raw), "release app.js is not UTF-8")
		source := stripFunction(string(raw), "resetStateForTest")
		startMarker, endMarker, tail := "\n  if (typeof module === \"object\" && module.exports) {\n    const exported = {};", "\n    module.exports = exported;\n  }\n})();", "\n})();\n"
		if p.workload == "satiksme" {
			startMarker, endMarker, tail = "\n  var exported = {};\n  if (typeof module === \"object\" && module.exports) {", "\n  return exported;\n});", "\n  return {};\n});\n"
		}
		start, end := strings.Index(source, startMarker), strings.LastIndex(source, endMarker)
		require(start >= 0 && end >= 0, p.workload+" app test harness markers not found")
		require(end > start, "app test harness markers are inverted")
		raw = []byte(source[:start] + tail)
	}
	hash := fmt.Sprintf("%x", sha256.Sum256(raw))
	p.hashes[path] = hash
	return hash
}
func (p *probe) assets(rootBody string) {
	assets := []string{"app.js", "app.css", "external-feed.js", "vendor/leaflet.js", "vendor/leaflet.css"}
	if p.workload == "satiksme" {
		assets = []string{"app.js", "app.css", "leaflet/leaflet.js", "leaflet/leaflet.css"}
	}
	for _, asset := range assets {
		hash := p.hash(asset)
		require(strings.Contains(rootBody, "/assets/"+asset+"?v="+hash), "root shell does not reference release asset hash for "+asset)
		path := "/assets/" + asset
		r := p.status(path, "GET", 200, nil, nil)
		internal(path, r, p.workload)
		if p.workload == "train" && asset == "app.js" {
			b := body(r)
			require(!privateHostname(b), "public app.js exposes private hostname")
			for _, needle := range []string{"localhost", "127.0.0.1", "0.0.0.0", "cloudflared", "trycloudflare", "cfargotunnel", "argotunnel"} {
				require(!strings.Contains(b, needle), "public app.js exposes private hostname")
			}
		}
		require(fmt.Sprintf("%x", sha256.Sum256(r.body)) == hash, "public asset "+asset+" hash does not match release hash")
		versioned := path + "?v=" + hash
		r = p.status(versioned, "GET", 200, nil, nil)
		internal(versioned, r, p.workload)
		security(versioned, r)
		index(versioned, r)
		immutable(versioned, r)
	}
	for _, asset := range assets {
		path := "/assets/" + asset
		r := p.status(path, "GET", 200, nil, [][2]string{{"Range", "bytes=0-63"}})
		store(path, r)
		index(path, r)
		internal(path, r, p.workload)
		security(path, r)
		require(h(r, "content-range") == "", path+" range request returned Content-Range")
	}
}
func (p *probe) shell(path, mode string, leaflet, telegram bool) {
	r := p.status(path, "GET", 200, nil, nil)
	store(path, r)
	index(path, r)
	head := p.status(path, "HEAD", 200, nil, nil)
	store(path, head)
	index(path, head)
	framing(path, r, telegram)
	framing(path, head, telegram)
	if p.workload == "satiksme" {
		internal(path, r, p.workload)
	}
	shellContent(path, r, p.workload)
	b := body(r)
	marker := `mode: "` + mode + `"`
	if p.workload == "satiksme" {
		marker = `"mode":"` + mode + `"`
	}
	require(strings.Contains(b, marker), path+" shell missing expected mode "+mode)
	for _, asset := range []string{"app.js", "app.css"} {
		require(strings.Contains(b, "/assets/"+asset+"?v="+p.hash(asset)), path+" shell does not reference release asset hash for "+asset)
	}
	if p.workload == "satiksme" {
		for _, asset := range []string{"leaflet/leaflet.js", "leaflet/leaflet.css"} {
			require(strings.Contains(b, "/assets/"+asset+"?v="+p.hash(asset)) == leaflet, path+" shell unexpected Leaflet asset "+asset)
		}
		require(strings.Contains(b, `"liveTransportViewerHeartbeatEnabled":true`), path+" shell missing public live viewer heartbeat writes")
		require(strings.Contains(b, `"telegramMiniApp":true`) == telegram, path+" unexpected Telegram Mini App flag")
		if !telegram {
			require(!strings.Contains(b, `"telegramMiniApp"`), path+" public shell exposes Telegram Mini App flag")
		}
	}
	require(!strings.Contains(b, "telegram-login.js"), path+" shell contains unexpected public login script")
	require(strings.Contains(b, "telegram-web-app.js") == telegram, path+" shell has unexpected Telegram WebApp script")
}
func (p *probe) missing(path string, status int, noindex bool) {
	r := p.status(path, "GET", status, nil, nil)
	store(path, r)
	if noindex {
		index(path, r)
	}
}
func (p *probe) methods(path, allow string, post, noStore bool) {
	r := p.status(path, "HEAD", 200, nil, nil)
	if noStore && allow == "" {
		store(path, r)
		internal(path, r, p.workload)
	}
	methods := []string{"OPTIONS"}
	if post {
		methods = []string{"POST", "OPTIONS"}
	}
	for _, method := range methods {
		var data *string
		if method == "POST" {
			data = pointer("")
		}
		r := p.status(path, method, 405, data, nil)
		require(allow == "" || h(r, "allow") == allow, method+" "+path+" unexpected Allow header")
		if noStore {
			store(path, r)
		}
		cors(path, r)
	}
}

func run(args []string) {
	switch {
	case len(args) == 1 && member(args[0], "--help", "-h"):
		fmt.Println("arbuzas-public-validate hardening train|satiksme ROOT RELEASE | anonymous train PAGE CONFIG | anonymous satiksme CONFIG")
	case len(args) == 4 && args[0] == "hardening" && member(args[1], "train", "satiksme"):
		p := newProbe(args[1], args[2], args[3])
		defer p.s.close()
		if args[1] == "train" {
			trainHardening(p)
		} else {
			satiksmeHardening(p)
		}
	case len(args) == 4 && args[0] == "anonymous" && args[1] == "train":
		anonymous("train", args[3], args[2])
	case len(args) == 3 && args[0] == "anonymous" && args[1] == "satiksme":
		anonymous("satiksme", args[2], "")
	default:
		panic(validationError("invalid public validation arguments"))
	}
}
func main() {
	defer func() {
		if r := recover(); r != nil {
			if e, ok := r.(validationError); ok {
				fmt.Fprintln(os.Stderr, e)
				os.Exit(1)
			}
			panic(r)
		}
	}()
	run(os.Args[1:])
}
