package main

import (
	"fmt"
	"strconv"
	"strings"
	"unicode/utf8"
)

func exact(value any, name, keys string) error {
	row := asObject(value)
	if row == nil {
		return fmt.Errorf("%s must be an object", name)
	}
	required := strings.Fields(keys)
	if len(row) != len(required) {
		return fmt.Errorf("%s has missing or extra fields", name)
	}
	for key := range row {
		if !contains(keys, key) {
			return fmt.Errorf("%s has missing or extra fields", name)
		}
	}
	return nil
}
func checkedText(value any, name string, maximum int, empty bool, extra string) (string, error) {
	text, ok := value.(string)
	if !ok {
		return "", fmt.Errorf("%s must be a string", name)
	}
	invalid := !empty && text == "" || utf8.RuneCountInString(text) > maximum
	for _, c := range text {
		if c < 32 {
			invalid = true
		}
	}
	if invalid {
		return "", fmt.Errorf("%s is not a valid string", name)
	}
	if extra != "" && !asciiAllowed(text, extra) {
		return "", fmt.Errorf("%s contains unsupported characters", name)
	}
	return text, nil
}
func checkedNumber(value any, name string, low, high float64) (float64, error) {
	number, ok := numeric(value)
	if !ok || number < low || number > high {
		return 0, fmt.Errorf("%s must be numeric in %g..%g", name, low, high)
	}
	return number, nil
}
func checkedURL(value any, name string, https bool) error {
	raw, err := checkedText(value, name, 2048, false, "")
	if err != nil {
		return err
	}
	invalid := func() error { return fmt.Errorf("%s is not an approved credential-free URL", name) }
	if before, after, found := strings.Cut(raw, "#"); found {
		if after != "" {
			return invalid()
		}
		raw = before
	}
	if before, after, found := strings.Cut(raw, "?"); found {
		if after != "" {
			return invalid()
		}
		raw = before
	}
	scheme := "http"
	if https {
		scheme = "https"
	}
	prefix, tail, found := strings.Cut(raw, "://")
	if !found || !strings.EqualFold(prefix, scheme) {
		return fmt.Errorf("%s is not an approved URL", name)
	}
	authority, path := tail, ""
	if before, after, found := strings.Cut(tail, "/"); found {
		authority, path = before, "/"+after
	}
	host, port, hasPort := strings.Cut(authority, ":")
	portOK := https
	if hasPort && port != "" {
		number, err := strconv.ParseUint(port, 10, 16)
		portOK = digits(port) && err == nil && number > 0
	}
	if host == "" || !asciiAllowed(host, ".-") || !portOK || strings.Contains(authority, "@") || !https && (host != "127.0.0.1" || !strings.HasPrefix(path, "/") || !asciiAllowed(path, "_./-")) {
		return invalid()
	}
	return nil
}
func validateConfig(c object) error {
	if err := exact(c, "config", "version enabled paused_reason repair_mode public ssh containers container_endpoints spacetime pixel thresholds reporting standby_devices"); err != nil {
		return err
	}
	if version, ok := integer(c["version"], 1, 1); !ok || version != 1 || !isBool(c["enabled"]) {
		return fmt.Errorf("config version or enabled flag is invalid")
	}
	if _, err := checkedText(c["paused_reason"], "paused_reason", 256, true, ""); err != nil {
		return err
	}
	if c["repair_mode"] != "disabled" {
		return fmt.Errorf("repair_mode must remain disabled")
	}
	p := get(c, "public")
	if err := exact(p, "public", "page_url livez_url protected_health_url timeout_seconds"); err != nil {
		return err
	}
	for _, field := range []string{"page_url", "livez_url", "protected_health_url"} {
		if err := checkedURL(get(p, field), field, true); err != nil {
			return err
		}
	}
	if _, err := checkedNumber(get(p, "timeout_seconds"), "public.timeout_seconds", .1, 120); err != nil {
		return err
	}
	ssh := get(c, "ssh")
	if err := exact(ssh, "ssh", "binary host user connect_timeout_seconds command_timeout_seconds"); err != nil {
		return err
	}
	for _, field := range []struct {
		key   string
		max   int
		extra string
	}{{"binary", 256, "_./+-"}, {"host", 253, "_.-"}, {"user", 64, "_.-"}} {
		if _, err := checkedText(get(ssh, field.key), "ssh."+field.key, field.max, false, field.extra); err != nil {
			return err
		}
	}
	for _, field := range []struct {
		key string
		max float64
	}{{"connect_timeout_seconds", 120}, {"command_timeout_seconds", 300}} {
		if _, err := checkedNumber(get(ssh, field.key), "ssh."+field.key, 1, field.max); err != nil {
			return err
		}
	}
	containers, ok := c["containers"].([]any)
	if !ok || len(containers) == 0 || len(containers) > 32 {
		return fmt.Errorf("containers must be a non-empty bounded array")
	}
	names := map[string]bool{}
	for _, row := range containers {
		if err := exact(row, "container", "name health_required"); err != nil {
			return err
		}
		name, err := checkedText(get(row, "name"), "container.name", 128, false, "_.-")
		if err != nil {
			return err
		}
		if names[name] || !isBool(get(row, "health_required")) {
			return fmt.Errorf("duplicate container or invalid health_required")
		}
		names[name] = true
	}
	endpoints, ok := c["container_endpoints"].([]any)
	if !ok || len(endpoints) == 0 || len(endpoints) > 64 {
		return fmt.Errorf("container_endpoints must be a non-empty bounded array")
	}
	endpointNames := map[string]bool{}
	for _, row := range endpoints {
		if err := exact(row, "endpoint", "name container url"); err != nil {
			return err
		}
		name, err := checkedText(get(row, "name"), "endpoint.name", 128, false, "_.-")
		if err != nil {
			return err
		}
		container, err := checkedText(get(row, "container"), "endpoint.container", 128, false, "_.-")
		if err != nil {
			return err
		}
		if endpointNames[name] || !names[container] {
			return fmt.Errorf("duplicate endpoint or unconfigured container")
		}
		endpointNames[name] = true
		if err := checkedURL(get(row, "url"), "endpoint.url", false); err != nil {
			return err
		}
	}
	st := get(c, "spacetime")
	if err := exact(st, "spacetime", "binary server database ticket_id expected_operator_identity timeout_seconds"); err != nil {
		return err
	}
	for _, field := range []struct {
		key   string
		max   int
		extra string
	}{{"binary", 256, "_./+-"}, {"database", 128, "_.-"}, {"ticket_id", 128, "_.:-"}} {
		if _, err := checkedText(get(st, field.key), "spacetime."+field.key, field.max, false, field.extra); err != nil {
			return err
		}
	}
	if err := checkedURL(get(st, "server"), "spacetime.server", true); err != nil {
		return err
	}
	identity, err := checkedText(get(st, "expected_operator_identity"), "spacetime.expected_operator_identity", 64, false, "")
	if err != nil {
		return err
	}
	if !validIdentity(identity) {
		return fmt.Errorf("invalid operator identity")
	}
	if _, err := checkedNumber(get(st, "timeout_seconds"), "spacetime.timeout_seconds", 1, 120); err != nil {
		return err
	}
	px := get(c, "pixel")
	if err := exact(px, "pixel", "adb_binary serial timeout_seconds curl_path health_url"); err != nil {
		return err
	}
	for _, field := range []struct {
		key   string
		max   int
		extra string
	}{{"adb_binary", 256, "_./+-"}, {"serial", 128, "_.:-"}} {
		if _, err := checkedText(get(px, field.key), "pixel."+field.key, field.max, false, field.extra); err != nil {
			return err
		}
	}
	if _, err := checkedNumber(get(px, "timeout_seconds"), "pixel.timeout_seconds", 1, 120); err != nil {
		return err
	}
	path, err := checkedText(get(px, "curl_path"), "pixel.curl_path", 512, false, "_./+-")
	if err != nil {
		return err
	}
	if !strings.HasPrefix(path, "/") {
		return fmt.Errorf("pixel.curl_path must be absolute")
	}
	if err := checkedURL(get(px, "health_url"), "pixel.health_url", false); err != nil {
		return err
	}
	t := get(c, "thresholds")
	if err := exact(t, "thresholds", "pixel_frame_age_millis relay_frame_age_millis resources"); err != nil {
		return err
	}
	for _, field := range []string{"pixel_frame_age_millis", "relay_frame_age_millis"} {
		pair := get(t, field)
		if err := exact(pair, field, "warning failure"); err != nil {
			return err
		}
		warning, err := checkedNumber(get(pair, "warning"), field, 1, 3000)
		if err != nil {
			return err
		}
		if _, ok := integer(get(pair, "failure"), 3000, 3000); !ok || warning >= 3000 {
			return fmt.Errorf("%s requires warning below the 3000 ms product boundary", field)
		}
	}
	if err := exact(get(t, "resources"), "resources", "host pixel"); err != nil {
		return err
	}
	for _, section := range []struct {
		name, keys string
		fields     []struct {
			name string
			max  float64
		}
	}{
		{"host", "memory_used_percent root_disk_used_percent container_cpu_percent container_memory_percent", []struct {
			name string
			max  float64
		}{{"memory_used_percent", 100}, {"root_disk_used_percent", 100}, {"container_cpu_percent", 10000}, {"container_memory_percent", 100}}},
		{"pixel", "battery_temperature_c thermal_status memory_used_percent data_disk_used_percent battery_level_percent", []struct {
			name string
			max  float64
		}{{"battery_temperature_c", 100}, {"thermal_status", 6}, {"memory_used_percent", 100}, {"data_disk_used_percent", 100}}},
	} {
		values := get(t, "resources", section.name)
		if err := exact(values, section.name, section.keys); err != nil {
			return err
		}
		for _, field := range section.fields {
			pair := get(values, field.name)
			if err := exact(pair, field.name, "warning failure"); err != nil {
				return err
			}
			warning, err := checkedNumber(get(pair, "warning"), field.name, 0, field.max)
			if err != nil {
				return err
			}
			failure, err := checkedNumber(get(pair, "failure"), field.name, 0, field.max)
			if err != nil {
				return err
			}
			if warning >= failure {
				return fmt.Errorf("%s.warning must be lower than failure", field.name)
			}
		}
	}
	battery := get(t, "resources", "pixel", "battery_level_percent")
	if err := exact(battery, "battery_level_percent", "warning_below failure_below"); err != nil {
		return err
	}
	failure, err := checkedNumber(get(battery, "failure_below"), "battery.failure_below", 0, 100)
	if err != nil {
		return err
	}
	warning, err := checkedNumber(get(battery, "warning_below"), "battery.warning_below", 0, 100)
	if err != nil {
		return err
	}
	if failure >= warning {
		return fmt.Errorf("battery failure must be below warning")
	}
	if err := exact(get(c, "reporting"), "reporting", "max_degraded_evidence_reports"); err != nil {
		return err
	}
	if _, ok := integer(get(c, "reporting", "max_degraded_evidence_reports"), 1, 1000); !ok {
		return fmt.Errorf("invalid evidence retention")
	}
	standby, ok := c["standby_devices"].([]any)
	if !ok || len(standby) > 16 {
		return fmt.Errorf("standby_devices must be a bounded array")
	}
	serials := map[string]bool{}
	for _, serial := range standby {
		text, err := checkedText(serial, "standby_devices", 128, false, "_.:-")
		if err != nil {
			return err
		}
		if serials[text] {
			return fmt.Errorf("duplicate standby device")
		}
		serials[text] = true
	}
	return nil
}
func validIdentity(text string) bool {
	if len(text) != 64 {
		return false
	}
	for _, c := range text {
		if !(c >= '0' && c <= '9' || c >= 'a' && c <= 'f') {
			return false
		}
	}
	return true
}
