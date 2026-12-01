package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.json.JsonPrimitive

/** Keeps durable Ticket traces useful without copying client identity or arbitrary runtime text. */
internal object TicketTracePrivacy {
  private val dateWorkFields = setOf("date_prepare_us", "date_group_us", "date_glyph_us", "date_rows_us")
  private val numericFields = TicketActionTiming.Phase.entries.map { it.field }.toSet() +
    TicketActionTiming.ProofStage.entries.flatMap { it.fields } +
    setOf("private_samples", "prep_runs", "prep_hits", "prep_join", "prep_full", "prep_jobs", "date_age_ms", "pair_age_ms",
    "rejected_date_age_ms", "rejected_pair_age_ms",
    "blocked_ms",
    "bytes",
    "clients",
    "count",
    "cards_count",
    "date_ranges_count",
    "controls_count",
    "candidate_cards_count",
    "associated_controls_count",
    "classifier_us",
    "date_reader_us",
    "capture_us",
    "capture_session_ended_ago_ms",
    "helper_pid",
    "pre_exec_pid",
    "main_pid",
    "crash_frame_count",
    "crash_lookup_reads",
    "crash_window_start_ms",
    "crash_window_end_ms",
    "capture_cpu_us",
    "readback_us",
    "readback_cpu_us",
    "gpu_readback_us",
    "gpu_wait_us",
    "normalize_us",
    "normalize_cpu_us",
    "recognizer_us",
    "recognizer_cpu_us",
    "recognizer_gc_count",
    "recognizer_gc_ms",
    "date_prepare_us",
    "date_group_us",
    "date_glyph_us",
    "date_rows_us",
    "pair_span_ms",
    "latest_cards_count",
    "registration_cards_count",
    "activated_cards_count",
    "eligible_cards_count",
    "requested_probes",
    "received_probes",
    "typed_probes",
    "unknown_probes",
    "observed_age_ms",
    "suppressed_count",
    "database_to_finished_ms",
    "database_to_first_tap_ms",
    "database_to_popup_ready_ms",
    "database_to_browser_ack_ms",
    "database_to_phone_ms",
    "database_to_result_ms",
    "duration_ms",
    "portrait_ms",
    "elapsed_ms",
    "exit_code",
    "tap_x",
    "tap_y",
    "fps",
    "frame_age_ms",
    "frame_sequence",
    "frames",
    "generation",
    "height",
    "hierarchy_len",
    "last_fresh_frame_age_ms",
    "nodes",
    "phone_to_input_typed_ms",
    "phone_to_first_input_ms",
    "phone_to_first_tap_ms",
    "phone_to_marker_ready_ms",
    "phone_to_ok_tap_ms",
    "phone_to_popup_ready_ms",
    "phone_to_result_ms",
    "phone_to_ticket_detail_ready_ms",
    "phone_to_gate_ms",
    "phone_to_browser_ack_ms",
    "phone_to_cleanup_ms",
    "portrait_ms",
    "preflight_ms",
    "popup_open_ms",
    "popup_to_first_input_ms",
    "startup_fps",
    "startup_frames",
    "stdout_len",
    "timeout_ms",
    "total_ms",
    "video_clients",
    "width"
  )
  private val booleanFields = setOf(
    "shell_started", "main_started", "marker_pids_match", "capture_requested", "main_completed",
    "uncaught_handler", "observation_valid",
    "capture_job_active",
    "capture_process_alive",
    "capture_stop_in_progress",
    "registration_reproof_used",
    "registration_date_refresh_used",
    "prep_reused", "prep_discarded",
    "prep_retained_pair",
    "accepted_demand", "prep_eligible", "prep_cached", "owners_clear",
    "opener_proved", "opener_permitted", "repair_ok", "repair_cleaned",
    "active",
    "available",
    "cleaned",
    "complete",
    "control_sensitive",
    "fresh_frame_ready",
    "focused",
    "h264_active",
    "interactive",
    "list_observed",
    "home_observed",
    "detail_observed",
    "validity_known",
    "validity_current",
    "ok",
    "popup_input_present",
    "popup_edit_text_present",
    "popup_label_present",
    "popup_submit_present",
    "popup_surface_proved",
    "recovered",
    "stream_active",
    "success",
    "video",
    "wake_in_progress"
  )
  private val token = Regex("(?:^|\\s)([a-z][a-z0-9_]*)=([^\\s]+)")
  private val eventToken = Regex("^[a-z][a-z0-9_]{0,95}$")
  private val eventPrefixes = setOf(
    "session_", "spacetime_", "startup_phase_", "hardware_", "stream_", "recovery_",
    "display_capture", "loading_", "client_", "keyframe", "ticket_brightness_",
    "latest_ticket_reselect_", "control_code_", "ticket_control_code_", "ticket_card_",
    "wake_", "fast_public_open_"
  )
  private val failurePrefixes = setOf(
    "ticket_action_", "ticket_service_", "ticket_server_", "ticket_screen_",
    "ticket_foreground_", "ticket_phone_automation_",
    "service_destroy_", "phone_portrait_", "keyboard_clamp_", "video_client_",
    "http_request_", "blackout_overlay_"
  )
  private val failureSuffixes = setOf("failed", "unproved", "unverified", "timeout", "blocked")
  private val exactEvents = setOf(
    "display_readiness", "ticket_action_timing", "ticket_action_proof_timing", "ticket_action_preparation_timing", "ticket_state_event", "ticket_slider_start_unknown", "ticket_slider_semantic_missing",
    "ticket_slider_semantic_unstable", "ticket_slider_semantic_fence_changed",
    "vivi_hard_reset", "vivi_reauth_package_clear", "display_capture_blocked"
  )
  private val workerStates = setOf("absent", "starting", "active", "idle")
  private val fixedValues = mapOf(
    "picture_handoff" to setOf("no_picture", "different_picture", "proof_not_fresh", "date_not_current", "detail_unproved", "retained", "no_raw_proof", "terminal_ineligible"),
    "device_worker" to workerStates,
    "input_worker" to workerStates,
    "wake_worker" to workerStates,
    "foreground_worker" to workerStates,
    "startup_condition" to setOf("pending_exec_init_missing", "other", "empty"),
    "crash_thread" to setOf("main", "other", "unknown"),
    "candidate_snapshot_failure" to TicketRegistrationEvidenceFailure.entries.map { it.wireName }.toSet(),
    "candidate_discard_reason" to TicketActionTiming.CandidateDiscard.entries.map { it.wireName }.toSet(),
    "lane_holder" to ControlCodePhoneMutationLane.Owner.entries.map { it.wireName }.toSet() + "none",
    "registration_failure_stage" to TicketActionTiming.RegistrationFailureStage.entries.map { it.wireName }.toSet(),
    "registration_failure" to TicketRegistrationEvidenceFailure.entries.map { it.wireName }.toSet(),
    "probe_mode" to setOf("full", "current"),
    "proof_path" to setOf("requested", "capture_only", "capture_only_renewal"),
    "observed_screen" to TicketVisualPhoneState.entries.map { it.wireName }.toSet(),
    "prior_screen" to setOf("busy", "capture_unavailable", "ticket_detail_activated", "ticket_detail_unused",
      "login", "blocked", "ticket_list", "unknown"),
    "proof_failure" to setOf("source_changed", "probe_not_dispatched", "probe_reply_missing", "probe_invalid",
      "screen_unknown", "capture_disagreed"),
    "selection_failure" to setOf("opener_not_permitted", "unresolved_card_target", "eligible_card_missing", "target_missing"),
    "failure_stage" to setOf("engine_busy", "shell_start", "pre_main", "exec_init", "timeout", "process", "decode"),
    "capture_cleanup_result" to setOf("not_run", "cleanup_ok", "cleanup_leftovers",
      "direct_cleanup_timeout", "direct_cleanup_failed", "start_cleanup_reused_clean_stop",
      "post_start_sanity_ok", "post_start_sanity_stale_processes", "unknown"),
    "terminal_status" to setOf("succeeded", "failed", "needs_attention", "cancelled", "pending", "running", "idle"),
    "terminal_stage" to setOf("not_dispatched", "retry_not_dispatched", "outcome_unknown", "complete", "other"),
    "level" to setOf("info", "warn", "error"),
    "streamState" to setOf(
      "idle", "starting", "streaming", "live", "control_transition", "control_active",
      "control_exit", "soft_recovery", "needs_attention", "client_disconnected", "unavailable",
      "stopped"
    ),
    "captureMode" to setOf("idle", "display_hardware_h264"),
    "hardwareH264State" to setOf("idle", "starting", "active", "restarting", "unavailable"),
    "hardwareH264HelperState" to setOf("unavailable", "installed", "ready", "capture_blocked"),
    "hardwareH264Visibility" to setOf("not_run", "visible", "blocked", "unknown"),
    "streamWatchdogStage" to setOf(
      "idle", "watching", "waiting_phone_ready", "healthy", "waiting_startup", "waiting_frame",
      "waiting_encoder", "cooldown", "recovering", "blocked"
    ),
    "lastStreamWatchdogAction" to setOf(
      "none", "keep_active", "wait_first_frame", "restart_capture_engine", "display_capture_blocked"
    )
  )

