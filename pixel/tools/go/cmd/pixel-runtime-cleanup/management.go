package main

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"unicode"
)

func managementCommand(values []string, inheritError bool) (int, []byte) {
	return commandCode(values, nil, true, inheritError)
}

func managementText(values []string) string {
	_, raw := managementCommand(values, false)
	return strings.TrimRight(lossy(raw), "\n")
}

func executable(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.Mode().IsRegular() && info.Mode().Perm()&0111 != 0
}

func readable(path string) bool {
	file, err := os.Open(path)
	if err != nil {
		return false
	}
	file.Close()
	return true
}

func commandPath(name string) string {
	return managementText([]string{"sh", "-c", "command -v \"$1\" 2>/dev/null || true", "management-command", name})
}

func firstLine(value string) string {
	return strings.Split(strings.ReplaceAll(value, "\r", ""), "\n")[0]
}

func firstNonempty(path string) string {
	for _, line := range strings.Split(readTextFile(path), "\n") {
		if line = strings.TrimSpace(line); line != "" {
			return line
		}
	}
	return ""
}

func yes(value bool) string {
	if value {
		return "1"
	}
	return "0"
}

func none(value string) string {
	if value == "" {
		return "none"
	}
	return value
}

func configureManagement(report, deep bool) int {
	for _, row := range [][2]string{
		{"STACK_BIN_DIR", variable("PIXEL_STACK_BIN_DIR", "/data/local/pixel-stack/bin")},
		{"SSH_ROOT", variable("PIXEL_SSH_ROOT", "/data/local/pixel-stack/ssh")},
		{"SSH_LEGACY_ROOT", variable("PIXEL_SSH_LEGACY_ROOT", "/data/adb/pixel-stack/ssh")},
		{"VPN_ROOT", variable("PIXEL_VPN_ROOT", "/data/local/pixel-stack/vpn")},
		{"DDNS_CONF_FILE", variable("PIXEL_DDNS_CONF_FILE", "/data/local/pixel-stack/conf/ddns.env")},
		{"SYSTEM_PASSWD_FILE", variable("PIXEL_SSH_SYSTEM_PASSWD_FILE", "/system/etc/passwd")},
		{"PASSWORD_HASH_SOURCE_FILE", variable("PIXEL_SSH_PASSWORD_HASH_SOURCE_FILE", "/data/local/pixel-stack/conf/ssh/root_password.hash")},
		{"RUNTIME_AUTHORIZED_KEYS_FILE", variable("PIXEL_SSH_RUNTIME_AUTHORIZED_KEYS_FILE", "/debug_ramdisk/pixel-ssh-auth/authorized_keys")},
		{"DDNS_LAST_IPV4_FILE", variable("PIXEL_DDNS_LAST_IPV4_FILE", "/data/local/pixel-stack/run/ddns-last-ipv4")},
		{"PIXEL_STACK_CURL_ROOTFS", variable("PIXEL_STACK_CURL_ROOTFS", "/data/local/pixel-stack/chroots/adguardhome")},
		{"REPORT_MODE", yes(report)}, {"DEEP_MODE", yes(deep)},
	} {
		os.Setenv(row[0], row[1])
	}
	for _, row := range [][3]string{
		{"VPN_HEALTH_BIN", "STACK_BIN_DIR", "pixel-vpn-health.sh"},
		{"VPN_CONF_FILE", "VPN_ROOT", "conf/tailscale.env"},
		{"SSH_CONF_FILE", "SSH_ROOT", "conf/dropbear.env"},
		{"PASSWD_FILE", "SSH_ROOT", "etc/passwd"},
		{"LEGACY_PASSWD_FILE", "SSH_LEGACY_ROOT", "etc/passwd"},
		{"AUTHORIZED_KEYS_FILE", "SSH_ROOT", "home/root/.ssh/authorized_keys"},
		{"WIRELESS_DEBUG_TLS_PORT_FILE", "VPN_ROOT", "run/wireless-debug-tls-port"},
	} {
		os.Setenv(row[0], variable(row[1], "")+"/"+row[2])
	}
	if !readable(variable("VPN_CONF_FILE", "")) {
		os.Setenv("VPN_CONF_FILE", "/data/local/pixel-stack/conf/vpn/tailscale.env")
	}
	delimiter := []byte("\x00pixel-management-env\x00")
	code, output := managementCommand([]string{"sh", "-c", "set -eu; set -a; if [ -r \"$SSH_CONF_FILE\" ]; then . \"$SSH_CONF_FILE\"; fi; if [ -r \"$VPN_CONF_FILE\" ]; then . \"$VPN_CONF_FILE\"; fi; if [ -r \"$DDNS_CONF_FILE\" ]; then . \"$DDNS_CONF_FILE\"; fi; printf '\\000pixel-management-env\\000'; env -0"}, true)
	index := bytes.LastIndex(output, delimiter)
	prefix := index
	if prefix < 0 {
		prefix = len(output)
	}
	// Retain configuration stdout; exported private values are never reported.
	os.Stdout.Write(output[:prefix])
	if code != 0 {
		return code
	}
	if index < 0 {
		return 1
	}
	for _, row := range bytes.Split(output[index+len(delimiter):], []byte{0}) {
		if index := bytes.IndexByte(row, '='); index >= 0 {
			if os.Setenv(string(row[:index]), string(row[index+1:])) != nil {
				return 1
			}
		}
	}
	return 0
}

