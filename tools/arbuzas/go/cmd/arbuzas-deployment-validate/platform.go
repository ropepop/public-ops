package main

import (
	"errors"
	"fmt"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"time"
	"unicode"
	"unicode/utf8"
)

func platformError(err error) string {
	if err == nil {
		return ""
	}
	if errors.Is(err, exec.ErrNotFound) {
		err = syscall.ENOENT
	}
	var errno syscall.Errno
	if errors.As(err, &errno) {
		message := errno.Error()
		return strings.ToUpper(message[:1]) + message[1:] + fmt.Sprintf(" (os error %d)", errno)
	}
	return err.Error()
}

func platformRead(path string) string {
	raw, err := os.ReadFile(path)
	require(err == nil, platformError(err))
	require(utf8.Valid(raw), "stream did not contain valid UTF-8")
	return strings.ReplaceAll(strings.ReplaceAll(string(raw), "\r\n", "\n"), "\r", "\n")
}

func platformOutput(name string, args ...string) ([]byte, bool) {
	// Linux's parent-death signal belongs to the thread that starts the child.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	out, err := transport(name, args...).Output()
	if err != nil {
		var status *exec.ExitError
		if !errors.As(err, &status) {
			require(false, platformError(err))
		}
		return nil, false
	}
	return out, true
}

func platformNumber(value any) float64 {
	if number, ok := numeric(value); ok {
		return number
	}
	if value, ok := value.(string); ok {
		value = strings.TrimSpace(value)
		if strings.EqualFold(value, "nan") {
			return math.NaN()
		}
		if number, err := strconv.ParseFloat(value, 64); err == nil {
			return number
		}
	}
	require(false, "invalid monitoring number")
	return 0
}

func platformFloat(value float64) string {
	if math.IsNaN(value) {
		return "nan"
	}
	if math.IsInf(value, 1) {
		return "inf"
	}
	if math.IsInf(value, -1) {
		return "-inf"
	}
	if value != 0 && (math.Abs(value) < 1e-5 || math.Abs(value) >= 1e16) {
		mantissa, exponent, _ := strings.Cut(strconv.FormatFloat(value, 'e', -1, 64), "e")
		power, _ := strconv.Atoi(exponent)
		return fmt.Sprintf("%se%+d", mantissa, power)
	}
	result := strconv.FormatFloat(value, 'f', -1, 64)
	if !strings.Contains(result, ".") {
		result += ".0"
	}
	return result
}

func platformMemory(report any) {
	missing := []string{}
	object, _ := report.(map[string]any)
	for _, key := range []string{"real_pressure_pct", "provider_like_pct", "reclaimable_cache_pct", "available_kb", "total_kb"} {
		if _, ok := object[key]; !ok {
			missing = append(missing, key)
		}
	}
	require(len(missing) == 0, "memory report missing keys: "+strings.Join(missing, ", "))
	real := platformNumber(get(report, "real_pressure_pct"))
	provider := platformNumber(get(report, "provider_like_pct"))
	cache := platformNumber(get(report, "reclaimable_cache_pct"))
	for _, sample := range []struct {
		value float64
		label string
	}{{real, "real pressure"}, {provider, "provider-like memory"}, {cache, "reclaimable cache"}} {
		require(sample.value >= 0 && sample.value <= 100, sample.label+" out of range: "+platformFloat(sample.value))
	}
	require(provider >= real, "provider-like value "+platformFloat(provider)+" is lower than real pressure "+platformFloat(real))
	require(get(get(report, "formulas"), "real_pressure") == "(MemTotal - MemAvailable) / MemTotal", "real pressure formula must use MemAvailable")
	require(get(get(report, "formulas"), "provider_like") == "(MemTotal - MemFree - Buffers) / MemTotal", "provider-like formula changed")
}

func platformFetch(base, path string) []byte {
	result, ok := platformOutput("curl", "--disable", "-fsSL", "--max-time", "30", "-H", "Accept: application/json", base+path)
	require(ok, "monitoring HTTP request failed: "+path)
	return result
}

func platformFetchJSON(base, path string) any {
	return decodeJSON(platformFetch(base, path), "invalid monitoring JSON")
}