  private val crashIdentifierPatterns = mapOf(
    "crash_bottom_frame_class" to Regex("[A-Za-z_$][A-Za-z0-9_$]*(?:\\.[A-Za-z_$][A-Za-z0-9_$]*)*"),
    "crash_zygote_method" to Regex("[A-Za-z_$][A-Za-z0-9_$]*")
  )

  private fun crashIdentifierValue(field: String, value: String): String? =
    value.takeIf { it.length <= (if (field == "crash_zygote_method") 64 else 256) &&
      crashIdentifierPatterns[field]?.matches(it) == true }

  fun allowlistedFields(detail: String): Map<String, String> {
    if (detail.isBlank()) return emptyMap()
    return buildMap {
      token.findAll(detail).forEach { match ->
        val key = match.groupValues[1]
        val value = match.groupValues[2]
        when {
          key in dateWorkFields -> dateWorkValue(value)?.let { put(key, value) }
          key in numericFields && value.matches(Regex("-?[0-9]{1,18}")) -> put(key, value)
          key in booleanFields && value in setOf("true", "false") -> put(key, value)
          key in crashIdentifierPatterns -> crashIdentifierValue(key, value)?.let { put(key, it) }
          value in fixedValues[key].orEmpty() -> put(key, value)
        }
      }
    }
  }

