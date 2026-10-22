package main

import (
	"fmt"
	"math"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"syscall"
	"unicode"
	"unicode/utf8"
)

func mounts(container any) any {
	out := map[string]any{}
	for _, m := range items(defaultValue(container, "Mounts", []any{})) {
		out[text(get(m, "Destination"))] = []any{get(m, "Source"), get(m, "RW")}
	}
	return out
}
func bounded(container any, user string, pids uint64, expectedTmpfs map[string]any, memory, cpu uint64) {
	host, config := get(container, "HostConfig"), get(container, "Config")
	require(strictEqual(get(config, "User"), user), fmt.Sprintf("%s runs as %s", py(get(get(config, "Labels"), "com.docker.compose.service"), false), py(get(config, "User"), true)))
	require(strictEqual(get(host, "ReadonlyRootfs"), true) && strictEqual(get(host, "Privileged"), false), "container root filesystem or privilege policy is unsafe")
	objectEqual(get(host, "CapDrop"), []any{"ALL"}, "container capability policy is unsafe")
	require(contains(get(host, "SecurityOpt"), "no-new-privileges:true"), "container no-new-privileges policy is missing: "+py(get(host, "SecurityOpt"), true))
	require(equal(get(host, "PidsLimit"), pids), fmt.Sprintf("container process limit is %s, expected %d", py(get(host, "PidsLimit"), true), pids))
	log := get(host, "LogConfig")
	require(strictEqual(get(log, "Type"), "local") && equal(get(log, "Config"), map[string]any{"max-file": "3", "max-size": "10m"}), "container logging is not bounded: "+py(log, true))
	tmpfs := get(host, "Tmpfs")
	if !truth(tmpfs) {
		tmpfs = map[string]any{}
	}
	require(setEqual(keys(tmpfs), keys(expectedTmpfs)), "container tmpfs targets differ from expected")
	for target, value := range entries(tmpfs) {
		options := text(value)
		parts := set(strings.Split(options, ",")...)
		require(parts["rw"] && parts["noexec"] && parts["nosuid"] && parts["nodev"], fmt.Sprintf("unsafe tmpfs options for %s: %s", target, py(options, true)))
		sizes := []string{}
		for part := range parts {
			if strings.HasPrefix(part, "size=") {
				sizes = append(sizes, part[5:])
			}
		}
		var n uint64
		ok := false
		if len(sizes) == 1 && sizes[0] != "" {
			s := sizes[0]
			factor := uint64(1)
			switch strings.ToLower(s[len(s)-1:]) {
			case "k":
				factor = 1024
				s = s[:len(s)-1]
			case "m":
				factor = 1024 * 1024
				s = s[:len(s)-1]
			case "g":
				factor = 1024 * 1024 * 1024
				s = s[:len(s)-1]
			}
			var e error
			n, e = strconv.ParseUint(strings.TrimSpace(s), 10, 64)
			ok = e == nil && n <= math.MaxUint64/factor
			n *= factor
		}
		want, _ := uintValue(expectedTmpfs[target])
		require(len(sizes) == 1 && ok && n == want, fmt.Sprintf("unsafe tmpfs size for %s: %s", target, py(options, true)))
	}
	if memory > 0 {
		for _, row := range [][2]string{{"Memory", "memory"}, {"MemorySwap", "memory plus swap"}} {
			require(equal(get(host, row[0]), memory), fmt.Sprintf("container %s limit is %s, expected %d", row[1], py(get(host, row[0]), true), memory))
		}
	}
	if cpu > 0 {
		require(equal(get(host, "NanoCpus"), cpu), fmt.Sprintf("container CPU limit is %s, expected %d", py(get(host, "NanoCpus"), true), cpu))
	}
}

const unsetAnalyzer = "CHAT_ID PHONE PASSWORD SESSION_FILE API_ID API_ID_FILE API_HASH API_HASH_FILE GOOGLE_API_KEY GOOGLE_API_KEY_FILE MODEL_API_KEY MODEL_API_KEY_FILE MODEL_PROVIDER MODEL_BASE_URL MODEL_NAME MODEL_TIMEOUT GOOGLE_MODEL_AUTO GOOGLE_MODELS_URL GOOGLE_MODEL_POLICY MODEL_NATIVE_OLLAMA MODEL_CALL_DELAY RETRY_BASE_DELAY RETRY_MAX_DELAY DRY_RUN PROCESS_START PROCESS_END POLL_INTERVAL PROCESS_INTERVAL COLLECTION_PAGE_SIZE BATCH_LIMIT MAX_MESSAGE_AGE MIN_CONFIDENCE"

