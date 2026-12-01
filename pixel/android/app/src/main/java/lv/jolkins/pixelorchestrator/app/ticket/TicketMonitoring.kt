package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.Serializable
import lv.jolkins.pixelorchestrator.deviceexec.DeviceResult

internal const val TICKET_MONITOR_INTERVAL_MILLIS = 5 * 60_000L
internal const val TICKET_MONITOR_FRESH_MILLIS = 30_000L
private const val TICKET_MONITOR_RECHECK_MILLIS = 15_000L
private const val TICKET_MONITOR_RECHECK_WINDOW_MILLIS = 3 * 60_000L
internal const val TICKET_CAPTURE_PRE_EXEC_MARKER = "CAPTURE_PRE_EXEC"
private fun ticketMonitoringMarkerPid(result: DeviceResult, marker: String): Long? =
  (result.stdout.lineSequence() + result.stderr.lineSequence())
    .mapNotNull { Regex("${Regex.escape(marker)} pid=([0-9]{1,10})")
      .matchEntire(it)?.groupValues?.get(1)?.toLongOrNull() }
    .filter { it in 2..Int.MAX_VALUE.toLong() }.toList().singleOrNull()

internal fun ticketMonitoringHelperPid(result: DeviceResult): Long? =
  ticketMonitoringMarkerPid(result, TicketUserDisplayCaptureMain.START_MARKER)
    ?: ticketMonitoringMarkerPid(result, TICKET_CAPTURE_PRE_EXEC_MARKER)

internal fun ticketMonitoringMainCompleted(result: DeviceResult): Boolean {
  val pid = ticketMonitoringHelperPid(result) ?: return false
  return ticketMonitoringMarkerPid(result, TicketUserDisplayCaptureMain.COMPLETE_MARKER) == pid
}

internal fun ticketMonitoringLifetimeFields(result: DeviceResult): Map<String, String> = buildMap {
  val shellPid = ticketMonitoringMarkerPid(result, TICKET_CAPTURE_PRE_EXEC_MARKER)
  val mainPid = ticketMonitoringMarkerPid(result, TicketUserDisplayCaptureMain.START_MARKER)
  val pid = ticketMonitoringHelperPid(result)
  shellPid?.let { put("pre_exec_pid", it.toString()) }
  mainPid?.let { put("main_pid", it.toString()) }
  pid?.let { put("helper_pid", it.toString()) }
  put("shell_started", (shellPid != null).toString())
  put("main_started", (mainPid != null).toString())
  put("marker_pids_match", (shellPid != null && shellPid == mainPid).toString())
  put("capture_requested", (pid != null &&
    ticketMonitoringMarkerPid(result, TicketUserDisplayCaptureMain.REQUEST_MARKER) == pid).toString())
  put("main_completed", ticketMonitoringMainCompleted(result).toString())
  put("uncaught_handler", (result.stdout.lineSequence() + result.stderr.lineSequence())
    .any { it == TicketUserDisplayCaptureMain.UNCAUGHT_MARKER }.toString())
}

internal fun ticketMonitoringFailureStage(result: DeviceResult, startupCondition: String = "other"): String? {
  if (result.ok) return null
  return when {
    startupCondition == "pending_exec_init_missing" -> "exec_init"
    result.exitCode == 124 -> "timeout"
    else -> "process"
  }
}

internal data class TicketMonitoringCrash(
  val condition: String = "empty",
  val thread: String = "unknown",
  val frameCount: Int = 0,
  val bottomFrameClass: String = "unknown",
  val zygoteMethod: String = "unknown"
) {
  fun fields() = mapOf("startup_condition" to condition, "crash_thread" to thread,
    "crash_frame_count" to frameCount.toString(), "crash_bottom_frame_class" to bottomFrameClass,
    "crash_zygote_method" to zygoteMethod)
}

/** Only bounded identifiers and the manually verified condition leave this parser. */
internal fun ticketMonitoringCrash(log: String, helperPid: Long,
  startedAt: Long, endedAt: Long): TicketMonitoringCrash {
  val payloads = log.lineSequence().mapNotNull { line ->
    val fields = line.trim().split(Regex("\\s+"), limit = 5)
    if (fields.size != 5 || fields[1].toLongOrNull() != helperPid) return@mapNotNull null
    val at = fields[0].toBigDecimalOrNull()?.movePointRight(3)?.toLong() ?: return@mapNotNull null
    fields[4].substringAfter(": ", "").takeIf { at in startedAt..endedAt }
  }.toList()
  if (payloads.isEmpty()) return TicketMonitoringCrash()
  val frame = Regex("at ([A-Za-z_$][A-Za-z0-9_$.]{0,255})\\.([A-Za-z_$][A-Za-z0-9_$]{0,63})\\([^)]*\\)")
  val known = payloads.indexOfFirst { it == "java.lang.IllegalStateException: pendingExecInit is null" }
  val start = if (known >= 0) known + 1 else payloads.indexOfFirst { frame.matches(it.trim()) }.coerceAtLeast(0)
  val frames = payloads.drop(start).map { it.trim() }.takeWhile(frame::matches)
  val parsed = frames.mapNotNull(frame::matchEntire)
  val thread = payloads.take(start).lastOrNull { it.startsWith("FATAL EXCEPTION: ") }
    ?.let { if (it == "FATAL EXCEPTION: main") "main" else "other" } ?: "unknown"
  val condition = if (known >= 0 && frames.firstOrNull() ==
    "at example.invalid.os.ExecInit.getPendingExecInit(ExecInit.java:60)") "pending_exec_init_missing" else "other"
  return TicketMonitoringCrash(condition, thread, parsed.size,
    parsed.lastOrNull()?.groupValues?.get(1) ?: "unknown",
    parsed.lastOrNull { it.groupValues[1] == "example.invalid.os.ZygoteInit" }
      ?.groupValues?.get(2) ?: "unknown")
}