func platformNow() float64 { return float64(time.Now().UnixNano()) / 1e9 }

var platformQueries = [][3]string{
	{"cpu", "system.cpu", "user,system"},
	{"memory", "system.ram", "free,used,cached,buffers"},
	{"load", "system.load", "load1"},
	{"network", "system.net", "received,sent"},
	{"disk I/O", "disk.io&instances=disk.sda", "reads,writes"},
	{"disk utilization", "disk.util&instances=disk_util.sda", "utilization"},
	{"disk space", "disk.space&instances=disk_space.%2F", "avail,used,reserved for root"},
	{"uptime", "system.uptime", "uptime"},
	{"services", "systemd.service_unit_state", ""},
	{"container CPU", "cgroup.cpu", ""},
	{"container memory", "cgroup.mem_usage", ""},
}

func platformAPI(base string) {
	nodes, _ := get(platformFetchJSON(base, "/api/v3/nodes"), "nodes").([]any)
	require(len(nodes) > 0 && truth(get(nodes[0], "v")), "dashboard nodes endpoint did not return the Netdata node and version")
	_, alarms := get(platformFetchJSON(base, "/api/v1/alarms?active"), "alarms").(map[string]any)
	require(alarms, "dashboard alarms endpoint did not return an alarms object")
	for _, query := range platformQueries {
		name, context, required := query[0], query[1], query[2]
		recent := name == "disk space" || name == "uptime" || name == "services" || strings.HasPrefix(name, "container ")
		after, points, groups := -900, 60, "dimension"
		if recent {
			after, points = -60, 1
		}
		if name == "services" {
			groups = "instance,dimension"
		} else if strings.HasPrefix(name, "container ") {
			groups = "instance"
		}
		path := fmt.Sprintf("/api/v3/data?contexts=%s&after=%d&points=%d&time_group=avg&group_by=%s", context, after, points, groups)
		platformMetric(platformFetchJSON(base, path), name, required, platformNow())
	}
}

func platformMetric(payload any, name, required string, clock float64) {
	result := get(payload, "result")
	labels, labelOK := get(result, "labels").([]any)
	rows, rowOK := get(result, "data").([]any)
	require(labelOK && len(labels) > 0 && labels[0] == "time" && rowOK && len(rows) > 0, "dashboard "+name+" query returned no labeled data rows")
	missing := map[string]bool{}
	for _, label := range strings.Split(required, ",") {
		if label != "" && !contains(labels, label) {
			missing[label] = true
		}
	}
	require(len(missing) == 0, "dashboard "+name+" query is missing labels: "+py(platformSortedKeys(missing), true))
	newest := math.Inf(-1)
	for _, row := range rows {
		if row, ok := row.([]any); ok && len(row) > 0 {
			stamp := platformNumber(row[0])
			if !math.IsNaN(stamp) && !math.IsInf(stamp, 0) {
				newest = math.Max(newest, stamp)
			}
		}
	}
	require(!math.IsInf(newest, -1) && clock-newest <= 120, "dashboard "+name+" query returned delayed metric samples")
	has := func(needle string) bool {
		for _, label := range labels {
			if strings.Contains(py(label, false), needle) {
				return true
			}
		}
		return false
	}
	if name == "services" {
		for _, service := range []string{"containerd", "docker", "netdata", "ssh", "tailscaled"} {
			require(has("unit_"+service+"_service_state@"), "dashboard services query is missing "+service+".service")
		}
	} else if name == "container CPU" {
		require(has(".cpu@"), "dashboard container CPU query returned no container instances")
	} else if name == "container memory" {
		require(has(".mem_usage@"), "dashboard container memory query returned no container instances")
	}
}

func platformSortedKeys(set map[string]bool) []any {
	names := make([]string, 0, len(set))
	for name := range set {
		names = append(names, name)
	}
	sort.Strings(names)
	result := make([]any, 0, len(names))
	for _, name := range names {
		result = append(result, name)
	}
	return result
}

func platformTailscaleStatus() any {
	result, ok := platformOutput("tailscale", "status", "--json")
	require(ok, "failed to read Tailscale status")
	return decodeJSON(result, "invalid Tailscale status JSON")
}