func publicContainer(payload any, service, tunnelName, network string) {
	require(service == "train_bot" || service == "satiksme_bot", "unsupported public application")
	containers := map[string]any{}
	for _, v := range items(payload) {
		containers[text(get(get(get(v, "Config"), "Labels"), "com.docker.compose.service"))] = v
	}
	app, aok := containers[service]
	tunnel, tok := containers[tunnelName]
	require(aok && tok, "missing inspected containers")
	train := service == "train_bot"
	tmp := uint64(16777216)
	run := "/srv/satiksme-bot/run"
	memory, cpu := uint64(0), uint64(0)
	if train {
		tmp = 33554432
		run = "/srv/train-bot/run"
		memory = 536870912
		cpu = 1000000000
	}
	bounded(app, "1001:1001", 128, map[string]any{"/tmp": tmp, run: uint64(8388608)}, memory, cpu)
	bounded(tunnel, "501:50", 64, map[string]any{"/tmp": uint64(8388608)}, 0, 0)
	if analyzer, ok := containers["satiksme_analyzer"]; ok {
		bounded(analyzer, "0:0", 128, map[string]any{"/tmp": uint64(16777216)}, 0, 0)
		require(strictEqual(get(get(analyzer, "HostConfig"), "CapAdd"), []any{"DAC_READ_SEARCH"}), "private analyzer has unexpected read capability policy")
		require(setEqual(keys(get(get(analyzer, "NetworkSettings"), "Networks")), set("arbuzas_satiksme_analyzer_egress")), "private analyzer shares a public application network")
		noPorts(get(get(analyzer, "NetworkSettings"), "Ports"), "private analyzer publishes host ports")
		analyzerMounts := map[string]any{"/srv/satiksme-chat-analyzer/state": []any{"/srv/example.invalid/satiksme-chat-analyzer/state", true}, "/srv/satiksme-bot/data/catalog/generated": []any{"/srv/example.invalid/satiksme-bot/data/catalog/generated", false}, "/etc/example.invalid/env/satiksme-chat-analyzer.env": []any{"/etc/example.invalid/env/satiksme-chat-analyzer.env", false}, "/etc/example.invalid/secrets/satiksme-chat-analyzer": []any{"/etc/example.invalid/secrets/satiksme-chat-analyzer", false}, "/etc/example.invalid/secrets/satiksme-bot-spacetime.key": []any{"/etc/example.invalid/secrets/satiksme-bot-spacetime.key", false}}
		if strictEqual(get(get(analyzer, "Config"), "Image"), housekeeperRuntime) {
			programs := items(get(mounts(analyzer), "/usr/local/bin"))
			require(len(programs) == 2, "private analyzer executable bind is missing")
			source, ok := programs[0].(string)
			require(ok && filepath.Clean(source) == source && regex(`^/etc/example.invalid/releases/[A-Za-z0-9._-]+/generated/artifacts/satiksme_bot$`).MatchString(source), "private analyzer executable bind has an unsafe source")
			analyzerMounts["/usr/local/bin"] = []any{source, false}
			analyzerMounts["/etc/ssl/certs/ca-certificates.crt"] = []any{source + "/ca-certificates.crt", false}
			require(strictEqual(get(mounts(app), "/usr/local/bin"), []any{source, false}) && strictEqual(get(mounts(app), "/etc/ssl/certs/ca-certificates.crt"), []any{source + "/ca-certificates.crt", false}), "private analyzer does not share the verified executable release")
			entrypoint := get(get(analyzer, "Config"), "Entrypoint")
			require(entrypoint == nil || strictEqual(entrypoint, []any{}), "private analyzer runtime has an unexpected entrypoint")
		}
		objectEqual(mounts(analyzer), analyzerMounts, "private analyzer has unexpected mounts")
		require(strictEqual(get(get(analyzer, "Config"), "Image"), get(get(app, "Config"), "Image")), "private analyzer does not share the verified application release")
	}
	if !train {
		configured := []string{}
		for _, v := range items(get(get(app, "Config"), "Env")) {
			s := text(v)
			if strings.HasPrefix(s, "SATIKSME_CHAT_ANALYZER_") {
				configured = append(configured, s)
			}
		}
		sort.Strings(configured)
		require(len(configured) == 1 && configured[0] == "SATIKSME_CHAT_ANALYZER_ENABLED=false", "public Satiksme container receives analyzer configuration or credentials")
		commands := []string{}
		for _, v := range items(get(get(app, "Config"), "Cmd")) {
			commands = append(commands, text(v))
		}
		command := strings.Join(commands, "\n")
		for _, v := range []string{"Satiksme chat analyzer must stay disabled in the public container", "export SATIKSME_CHAT_ANALYZER_ENABLED=\"false\""} {
			require(strings.Contains(command, v), "public Satiksme analyzer fail-closed command is missing: "+v)
		}
		block, ok := analyzerUnsetBlock(command)
		require(ok, "public Satiksme analyzer fail-closed command has no bounded unset block")
		actual := set(regex(`SATIKSME_CHAT_ANALYZER_[A-Z0-9_]+`).FindAllString(block, -1)...)
		expected := map[string]bool{}
		for _, v := range strings.Fields(unsetAnalyzer) {
			expected["SATIKSME_CHAT_ANALYZER_"+v] = true
		}
		missing, unexpected := []any{}, []any{}
		for v := range expected {
			if !actual[v] {
				missing = append(missing, v)
			}
		}
		for v := range actual {
			if !expected[v] {
				unexpected = append(unexpected, v)
			}
		}
		sort.Slice(missing, func(i, j int) bool { return missing[i].(string) < missing[j].(string) })
		sort.Slice(unexpected, func(i, j int) bool { return unexpected[i].(string) < unexpected[j].(string) })
		require(setEqual(actual, expected), fmt.Sprintf("public Satiksme analyzer unset block mismatch: missing=%s unexpected=%s", py(missing, true), py(unexpected, true)))
	}
	prefix := "satiksme"
	suffixes := []string{"state", "data/catalog/source", "data/catalog/generated", "data/public-bundles"}
	if train {
		prefix = "train"
		suffixes = []string{"state", "data/schedules", "data/public-bundles"}
	}
	appRoot, hostRoot := "/srv/"+prefix+"-bot", "/srv/example.invalid/"+prefix+"-bot"
	expected := map[string]any{}
	for _, suffix := range suffixes {
		expected[appRoot+"/"+suffix] = []any{hostRoot + "/" + suffix, true}
	}
	expected[appRoot+"/.env"] = []any{"/etc/example.invalid/env/" + prefix + "-bot.env", false}
	secrets := []string{prefix + "-bot-spacetime.key", prefix + "-bot-web-session-secret"}
	if !train {
		secrets = append(secrets, "satiksme-telegram-client.secret")
	}
	for _, name := range secrets {
		path := "/etc/example.invalid/secrets/" + name
		expected[path] = []any{path, false}
	}
	if strictEqual(get(get(app, "Config"), "Image"), housekeeperRuntime) {
		programs := items(get(mounts(app), "/usr/local/bin"))
		require(len(programs) == 2, "Train executable bind is missing")
		source, ok := programs[0].(string)
		require(ok && filepath.Clean(source) == source && regex(`^/etc/example.invalid/releases/[A-Za-z0-9._-]+/generated/artifacts/`+service+`$`).MatchString(source), "public executable bind has an unsafe release source")
		expected["/usr/local/bin"] = []any{source, false}
		expected["/etc/ssl/certs/ca-certificates.crt"] = []any{source + "/ca-certificates.crt", false}
		entrypoint := get(get(app, "Config"), "Entrypoint")
		require(entrypoint == nil || strictEqual(entrypoint, []any{}), "Train executable runtime has an unexpected entrypoint")
	}
	objectEqual(mounts(app), expected, "unexpected "+service+" mounts")
	tunnelMounts := mounts(tunnel)
	require(setEqual(keys(tunnelMounts), set("/etc/cloudflared/config.yml", "/run/example.invalid/cloudflared/credentials.json")), "unexpected "+tunnelName+" mounts: "+py(tunnelMounts, true))
	for _, v := range entries(tunnelMounts) {
		require(!truth(items(v)[1]), "unexpected "+tunnelName+" mounts: "+py(tunnelMounts, true))
	}
	require(strictEqual(items(get(tunnelMounts, "/run/example.invalid/cloudflared/credentials.json"))[0], "/etc/example.invalid/cloudflared/"+prefix+"-bot.json"), "unexpected "+tunnelName+" credential source")
	require(strings.HasSuffix(py(items(get(tunnelMounts, "/etc/cloudflared/config.yml"))[0], false), "/generated/cloudflared/"+prefix+"-bot.yml"), "unexpected "+tunnelName+" configuration source")
	for _, c := range []any{app, tunnel} {
		require(setEqual(keys(get(get(c, "NetworkSettings"), "Networks")), set(network)), "unexpected Docker networks")
		noPorts(get(get(c, "NetworkSettings"), "Ports"), "container unexpectedly publishes host ports")
	}
	require(strictEqual(get(get(tunnel, "Config"), "Image"), "cloudflare/cloudflared@sha256:faa8e0a1475f137c910be6025f43c8e4092fdd35461b31e19fd1390657a1ff39"), "tunnel image is not pinned as expected")
}
func noPorts(ports any, message string) {
	if truth(ports) {
		for _, v := range entries(ports) {
			require(!truth(v), message)
		}
	}
}
func qbitInspect(app, house any, internal, web, peer string) {
	app, house = first(app), first(house)
	host, other := get(app, "HostConfig"), get(house, "HostConfig")
	ports := get(get(app, "NetworkSettings"), "Ports")
	for _, row := range []struct {
		key   string
		want  uint64
		label string
	}{{"Memory", 805306368, "memory limit"}, {"MemoryReservation", 402653184, "memory reservation"}, {"MemorySwap", 805306368, "memory+swap limit"}} {
		require(equal(get(host, row.key), row.want), fmt.Sprintf("unexpected qBittorrent %s: %s", row.label, py(get(host, row.key), true)))
	}
	require(strictEqual(get(get(app, "State"), "OOMKilled"), false), "qBittorrent has recorded an out-of-memory kill")
	for _, row := range [][2]string{{"Memory", "memory limit"}, {"MemorySwap", "memory+swap limit"}} {
		require(equal(get(other, row[0]), 134217728), "unexpected qBittorrent housekeeper "+row[1]+": "+py(get(other, row[0]), true))
	}
	require(strictEqual(get(get(house, "State"), "OOMKilled"), false), "qBittorrent housekeeper has recorded an out-of-memory kill")
	objectEqual(get(ports, internal+"/tcp"), []any{map[string]any{"HostIp": "127.0.0.1", "HostPort": web}}, "unexpected qBittorrent WebUI publishing")
	for _, protocol := range []string{"tcp", "udp"} {
		bindings := get(ports, peer+"/"+protocol)
		require(truth(bindings), "missing public peer "+protocol+" binding")
		for _, b := range items(bindings) {
			require(strictEqual(get(b, "HostPort"), peer), "wrong public peer "+protocol+" port: "+py(bindings, true))
			require(!strictEqual(get(b, "HostIp"), "127.0.0.1") && !strictEqual(get(b, "HostIp"), "::1"), "peer "+protocol+" is loopback-only: "+py(bindings, true))
		}
	}
}
func network(payload any, jelly bool) {
	v := first(payload)
	subnet, gateway := "192.0.2.1/28", "192.0.2.1"
	if jelly {
		subnet, gateway = "192.0.2.1/28", "192.0.2.1"
	}
	objectEqual(get(get(v, "IPAM"), "Config"), []any{map[string]any{"Subnet": subnet, "Gateway": gateway}}, "unexpected private network IPAM")
	containers := entries(get(v, "Containers"))
	if jelly {
		members := []any{}
		for _, c := range containers {
			if n, ok := get(c, "Name").(string); ok && strings.HasSuffix(n, "-jellyfin-1") {
				members = append(members, c)
			}
		}
		require(len(members) == 1, "unexpected Jellyfin private network membership")
		require(strictEqual(get(members[0], "IPv4Address"), "192.0.2.1/28"), "unexpected Jellyfin private network address")
		require(strictEqual(get(get(v, "Options"), "com.docker.network.bridge.enable_icc"), "false"), "unexpected Jellyfin private network isolation")
	} else {
		for _, suffix := range []string{"-qbittorrent-1", "-qbittorrent_housekeeper-1"} {
			found := false
			for _, c := range containers {
				if n, ok := get(c, "Name").(string); ok && strings.HasSuffix(n, suffix) {
					found = true
				}
			}
			require(found, "missing qBittorrent private network member")
		}
	}
}
func qbitPolicy(preferences, status any, environment string, build any, hostname, internal, peer string) {
	require(strings.HasPrefix(py(defaultValue(build, "libtorrent", ""), false), "2."), "unexpected qBittorrent libtorrent build: "+py(build, true))
	internalPort, e := strconv.ParseUint(internal, 10, 16)
	require(e == nil, "invalid qBittorrent internal port")
	peerPort, e := strconv.ParseUint(peer, 10, 16)
	require(e == nil, "invalid qBittorrent peer port")
	expected := map[string]any{"async_io_threads": 2, "checking_memory_use": 8, "connection_speed": 10, "disk_io_type": 3, "disk_io_read_mode": 0, "disk_io_write_mode": 0, "disk_queue_size": 1048576, "file_pool_size": 32, "hashing_threads": 1, "max_active_checking_torrents": 1, "max_concurrent_http_announces": 10, "max_connec": 80, "max_connec_per_torrent": 20, "max_uploads": 12, "max_uploads_per_torrent": 4, "queueing_enabled": false, "request_queue_size": 50, "save_resume_data_interval": 1, "send_buffer_low_watermark": 16, "send_buffer_watermark": 128, "send_buffer_watermark_factor": 25, "socket_receive_buffer_size": 65536, "socket_send_buffer_size": 65536, "torrent_stop_condition": "MetadataReceived", "bypass_local_auth": true, "bypass_auth_subnet_whitelist_enabled": true, "web_ui_reverse_proxy_enabled": true, "web_ui_reverse_proxies_list": "192.0.2.1", "web_ui_domain_list": hostname + ";localhost;127.0.0.1;qbittorrent", "alternative_webui_enabled": true, "alternative_webui_path": "/vuetorrent", "web_ui_port": internalPort, "web_ui_clickjacking_protection_enabled": true, "web_ui_csrf_protection_enabled": true, "web_ui_secure_cookie_enabled": true, "web_ui_host_header_validation_enabled": true, "web_ui_upnp": false, "use_https": false, "listen_port": peerPort, "temp_path_enabled": true, "max_ratio_enabled": false, "max_ratio_act": 0, "max_seeding_time_enabled": false, "max_inactive_seeding_time_enabled": false}
	for _, key := range sortedKeys(expected) {
		want := expected[key]
		actual := get(preferences, key)
		require(equal(actual, want), fmt.Sprintf("qBittorrent preference %s=%s, expected %s", key, py(actual, true), py(want, true)))
	}
	for _, row := range [][2]string{{"save_path", "/downloads"}, {"temp_path", "/downloads/.incomplete"}} {
		actual := strings.TrimRight(py(defaultValue(preferences, row[0], ""), false), "/")
		require(actual == row[1], fmt.Sprintf("qBittorrent preference %s=%s, expected %s", row[0], py(actual, true), py(row[1], true)))
	}
	subnets := strings.ReplaceAll(text(defaultValue(preferences, "bypass_auth_subnet_whitelist", "")), ",", "\n")
	actual := map[string]bool{}
	for _, v := range strings.FieldsFunc(subnets, func(c rune) bool { return strings.ContainsRune("\n\r\v\f\x1c\x1d\x1e\u0085\u2028\u2029", c) }) {
		v = strings.TrimFunc(v, whitespace)
		if v != "" {
			actual[v] = true
		}
	}
	require(setEqual(actual, set("127.0.0.1/32", "::1/128", "192.0.2.1/28", "192.0.2.1/10", "2001:db8::1/48")), "qBittorrent auth bypass subnets differ from expected")
	require(strictEqual(get(status, "healthy"), true) && equal(get(status, "soft_cap_bytes"), uint64(25769803776)), "unexpected housekeeper status: "+py(status, true))
	environment = strings.ReplaceAll(strings.ReplaceAll(environment, "\r\n", "\n"), "\r", "\n")
	env := map[string]string{}
	for _, line := range strings.Split(environment, "\n") {
		if k, v, ok := strings.Cut(line, "="); ok {
			env[k] = v
		}
	}
	for _, row := range [][2]string{{"QBITTORRENT_URL", "http://qbittorrent:" + internal}, {"DOWNLOAD_PATH", "/downloads"}, {"SOFT_CAP_BYTES", "25769803776"}, {"MIN_COMPLETED_AGE", "168h"}, {"MIN_RATIO", "1.0"}} {
		got := any(nil)
		if s, ok := env[row[0]]; ok {
			got = s
		}
		require(got == row[1], fmt.Sprintf("housekeeper %s=%s, expected %s", row[0], py(got, true), py(row[1], true)))
	}
	_, user := env["QBITTORRENT_USERNAME"]
	_, password := env["QBITTORRENT_PASSWORD_FILE"]
	require(!user && !password, "housekeeper unexpectedly has qBittorrent login credentials")
}
func jellyInspect(payload any, user, internal, port string) {
	app := first(payload)
	host, config := get(app, "HostConfig"), get(app, "Config")
	ports := get(get(app, "NetworkSettings"), "Ports")
	for _, row := range []struct {
		key   string
		want  uint64
		label string
	}{{"Memory", 536870912, "memory limit"}, {"MemoryReservation", 134217728, "memory reservation"}, {"MemorySwap", 536870912, "memory plus swap limit"}, {"NanoCpus", 750000000, "CPU limit"}, {"PidsLimit", 256, "process limit"}} {
		require(equal(get(host, row.key), row.want), "unexpected Jellyfin "+row.label+": "+py(get(host, row.key), true))
	}
	require(strictEqual(get(host, "ReadonlyRootfs"), true), "Jellyfin root filesystem is not read-only")
	require(strictEqual(get(host, "Privileged"), false), "Jellyfin is unexpectedly privileged")
	objectEqual(get(host, "CapDrop"), []any{"ALL"}, "unexpected Jellyfin capability policy")
	require(contains(get(host, "SecurityOpt"), "no-new-privileges:true"), "Jellyfin no-new-privileges is missing: "+py(get(host, "SecurityOpt"), true))
	require(get(host, "Tmpfs") == nil || strictEqual(get(host, "Tmpfs"), map[string]any{}), "Jellyfin unexpectedly uses RAM-backed tmpfs: "+py(get(host, "Tmpfs"), true))
	require(strictEqual(get(get(app, "State"), "OOMKilled"), false), "Jellyfin has recorded an out-of-memory kill")
	require(strictEqual(get(config, "User"), user), "Jellyfin runs as "+py(get(config, "User"), true)+", expected "+py(user, true))
	key := internal + "/tcp"
	objectEqual(get(ports, key), []any{map[string]any{"HostIp": "127.0.0.1", "HostPort": port}}, "unexpected Jellyfin Web publishing")
	for p, v := range entries(ports) {
		require(p == key || !truth(v), "unexpected published Jellyfin port "+p+": "+py(v, true))
	}
	objectEqual(mounts(app), map[string]any{"/config": []any{"/srv/example.invalid/jellyfin/config", true}, "/cache": []any{"/srv/example.invalid/jellyfin/cache", true}, "/tmp": []any{"/srv/example.invalid/jellyfin/tmp", true}, "/transcodes": []any{"/srv/example.invalid/jellyfin/transcodes", true}, "/media": []any{"/srv/example.invalid/qbittorrent/storage/payload", false}}, "unexpected Jellyfin mounts")
	require(setEqual(keys(get(get(app, "NetworkSettings"), "Networks")), set("arbuzas_jellyfin_private")), "unexpected Jellyfin Docker networks")
}
func publicState(service string) {
	roots := []string{}
	switch service {
	case "train_bot":
		roots = []string{"/srv/example.invalid/train-bot/state", "/srv/example.invalid/train-bot/data/schedules", "/srv/example.invalid/train-bot/data/public-bundles"}
	case "satiksme_bot":
		roots = []string{"/srv/example.invalid/satiksme-bot/state", "/srv/example.invalid/satiksme-bot/data/catalog/source", "/srv/example.invalid/satiksme-bot/data/catalog/generated", "/srv/example.invalid/satiksme-bot/data/public-bundles"}
	default:
		require(false, "unsupported public application")
	}
	var inspect func(string)
	inspect = func(path string) {
		m, e := os.Lstat(path)
		checked(e)
		s := m.Sys().(*syscall.Stat_t)
		require(m.Mode()&os.ModeSymlink == 0 && s.Uid == 1001 && s.Gid == 1001, "unsafe application state metadata: "+path)
		if m.IsDir() {
			children, e := os.ReadDir(path)
			checked(e)
			for _, child := range children {
				inspect(filepath.Join(path, child.Name()))
			}
		}
	}
	for _, root := range roots {
		m, e := os.Lstat(root)
		checked(e)
		s := m.Sys().(*syscall.Stat_t)
		require(m.IsDir() && s.Mode&07777 == 0750, "unsafe application state root: "+root)
		inspect(root)
	}
}