func ipv4ForInterface(iface string) string {
	if iface == "" {
		return ""
	}
	for _, line := range strings.Split(strings.ReplaceAll(managementText([]string{"ip", "-4", "addr", "show", "dev", iface}), "\r", ""), "\n") {
		fields := strings.Fields(line)
		if strings.Contains(line, "inet ") && len(fields) > 1 {
			return strings.Split(fields[1], "/")[0]
		}
	}
	return ""
}

func firstInterface(prefixes []string) string {
	for _, line := range strings.Split(strings.ReplaceAll(managementText([]string{"ip", "-o", "-4", "addr", "show"}), "\r", ""), "\n") {
		fields := strings.Fields(line)
		if len(fields) > 1 {
			for _, prefix := range prefixes {
				if strings.HasPrefix(fields[1], prefix) {
					return fields[1]
				}
			}
		}
	}
	return ""
}

func transport(iface string) string {
	for _, row := range []struct {
		prefixes []string
		name     string
	}{
		{[]string{"wlan", "wifi"}, "wifi"},
		{[]string{"rmnet", "ccmni", "pdp", "wwan"}, "cellular"},
		{[]string{"tailscale", "tun"}, "vpn"},
	} {
		for _, prefix := range row.prefixes {
			if strings.HasPrefix(iface, prefix) {
				return row.name
			}
		}
	}
	if iface == "" {
		return "unknown"
	}
	return "other"
}

func adbdPorts() []string {
	ports, seen := []string{}, map[string]bool{}
	for _, line := range strings.Split(managementText([]string{"ss", "-ltnp"}), "\n") {
		if !strings.Contains(line, "adbd") {
			continue
		}
		fields := strings.Fields(line)
		address := ""
		if len(fields) > 3 {
			address = strings.NewReplacer("[", "", "]", "").Replace(fields[3])
		}
		port := ""
		for _, separator := range []byte{':', '.'} {
			if index := strings.LastIndexByte(address, separator); index >= 0 && wholeNumber(address[index+1:]) {
				port = address[index+1:]
				break
			}
		}
		if port != "" && !seen[port] {
			seen[port] = true
			ports = append(ports, port)
		}
	}
	return ports
}

func sshPresent(port string) bool {
	for _, line := range strings.Split(managementText([]string{"ss", "-ltnp"}), "\n") {
		fields := strings.Fields(line)
		if len(fields) < 4 || fields[0] != "LISTEN" || !strings.Contains(line, "dropbear") {
			continue
		}
		address := strings.NewReplacer("[", "", "]", "").Replace(fields[3])
		if (strings.HasSuffix(address, ":"+port) || strings.HasSuffix(address, "."+port)) && !strings.HasPrefix(address, "127.0.0.1:") && !strings.HasPrefix(address, "::1:") {
			return true
		}
	}
	return false
}

func sshBanner(port string, hosts []string) bool {
	if commandPath("nc") == "" {
		return true
	}
	timeout := commandPath("timeout") != ""
	for _, host := range hosts {
		if host == "" {
			continue
		}
		values := []string{}
		if timeout {
			values = append(values, "timeout", "3")
		}
		values = append(values, "sh", "-c", "nc -w 1 -W 1 \"$1\" \"$2\" </dev/null 2>/dev/null", "management-banner", host, port)
		if strings.HasPrefix(firstLine(managementText(values)), "SSH-2.0-") {
			return true
		}
	}
	return false
}

