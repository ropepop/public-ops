package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull

/** One protected display source; these requested samples never grant public control readiness. */
internal class TicketCaptureOnlyObservation(
  private val generation: Long,
  private val nowMillis: () -> Long,
  private val allowed: () -> Boolean,
  private val capture: suspend () -> TicketVisualActionObservation?
) {
  private var lastProbe = 0L
  private var lastCaptureUs = 0L
  var failure = "capture_missing"
    private set
  private var attempts = 0
  private var samples = 0
  private var elapsedMillis = 0L
  private var budgetMillis = 0L

  fun failureDetail(): String = "count=$attempts private_samples=$samples elapsed_ms=$elapsedMillis timeout_ms=$budgetMillis"

  suspend fun stable(timeoutMillis: Long): TicketVisualActionObservation? {
    attempts = 0
    samples = 0
    elapsedMillis = 0L
    budgetMillis = timeoutMillis
    failure = "capture_timeout"
    val started = nowMillis()
    var waitingForCapture = false
    try {
      val result = withTimeoutOrNull(timeoutMillis) {
        val consensus = TicketVisualObservationConsensus()
        while (allowed()) {
          attempts++
          waitingForCapture = true
          val sample = capture().also { waitingForCapture = false }
            ?: run { failure = "capture_missing"; return@withTimeoutOrNull null }
          samples++
          failure = when {
            !allowed() -> "authority_changed"
            sample.captureGeneration != generation -> "source_changed"
            sample.probeId <= lastProbe || sample.captureStartUs <= lastCaptureUs -> "capture_replayed"
            !ticketVisualObservationIsFreshForDispatch(sample, nowMillis(), 3_000L) -> "capture_stale"
            else -> ""
          }
          if (failure.isNotBlank()) return@withTimeoutOrNull null
          lastProbe = sample.probeId
          lastCaptureUs = sample.captureStartUs
          consensus.offer(sample, allowUnknown = true)?.let {
            failure = if (it.state == TicketVisualPhoneState.UNKNOWN) "screen_unknown" else ""
            return@withTimeoutOrNull it
          }
          failure = if (sample.state == TicketVisualPhoneState.UNKNOWN) "screen_unknown"
            else if (samples == 1) "capture_unpaired" else "capture_disagreed"
          delay(100L)
        }
        failure = "authority_changed"
        null
      }
      if (waitingForCapture && failure != "screen_unknown") failure = when (samples) {
        0 -> "capture_timeout"
        1 -> "capture_unpaired"
        else -> "capture_disagreed"
      }
      return result
    } finally {
      elapsedMillis = (nowMillis() - started).coerceAtLeast(0L)
    }
  }
}