func platformDNSName(status any, trim bool) string {
	root, ok := status.(map[string]any)
	require(ok, "invalid Tailscale status object")
	me, exists := root["Self"]
	if !exists {
		me = map[string]any{}
	}
	self, ok := me.(map[string]any)
	require(ok, "invalid Tailscale Self object")
	dns := ""
	if value, exists := self["DNSName"]; exists {
		dns = text(value)
	}
	if trim {
		dns = strings.TrimFunc(dns, platformWhitespace)
	}
	return strings.TrimRight(dns, ".")
}

func platformRouteMap(payload any, key string) map[string]any {
	root, ok := payload.(map[string]any)
	require(ok, "invalid Tailscale Serve object")
	if value, exists := root[key]; exists {
		result, ok := value.(map[string]any)
		require(ok, "invalid Tailscale "+key+" object")
		return result
	}
	return nil
}

func platformForPort(value any, port string) map[string]any {
	result := map[string]any{}
	if values, ok := value.(map[string]any); ok {
		for key, value := range values {
			if key[strings.LastIndex(key, ":")+1:] == port {
				result[key] = value
			}
		}
	}
	return result
}

func platformRouteExpected(dns, port string) any {
	return map[string]any{dns + ":" + port: map[string]any{"Handlers": map[string]any{"/": map[string]any{"Proxy": "http://127.0.0.1:" + port}}}}
}

func platformRoute(payload, status any, port string) {
	dnsValue, _ := get(status, "Self").(map[string]any)
	dns, exists := dnsValue["DNSName"]
	if !exists {
		dns = ""
	}
	name := strings.TrimRight(text(dns), ".")
	require(name != "", "missing Tailscale DNS name for Netdata HTTPS")
	tcp := get(get(payload, "TCP"), port)
	web := platformForPort(get(payload, "Web"), port)
	allow := get(payload, "AllowFunnel")
	_, object := allow.(map[string]any)
	require(!truth(allow) || object, "unexpected Tailscale AllowFunnel shape")
	funnel := platformForPort(allow, port)
	require(equal(tcp, map[string]any{"HTTPS": true}) && equal(web, platformRouteExpected(name, port)) && !truth(funnel), "unexpected Netdata Serve route: tcp="+py(tcp, true)+", web="+py(web, true)+", funnel="+py(funnel, true))
}

func platformRouteState(payload, status any, port string, previous bool) string {
	dns := platformDNSName(status, false)
	require(previous || dns != "", "missing Tailscale DNS name for Netdata HTTPS")
	tcp := platformRouteMap(payload, "TCP")[port]
	web := platformForPort(platformRouteMap(payload, "Web"), port)
	allow := get(payload, "AllowFunnel")
	_, object := allow.(map[string]any)
	if truth(allow) && !object {
		if previous {
			return "conflict"
		}
		require(false, "unexpected Tailscale AllowFunnel shape")
	}
	if len(platformForPort(allow, port)) > 0 {
		return "conflict"
	}
	if tcp == nil && !truth(web) {
		return "absent"
	}
	if equal(tcp, map[string]any{"TCPForward": "127.0.0.1:" + port}) && !truth(web) {
		return "legacy_tcp"
	}
	if equal(tcp, map[string]any{"HTTPS": true}) && equal(web, platformRouteExpected(dns, port)) {
		return "exact"
	}
	return "conflict"
}

func platformWithoutRoute(payload any, port string) any {
	platformRouteMap(payload, "TCP")
	platformRouteMap(payload, "Web")
	result := map[string]any{}
	for key, value := range payload.(map[string]any) {
		if key == "TCP" || key == "Web" {
			kept := map[string]any{}
			for route, entry := range value.(map[string]any) {
				if (key == "TCP" && route != port) || (key == "Web" && route[strings.LastIndex(route, ":")+1:] != port) {
					kept[route] = entry
				}
			}
			result[key] = kept
		} else {
			result[key] = value
		}
	}
	return result
}

