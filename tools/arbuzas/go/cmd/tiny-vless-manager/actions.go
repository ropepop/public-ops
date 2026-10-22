package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"time"
)

type unitState struct {
	Enabled bool `json:"enabled"`
	Active  bool `json:"active"`
}

func captureUnits() map[string]unitState {
	result := map[string]unitState{}
	for _, unit := range units {
		result[unit] = unitState{succeeds("systemctl", "is-enabled", "--quiet", unit), succeeds("systemctl", "is-active", "--quiet", unit)}
	}
	return result
}
func restoreUnits(states map[string]unitState) {
	run("systemctl", "daemon-reload")
	for _, unit := range sortedKeys(states) {
		state := states[unit]
		if state.Enabled {
			run("systemctl", "enable", unit)
		} else {
			command([]string{"systemctl", "disable", unit}, false, false, 120)
		}
		if state.Active {
			command([]string{"systemctl", "restart", unit}, false, false, 180)
		} else {
			command([]string{"systemctl", "stop", unit}, false, false, 120)
		}
	}
}
func activatePolicies() {
	for _, args := range [][]string{{"systemctl", "daemon-reload"}, {"systemctl", "enable", units[0]}, {"systemctl", "enable", units[2]}, {"systemctl", "restart", units[0]}, {"systemctl", "restart", units[2]}} {
		run(args...)
	}
	command([]string{"systemctl", "restart", units[1]}, false, true, 180)
}
func refreshNginx(changed bool) {
	run("systemctl", "daemon-reload")
	if changed {
		run("nginx", "-t")
		run("systemctl", "restart", "nginx.service")
	}
	require(succeeds("systemctl", "is-active", "--quiet", "nginx.service"), "nginx_inactive")
}
func restoreNginx() {
	run("systemctl", "daemon-reload")
	run("nginx", "-t")
	run("systemctl", "restart", "nginx.service")
}
func inspect() any {
	v := decode([]byte(output("docker", "inspect", container)), "container_inspect_invalid")
	array, ok := v.([]any)
	require(ok && len(array) == 1, "container_inspect_invalid")
	_, ok = array[0].(map[string]any)
	require(ok, "container_inspect_invalid")
	return array[0]
}
func compose(arguments []string, override string) {
	argv := []string{"docker", "compose", "--project-name", "tiny-vless", "--env-file", envPath, "-f", composePath}
	if override != "" {
		argv = append(argv, "-f", override)
	}
	argv = append(argv, arguments...)
	command(argv, false, true, 300)
}
func recreate(override string) {
	compose([]string{"up", "-d", "--no-build", "--pull", "never", "--force-recreate", "--no-deps", "3xui"}, override)
}
func waitRunning(expected string) {
	for i := 0; i < 60; i++ {
		healthy := false
		code := attempt(func() {
			v := inspect()
			healthy = equal(get(v, "State", "Running"), true) && (expected == "" || equal(get(v, "Image"), expected))
		})
		if code == "" && healthy {
			return
		}
		time.Sleep(time.Second)
	}
	panic(failure("container_not_running"))
}
func validImage(id string) bool { return matches(`^sha256:[0-9a-f]{64}$`, id) }
func validReference(reference string) bool {
	return reference != "" && len(reference) <= 512 && !strings.ContainsAny(reference, "\r\n\x00")
}
func rollbackContainer(id, reference string) {
	require(validImage(id), "rollback_image_invalid")
	require(validReference(reference), "rollback_image_reference_invalid")
	path, file := temporary("/run", "tiny-vless-rollback-")
	defer syscall.Unlink(path)
	defer file.Close()
	raw := []byte("services:\n  3xui:\n    image: " + string(jsonBytes(reference)) + "\n")
	n, err := file.Write(raw)
	checked(err)
	require(n == len(raw), "unexpected_failure")
	checked(file.Sync())
	recreate(path)
	waitRunning(id)
}
func writePending(id, reference string, saved []savedFile, states map[string]unitState, backup string) {
	require(!exists(pendingPath), "pending_rollback_exists")
	require(validImage(id), "rollback_image_invalid")
	require(validReference(reference), "rollback_image_reference_invalid")
	paths := map[string]bool{}
	values := map[string]snapshot{}
	for _, s := range saved {
		paths[s.Path] = true
		values[s.Path] = s.Value
	}
	require(allowedSnapshotPaths(paths), "pending_rollback_snapshot_incomplete")
	require(len(states) == len(units), "pending_rollback_unit_state_incomplete")
	for _, unit := range units {
		_, ok := states[unit]
		require(ok, "pending_rollback_unit_state_incomplete")
	}
	v := map[string]any{"version": 1, "database_backup": backup, "previous_image_id": id, "previous_image_reference": reference, "files": values, "units": states}
	parent := filepath.Dir(pendingPath)
	checked(os.MkdirAll(parent, 0777))
	owner(parent, 0, 0, true)
	mode(parent, 0700)
	atomic(pendingPath, append(jsonBytes(v), '\n'), 0600, 0, 0)
}