// The previous Rust regex uses Unicode 16 word boundaries. Go's pinned tables
// are Unicode 15; these additions retain the three shell-token boundaries.
func rustWord(r rune) bool {
	if unicode.IsLetter(r) || unicode.IsMark(r) || unicode.IsDigit(r) || unicode.Is(unicode.Nl, r) || unicode.Is(unicode.Pc, r) || unicode.Is(unicode.Properties["Other_Alphabetic"], r) || r == 0x200c || r == 0x200d {
		return true
	}
	for _, span := range [][2]rune{
		{0x897, 0x897},
		{0x1c89, 0x1c8a},
		{0xa7cb, 0xa7cd},
		{0xa7da, 0xa7dc},
		{0x105c0, 0x105f3},
		{0x10d40, 0x10d65},
		{0x10d69, 0x10d6d},
		{0x10d6f, 0x10d85},
		{0x10ec2, 0x10ec4},
		{0x10efc, 0x10efc},
		{0x11380, 0x11389},
		{0x1138b, 0x1138b},
		{0x1138e, 0x1138e},
		{0x11390, 0x113b5},
		{0x113b7, 0x113c0},
		{0x113c2, 0x113c2},
		{0x113c5, 0x113c5},
		{0x113c7, 0x113ca},
		{0x113cc, 0x113d3},
		{0x113e1, 0x113e2},
		{0x116d0, 0x116e3},
		{0x11bc0, 0x11be0},
		{0x11bf0, 0x11bf9},
		{0x11f5a, 0x11f5a},
		{0x13460, 0x143fa},
		{0x16100, 0x16139},
		{0x16d40, 0x16d6c},
		{0x16d70, 0x16d79},
		{0x18cff, 0x18cff},
		{0x1ccf0, 0x1ccf9},
		{0x1e5d0, 0x1e5fa},
		{0x2ebf0, 0x2ee5d},
	} {
		if r >= span[0] && r <= span[1] {
			return true
		}
	}
	return false
}
func analyzerUnsetBlock(command string) (string, bool) {
	boundary := func(index int) bool {
		if index == 0 {
			return true
		}
		r, _ := utf8.DecodeLastRuneInString(command[:index])
		return !rustWord(r)
	}
	afterSpace := func(index int) int {
		for index < len(command) {
			r, n := utf8.DecodeRuneInString(command[index:])
			if !unicode.IsSpace(r) {
				break
			}
			index += n
		}
		return index
	}
	for start := 0; start < len(command); {
		found := strings.Index(command[start:], "unset")
		if found < 0 {
			break
		}
		found += start
		start = found + 5
		body := afterSpace(start)
		if !boundary(found) || body == start {
			continue
		}
		for next := body; next < len(command); {
			found := strings.Index(command[next:], "mkdir")
			if found < 0 {
				break
			}
			found += next
			next = found + 5
			flag := afterSpace(next)
			if !boundary(found) || flag == next || !strings.HasPrefix(command[flag:], "-p") {
				continue
			}
			end := flag + 2
			if end < len(command) {
				r, _ := utf8.DecodeRuneInString(command[end:])
				if rustWord(r) {
					continue
				}
			}
			return command[body:found], true
		}
	}
	return "", false
}