func platformWhitespace(value rune) bool {
	return unicode.IsSpace(value) || (value >= 0x1c && value <= 0x1f)
}
func platformWord(value rune) bool {
	return value == '_' || unicode.IsLetter(value) || unicode.IsNumber(value) || (value >= 0x2ebf0 && value <= 0x2ee5d)
}
func platformBoundary(value string, start, end int) bool {
	left, _ := utf8.DecodeLastRuneInString(value[:start])
	right, _ := utf8.DecodeRuneInString(value[end:])
	return (start == 0 || !platformWord(left)) && (end == len(value) || !platformWord(right))
}

func platformResponsive(document string) bool {
	meta := regexp.MustCompile("(?i)<meta([^>]*)>")
	space := "[\\t\\n\\v\\f\\r \\x{1c}-\\x{1f}\\x{85}\\p{Z}]"
	name := regexp.MustCompile("(?i)name" + space + "*=" + space + "*[\"']v[iİı]ewport[\"']")
	width := regexp.MustCompile("(?i)w[iİı]dth" + space + "*=" + space + "*dev[iİı]ce-w[iİı]dth")
	matched := []string{}
	for _, found := range meta.FindAllStringSubmatchIndex(document, -1) {
		attrs := document[found[2]:found[3]]
		first, _ := utf8.DecodeRuneInString(attrs)
		if attrs != "" && platformWord(first) {
			continue
		}
		for _, field := range name.FindAllStringIndex(attrs, -1) {
			before, _ := utf8.DecodeLastRuneInString(attrs[:field[0]])
			if field[0] == 0 || !platformWord(before) {
				matched = append(matched, document[found[0]:found[1]])
				break
			}
		}
	}
	if len(matched) != 1 {
		return false
	}
	for _, field := range width.FindAllStringIndex(matched[0], -1) {
		if platformBoundary(matched[0], field[0], field[1]) {
			return true
		}
	}
	return false
}

func platformLstat(path string) os.FileInfo {
	info, err := os.Lstat(path)
	require(err == nil, platformError(err))
	return info
}

func platformNativeHTML(root, verify, base string) {
	manifest := load(filepath.Join(root, "example.invalid/build.json"))
	native := get(manifest, "nativeMobile")
	script, scriptOK := get(native, "script").(string)
	style, styleOK := get(native, "stylesheet").(string)
	require(scriptOK && styleOK, "native mobile manifest is missing its script or stylesheet")
	styleTag := "<link rel=\"stylesheet\" href=\"/example.invalid/" + style + "\" data-kitty-netdata-mobile=\"stylesheet\">"
	scriptTag := "<script defer src=\"/example.invalid/" + script + "\" data-kitty-netdata-mobile=\"script\"></script>"
	managed := map[string]bool{}
	for _, name := range []string{"index.html", "v3/agent.html", "v3/index.html", "v3/local-agent.html"} {
		path := filepath.Join(root, name)
		info, err := os.Lstat(path)
		require(err == nil && info.Mode().IsRegular(), "native Netdata entrypoint is missing or unsafe: "+path)
		stat := info.Sys().(*syscall.Stat_t)
		require(stat.Uid == 0 && stat.Gid == 0, "native Netdata entrypoint is not root-owned: "+path)
		require(stat.Mode&07777 == 0644, "native Netdata entrypoint mode is not 0644: "+path)
		document := platformRead(path)
		require(platformResponsive(document), "native Netdata entrypoint has no unique responsive viewport: "+path)
		require(strings.Count(document, "<!-- arbuzas-native-mobile:start -->") == 1, "native Netdata entrypoint has no unique managed block: "+path)
		require(strings.Count(document, styleTag) == 1 && strings.Count(document, scriptTag) == 1, "native Netdata entrypoint does not reference the current mobile assets: "+path)
		managed[path] = true
	}
	reported := map[string]bool{}
	for _, line := range strings.Split(platformRead(verify), "\n") {
		fields := strings.FieldsFunc(line, platformWhitespace)
		if len(fields) > 0 {
			reported[fields[len(fields)-1]] = true
		}
	}
	unexpected, missing := map[string]bool{}, map[string]bool{}
	for name := range reported {
		if !managed[name] {
			unexpected[name] = true
		}
	}
	for name := range managed {
		if !reported[name] {
			missing[name] = true
		}
	}
	require(len(unexpected) == 0, "unexpected modified netdata-dashboard package files: "+py(platformSortedKeys(unexpected), true))
	require(len(missing) == 0, "dpkg did not report the managed native HTML changes: "+py(platformSortedKeys(missing), true))
	for _, path := range []string{"/", "/v3/agent.html", "/v3/", "/v3/local-agent.html"} {
		raw := platformFetch(base, path)
		require(utf8.Valid(raw), "invalid utf-8 sequence")
		served := string(raw)
		require(strings.Count(served, styleTag) == 1 && strings.Count(served, scriptTag) == 1, "Netdata did not serve the current native mobile assets at "+path)
	}
}

