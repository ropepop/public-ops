package main

import (
	"math"
	"strconv"
	"strings"
)

func selectPixelHealth(h any) object {
	r := get(h, "recovery")
	goalObservation := "unknown"
	if get(h, "ticketState", "lastReason") == "ticket_goal_observation_paused" {
		goalObservation = "paused"
	}
	failure := func(field string) any {
		value := get(r, field)
		if value == nil || value == "" {
			return value
		}
		return enumValue(value, recoveryFailures, "reported", true)
	}
	return object{
		"ok": boolValue(get(h, "ok")), "session_state": enumValue(get(h, "sessionState"), sessionStates, "other", true), "stream_active": boolValue(get(h, "streamActive")), "stream_verdict": enumValue(get(h, "streamVerdict"), streamVerdicts, "other", true),
		"visible_frame_age_millis": optionalInt(get(h, "streamPipeline", "lastFrameSentAgoMillis"), -1, 1000000000000),
		"hardware_h264":            object{"active": boolValue(get(h, "hardwareH264", "active")), "available": boolValue(get(h, "hardwareH264", "available")), "visibility": enumValue(get(h, "hardwareH264", "lastVisibilityCheckResult"), visibility, "other", true)},
		"stream_pipeline":          object{"video_clients": optionalInt(get(h, "streamPipeline", "videoClients"), 0, 1000000000000), "encoder_running": boolValue(get(h, "hardwareH264", "active")), "last_frame_sent_ago_millis": optionalInt(get(h, "streamPipeline", "lastFrameSentAgoMillis"), -1, 1000000000000)},
		"ticket_state":             enumValue(get(h, "ticketState", "state"), ticketStates, "other", true), "vivi_state": enumValue(get(h, "viviState", "state"), viviStates, "OTHER_VIVI", false),
		"ticket_goal_observation": goalObservation,
		"recovery":                object{"desired_stage": enumValue(get(r, "desiredRecoveryStage"), recoveryStages, "other", true), "desired_result": enumValue(get(r, "lastDesiredRecoveryResult"), recoveryResults, "other", true), "desired_failure": failure("lastDesiredRecoveryFailureReason"), "stream_stage": enumValue(get(r, "streamStage"), recoveryStages, "other", true), "stream_result": enumValue(get(r, "lastStreamRecoveryResult"), recoveryResults, "other", true), "stream_failure": failure("lastStreamRecoveryFailureReason")},
	}
}
func pixelContract(h any) bool {
	hardware, recovery := get(h, "hardwareH264"), get(h, "recovery")
	if !isBool(get(h, "ok")) || !isBool(get(h, "streamActive")) || !rawEnum(get(h, "sessionState"), sessionStates, true) || !rawEnum(get(h, "streamVerdict"), streamVerdicts, true) || !isObject(hardware) || !isBool(get(hardware, "active")) || !isBool(get(hardware, "available")) || !rawEnum(get(hardware, "lastVisibilityCheckResult"), visibility, true) || !isObject(recovery) || !rawEnum(get(recovery, "streamStage"), recoveryStages, true) || !rawEnum(get(recovery, "lastStreamRecoveryResult"), recoveryResults, true) {
		return false
	}
	for _, field := range []string{"lastStreamRecoveryFailureReason", "lastDesiredRecoveryFailureReason"} {
		if value := get(recovery, field); value != nil {
			if _, ok := value.(string); !ok {
				return false
			}
		}
	}
	// Keep the pre-cutover report fields while the current V1 reporter uses them.
	for _, field := range []struct{ name, allowed string }{{"desiredRecoveryStage", recoveryStages}, {"lastDesiredRecoveryResult", recoveryResults}} {
		if value, exists := asObject(recovery)[field.name]; exists && !rawEnum(value, field.allowed, true) {
			return false
		}
	}
	if !isObject(get(h, "ticketState")) || !rawEnum(get(h, "ticketState", "state"), ticketStates, true) || !isObject(get(h, "viviState")) || !rawEnum(get(h, "viviState", "state"), viviStates, false) {
		return false
	}
	if !yes(get(h, "streamActive")) {
		return true
	}
	_, clients := integer(get(h, "streamPipeline", "videoClients"), 0, 1000000000000)
	_, age := integer(get(h, "streamPipeline", "lastFrameSentAgoMillis"), 0, 1000000000000)
	return isObject(get(h, "streamPipeline")) && clients && age
}
func parseBattery(output string) any {
	fields := map[string]int64{}
	for _, line := range lines(output, 128) {
		field, value, found := strings.Cut(strings.TrimSpace(line), ":")
		if !found || !contains("level status temperature", field) {
			continue
		}
		value = strings.TrimSpace(value)
		if !digits(strings.TrimPrefix(value, "-")) {
			continue
		}
		if number, err := strconv.ParseInt(value, 10, 64); err == nil {
			fields[field] = number
		}
	}
	level, l := fields["level"]
	status, s := fields["status"]
	temperature, t := fields["temperature"]
	if !l || !s || !t || level < 0 || level > 100 {
		return nil
	}
	return object{"level_percent": level, "temperature_c": rounded(float64(temperature)/10, 1), "status_code": status}
}
func elapsedSeconds(raw string) (int64, bool) {
	day, clock, hasDay := strings.Cut(raw, "-")
	days := int64(0)
	if hasDay {
		value, err := strconv.ParseInt(day, 10, 64)
		if err != nil {
			return 0, false
		}
		days = value
	} else {
		clock = raw
	}
	for _, c := range raw {
		if !(c >= '0' && c <= '9' || c == '-' || c == ':') {
			return 0, false
		}
	}
	parts := strings.Split(clock, ":")
	numbers := make([]int64, len(parts))
	for i, part := range parts {
		value, err := strconv.ParseInt(part, 10, 64)
		if err != nil || value < 0 {
			return 0, false
		}
		numbers[i] = value
	}
	if days < 0 {
		return 0, false
	}
	if len(numbers) == 3 {
		h, m, s := numbers[0], numbers[1], numbers[2]
		if h >= 24 || m >= 60 || s >= 60 || days > math.MaxInt64/86400 {
			return 0, false
		}
		seconds := h*3600 + m*60 + s
		base := days * 86400
		if base > math.MaxInt64-seconds {
			return 0, false
		}
		return base + seconds, true
	}
	if len(numbers) == 2 && days == 0 && !hasDay && numbers[1] < 60 {
		m, s := numbers[0], numbers[1]
		if m > math.MaxInt64/60 || m*60 > math.MaxInt64-s {
			return 0, false
		}
		return m*60 + s, true
	}
	return 0, false
}
func lifecycle(output string) object {
	rows := []string{}
	for _, line := range lines(output, 128) {
		if strings.TrimSpace(line) != "" {
			rows = append(rows, line)
		}
	}
	bad := object{"ok": false, "stuck_helper_count": 0, "stuck_start_stop_count": 0, "oldest_age_seconds": nil}
	if len(rows) == 0 {
		return bad
	}
	header := strings.Fields(rows[0])
	if len(header) < 6 {
		return bad
	}
	expected := []string{"PID", "PPID", "ELAPSED", "STAT", "NAME", "ARGS"}
	for i, key := range expected {
		if header[i] != key {
			return bad
		}
	}
	parents := map[int64]int64{}
	type helper struct{ parent, age int64 }
	helpers := []helper{}
	for _, line := range rows[1:] {
		fields := strings.Fields(line)
		if len(fields) < 6 {
			continue
		}
		pid, e1 := strconv.ParseInt(fields[0], 10, 64)
		parent, e2 := strconv.ParseInt(fields[1], 10, 64)
		age, ok := elapsedSeconds(fields[2])
		if e1 != nil || e2 != nil || !ok {
			continue
		}
		oldLifecycle := len(fields) >= 7 && fields[4] == "sh" && fields[5] == "sh" && contains("/data/local/pixel-stack/bin/pixel-ticket-start.sh /data/local/pixel-stack/bin/pixel-ticket-stop.sh", fields[6])
		nativeLifecycle := len(fields) >= 7 && fields[5] == "/data/local/pixel-stack/bin/pixel-runtime-cleanup" && contains("pixel-ticket-start.sh pixel-ticket-stop.sh", fields[6])
		if oldLifecycle || nativeLifecycle {
			parents[pid] = age
		} else if len(fields) == 7 && fields[4] == "tr" && fields[5] == "tr" && contains(`\000 \0 \x00`, fields[6]) {
			helpers = append(helpers, helper{parent, age})
		}
	}
	countParents, countHelpers := 0, 0
	var oldest any
	for pid, age := range parents {
		if age <= 60 {
			delete(parents, pid)
			continue
		}
		countParents++
		if oldest == nil || age > asInt(oldest, 0) {
			oldest = age
		}
	}
	for _, helper := range helpers {
		_, hasParent := parents[helper.parent]
		if helper.age > 60 && (helper.parent == 1 || hasParent) {
			countHelpers++
			if oldest == nil || helper.age > asInt(oldest, 0) {
				oldest = helper.age
			}
		}
	}
	return object{"ok": true, "stuck_helper_count": countHelpers, "stuck_start_stop_count": countParents, "oldest_age_seconds": oldest}
}
func pixelResources(c any) object {
	battery := adb(c, "shell", "dumpsys", "battery")
	thermal := adb(c, "shell", "dumpsys", "thermalservice")
	memory := adb(c, "shell", "cat", "/proc/meminfo")
	disk := adb(c, "shell", "df", "-Pk", "/data")
	var parsedBattery, parsedThermal, parsedMemory, parsedDisk any
	if battery.code == 0 {
		parsedBattery = parseBattery(battery.out)
	}
	if thermal.code == 0 {
		for _, line := range strings.Split(thermal.out, "\n") {
			key, value, found := strings.Cut(strings.TrimSpace(line), ":")
			if found && strings.EqualFold(key, "Thermal Status") {
				if number, err := strconv.ParseInt(strings.TrimSpace(value), 10, 64); err == nil && number >= 0 {
					parsedThermal = number
					break
				}
			}
		}
	}
	if memory.code == 0 {
		parsedMemory = parseMeminfo(memory.out)
	}
	if disk.code == 0 {
		parsedDisk = parseDisk(disk.out)
	}
	return object{"ok": parsedBattery != nil && parsedThermal != nil && parsedMemory != nil && parsedDisk != nil, "battery": parsedBattery, "thermal_status": parsedThermal, "memory": parsedMemory, "data_disk": parsedDisk}
}
func collectPixel(c any) object {
	state := adb(c, "get-state")
	adbState := enumValue(strings.TrimSpace(state.out), "device offline unauthorized unknown", "other", true)
	result := object{"ok": false, "adb_state": adbState}
	if state.code != 0 || adbState != "device" {
		result["error"] = "adb_unreachable"
		return result
	}
	command := quote(str(get(c, "curl_path"))) + " -fsS --max-time 5 " + quote(str(get(c, "health_url")))
	response := adb(c, "shell", "su", "-c", command)
	var health object
	if response.code == 0 {
		health = safeJSON(strings.TrimSpace(response.out))
	}
	if len(health) == 0 {
		result["error"] = "pixel_health_unavailable"
		return result
	}
	result["observed_at"] = observedText(observedNow())
	rotation := adb(c, "shell", "settings", "get", "system", "accelerometer_rotation")
	userRotation := adb(c, "shell", "settings", "get", "system", "user_rotation")
	rotations := [2]int64{asInt(strings.TrimSpace(rotation.out), -1), asInt(strings.TrimSpace(userRotation.out), -1)}
	resources := pixelResources(c)
	life := adb(c, "shell", "su", "-c", lifecycleCommand)
	lifeText := ""
	if life.code == 0 {
		lifeText = life.out
	}
	lifeSummary := lifecycle(lifeText)
	contract := pixelContract(health)
	portrait := rotations == [2]int64{0, 0}
	result["ok"] = yes(health["ok"]) && contract && portrait && yes(resources["ok"]) && yes(lifeSummary["ok"])
	result["health_contract_ok"] = contract
	result["health"] = selectPixelHealth(health)
	result["portrait_lock"] = object{"ok": portrait, "accelerometer_rotation": rotations[0], "user_rotation": rotations[1]}
	result["resources"] = resources
	result["ticket_lifecycle"] = lifeSummary
	return result
}
