package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"unicode/utf8"
)

func environmentMap(v any) map[string]string {
	result := map[string]string{}
	if entries, ok := get(v, "Config", "Env").([]any); ok {
		for _, item := range entries {
			if value, ok := item.(string); ok {
				if key, value, found := strings.Cut(value, "="); found {
					result[key] = value
				}
			}
		}
	}
	return result
}
func arrayContains(v any, value any) bool {
	a, ok := v.([]any)
	if !ok {
		return false
	}
	for _, item := range a {
		if equal(item, value) {
			return true
		}
	}
	return false
}
func validateContainer(source string) {
	env := loadEnv()
	require(env["LOCAL_PANEL_PORT"] == "12053" && env["PUBLIC_VLESS_PORT"] == "8443", "canonical_port_value_mismatch")
	address, found := env["PUBLIC_VLESS_ADDRESS"]
	if !found {
		address = "192.0.2.1"
	}
	require(matches(`^(?:[0-9]{1,3}\.){3}[0-9]{1,3}$`, address), "canonical_public_address_invalid")
	v := inspect()
	for _, key := range []string{"State", "Config", "HostConfig", "NetworkSettings"} {
		_, ok := get(v, key).(map[string]any)
		require(ok, "container_inspect_incomplete")
	}
	require(equal(get(v, "State", "Running"), true), "container_not_running")
	require(equal(get(v, "Config", "Labels", "com.docker.compose.project"), "tiny-vless"), "container_project_mismatch")
	require(equal(get(v, "Config", "Labels", "com.docker.compose.service"), "3xui"), "container_service_mismatch")
	require(equal(get(v, "Config", "Image"), imageReference(source)), "container_image_mismatch")
	host := get(v, "HostConfig")
	require(equal(get(host, "NanoCpus"), json.Number("1500000000")), "container_cpu_limit_mismatch")
	require(equal(get(host, "Memory"), json.Number("1073741824")) && equal(get(host, "MemorySwap"), json.Number("1073741824")), "container_memory_limit_mismatch")
	require(equal(get(host, "PidsLimit"), json.Number("256")) && equal(get(host, "CpusetCpus"), "0-1"), "container_process_limit_mismatch")
	require(arrayContains(get(host, "CapAdd"), "NET_ADMIN") && arrayContains(get(host, "CapAdd"), "NET_RAW"), "container_capability_mismatch")
	require(arrayContains(get(host, "SecurityOpt"), "no-new-privileges:true"), "container_security_option_mismatch")
	networks, ok := get(v, "NetworkSettings", "Networks").(map[string]any)
	require(ok && len(networks) == 1, "container_network_mismatch")
	for _, network := range networks {
		require(equal(get(network, "IPAddress"), "192.0.2.1"), "container_fixed_ip_mismatch")
	}
	for _, mount := range []struct{ dest, source, label string }{{"/etc/x-ui", "/opt/tiny-vless/db", "container_database_mount_mismatch"}, {"/root/cert", certPath, "container_certificate_mount_mismatch"}} {
		var item any
		if entries, ok := get(v, "Mounts").([]any); ok {
			for _, entry := range entries {
				if equal(get(entry, "Destination"), mount.dest) {
					item = entry
					break
				}
			}
		}
		require(item != nil, mount.label)
		actual, err1 := canonical(asString(get(item, "Source")))
		expected, err2 := canonical(mount.source)
		require(equal(get(item, "RW"), true) && err1 == nil && err2 == nil && actual == expected, mount.label)
	}
	expected := map[string][2]string{"2053/tcp": {"127.0.0.1", "12053"}, "2096/tcp": {"127.0.0.1", "12096"}, "8443/tcp": {"0.0.0.0", "8443"}, "8446/tcp": {"0.0.0.0", "8446"}, "18448/tcp": {address, "18448"}, "8447/udp": {"0.0.0.0", "8447"}, "51820/udp": {"0.0.0.0", "51820"}}
	bindings, ok := get(host, "PortBindings").(map[string]any)
	require(ok && len(bindings) == len(expected), "container_port_binding_mismatch")
	for port, pair := range expected {
		entries, ok := bindings[port].([]any)
		require(ok, "container_port_binding_mismatch")
		var normalized [][2]string
		for _, entry := range entries {
			if _, ok := entry.(map[string]any); !ok {
				continue
			}
			hostIP := asString(get(entry, "HostIp"))
			if hostIP == "" {
				hostIP = "0.0.0.0"
			}
			normalized = append(normalized, [2]string{hostIP, asString(get(entry, "HostPort"))})
		}
		require(len(normalized) == 1 && normalized[0] == pair, "container_port_binding_mismatch")
	}
	live := environmentMap(v)
	for _, name := range []string{"XUI_INIT_WEB_BASE_PATH", "XUI_WEB_BASE_PATH", "XUI_USERNAME", "XUI_PASSWORD", "XUI_API_TOKEN"} {
		actual, found := live[name]
		expected, present := env[name]
		require(found == present && actual == expected, "container_environment_mismatch")
	}
}
func validateManaged(source string) map[string]string {
	hashes := map[string]string{}
	for index, f := range managedFiles(source) {
		require(regular(f.dest), "managed_file_missing")
		raw := managedContents(source, f)
		require(bytes.Equal(read(f.dest), raw), "managed_file_drift")
		m := metadata(f.dest)
		require(uint32(m.Mode)&07777 == f.mode && m.Uid == 0 && m.Gid == 0, "managed_file_mode_mismatch")
		hashes[fmt.Sprintf("managed_%d_sha256", index+1)] = hash(raw)
	}
	return hashes
}
func listeners(port uint16) {
	env := loadEnv()
	address, found := env["PUBLIC_VLESS_ADDRESS"]
	if !found {
		address = "192.0.2.1"
	}
	tcp := output("ss", "-H", "-lnt")
	for _, value := range []string{"127.0.0.1:12053", "127.0.0.1:12096", "0.0.0.0:8443", "0.0.0.0:8446", address + ":18448", fmt.Sprintf("%s:%d", address, port)} {
		require(strings.Contains(tcp, value), "tcp_listener_mismatch")
	}
	udp := output("ss", "-H", "-lun")
	observed := map[uint64]bool{}
	for _, line := range lines(udp) {
		cols := strings.Fields(line)
		if len(cols) < 5 {
			continue
		}
		value := cols[len(cols)-2]
		i := strings.LastIndexByte(value, ':')
		if i < 0 {
			continue
		}
		p := strings.TrimPrefix(value[i+1:], "+")
		if !matches(`^[0-9]+$`, p) {
			continue
		}
		number, err := strconv.ParseUint(p, 10, 16)
		if err == nil {
			observed[number] = true
		}
	}
	require(observed[8447] && observed[51820], "udp_listener_mismatch")
	require(!observed[8444] && !observed[8445], "retired_vpn_listener_present")
	require(!observed[443], "standard_hysteria_listener_present")
}
func subscriptionRoute() (string, string) {
	c := connection(dbPath, true)
	defer c.Close()
	settings := map[string]string{}
	for _, row := range queryRows(c.Query("SELECT CASE WHEN 1 THEN key END, CASE WHEN 1 THEN value END FROM settings")) {
		settings[sqlText(row[0])] = sqlText(row[1])
	}
	route := "/" + strings.Trim(settings["subPath"], "/") + "/"
	require(route != "//" && matches(`^/[0-9A-Za-z._~/-]+/$`, route), "subscription_route_invalid")
	id := strings.TrimSpace(text(legacyID))
	require(matches(`^(?:[0-9a-z]{16}|[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12})$`, id), "subscription_identity_invalid")
	return route, id
}