func platformContainsAll(document string, markers []string, prefix string) {
	for _, marker := range markers {
		require(strings.Contains(document, marker), prefix+": "+marker)
	}
}

func platformHeadersFetch(url string) (string, map[string]string) {
	headers, err := os.CreateTemp("", ".tmp")
	require(err == nil, platformError(err))
	path := headers.Name()
	defer os.Remove(path)
	require(headers.Close() == nil, "could not close dashboard headers file")
	result, ok := platformOutput("curl", "--disable", "-fsSL", "--max-time", "30", "-D", path, url)
	require(ok, "monitoring dashboard HTTP request failed")
	values := map[string]string{}
	for _, line := range strings.Split(platformRead(path), "\n") {
		if strings.HasPrefix(line, "HTTP/") {
			values = map[string]string{}
		} else if key, value, ok := strings.Cut(line, ":"); ok {
			key = strings.ToLower(key)
			if _, exists := values[key]; !exists {
				values[key] = strings.TrimSpace(value)
			}
		}
	}
	require(utf8.Valid(result), "invalid utf-8 sequence")
	return string(result), values
}

func platformDate(value string) float64 {
	for _, layout := range []string{"Mon, 02 Jan 2006 15:04:05 -0700", "02 Jan 2006 15:04:05 -0700", "Mon, 02 Jan 2006 15:04:05 GMT", "02 Jan 2006 15:04:05 GMT"} {
		if date, err := time.Parse(layout, value); err == nil {
			return float64(date.Unix())
		}
	}
	require(false, "invalid dashboard Expires header")
	return 0
}