  fun eventName(value: String): String? {
    if (!eventToken.matches(value)) return null
    return value.takeIf {
      it in exactEvents || eventPrefixes.any(it::startsWith) ||
        (failurePrefixes.any(it::startsWith) && failureSuffixes.any(it::endsWith))
    }
  }

  fun cardSelectionFields(observation: TicketVisualActionObservation,
    target: TicketVisualActionTarget): Map<String, String> = mapOf(
    "observed_screen" to observation.state.wireName,
    "opener_proved" to (observation.discoveryBounds != null).toString(),
    "opener_permitted" to (observation.unusedDiscoveryBoundsFor(target) != null).toString(),
    "selection_failure" to when {
      observation.discoveryBounds != null && observation.unusedDiscoveryBoundsFor(target) == null -> "opener_not_permitted"
      observation.cards.isEmpty() -> "unresolved_card_target"
      observation.latestRegistrationCard() == null -> "eligible_card_missing"
      else -> "target_missing"
    },
    "cards_count" to observation.cards.size.coerceAtMost(64).toString(),
    "latest_cards_count" to observation.cards.count { it.latest }.coerceAtMost(64).toString(),
    "registration_cards_count" to observation.cards.count { it.registrationBounds != null }.coerceAtMost(64).toString(),
    "activated_cards_count" to observation.cards.count { it.activatedDetailBounds != null }.coerceAtMost(64).toString(),
    "eligible_cards_count" to observation.cards.count { it.latest && it.registrationBounds != null }.coerceAtMost(64).toString(),
    "list_observed" to (observation.state == TicketVisualPhoneState.TICKET_LIST).toString(),
    "home_observed" to (observation.state == TicketVisualPhoneState.VIVI_HOME).toString(),
    "detail_observed" to (observation.state in setOf(TicketVisualPhoneState.UNACTIVATED_DETAIL,
      TicketVisualPhoneState.ACTIVATED_DETAIL)).toString(),
    "validity_known" to (observation.detailValidityCurrent != null).toString(),
    "validity_current" to (observation.detailValidityCurrent == true).toString()
  )