const rustWhitespace = `[\t-\r \x{85}\p{Z}]`

// Preserve the seven Unicode16 digit ranges absent from Go's Unicode15.
const rustDecimal = `[\p{Nd}\x{10d40}-\x{10d49}\x{116d0}-\x{116e3}\x{11bf0}-\x{11bf9}\x{16130}-\x{16139}\x{16d70}-\x{16d79}\x{1ccf0}-\x{1ccf9}\x{1e5f1}-\x{1e5fa}]`

func validateNginx(requested uint16) uint16 {
	env := loadEnv()
	address, found := env["PUBLIC_VLESS_ADDRESS"]
	if !found {
		address = "192.0.2.1"
	}
	require(regular(nginxSite), "nginx_site_missing")
	rendered := text(nginxSite)
	pattern := regexp.MustCompile(`(?m)^` + rustWhitespace + `*listen` + rustWhitespace + `+` + regexp.QuoteMeta(address) + `:(` + rustDecimal + `+)` + rustWhitespace + `+default_server;`)
	captures := pattern.FindStringSubmatch(rendered)
	require(len(captures) > 1, "nginx_listener_not_detected")
	port, err := strconv.ParseUint(captures[1], 10, 16)
	require(err == nil && port > 0, "nginx_listener_not_detected")
	require(uint16(port) == requested, "nginx_listener_port_mismatch")
	cap, id := strings.TrimSpace(text(capability)), strings.TrimSpace(text(legacyID))
	require(cap != "" && id != "", "canonical_secret_empty")
	require(strings.Contains(rendered, cap) && strings.Contains(rendered, id) && !strings.Contains(rendered, "__"), "nginx_rendered_config_mismatch")
	require(uint32(metadata(nginxSite).Mode)&07777 == 0600, "nginx_site_mode_mismatch")
	a, ea := canonical(nginxEnabled)
	b, eb := canonical(nginxSite)
	require(isSymlink(nginxEnabled) && ea == nil && eb == nil && a == b, "nginx_site_not_enabled")
	require(succeeds("nginx", "-t"), "nginx_config_invalid")
	require(succeeds("systemctl", "is-active", "--quiet", "nginx.service"), "nginx_inactive")
	properties := output("systemctl", "show", "nginx.service", "--property=CPUQuotaPerSecUSec", "--property=MemoryHigh", "--property=MemoryMax", "--property=TasksMax")
	values := map[string]string{}
	for _, line := range lines(properties) {
		if key, value, found := strings.Cut(line, "="); found {
			values[key] = value
		}
	}
	require(values["CPUQuotaPerSecUSec"] == "100ms" || values["CPUQuotaPerSecUSec"] == "100000us", "nginx_cpu_limit_mismatch")
	require((values["MemoryHigh"] == "33554432" || values["MemoryHigh"] == "32M") && (values["MemoryMax"] == "67108864" || values["MemoryMax"] == "64M"), "nginx_memory_limit_mismatch")
	require(values["TasksMax"] == "32", "nginx_task_limit_mismatch")
	validateResponse(address, uint16(port))
	return uint16(port)
}
func validateFirewall() {
	require(succeeds("iptables", "-w", "-C", "DOCKER-USER", "-j", "TINYVLESS-FILTER"), "firewall_jump_missing")
	count := 0
	for _, line := range lines(output("iptables", "-w", "-S", "DOCKER-USER")) {
		if line == "-A DOCKER-USER -j TINYVLESS-FILTER" {
			count++
		}
	}
	require(count == 1, "firewall_jump_count_mismatch")
	require(succeeds("iptables", "-w", "-C", "TINYVLESS-FILTER", "-s", "192.0.2.1/32", "-p", "tcp", "-m", "multiport", "--dports", "25,465,587", "-j", "REJECT", "--reject-with", "tcp-reset"), "firewall_mail_block_missing")
	for _, destination := range reserved {
		require(succeeds("iptables", "-w", "-C", "TINYVLESS-FILTER", "-s", "192.0.2.1/32", "-d", destination, "-j", "REJECT"), "firewall_reserved_block_missing")
	}
	last := ""
	for _, line := range lines(output("iptables", "-w", "-S", "TINYVLESS-FILTER")) {
		if strings.TrimSpace(line) != "" {
			last = line
		}
	}
	require(last == "-A TINYVLESS-FILTER -j RETURN", "firewall_return_missing")
}
func resolveVeth() string {
	pid, ok := intNumber(get(inspect(), "State", "Pid"))
	require(ok && pid > 0, "container_pid_invalid")
	iflink := strings.TrimSpace(output("docker", "exec", container, "sh", "-c", "cat /sys/class/net/eth0/iflink"))
	require(matches(`^[0-9]+$`, iflink), "container_iflink_invalid")
	entries, err := os.ReadDir("/sys/class/net")
	checked(err)
	var found []string
	for _, entry := range entries {
		raw, err := os.ReadFile(filepath.Join("/sys/class/net", entry.Name(), "ifindex"))
		if err == nil && utf8.Valid(raw) && strings.TrimSpace(string(raw)) == iflink {
			found = append(found, entry.Name())
		}
	}
	require(len(found) == 1, "container_veth_not_found")
	iface := found[0]
	require(iface != "" && iface != "eth0" && iface != "tailscale0" && iface != "lo" && iface != "ifb-tinyvless" && matches(`^[A-Za-z0-9_.-]+$`, iface), "container_veth_unsafe")
	return iface
}
func tbfExpected(raw string) bool {
	for _, line := range lines(strings.ToLower(raw)) {
		line = strings.Join(strings.Fields(line), " ")
		if strings.Contains(line, "qdisc tbf") && strings.Contains(" "+line+" ", " root ") && strings.Contains(line, "rate 100mbit") && strings.Contains(line, "burst 2mb") && strings.Contains(line, "lat 50ms") {
			return true
		}
	}
	return false
}
func filterExpected(raw string) bool {
	var v any
	code := attempt(func() { v = decode([]byte(raw), "invalid") })
	if code != "" {
		return false
	}
	a, ok := v.([]any)
	if !ok || len(a) != 2 {
		return false
	}
	var detailed []any
	for _, item := range a {
		if _, ok := item.(map[string]any); !ok {
			return false
		}
		if !equal(get(item, "protocol"), "all") || !equal(get(item, "pref"), json.Number("1")) || !equal(get(item, "kind"), "matchall") || !equal(get(item, "chain"), json.Number("0")) {
			return false
		}
		if _, ok := get(item, "options").(map[string]any); ok {
			detailed = append(detailed, item)
		}
	}
	if len(detailed) != 1 {
		return false
	}
	actions, ok := get(detailed[0], "options", "actions").([]any)
	if !ok || len(actions) != 1 {
		return false
	}
	item := actions[0]
	if _, ok := item.(map[string]any); !ok {
		return false
	}
	return equal(get(item, "order"), json.Number("1")) && equal(get(item, "kind"), "mirred") && equal(get(item, "mirred_action"), "redirect") && equal(get(item, "direction"), "egress") && equal(get(item, "to_dev"), "ifb-tinyvless") && equal(get(item, "control_action", "type"), "stolen")
}
func timerUnscheduled(value string) bool {
	pattern := regexp.MustCompile(`(?i)n/a` + rustWhitespace + `+n/a`)
	for _, span := range pattern.FindAllStringIndex(value, -1) {
		left, right := true, true
		if span[0] > 0 {
			r, _ := utf8.DecodeLastRuneInString(value[:span[0]])
			left = !rustWord(r)
		}
		if span[1] < len(value) {
			r, _ := utf8.DecodeRuneInString(value[span[1]:])
			right = !rustWord(r)
		}
		if left && right {
			return true
		}
	}
	return false
}
func validateRate() {
	iface := resolveVeth()
	qdisc := output("tc", "qdisc", "show", "dev", iface)
	require(tbfExpected(qdisc) && strings.Contains(strings.ToLower(qdisc), "qdisc ingress ffff:"), "rate_limit_host_qdisc_mismatch")
	require(filterExpected(output("tc", "-j", "filter", "show", "dev", iface, "parent", "ffff:")), "rate_limit_redirect_missing")
	require(tbfExpected(output("tc", "qdisc", "show", "dev", "ifb-tinyvless")), "rate_limit_ifb_qdisc_mismatch")
	require(succeeds("ip", "link", "show", "dev", "ifb-tinyvless"), "rate_limit_ifb_missing")
	require(succeeds("systemctl", "is-enabled", "--quiet", units[2]) && succeeds("systemctl", "is-active", "--quiet", units[2]), "rate_limit_timer_inactive")
	timers := strings.TrimSpace(output("systemctl", "list-timers", "--all", "--no-legend", "--no-pager", units[2]))
	require(timers != "" && !strings.HasPrefix(timers, "- -") && !timerUnscheduled(timers), "rate_limit_timer_unscheduled")
}