func platformDashboard(root, url string) {
	info, err := os.Lstat(root)
	require(err == nil && info.IsDir(), "managed example.invalid dashboard directory is missing or unsafe")
	manifest := load(filepath.Join(root, "build.json"))
	require(get(manifest, "dashboard") == "example.invalid Operations", "unexpected example.invalid dashboard manifest name")
	require(get(manifest, "ui") == "arrow" && get(manifest, "api") == "netdata-v3", "example.invalid dashboard manifest is missing its UI or API contract")
	assets, ok := get(manifest, "assets").([]any)
	require(ok && len(assets) == 4, "example.invalid dashboard manifest must list four hashed assets")
	native, nativeOK := get(manifest, "nativeMobile").(map[string]any)
	_, scriptPresent := native["script"]
	_, stylePresent := native["stylesheet"]
	_, viewportPresent := native["viewport"]
	require(nativeOK && len(native) == 3 && scriptPresent && stylePresent && viewportPresent, "example.invalid dashboard manifest is missing its exact nativeMobile contract")
	scriptName, styleName := py(get(native, "script"), false), py(get(native, "stylesheet"), false)
	require(regexp.MustCompile("^native-mobile\\.[A-Z0-9]{8}\\.js$").MatchString(scriptName), "native Netdata mobile JavaScript is not safely content-hashed")
	require(regexp.MustCompile("^native-mobile\\.[A-Z0-9]{8}\\.css$").MatchString(styleName), "native Netdata mobile stylesheet is not safely content-hashed")
	require(get(native, "viewport") == "width=device-width, initial-scale=1, viewport-fit=cover", "native Netdata mobile viewport is unexpected")
	require(contains(assets, scriptName) && contains(assets, styleName), "native Netdata mobile assets are absent from the manifest asset list")
	names, expected := []string{}, map[string]bool{}
	for _, value := range assets {
		name := text(value)
		names = append(names, name)
		expected[name] = true
	}
	require(len(expected) == len(names), "example.invalid dashboard manifest repeats an asset")
	expected["index.html"], expected["build.json"] = true, true
	children, err := os.ReadDir(root)
	require(err == nil, platformError(err))
	actual := map[string]bool{}
	for _, child := range children {
		info := platformLstat(filepath.Join(root, child.Name()))
		require(info.Mode().IsRegular(), "dashboard directory contains a symlink or non-file entry")
		actual[child.Name()] = true
	}
	missing := map[string]bool{}
	for name := range expected {
		if !actual[name] {
			missing[name] = true
		}
	}
	require(len(missing) == 0, "example.invalid dashboard is missing current files: "+py(platformSortedKeys(missing), true))
	safe := regexp.MustCompile("^(?:app|native-mobile)\\.[A-Z0-9]{8}\\.(?:js|css)$")
	invalid := map[string]bool{}
	for name := range actual {
		if !expected[name] && !safe.MatchString(name) {
			invalid[name] = true
		}
	}
	require(len(invalid) == 0, "dashboard contains invalid retained assets: "+py(platformSortedKeys(invalid), true))
	paths := []string{root}
	for _, child := range children {
		paths = append(paths, filepath.Join(root, child.Name()))
	}
	for _, path := range paths {
		info := platformLstat(path)
		stat := info.Sys().(*syscall.Stat_t)
		require(stat.Uid == 0, "dashboard path is not root-owned: "+path)
		typeName, modeName, mode := "file", "0644", uint32(0644)
		if info.IsDir() {
			typeName, modeName, mode = "directory", "0755", 0755
		}
		require(uint32(stat.Mode)&07777 == mode, "dashboard "+typeName+" mode is not "+modeName+": "+path)
		require(info.Mode()&os.ModeSymlink == 0, "dashboard path must not be a symlink: "+path)
	}
	index := platformRead(filepath.Join(root, "index.html"))
	require(strings.Contains(index, "example.invalid Operations") && strings.Contains(index, "data-dashboard-build="), "example.invalid dashboard index is missing its visible title or build marker")
	for _, name := range names {
		require(!strings.HasPrefix(name, "app.") || strings.Contains(index, "./"+name), "dashboard index does not reference "+name)
		require(safe.MatchString(name), "unsafe dashboard asset name: "+name)
	}
	appScript, appStyle := "", ""
	for _, name := range names {
		if strings.HasPrefix(name, "app.") && strings.HasSuffix(name, ".js") && appScript == "" {
			appScript = name
		}
		if strings.HasPrefix(name, "app.") && strings.HasSuffix(name, ".css") && appStyle == "" {
			appStyle = name
		}
	}
	require(appScript != "" && appStyle != "", "dashboard manifest is missing its app JavaScript or CSS")
	platformContainsAll(platformRead(filepath.Join(root, appScript)), []string{"netdataDashboardUi", "/api/v3/data?contexts=system.cpu", "/api/v3/data?contexts=cgroup.cpu", "Containers by memory", "Core control plane"}, "dashboard JavaScript is missing marker")
	style := platformRead(filepath.Join(root, appStyle))
	require(strings.Contains(style, ".summary-grid") && strings.Contains(style, "@media(max-width:720px)"), "dashboard stylesheet is missing desktop or phone layout rules")
	platformContainsAll(platformRead(filepath.Join(root, scriptName)), []string{"#main > [data-testid=\"collapsible\"]", "[data-testid=\"sidebar-tabs\"]", "[data-testid=\"sidebarHeader-icon\"]", "requestAnimationFrame", "MutationObserver", "kittyNetdataMobileShim"}, "native Netdata mobile JavaScript is missing marker")
	platformContainsAll(platformRead(filepath.Join(root, styleName)), []string{"@media(max-width:700px)", "[data-testid=dashboard-list]", "[data-menuid]", "scroll-snap-type:x mandatory", "[data-testid=chart][data-chartid]"}, "native Netdata mobile stylesheet is missing marker")
	served, headers := platformHeadersFetch(url)
	require(strings.Contains(served, "example.invalid Operations"), "Netdata did not serve the managed example.invalid dashboard")
	if strings.EqualFold(strings.TrimSpace(headers["cache-control"]), "public") {
		expires := headers["expires"]
		require(strings.TrimSpace(expires) != "", "cacheable dashboard index is missing an Expires header")
		seconds := platformDate(expires) - platformNow()
		require(seconds >= 82000 && seconds <= 88000, fmt.Sprintf("unexpected dashboard index cache lifetime: %.0f seconds", seconds))
	}
	for _, name := range names {
		require(len(platformFetch(url, name)) > 0, "Netdata served an empty dashboard asset: "+name)
	}
}