  /** Helper-only work measurements; -1 means that stage was deliberately not searched. */
  fun probeFields(fields: Map<String, String>): Map<String, String> = buildMap {
    fields["probe_mode"]?.takeIf { it in setOf("full", "current") }?.let { put("probe_mode", it) }
    for (key in setOf("date_ranges_count", "controls_count", "candidate_cards_count", "associated_controls_count")) {
      fields[key]?.toLongOrNull()?.takeIf { it in -1L..64L }?.let { put(key, it.toString()) }
    }
    for (key in setOf("classifier_us", "date_reader_us", "capture_us", "capture_cpu_us",
      "readback_us", "readback_cpu_us", "gpu_readback_us", "gpu_wait_us", "normalize_us", "normalize_cpu_us", "recognizer_us", "recognizer_cpu_us",
      "date_prepare_us", "date_group_us", "date_glyph_us", "date_rows_us")) {
      fields[key]?.toLongOrNull()?.takeIf { it in 0L..60_000_000L }?.let { put(key, it.toString()) }
    }
    fields["recognizer_gc_count"]?.toLongOrNull()?.takeIf { it in 0L..1_000_000L }
      ?.let { put("recognizer_gc_count", it.toString()) }
    fields["recognizer_gc_ms"]?.toLongOrNull()?.takeIf { it in 0L..60_000L }
      ?.let { put("recognizer_gc_ms", it.toString()) }
  }

  fun fixedValue(field: String, value: String): String {
    return value.takeIf { it in fixedValues[field].orEmpty() } ?: "unknown"
  }

  fun numericValue(value: String, allowNegative: Boolean = false): String {
    val pattern = if (allowNegative) Regex("-?[0-9]{1,18}") else Regex("[0-9]{1,18}")
    return value.takeIf(pattern::matches).orEmpty()
  }


  fun numericJsonValue(value: String, allowNegative: Boolean = false): JsonPrimitive? {
    return numericValue(value, allowNegative).toLongOrNull()?.let(::JsonPrimitive)
  }

  fun booleanJsonValue(value: String): JsonPrimitive? {
    return when (value) {
      "true" -> JsonPrimitive(true)
      "false" -> JsonPrimitive(false)
      else -> null
    }
  }

  fun typedFieldValue(field: String, value: String): JsonPrimitive? {
    return when (field) {
      in dateWorkFields -> dateWorkValue(value)?.let(::JsonPrimitive)
      in numericFields -> numericJsonValue(value, allowNegative = true)
      in booleanFields -> booleanJsonValue(value)
      in crashIdentifierPatterns -> crashIdentifierValue(field, value)?.let(::JsonPrimitive)
      in fixedValues -> value.takeIf { it in fixedValues[field].orEmpty() }?.let(::JsonPrimitive)
      else -> null
    }
  }

  private fun dateWorkValue(value: String): Long? =
    numericValue(value).toLongOrNull()?.takeIf { it in 0L..60_000_000L }
}

/** Only repeated capture failures are coalesced; action and terminal delivery never pass this gate. */
internal class TicketCaptureDiagnosticWindow {
  private val windows = mutableMapOf<String, Pair<Long, Long>>()
  @Synchronized fun admit(key: String, nowMillis: Long): Long? {
    if (key.startsWith("display_capture_monitoring_pre_main_failed:") ||
      key.startsWith("display_capture_monitoring_shell_start_failed:") ||
      key.startsWith("display_capture_monitoring_exec_init_failed:")) return 0L
    val prior = windows[key]
    if (prior != null && nowMillis - prior.first in 0L until 60_000L) {
      windows[key] = prior.first to (prior.second + 1L).coerceAtMost(1_000_000L)
      return null
    }
    if (windows.size >= 32 && key !in windows) windows.remove(windows.keys.first())
    windows[key] = nowMillis to 0L
    return prior?.second ?: 0L
  }
}