type pending struct {
	id, reference string
	saved         []savedFile
	states        map[string]unitState
	backup        string
}

func loadPending() pending {
	require(regular(pendingPath), "pending_rollback_missing")
	require(uint32(metadata(pendingPath).Mode)&07777 == 0600, "pending_rollback_mode_invalid")
	v := decode(read(pendingPath), "pending_rollback_invalid")
	_, ok := v.(map[string]any)
	require(ok && equal(get(v, "version"), json.Number("1")), "pending_rollback_invalid")
	backup := asString(get(v, "database_backup"))
	parent, _ := filepath.Split(backup)
	components := func(path string) string {
		var result []string
		for _, part := range strings.Split(path, "/") {
			if part != "" && part != "." {
				result = append(result, part)
			}
		}
		return strings.Join(result, "/")
	}
	validBackup := strings.HasPrefix(parent, "/") && components(parent) == components(backups) && regular(backup)
	if validBackup {
		m := metadata(backup)
		validBackup = m.Uid == 0 && uint32(m.Mode)&07777 == 0600
	}
	require(validBackup, "pending_rollback_database_invalid")
	id := asString(get(v, "previous_image_id"))
	require(validImage(id), "pending_rollback_invalid")
	reference := asString(get(v, "previous_image_reference"))
	require(reference != "", "pending_rollback_invalid")
	values, ok := get(v, "files").(map[string]any)
	require(ok, "pending_rollback_invalid")
	paths := map[string]bool{}
	for path := range values {
		paths[path] = true
	}
	require(allowedSnapshotPaths(paths), "pending_rollback_invalid")
	var saved []savedFile
	for _, path := range sortedKeys(values) {
		saved = append(saved, savedFile{path, parseSnapshot(values[path])})
	}
	rawStates, ok := get(v, "units").(map[string]any)
	require(ok && len(rawStates) == len(units), "pending_rollback_invalid")
	for _, unit := range units {
		_, ok := rawStates[unit]
		require(ok, "pending_rollback_invalid")
	}
	states := map[string]unitState{}
	for name, value := range rawStates {
		enabled, ok := get(value, "enabled").(bool)
		require(ok, "pending_rollback_invalid")
		active, ok := get(value, "active").(bool)
		require(ok, "pending_rollback_invalid")
		states[name] = unitState{enabled, active}
	}
	return pending{id, reference, saved, states, backup}
}
func clearPending() {
	require(!isSymlink(pendingPath), "pending_rollback_invalid")
	if exists(pendingPath) {
		checked(syscall.Unlink(pendingPath))
	}
}
func rollback() {
	p := loadPending()
	run("docker", "stop", "--time", "30", container)
	for _, suffix := range []string{"-wal", "-shm"} {
		path := dbPath + suffix
		if exists(path) {
			checked(syscall.Unlink(path))
		}
	}
	atomic(dbPath, read(p.backup), 0600, 0, 0)
	restoreManaged(p.saved)
	restoreNginx()
	rollbackContainer(p.id, p.reference)
	timer := p.states[units[2]]
	if timer.Enabled || timer.Active {
		command([]string{ratePath}, false, true, 180)
	}
	restoreUnits(p.states)
	clearPending()
}
func actionError(code, fallback string) string {
	if code == "unexpected_failure" {
		return fallback
	}
	return code
}
func adopt(source string) {
	requireRoot()
	validateSource(source)
	checked(os.MkdirAll(secrets, 0777))
	owner(secrets, 0, 0, true)
	mode(secrets, 0700)
	checked(os.MkdirAll(filepath.Dir(envPath), 0777))
	var created []string
	var swaps []swap
	var saved []savedFile
	states := captureUnits()
	code := attempt(func() {
		for _, link := range links {
			made := false
			if link[1] == certPath {
				made = copyCert(link[0], link[1])
			} else {
				made = copySecret(link[0], link[1])
			}
			if made {
				created = append(created, link[1])
			}
		}
		for _, link := range links {
			swaps = append(swaps, beginSwap(link[0], link[1]))
		}
		backupDatabase()
		var changed map[string]bool
		saved, changed = stage(source)
		refreshNginx(changed[nginxLimits])
		activatePolicies()
		canonicalReady()
		require(linksValid(), "compatibility_links_invalid")
		for i := range swaps {
			swaps[i].commit()
		}
	})
	if code != "" {
		restoration := attempt(func() {
			restoreManaged(saved)
			for i := len(swaps) - 1; i >= 0; i-- {
				swaps[i].rollback()
			}
			for i := len(created) - 1; i >= 0; i-- {
				remove(created[i])
			}
			restoreUnits(states)
			for _, s := range saved {
				if s.Path == nginxLimits {
					restoreNginx()
					break
				}
			}
		})
		require(restoration == "", "adopt_rollback_failed")
		panic(failure(actionError(code, "adopt_failed")))
	}
	printLine("tiny_vless_adopted=true\ncanonical_items_created=%d\ncompatibility_links_ready=true\ndatabase_backup_created=true\ncontainer_recreated=false\nmanaged_file_count=%d\nfirewall_unit_enabled=true\nrate_limit_timer_enabled=true", len(created), len(managedFiles(source)))
}
func deploy(source string, requested uint16, deferRollback bool) {
	requireRoot()
	validateSource(source)
	canonicalReady()
	require(linksValid(), "compatibility_links_invalid")
	previous := inspect()
	require(equal(get(previous, "State", "Running"), true), "predeploy_container_not_running")
	_, ok := get(previous, "Config").(map[string]any)
	require(ok, "predeploy_container_invalid")
	require(equal(get(previous, "Config", "Labels", "com.docker.compose.project"), "tiny-vless"), "predeploy_project_mismatch")
	id := asString(get(previous, "Image"))
	require(validImage(id), "predeploy_image_invalid")
	reference := asString(get(previous, "Config", "Image"))
	require(reference != "", "predeploy_image_reference_invalid")
	run("docker", "image", "inspect", imageReference(source))
	command([]string{"env", "ARBUZAS_RELEASE_ID=" + strings.TrimPrefix(imageReference(source), imageRepository+":"), "docker", "compose", "--project-name", "tiny-vless", "--env-file", envPath, "-f", filepath.Join(source, "docker-compose.yml"), "config", "--quiet"}, false, true, 300)
	states := captureUnits()
	var saved []savedFile
	recreated, pendingWritten := false, false
	code := attempt(func() {
		backup := backupDatabase()
		var changed map[string]bool
		saved, changed = stage(source)
		writePending(id, reference, saved, states, backup)
		pendingWritten = true
		preserveFloor()
		before := semanticFingerprint(backup)
		refreshNginx(changed[nginxLimits])
		compose([]string{"config", "--quiet"}, "")
		recreated = true
		recreate("")
		waitRunning("")
		activatePolicies()
		validateComponent(source, "standard", requested)
		require(semanticFingerprint(backup) == before, "profile_state_changed")
	})
	if code != "" {
		restoration := attempt(func() {
			if pendingWritten {
				if !deferRollback {
					rollback()
				}
			} else if len(saved) > 0 {
				restoreManaged(saved)
				restoreNginx()
				restoreUnits(states)
				if recreated {
					rollbackContainer(id, reference)
					activatePolicies()
				}
			}
		})
		require(restoration == "", "deploy_rollback_failed")
		panic(failure(actionError(code, "deploy_failed")))
	}
	printLine("tiny_vless_deployed=true\ndatabase_backup_created=true\ncontainer_recreated=true\nrollback_used=false\nfirewall_reapplied=true\nrate_limit_reapplied=true\nprofile_state_preserved=true\npending_rollback_ready=true\nstandard_validation_passed=true")
}
func validateAction(source, level string, port uint16) {
	requireRoot()
	v := validateComponent(source, level, port)
	printLine("tiny_vless_valid=true\nvalidation_level=%s\ndatabase_integrity=true", level)
	for _, key := range sortedKeys(v.counts) {
		printLine("%s=%d", key, v.counts[key])
	}
	printLine("container_project_valid=true\ncontainer_identity_valid=true\ncontainer_resources_valid=true\ncontainer_mounts_valid=true\ncontainer_listeners_valid=true\ncompatibility_links_valid=true")
	for _, key := range sortedKeys(v.hashes) {
		printLine("%s=%s", key, v.hashes[key])
	}
	if level != "fast" {
		matches := v.port != nil && *v.port == port
		printLine("nginx_config_valid=true\nnginx_limits_valid=true\nclearnet_listener_detected=true\nsubscription_response_valid=true\nsubscription_concealment_valid=true\nfirewall_valid=true\nbidirectional_100mbit_limit_valid=true\nrate_limit_timer_scheduled=true\nclearnet_port_matches_request=%t", matches)
	}
	if level == "full" {
		printLine("tailscale_target_routes_valid=true\ntailscale_non_target_routes_present=true")
	}
}