func platformCharts(infoURL, chartsURL, containers string) {
	info := platformFetchJSON(infoURL, "")
	labels := get(info, "host_labels")
	hostname := get(labels, "_hostname")
	require(hostname == "example.invalid", "unexpected Netdata hostname: "+py(hostname, true))
	missing := []string{}
	for _, pair := range [][2]string{{"environment", "production"}, {"role", "application-host"}, {"stack", "example.invalid"}, {"access", "tailscale-private"}} {
		if get(labels, pair[0]) != pair[1] {
			missing = append(missing, py(pair[0], true)+": "+py(pair[1], true))
		}
	}
	require(len(missing) == 0, "missing expected Netdata host labels: {"+strings.Join(missing, ", ")+"}")
	containerNames := []string{}
	for _, name := range strings.Split(containers, ",") {
		if name != "" {
			containerNames = append(containerNames, name)
		}
	}
	require(len(containerNames) > 0, "no running example.invalid containers were available for Netdata validation")
	services := []string{}
	for _, name := range []string{"containerd", "docker", "netdata", "ssh", "tailscaled"} {
		services = append(services, "systemdunits_kitty-gration-core.unit_"+name+"_service_state")
	}
	deadline := time.Now().Add(90 * time.Second)
	var retained any
	missingChecks, missingContainers, missingServices := []string{}, []string{}, []string{}
	for time.Now().Before(deadline) {
		retained = platformFetchJSON(chartsURL, "")
		charts, ok := get(retained, "charts").(map[string]any)
		require(ok, "invalid Netdata charts object")
		descriptors := []string{}
		for _, key := range platformSortedKeys(keys(charts)) {
			id := key.(string)
			parts := []string{id}
			for _, name := range []string{"name", "family", "context", "title", "type"} {
				parts = append(parts, py(defaultValue(charts[id], name, ""), false))
			}
			descriptors = append(descriptors, strings.ToLower(strings.Join(parts, " ")))
		}
		has := func(matches func(string) bool) bool {
			for _, descriptor := range descriptors {
				if matches(descriptor) {
					return true
				}
			}
			return false
		}
		missingContainers = []string{}
		for _, name := range containerNames {
			if _, exists := charts["cgroup_"+name+".cpu"]; !exists {
				missingContainers = append(missingContainers, name)
			}
		}
		missingServices = []string{}
		for _, name := range services {
			if _, exists := charts[name]; !exists {
				missingServices = append(missingServices, name)
			}
		}
		sort.Strings(missingServices)
		checks := []struct {
			name string
			pass bool
		}{
			{"cpu", has(func(value string) bool {
				return strings.Contains(value, "system.cpu") || strings.Contains(value, "cpu utilization")
			})},
			{"memory", has(func(value string) bool {
				return strings.Contains(value, "system.ram") || strings.Contains(value, "ram utilization")
			})},
			{"filesystem", has(func(value string) bool {
				return strings.Contains(value, "disk_space") || strings.Contains(value, "disk space")
			})},
			{"disk_io", has(func(value string) bool {
				return strings.HasPrefix(value, "disk.") || strings.Contains(value, "disk i/o") || strings.Contains(value, "disk throughput")
			})},
			{"containers", len(missingContainers) == 0}, {"core_services", len(missingServices) == 0},
		}
		missingChecks = []string{}
		for _, check := range checks {
			if !check.pass {
				missingChecks = append(missingChecks, check.name)
			}
		}
		if len(missingChecks) == 0 {
			break
		}
		time.Sleep(5 * time.Second)
	}
	if len(missingChecks) > 0 {
		message := "missing expected Netdata charts: " + strings.Join(missingChecks, ", ")
		if len(missingContainers) > 0 {
			message += "\nmissing example.invalid container CPU charts: " + strings.Join(missingContainers, ", ")
		}
		if len(missingServices) > 0 {
			message += "\nmissing core service charts: " + strings.Join(missingServices, ", ")
		}
		if charts, ok := get(retained, "charts").(map[string]any); ok && len(charts) > 0 {
			names := platformSortedKeys(keys(charts))
			if len(names) > 80 {
				names = names[:80]
			}
			rendered := []string{}
			for _, name := range names {
				rendered = append(rendered, name.(string))
			}
			message += "\n" + strings.Join(rendered, "\n")
		}
		require(false, message)
	}
	charts, ok := get(retained, "charts").(map[string]any)
	require(ok, "invalid Netdata charts object")
	docker, sensors := []string{}, []string{}
	for _, key := range platformSortedKeys(keys(charts)) {
		id := key.(string)
		value := defaultValue(charts[id], "context", "")
		context := py(value, false)
		if strings.HasPrefix(id, "docker.") || strings.HasPrefix(context, "docker.") {
			docker = append(docker, id)
		}
		if strings.Contains(strings.ToLower(id), "temperature") || strings.Contains(strings.ToLower(id), "fan") || strings.Contains(strings.ToLower(context), "temperature") || strings.Contains(strings.ToLower(context), "fan") {
			sensors = append(sensors, id)
		}
	}
	if len(docker) > 20 {
		docker = docker[:20]
	}
	require(len(docker) == 0, "unexpected Docker charts still enabled: "+strings.Join(docker, ", "))
	if len(sensors) == 0 {
		fmt.Println("optional hardware sensor charts unavailable on this VPS")
	} else {
		if len(sensors) > 20 {
			sensors = sensors[:20]
		}
		fmt.Println("optional hardware sensor charts: " + strings.Join(sensors, ", "))
	}
}

