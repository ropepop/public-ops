package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.Serializable

internal const val TICKET_MONITOR_INTERVAL_MILLIS = 5 * 60_000L
internal const val TICKET_MONITOR_FRESH_MILLIS = 30_000L
private const val TICKET_MONITOR_RECHECK_MILLIS = 15_000L
private const val TICKET_MONITOR_RECHECK_WINDOW_MILLIS = 3 * 60_000L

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
  return if (result.ok) ticketMonitoringObservation(result.observation.state, false,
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
    (observation == null && regularCheckDue(now)) ||
      (nextRecheckAt > 0L && now >= nextRecheckAt && now <= recheckUntil)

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
