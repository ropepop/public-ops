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

  suspend fun stable(timeoutMillis: Long): TicketVisualActionObservation? = withTimeoutOrNull(timeoutMillis) {
    val consensus = TicketVisualObservationConsensus()
    while (allowed()) {
      val sample = capture() ?: run { failure = "capture_missing"; return@withTimeoutOrNull null }
      failure = when {
        !allowed() -> "authority_changed"
        sample.captureGeneration != generation -> "source_changed"
        sample.probeId <= lastProbe || sample.captureStartUs <= lastCaptureUs -> "capture_replayed"
        !ticketVisualObservationIsFreshForDispatch(sample, nowMillis(), 3_000L) -> "capture_stale"
        else -> ""
      }
      if (failure.isNotBlank()) return@withTimeoutOrNull null
      if (lastCaptureUs > 0L && nowMillis() - lastCaptureUs / 1_000L > 3_000L) consensus.reset()
      lastProbe = sample.probeId
      lastCaptureUs = sample.captureStartUs
      consensus.offer(sample, allowUnknown = true)?.let {
        failure = if (it.state == TicketVisualPhoneState.UNKNOWN) "screen_unknown" else ""
        return@withTimeoutOrNull it
      }
      failure = if (sample.state == TicketVisualPhoneState.UNKNOWN) "screen_unknown" else "capture_disagreed"
      delay(100L)
    }
    failure = "authority_changed"
    null
  }
}