func publicIPv4(cached string) string {
	curl := commandPath("curl")
	root := variable("PIXEL_STACK_CURL_ROOTFS", "")
	chroot := false
	if curl == "" && executable(joined(root, "usr/bin/curl")) && executable(joined(root, "usr/bin/env")) {
		code, _ := managementCommand([]string{"chroot", root, "/usr/bin/env", "-i", "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "/usr/bin/curl", "-V"}, false)
		chroot = code == 0
	}
	if curl == "" && !chroot {
		return cached
	}
	urls := variable("PUBLIC_IP_DISCOVERY_V4_URLS", "https://api.ipify.org?format=json,https://checkip.amazonaws.com,https://ipv4.icanhazip.com")
	for _, url := range strings.Split(urls, ",") {
		url = strings.TrimSpace(url)
		if url == "" {
			continue
		}
		values := []string{curl}
		if chroot {
			values = []string{"chroot", root, "/usr/bin/env", "-i", "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "/usr/bin/curl"}
		}
		body := managementText(append(values, "-fsS", "--connect-timeout", "2", "--max-time", "4", url))
		if body == "" {
			continue
		}
		compact := strings.NewReplacer("\r", "", "\n", "").Replace(body)
		ip := ""
		for index := 0; index < len(compact); {
			found := strings.Index(compact[index:], "\"ip\"")
			if found < 0 {
				break
			}
			index += found + len("\"ip\"")
			value := strings.TrimLeftFunc(compact[index:], unicode.IsSpace)
			if !strings.HasPrefix(value, ":") {
				continue
			}
			value = strings.TrimSpace(value[1:])
			if strings.HasPrefix(value, "\"") {
				if end := strings.IndexByte(value[1:], '"'); end >= 0 {
					ip = value[1 : end+1]
				}
			}
		}
		if ip == "" {
			ip = strings.TrimSpace(firstLine(body))
		}
		parts := strings.Split(ip, ".")
		valid := len(parts) == 4
		for _, part := range parts {
			valid = valid && len(part) >= 1 && len(part) <= 3 && wholeNumber(part)
		}
		if valid {
			return ip
		}
	}
	return cached
}

func rootHash(path string) string {
	for _, line := range strings.Split(readTextFile(path), "\n") {
		fields := strings.Split(line, ":")
		if fields[0] == "root" {
			if len(fields) > 1 {
				return fields[1]
			}
			return ""
		}
	}
	return ""
}

func sourceHash(path string) string {
	line := firstNonempty(path)
	if strings.HasPrefix(line, "root:") {
		return strings.Split(line, ":")[1]
	}
	if strings.HasPrefix(line, "$6$") {
		return line
	}
	return ""
}

func managementMain() int {
	report, deep := variable("PIXEL_MANAGEMENT_HEALTH_REPORT", "0") == "1", variable("PIXEL_MANAGEMENT_HEALTH_DEEP", "0") == "1"
	for _, argument := range os.Args[2:] {
		switch argument {
		case "--report":
			report = true
		case "--deep", "--full":
			deep = true
		default:
			fmt.Fprintln(os.Stderr, "unsupported management health argument: "+argument)
			return 2
		}
	}
	installSignals()
	if code := configureManagement(report, deep); code != 0 {
		return code
	}
	report, deep = variable("REPORT_MODE", "0") == "1", variable("DEEP_MODE", "0") == "1"
	port := variable("SSH_PORT", "2222")
	passwordRequested, keyRequested := variable("SSH_PASSWORD_AUTH", "1") == "1", variable("SSH_ALLOW_KEY_AUTH", "1") == "1"
	requireWireless := variable("MANAGEMENT_REQUIRE_WIRELESS_DEBUG", "0")
	uid := managementText([]string{"id", "-u"})
	pm, am, logcat := commandPath("pm"), commandPath("am"), commandPath("logcat")
	adbEnabled := firstLine(managementText([]string{"settings", "get", "global", "adb_enabled"}))
	adbWifiEnabled := firstLine(managementText([]string{"settings", "get", "global", "adb_wifi_enabled"}))
	wifiSetting := firstLine(managementText([]string{"settings", "get", "global", "wifi_on"}))
	tlsEnabled := firstLine(managementText([]string{"getprop", "persist.adb.tls_server.enable"}))
	tlsPortProp := firstLine(managementText([]string{"getprop", "service.adb.tls.port"}))
	if tlsPortProp == "0" {
		tlsPortProp = ""
	}
	vpnEnabled, tailscaledLive, tailscaledSocket, tailnet, guardV4, guardV6, vpnHealth := "0", "0", "0", "", "0", "0", false
	if vpnBin := variable("VPN_HEALTH_BIN", ""); executable(vpnBin) {
		os.Setenv("PIXEL_VPN_HEALTH_REPORT", "1")
		code, output := managementCommand([]string{vpnBin, "--report"}, false)
		vpnHealth = code == 0
		lines := strings.Split(lossy(output), "\n")
		for _, line := range lines[:len(lines)-1] {
			key, value, found := strings.Cut(line, "=")
			if !found {
				continue
			}
			switch key {
			case "vpn_enabled":
				vpnEnabled = value
			case "tailscaled_live":
				tailscaledLive = value
			case "tailscaled_sock":
				tailscaledSocket = value
			case "tailnet_ipv4":
				tailnet = value
			case "guard_chain_ipv4":
				guardV4 = value
			case "guard_chain_ipv6":
				guardV6 = value
			}
		}
	}
	fields := strings.Fields(strings.ReplaceAll(managementText([]string{"ip", "route", "get", "192.0.2.1"}), "\r", ""))
	routeInterface := ""
	for index := 0; index+1 < len(fields); index++ {
		if fields[index] == "dev" {
			routeInterface = fields[index+1]
			break
		}
	}
	activeTransport := transport(routeInterface)
	wifiInterface, mobileInterface := routeInterface, routeInterface
	if activeTransport != "wifi" {
		wifiInterface = firstInterface([]string{"wlan", "wifi"})
	}
	if activeTransport != "cellular" {
		mobileInterface = firstInterface([]string{"rmnet", "ccmni", "pdp", "wwan"})
	}
	wifiIP, mobileIP := ipv4ForInterface(wifiInterface), ipv4ForInterface(mobileInterface)
	wifiEnabled, wifiConnected := wifiSetting == "1" || wifiInterface != "", wifiIP != "" || activeTransport == "wifi"
	ports := adbdPorts()
	livePorts := strings.Join(ports, ",")
	wirelessLive := livePorts != ""
	tlsPort := tlsPortProp
	if tlsPort == "" {
		for _, port := range adbdPorts() {
			if port != "5555" {
				tlsPort = port
				break
			}
		}
	}
	if tlsPort == "" && len(ports) != 0 {
		tlsPort = ports[0]
	}
	publishedIP := firstNonempty(variable("DDNS_LAST_IPV4_FILE", ""))
	publicIP := publishedIP
	if deep {
		publicIP = publicIPv4(publishedIP)
	}
	fingerprint := fmt.Sprintf("transport=%s;wifi_enabled=%s;wifi_connected=%s;wifi_ipv4=%s;mobile_iface=%s;mobile_ipv4=%s;adbd_ports=%s;public_ipv4=%s", activeTransport, yes(wifiEnabled), yes(wifiConnected), none(wifiIP), none(mobileInterface), none(mobileIP), none(livePorts), none(publicIP))
	wirelessEnabled := adbEnabled == "1" && (adbWifiEnabled == "1" || tlsEnabled == "1" || wirelessLive)
	wirelessReason := "listener_missing"
	if wirelessLive {
		wirelessReason = "ok"
	} else if !wirelessEnabled {
		wirelessReason = "wireless_debug_disabled"
		if adbEnabled != "1" {
			wirelessReason = "adb_disabled"
		}
	}
	sshListener := sshPresent(port) && (!deep || sshBanner(port, []string{tailnet, wifiIP, mobileIP, "127.0.0.1"}))
	authMode := "disabled"
	if passwordRequested && keyRequested {
		authMode = "key_password"
	} else if passwordRequested {
		authMode = "password_only"
	} else if keyRequested {
		authMode = "key_only"
	}
	hash := sourceHash(variable("PASSWORD_HASH_SOURCE_FILE", ""))
	sourceReady := strings.HasPrefix(hash, "$6$")
	localReady := sourceReady && rootHash(variable("PASSWD_FILE", "")) == hash
	legacyPath := variable("LEGACY_PASSWD_FILE", "")
	legacyPresent := exists(legacyPath)
	legacyReady := !legacyPresent || sourceReady && rootHash(legacyPath) == hash
	systemReady := !sshListener || sourceReady && rootHash(variable("SYSTEM_PASSWD_FILE", "")) == hash
	passwordMismatch := sourceReady && (!localReady || !legacyReady || !systemReady)
	passwordReady := sourceReady && localReady && legacyReady && systemReady
	keyPath := variable("AUTHORIZED_KEYS_FILE", "")
	keyInfo, keyErr := os.Stat(keyPath)
	keySource := keyErr == nil && keyInfo.Size() > 0
	keyRuntime := !sshListener
	if sshListener && keySource {
		a, ae := os.ReadFile(keyPath)
		b, be := os.ReadFile(variable("RUNTIME_AUTHORIZED_KEYS_FILE", ""))
		if ae == nil && be == nil {
			if commandPath("cmp") == "" {
				a, b = bytes.TrimRight(a, "\n"), bytes.TrimRight(b, "\n")
			}
			keyRuntime = bytes.Equal(a, b)
		}
	}
	keyMismatch, keyReady := keySource && !keyRuntime, keySource && keyRuntime
	warnings := []string{}
	if passwordRequested && passwordMismatch {
		warnings = append(warnings, "password_auth_runtime_mismatch")
	}
	if keyRequested && keyMismatch {
		warnings = append(warnings, "key_auth_runtime_mismatch")
	}
	enabled, reason := vpnEnabled == "1", "ok"
	switch {
	case !enabled:
		reason = "disabled"
	case uid != "0":
		reason = "root_unavailable"
	case pm == "" || am == "" || logcat == "":
		reason = "android_command_missing"
	case !vpnHealth:
		reason = "vpn_unhealthy"
	case tailnet == "":
		reason = "tailnet_ip_missing"
	case requireWireless == "1" && !wirelessLive:
		reason = wirelessReason
	case !sshListener:
		reason = "ssh_listener_missing"
	case authMode == "disabled":
		reason = "ssh_auth_unconfigured"
	case passwordRequested && !keyRequested && !passwordReady && !passwordMismatch:
		reason = "password_auth_not_ready"
	case !passwordRequested && keyRequested && !keyReady && !keyMismatch:
		reason = "key_auth_not_ready"
	case !passwordReady && !keyReady && !passwordMismatch && !keyMismatch:
		reason = "ssh_auth_not_ready"
	}
	healthy := !enabled || reason == "ok"
	warning := "ok"
	if !enabled {
		warning = "disabled"
	} else if len(warnings) != 0 {
		warning = strings.Join(warnings, ",")
	}
	if sig := interrupted.Load(); sig != 0 {
		return 128 + int(sig)
	}
	if report {
		mode := "local"
		if deep {
			mode = "deep"
		}
		for _, row := range [][2]string{
			{"remote_uid", uid}, {"pm_path", pm}, {"am_path", am}, {"logcat_path", logcat},
			{"vpn_enabled", vpnEnabled}, {"vpn_health", yes(vpnHealth)}, {"tailscaled_live", tailscaledLive}, {"tailscaled_sock", tailscaledSocket}, {"tailnet_ipv4", tailnet}, {"guard_chain_ipv4", guardV4}, {"guard_chain_ipv6", guardV6},
			{"wireless_debug_enabled", yes(wirelessEnabled)}, {"wireless_debug_tls_enabled_prop", tlsEnabled}, {"wireless_debug_tls_port_prop", tlsPortProp}, {"wireless_debug_tls_port", tlsPort}, {"wireless_debug_live", yes(wirelessLive)}, {"wireless_debug_live_ports", livePorts}, {"wireless_debug_healthy", yes(wirelessLive)}, {"wireless_debug_reason", wirelessReason},
			{"wifi_enabled", yes(wifiEnabled)}, {"wifi_connected", yes(wifiConnected)}, {"wifi_ipv4", wifiIP}, {"mobile_iface", mobileInterface}, {"mobile_ipv4", mobileIP}, {"active_transport", activeTransport}, {"public_ipv4_candidate", publicIP}, {"ddns_published_ipv4", publishedIP}, {"network_fingerprint", fingerprint},
			{"ssh_port", port}, {"ssh_listener", yes(sshListener)}, {"ssh_auth_mode", authMode}, {"ssh_password_auth_requested", yes(passwordRequested)}, {"ssh_password_auth_ready", yes(passwordReady)}, {"ssh_password_hash_source_ready", yes(sourceReady)}, {"ssh_password_runtime_local_ready", yes(localReady)}, {"ssh_password_runtime_legacy_present", yes(legacyPresent)}, {"ssh_password_runtime_legacy_ready", yes(legacyReady)}, {"ssh_password_runtime_system_ready", yes(systemReady)}, {"ssh_password_runtime_mismatch", yes(passwordMismatch)},
			{"ssh_key_auth_requested", yes(keyRequested)}, {"ssh_key_auth_ready", yes(keyReady)}, {"ssh_key_source_ready", yes(keySource)}, {"ssh_key_runtime_ready", yes(keyRuntime)}, {"ssh_key_runtime_mismatch", yes(keyMismatch)}, {"management_auth_consistent", yes(!enabled || len(warnings) == 0)}, {"management_auth_warning_reason", warning}, {"management_require_wireless_debug", requireWireless}, {"management_enabled", yes(enabled)}, {"management_healthy", yes(healthy)}, {"management_reason", reason}, {"management_health_mode", mode},
		} {
			fmt.Printf("%s=%s\n", row[0], row[1])
		}
	}
	if healthy {
		return 0
	}
	return 1
}