func runPlatform(args []string) bool {
	if len(args) == 0 {
		return false
	}
	switch args[0] {
	case "memory-report":
		if len(args) != 2 {
			return false
		}
		platformMemory(load(args[1]))
	case "netdata-api":
		if len(args) != 2 {
			return false
		}
		platformAPI(args[1])
	case "netdata-route":
		if len(args) != 3 {
			return false
		}
		platformRoute(load(args[1]), platformTailscaleStatus(), args[2])
	case "netdata-route-state", "netdata-route-previous":
		if len(args) != 3 {
			return false
		}
		fmt.Println(platformRouteState(load(args[1]), platformTailscaleStatus(), args[2], args[0] == "netdata-route-previous"))
	case "netdata-route-post":
		if len(args) != 4 {
			return false
		}
		before, after, status := load(args[1]), load(args[2]), platformTailscaleStatus()
		require(platformDNSName(status, false) != "", "missing Tailscale DNS name for Netdata HTTPS")
		require(platformRouteState(after, status, args[3], false) == "exact", "unexpected Netdata Serve route")
		require(equal(platformWithoutRoute(before, args[3]), platformWithoutRoute(after, args[3])), "unrelated Tailscale Serve routes changed while adding Netdata")
	case "tailnet-self-name":
		if len(args) != 1 {
			return false
		}
		name := platformDNSName(platformTailscaleStatus(), true)
		require(name != "", "missing example.invalid Tailscale DNS name")
		fmt.Println(name)
	case "netdata-native":
		if len(args) != 4 {
			return false
		}
		platformNativeHTML(args[1], args[2], args[3])
	case "netdata-dashboard":
		if len(args) != 3 {
			return false
		}
		platformDashboard(args[1], args[2])
	case "netdata-charts":
		if len(args) != 4 {
			return false
		}
		platformCharts(args[1], args[2], args[3])
	default:
		return false
	}
	return true
}
