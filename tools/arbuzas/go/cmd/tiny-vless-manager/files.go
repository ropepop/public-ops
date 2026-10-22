package main

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"unicode"
)

func isSymlink(path string) bool {
	info, err := os.Lstat(path)
	return err == nil && info.Mode()&os.ModeSymlink != 0
}
func isFile(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.Mode().IsRegular()
}
func isDir(path string) bool { info, err := os.Stat(path); return err == nil && info.IsDir() }
func metadata(path string) *syscall.Stat_t {
	info, err := os.Stat(path)
	checked(err)
	v, ok := info.Sys().(*syscall.Stat_t)
	require(ok, "unexpected_failure")
	return v
}
func canonical(path string) (string, error) {
	if path == "" {
		return "", syscall.ENOENT
	}
	p, err := filepath.EvalSymlinks(path)
	if err != nil {
		return "", err
	}
	return filepath.Abs(p)
}
func lines(raw string) []string {
	result := strings.Split(raw, "\n")
	if len(result) > 0 && result[len(result)-1] == "" {
		result = result[:len(result)-1]
	}
	for i := range result {
		result[i] = strings.TrimSuffix(result[i], "\r")
	}
	return result
}
func validateSource(source string) {
	for _, f := range files {
		require(regular(filepath.Join(source, f.origin)), "source_bundle_incomplete")
	}
	require(regular(filepath.Join(source, "env.example")), "source_bundle_incomplete")
	compose := text(filepath.Join(source, "docker-compose.yml"))
	for _, needle := range []string{
		"image: " + imageRepository + ":${ARBUZAS_RELEASE_ID}", "container_name: tiny-vless-3xui", "- /opt/tiny-vless/db:/etc/x-ui", "- /etc/example.invalid/secrets/tiny-vless/cert:/root/cert",
		"ipv4_address: 192.0.2.1", "cpuset: \"0-1\"", "cpus: \"1.50\"", "mem_limit: 1g", "memswap_limit: 1g", "pids_limit: 256", "0.0.0.0:8447:8447/udp", "${PUBLIC_VLESS_ADDRESS:-192.0.2.1}:18448:18448/tcp",
	} {
		require(strings.Contains(compose, needle), "source_compose_contract_mismatch")
	}
	require(!strings.Contains(compose, ":443:443/tcp") && !strings.Contains(compose, ":443:443/udp"), "source_standard_vpn_port_present")
	require(!strings.Contains(compose, ":8444:8444/udp") && !strings.Contains(compose, ":8445:8445/udp"), "source_retired_vpn_port_present")
	require(!strings.Contains(compose, "./db:/etc/x-ui") && !strings.Contains(compose, "./cert:/root/cert"), "source_compose_uses_relative_state")
	unit := text(filepath.Join(source, "host/tiny-vless-rate-limit.service"))
	require(!strings.Contains(unit, "RemainAfterExit") && strings.Contains(unit, "Type=oneshot"), "source_rate_unit_not_recurring")
	rate := text(filepath.Join(source, "host/tiny-vless-rate-limit"))
	if nativeSource(source) {
		require(text(filepath.Join(source, "host/tiny-vless-abuse-blocks")) == nativeLauncher("abuse-blocks"), "source_abuse_script_contract_mismatch")
		managed := managedFiles(source)
		artifact := managed[len(managed)-1].origin
		info, err := os.Stat(artifact)
		require(regular(artifact) && err == nil && uint32(info.Sys().(*syscall.Stat_t).Mode)&0777 == 0755, "source_native_artifact_invalid")
		raw := read(artifact)
		require(len(raw) >= 64 && bytes.Equal(raw[:6], []byte{0x7f, 'E', 'L', 'F', 2, 1}) && bytes.Equal(raw[18:20], []byte{0x3e, 0}), "source_native_artifact_invalid")
	} else {
		for _, needle := range []string{"RATE=\"${RATE:-100mbit}\"", "BURST=\"${BURST:-2mb}\"", "LATENCY=\"${LATENCY:-50ms}\"", "SYS_CLASS_NET_ROOT=\"${SYS_CLASS_NET_ROOT:-/sys/class/net}\"", "healthy_configuration()", "tc -j filter show dev \"${host_veth}\" parent ffff:", "tc qdisc change dev \"${device}\" root tbf", "if healthy_configuration; then"} {
			require(strings.Contains(rate, needle), "source_rate_script_contract_mismatch")
		}
	}
	timer := text(filepath.Join(source, "host/tiny-vless-rate-limit.timer"))
	require(strings.Contains(timer, "OnBootSec=45s") && strings.Contains(timer, "OnUnitActiveSec=2min"), "source_rate_timer_mismatch")
	names := map[string]bool{}
	for _, line := range lines(text(filepath.Join(source, "env.example"))) {
		line = strings.TrimSpace(line)
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		name, value, found := strings.Cut(line, "=")
		require(found && value == "", "source_env_example_contains_value")
		names[name] = true
	}
	expected := []string{"XUI_INIT_WEB_BASE_PATH", "XUI_WEB_BASE_PATH", "XUI_USERNAME", "XUI_PASSWORD", "XUI_API_TOKEN", "LOCAL_PANEL_PORT", "PUBLIC_VLESS_PORT", "PUBLIC_VLESS_ADDRESS"}
	require(len(names) == len(expected), "source_env_example_mismatch")
	for _, name := range expected {
		require(names[name], "source_env_example_mismatch")
	}
}
func loadEnv() map[string]string {
	require(regular(envPath), "canonical_environment_missing")
	values := map[string]string{}
	for _, raw := range lines(text(envPath)) {
		line := strings.TrimSpace(raw)
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		if rest, found := strings.CutPrefix(line, "export "); found {
			line = strings.TrimLeftFunc(rest, unicode.IsSpace)
		}
		name, value, found := strings.Cut(line, "=")
		require(found, "canonical_environment_invalid")
		name = strings.TrimSpace(name)
		require(matches(`^[A-Za-z_][A-Za-z0-9_]*$`, name), "canonical_environment_invalid")
		value = strings.TrimSpace(value)
		if len(value) >= 2 && ((strings.HasPrefix(value, "\"") && strings.HasSuffix(value, "\"")) || (strings.HasPrefix(value, "'") && strings.HasSuffix(value, "'"))) {
			value = value[1 : len(value)-1]
		}
		values[name] = value
	}
	for _, name := range []string{"XUI_INIT_WEB_BASE_PATH", "XUI_WEB_BASE_PATH", "XUI_USERNAME", "XUI_PASSWORD", "XUI_API_TOKEN", "LOCAL_PANEL_PORT", "PUBLIC_VLESS_PORT"} {
		require(values[name] != "", "canonical_environment_incomplete")
	}
	return values
}
func certificateManifest(path string) map[string][]byte {
	root := path
	if isSymlink(path) {
		var err error
		root, err = canonical(path)
		checked(err)
	}
	require(isDir(root), "legacy_certificate_directory_missing")
	values := map[string][]byte{}
	var walk func(string)
	walk = func(path string) {
		entries, err := os.ReadDir(path)
		checked(err)
		for _, entry := range entries {
			p := filepath.Join(path, entry.Name())
			info, err := os.Lstat(p)
			checked(err)
			require(info.Mode()&os.ModeSymlink == 0, "certificate_tree_contains_symlink")
			if info.IsDir() {
				walk(p)
			} else {
				require(info.Mode().IsRegular(), "certificate_tree_contains_special_file")
				relative, err := filepath.Rel(root, p)
				checked(err)
				values[relative] = read(p)
			}
		}
	}
	walk(root)
	require(len(values) > 0, "certificate_tree_empty")
	for _, raw := range values {
		require(len(raw) > 0, "certificate_tree_empty")
	}
	return values
}
func hardenTree(path string) {
	owner(path, 0, 0, true)
	mode(path, 0700)
	entries, err := os.ReadDir(path)
	checked(err)
	for _, entry := range entries {
		p := filepath.Join(path, entry.Name())
		info, err := os.Lstat(p)
		checked(err)
		if info.IsDir() {
			hardenTree(p)
		} else if info.Mode().IsRegular() {
			owner(p, 0, 0, true)
			mode(p, 0600)
		}
	}
}
func canonicalReady() {
	loadEnv()
	require(uint32(metadata(envPath).Mode)&07777 == 0600, "canonical_environment_mode_invalid")
	for _, path := range []string{capability, legacyID} {
		require(regular(path) && len(read(path)) > 0, "canonical_secret_missing")
		require(uint32(metadata(path).Mode)&07777 == 0600, "canonical_secret_mode_invalid")
	}
	for relative := range certificateManifest(certPath) {
		require(uint32(metadata(filepath.Join(certPath, relative)).Mode)&07777 == 0600, "canonical_certificate_mode_invalid")
	}
}
func linksValid() bool {
	for _, link := range links {
		if !isSymlink(link[0]) {
			return false
		}
		a, ea := canonical(link[0])
		b, eb := canonical(link[1])
		if ea != nil || eb != nil || a != b {
			return false
		}
	}
	return true
}
func copySecret(source, dest string) bool {
	require(isFile(source), "legacy_secret_missing")
	raw := read(source)
	require(len(raw) > 0, "legacy_secret_empty")
	require(!isSymlink(dest), "canonical_secret_is_symlink")
	if exists(dest) {
		require(isFile(dest) && bytes.Equal(read(dest), raw), "canonical_secret_conflict")
		owner(dest, 0, 0, true)
		mode(dest, 0600)
		return false
	}
	atomic(dest, raw, 0600, 0, 0)
	return true
}
func copyCert(source, dest string) bool {
	manifest := certificateManifest(source)
	require(!isSymlink(dest), "canonical_certificate_is_symlink")
	if exists(dest) {
		other := certificateManifest(dest)
		require(len(other) == len(manifest), "canonical_certificate_conflict")
		for name, raw := range manifest {
			require(bytes.Equal(other[name], raw), "canonical_certificate_conflict")
		}
		hardenTree(dest)
		return false
	}
	staging := filepath.Join(filepath.Dir(dest), ".cert."+randomHex(16))
	checked(os.Mkdir(staging, 0777))
	defer func() {
		if exists(staging) {
			_ = removeDirectory(staging)
		}
	}()
	for _, relative := range sortedKeys(manifest) {
		atomic(filepath.Join(staging, relative), manifest[relative], 0600, 0, 0)
	}
	hardenTree(staging)
	checked(os.Rename(staging, dest))
	return true
}

type swap struct {
	path, backup string
	changed      bool
}

func beginSwap(path, target string) swap {
	checked(os.MkdirAll(filepath.Dir(path), 0777))
	if isSymlink(path) {
		a, ea := canonical(path)
		b, eb := canonical(target)
		if ea == nil && eb == nil && a == b {
			return swap{path: path}
		}
	}
	s := swap{path: path, changed: true}
	if exists(path) {
		s.backup = filepath.Join(filepath.Dir(path), "."+filepath.Base(path)+".arbuzas-pre-adopt-"+randomHex(16))
		checked(os.Rename(path, s.backup))
	}
	code := attempt(func() { checked(os.Symlink(target, path)); owner(path, 0, 0, false) })
	if code != "" {
		_ = attempt(func() { remove(path) })
		if s.backup != "" {
			_ = os.Rename(s.backup, path)
		}
		panic(failure(code))
	}
	return s
}
func (s swap) rollback() {
	if !s.changed {
		return
	}
	remove(s.path)
	if s.backup != "" {
		checked(os.Rename(s.backup, s.path))
	}
}
func (s *swap) commit() {
	if s.backup != "" {
		remove(s.backup)
	}
	s.backup = ""
}