type flattened struct {
	path  string
	value any
}

func flatten(v any, path string, out *[]flattened) {
	switch x := v.(type) {
	case map[string]any:
		for _, key := range sortedKeys(x) {
			flatten(x[key], path+"/"+key, out)
		}
	case []any:
		for i, item := range x {
			flatten(item, path+"/"+strconv.Itoa(i), out)
		}
	default:
		*out = append(*out, flattened{path, v})
	}
}
func validateTailscale() {
	v := decode([]byte(output("tailscale", "serve", "status", "--json")), "tailscale_status_invalid")
	var rows []flattened
	flatten(v, "", &rows)
	target := func(exposed, port int) bool {
		for _, row := range rows {
			if strings.Contains(row.path, fmt.Sprintf(":%d", exposed)) {
				if s, ok := row.value.(string); ok && strings.Contains(s, fmt.Sprintf("127.0.0.1:%d", port)) {
					return true
				}
			}
		}
		return false
	}
	require(target(10000, 12053) && target(443, 12096), "tailscale_target_route_missing")
	serialized := string(jsonBytes(v))
	for _, port := range []int{19999, 24680, 29096} {
		require(strings.Contains(serialized, fmt.Sprintf(":%d", port)), "tailscale_non_target_route_missing")
	}
	funnel := false
	for _, row := range rows {
		if strings.Contains(strings.ToLower(row.path), "allowfunnel") && (strings.Contains(row.path, ":443") || equal(row.value, true)) {
			funnel = true
		}
	}
	require(funnel, "tailscale_funnel_not_enabled")
}

type validation struct {
	counts map[string]int64
	hashes map[string]string
	port   *uint16
}

func validateComponent(source, level string, requested uint16) validation {
	validateSource(source)
	canonicalReady()
	require(linksValid(), "compatibility_links_invalid")
	v := validation{counts: validateDatabase(), hashes: validateManaged(source)}
	validateContainer(source)
	if level == "standard" || level == "full" {
		port := validateNginx(requested)
		listeners(port)
		validateFirewall()
		validateRate()
		v.port = ptr(port)
	}
	if level == "full" {
		validateTailscale()
	}
	return v
}