@Serializable
internal data class TicketMonitoringConfig(val enabled: Boolean, val epoch: String)
@Serializable
internal data class TicketMonitoringObservation(
  val status: String,
  val reason: String,
  val capturedAtMillis: Long
) {
  fun fresh(now: Long) = capturedAtMillis > 0L && now - capturedAtMillis in 0 until TICKET_MONITOR_FRESH_MILLIS
}

internal fun ticketMonitoringObservation(
  state: TicketVisualPhoneState?, busy: Boolean, capturedAtMillis: Long,
  detailValidityCurrent: Boolean? = null
): TicketMonitoringObservation {
  val reason = when {
    busy -> "busy"
    state == null -> "capture_unavailable"
    state in setOf(TicketVisualPhoneState.ACTIVATED_DETAIL, TicketVisualPhoneState.UNACTIVATED_DETAIL) &&
      detailValidityCurrent != true -> "unknown"
    state == TicketVisualPhoneState.ACTIVATED_DETAIL -> "ticket_detail_activated"
    state == TicketVisualPhoneState.UNACTIVATED_DETAIL -> "ticket_detail_unused"
    state == TicketVisualPhoneState.LOGIN_REQUIRED -> "login"
    state == TicketVisualPhoneState.BLOCKED -> "blocked"
    state in setOf(TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      TicketVisualPhoneState.TICKETS_TIME_EMPTY) -> "ticket_list"
    else -> "unknown"
  }
  val status = when (reason) {
    "ticket_detail_activated", "ticket_detail_unused" -> "ready"
    "capture_unavailable" -> "unavailable"
    else -> "not_ready"
  }
  return TicketMonitoringObservation(status, reason, capturedAtMillis)
}

/** A dispatched asynchronous probe is pending, not evidence that capture failed. */
internal fun ticketMonitoringProbeDispatch(probeId: Long?, now: Long): TicketMonitoringObservation? =
  if (probeId == null) ticketMonitoringObservation(null, false, now) else null

internal fun ticketMonitoringAfterRecovery(initial: TicketMonitoringObservation,
  result: TicketSelfRecoveryResult?, finalized: Boolean, now: Long): TicketMonitoringObservation {
  if (!finalized) return ticketMonitoringObservation(null, false, now)
  if (result == null) return initial.takeIf { it.fresh(now) } ?: ticketMonitoringObservation(null, false, now)
  val parkedList = result.state.parkedListViewport != null && !result.state.attention &&
    !ticketSelfRecoveryInputUncertain(result.state) &&
    result.observation.state == TicketVisualPhoneState.TICKET_LIST
  return if (result.ok || parkedList) ticketMonitoringObservation(result.observation.state, false,
    result.observation.captureStartUs / 1_000L, ticketSelfRecoveryCurrentReady(result.observation))
  else TicketMonitoringObservation("not_ready", "unknown", result.observation.captureStartUs / 1_000L)
}

/** Health cadence only; this state cannot authorize an input or renew a control observation. */
internal class TicketMonitoringSchedule {
  private var config: TicketMonitoringConfig? = null
  private var lastReported: TicketMonitoringObservation? = null
  private var lastReportedAt = 0L
  private var lastCheckedAt: Long? = null
  private var nextRecheckAt = 0L
  private var recheckUntil = 0L
  var acceptCapturedAfter = 0L
    private set
  fun configure(next: TicketMonitoringConfig?, now: Long): Boolean {
    if (config != next) {
      config = next
      lastReported = null
      lastReportedAt = 0L
      lastCheckedAt = null
      nextRecheckAt = 0L
      recheckUntil = 0L
      acceptCapturedAfter = now
    }
    return next?.enabled == true
  }

  private fun regularCheckDue(now: Long) =
    lastCheckedAt?.let { now - it >= TICKET_MONITOR_INTERVAL_MILLIS } ?: true

  fun checkDue(now: Long, observation: TicketMonitoringObservation? = null) =
    observation?.reason != "busy" && ((observation == null && regularCheckDue(now)) ||
      (nextRecheckAt > 0L && now >= nextRecheckAt && now <= recheckUntil))

  fun checked(now: Long) {
    // Extra captures must not postpone the ordinary check or reuse its old picture.
    if (regularCheckDue(now)) lastCheckedAt = now
    if (nextRecheckAt > 0L) nextRecheckAt = now + TICKET_MONITOR_RECHECK_MILLIS
    acceptCapturedAfter = now
  }
  fun shouldReport(observation: TicketMonitoringObservation, now: Long): Boolean =
    observation.fresh(now) && observation.capturedAtMillis >= acceptCapturedAfter &&
      observation.capturedAtMillis >= (lastReported?.capturedAtMillis ?: 0L) &&
      (lastReported?.status != observation.status ||
      lastReported?.reason != observation.reason || now - lastReportedAt >= TICKET_MONITOR_INTERVAL_MILLIS)

  fun reported(observation: TicketMonitoringObservation, now: Long) {
    if (observation.status == "ready") {
      nextRecheckAt = 0L
      recheckUntil = 0L
    } else if (recheckUntil == 0L || now - lastReportedAt >= TICKET_MONITOR_INTERVAL_MILLIS) {
      nextRecheckAt = now + TICKET_MONITOR_RECHECK_MILLIS
      recheckUntil = now + TICKET_MONITOR_RECHECK_WINDOW_MILLIS
    }
    lastReported = observation
    lastReportedAt = now
    lastCheckedAt = now
  }
}
