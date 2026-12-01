package main

import "sort"

func pushIf(values *[]string, condition bool, name string) {
	if condition {
		*values = append(*values, name)
	}
}
func metric(value any, high float64) (float64, bool) {
	number, ok := numeric(value)
	return number, ok && number >= 0 && number <= high
}
func dedup(values []string) []string {
	result := []string{}
	seen := map[string]bool{}
	for _, value := range values {
		if !seen[value] {
			result = append(result, value)
			seen[value] = true
		}
	}
	return result
}
func classify(number float64, thresholds any, failure, warning string, low bool, failures, warnings *[]string) {
	var failed, warned bool
	if low {
		failed = number <= timeout(thresholds, "failure_below")
		warned = number <= timeout(thresholds, "warning_below")
	} else {
		failed = number >= timeout(thresholds, "failure")
		warned = number >= timeout(thresholds, "warning")
	}
	if failed {
		*failures = append(*failures, failure)
	} else if warned {
		*warnings = append(*warnings, warning)
	}
}

type resourceMetric struct {
	value                   any
	high                    float64
	field, failure, warning string
	low                     bool
}

func evaluateResources(host, pixel, thresholds any) ([]string, []string) {
	failures, warnings := []string{}, []string{}
	limits := get(thresholds, "resources")
	apply := func(values []resourceMetric, section, invalid string, valid bool) {
		for _, value := range values {
			if _, ok := metric(value.value, value.high); !ok {
				valid = false
			}
		}
		if !valid {
			failures = append(failures, invalid)
			return
		}
		for _, value := range values {
			number, _ := metric(value.value, value.high)
			classify(number, get(limits, section, value.field), value.failure, value.warning, value.low, &failures, &warnings)
		}
	}
	if yes(get(host, "ok")) {
		summary := get(host, "resource_summary")
		values := []resourceMetric{
			{get(summary, "memory", "used_percent"), 100, "memory_used_percent", "host_memory_pressure", "Host memory usage is above its warning threshold.", false},
			{get(summary, "root_disk", "used_percent"), 100, "root_disk_used_percent", "host_root_disk_pressure", "Host root disk usage is above its warning threshold.", false},
		}
		docker := asObject(get(summary, "docker"))
		keys := []string{}
		for key := range docker {
			keys = append(keys, key)
		}
		sort.Strings(keys)
		for _, key := range keys {
			row := docker[key]
			values = append(values,
				resourceMetric{get(row, "cpu_percent"), 10000, "container_cpu_percent", "host_container_cpu_pressure", "A Ticket container is above its CPU warning threshold.", false},
				resourceMetric{get(row, "memory_percent"), 100, "container_memory_percent", "host_container_memory_pressure", "A Ticket container is above its memory warning threshold.", false})
		}
		apply(values, "host", "host_resource_metrics_invalid", len(docker) > 0)
	}
	if yes(get(pixel, "ok")) {
		summary := get(pixel, "resources")
		apply([]resourceMetric{
			{get(summary, "battery", "level_percent"), 100, "battery_level_percent", "pixel_battery_critical", "Pixel battery level is below its warning threshold.", true},
			{get(summary, "battery", "temperature_c"), 100, "battery_temperature_c", "pixel_battery_temperature_critical", "Pixel battery temperature is above its warning threshold.", false},
			{get(summary, "thermal_status"), 6, "thermal_status", "pixel_thermal_critical", "Pixel thermal status is above its warning threshold.", false},
			{get(summary, "memory", "used_percent"), 100, "memory_used_percent", "pixel_memory_pressure", "Pixel memory usage is above its warning threshold.", false},
			{get(summary, "data_disk", "used_percent"), 100, "data_disk_used_percent", "pixel_data_disk_pressure", "Pixel data disk usage is above its warning threshold.", false},
		}, "pixel", "pixel_resource_metrics_invalid", true)
	}
	return dedup(failures), dedup(warnings)
}
func recoveryFailed(r any) bool {
	return get(r, "desired_stage") == "failed" || get(r, "desired_result") == "failed" || truth(get(r, "desired_failure")) || contains("blocked failed", str(get(r, "stream_stage"))) || get(r, "stream_result") == "failed" || truth(get(r, "stream_failure"))
}
func lifecycleValid(value any) bool {
	if exact(value, "lifecycle", "ok stuck_helper_count stuck_start_stop_count oldest_age_seconds") != nil || !yes(get(value, "ok")) {
		return false
	}
	helpers, h := integer(get(value, "stuck_helper_count"), 0, 64)
	parents, p := integer(get(value, "stuck_start_stop_count"), 0, 64)
	if !h || !p {
		return false
	}
	if helpers+parents == 0 {
		return get(value, "oldest_age_seconds") == nil
	}
	_, ok := integer(get(value, "oldest_age_seconds"), 61, 315576000)
	return ok
}
func checkFrame(value, limits any, failure string, failures, warnings *[]string) {
	age, ok := integer(value, 0, 1000000000000)
	if !ok || float64(age) > timeout(limits, "failure") {
		*failures = append(*failures, failure)
	} else if float64(age) > timeout(limits, "warning") {
		*warnings = append(*warnings, failure+": above the early-warning target but within the product freshness boundary.")
	}
}
func evaluateSnapshot(snapshot, thresholds, standby any) object {
	failures, warnings := []string{}, []string{}
	for _, name := range []string{"public", "host", "spacetime", "pixel"} {
		surface := get(snapshot, name)
		pushIf(&failures, !isObject(surface) || !yes(get(surface, "ok")), name+"_unhealthy")
	}
	devices, ok := standby.([]any)
	if !ok || len(devices) == 0 {
		warnings = append(warnings, "Only one physical Pixel is configured; standby failover cannot be proven without a second device.")
	}
	rf, rw := evaluateResources(get(snapshot, "host"), get(snapshot, "pixel"), thresholds)
	failures = append(failures, rf...)
	warnings = append(warnings, rw...)
	st, pixel := get(snapshot, "spacetime"), get(snapshot, "pixel")
	health := get(pixel, "health")
	pixelOK := yes(get(pixel, "ok"))
	known, active, warm := false, false, false
	mode := "unknown"
	if pixelOK {
		pushIf(&failures, !truth(get(pixel, "portrait_lock", "ok")), "portrait_unlocked")
		life := get(pixel, "ticket_lifecycle")
		if !lifecycleValid(life) {
			failures = append(failures, "pixel_ticket_lifecycle_metrics_invalid")
		} else {
			pushIf(&failures, asInt(get(life, "stuck_helper_count"), 0) > 0 || asInt(get(life, "stuck_start_stop_count"), 0) > 0, "pixel_ticket_lifecycle_stuck")
		}
	}
	if yes(get(st, "ok")) {
		desired := truth(get(st, "desired_active"))
		viewers := asInt(get(st, "viewer_count"), 0)
		active = desired || viewers > 0
		known = true
		mode = "no_active_viewer"
		if active {
			mode = "active_viewer"
		}
		relay := get(st, "relay_status")
		clients := asInt(get(st, "relay_video_clients"), 0)
		warmth := get(st, "page_open_warm")
		_, sessions := integer(get(warmth, "retained_sessions"), 1, 1000000)
		_, remaining := integer(get(warmth, "remaining_millis"), 1, warmMax)
		warm = active && clients == 0 && isObject(warmth) && sessions && remaining
		if warm {
			mode = "warm_no_viewer"
		}
		pushIf(&failures, asInt(get(st, "pending_stream_commands"), 0) != 0, "pending_stream_commands")
		if active {
			pushIf(&failures, !desired || viewers < 1, "viewer_desired_state_mismatch")
			relayAge, fresh := integer(get(st, "relay_report_age_millis"), 0, 1000000000000)
			pushIf(&failures, !fresh || relayAge > 5000, "relay_report_stale_or_unavailable")
			pushIf(&failures, get(st, "phone_stream_state") != "streaming" || !truth(get(st, "phone_desired_active")), "phone_report_not_streaming")
			pushIf(&failures, !truth(get(relay, "phone_connected")) || !truth(get(relay, "phone_desired")), "relay_phone_state_mismatch")
			pushIf(&failures, !contains("streaming", lowerString(get(relay, "phone_stream_state"))), "relay_phone_not_streaming")
			if warm {
				pushIf(&failures, !contains("idle live waiting_keyframe stale_recovering", str(get(st, "relay_stream_verdict"))), "warm_relay_unavailable")
				warnings = append(warnings, "Intentional page warmth has no browser video client; live picture freshness and browser/action proof were not assessed.")
			} else {
				pushIf(&failures, get(st, "relay_stream_verdict") != "live" || clients < 1, "relay_not_live")
				pushIf(&failures, !truth(get(relay, "live")), "relay_phone_state_mismatch")
				if clients == 0 {
					failure := "warm_hold_missing_or_expired"
					if warmth == nil {
						failure = "warm_state_coverage_unavailable"
					}
					failures = append(failures, failure)
				}
				checkFrame(get(st, "relay_last_frame_ago_millis"), get(thresholds, "relay_frame_age_millis"), "relay_frame_stale", &failures, &warnings)
			}
			if pixelOK {
				verdicts := "live"
				if warm {
					verdicts = "live waiting_keyframe stale_recovering"
				}
				pushIf(&failures, get(health, "session_state") != "live" || !truth(get(health, "stream_active")) || !contains(verdicts, str(get(health, "stream_verdict"))), "pixel_stream_not_live")
				hardware, pipeline := get(health, "hardware_h264"), get(health, "stream_pipeline")
				pushIf(&failures, !truth(get(hardware, "active")) || !truth(get(hardware, "available")) || !warm && get(hardware, "visibility") != "visible", "pixel_hardware_capture_not_visible")
				pushIf(&failures, asInt(get(pipeline, "video_clients"), 0) < 1 || !truth(get(pipeline, "encoder_running")), "pixel_pipeline_not_live")
				if !warm {
					checkFrame(get(health, "visible_frame_age_millis"), get(thresholds, "pixel_frame_age_millis"), "pixel_frame_stale", &failures, &warnings)
					checkFrame(get(pipeline, "last_frame_sent_ago_millis"), get(thresholds, "pixel_frame_age_millis"), "pixel_pipeline_frame_stale", &failures, &warnings)
				}
				if warm && get(health, "ticket_state") == "needs_attention" && get(health, "vivi_state") == "TICKET_DETAIL" && get(health, "ticket_goal_observation") == "paused" {
					warnings = append(warnings, "Intentional warmth has a retained ticket detail but no current ticket-goal observation; readiness was not assessed.")
				} else {
					pushIf(&failures, get(health, "ticket_state") != "live" || get(health, "vivi_state") != "TICKET_DETAIL", "pixel_ticket_state_not_live")
				}
				pushIf(&failures, isObject(get(health, "recovery")) && recoveryFailed(get(health, "recovery")), "pixel_recovery_failed")
			}
			warnings = append(warnings, "Authenticated browser proof was not collected by the standalone monitor; backend live proof remains authoritative for unattended checks.")
		} else {
			pushIf(&failures, desired || viewers != 0, "idle_desired_state_mismatch")
			if pixelOK {
				pushIf(&failures, truth(get(health, "stream_active")), "idle_pixel_stream_still_active")
				pushIf(&failures, get(health, "stream_verdict") != "idle", "idle_pixel_stream_verdict")
				session, ticket := str(get(health, "session_state")), str(get(health, "ticket_state"))
				pushIf(&failures, !contains("idle stopped client_disconnected", session) || !contains("idle stopped client_disconnected", ticket) || ticket != session, "idle_pixel_state_not_settled")
				value, isBoolean := get(health, "hardware_h264", "active").(bool)
				pushIf(&failures, !isBoolean || value, "idle_pixel_hardware_capture_active")
				pushIf(&failures, !yes(get(health, "hardware_h264", "available")), "pixel_hardware_capture_unavailable")
				pushIf(&failures, !isObject(get(health, "recovery")) || recoveryFailed(get(health, "recovery")), "pixel_recovery_failed")
			}
			verdict := get(st, "relay_stream_verdict")
			pushIf(&failures, verdict != nil && str(verdict) != "idle" && str(verdict) != "" || asInt(get(st, "relay_video_clients"), 0) != 0, "idle_relay_still_active")
		}
	}
	failures = dedup(failures)
	stream := "idle"
	if warm {
		stream = "warm"
	} else if known && active {
		stream = "live"
	}
	status := "healthy_" + stream
	verdict := stream
	if len(failures) > 0 {
		status = "degraded"
		verdict = "degraded"
	}
	var age any
	if known && active && !warm && pixelOK {
		age = get(health, "visible_frame_age_millis")
	}
	return object{"status": status, "viewer_mode": mode, "stream_verdict": verdict, "frame_age_millis": age, "failures": failures, "warnings": warnings}
}
