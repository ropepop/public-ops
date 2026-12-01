package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull

/** Native completion freshness is decoder-proved; the newest frame still expires here. No public readiness. */
internal class TicketCaptureOnlyObservation(
  private val generation: Long,
  private val nowMillis: () -> Long,
  private val allowed: () -> Boolean,
  private val capture: suspend () -> Pair<TicketVisualActionObservation, TicketVisualActionObservation>?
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

  fun acceptedDetail(): String = "private_samples=$samples elapsed_ms=$elapsedMillis"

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
        while (allowed()) {
          attempts++
          waitingForCapture = true
          val pair = capture().also { waitingForCapture = false }
            ?: run { failure = "capture_missing"; return@withTimeoutOrNull null }
          samples += 2
          for (sample in listOf(pair.first, pair.second)) {
            failure = when {
              !allowed() -> "authority_changed"
              sample.captureGeneration != generation -> "source_changed"
              sample.probeId <= lastProbe || sample.captureStartUs <= lastCaptureUs -> "capture_replayed"
              else -> ""
            }
            if (failure.isNotBlank()) return@withTimeoutOrNull null
            lastProbe = sample.probeId
            lastCaptureUs = sample.captureStartUs
          }
          if (!ticketVisualObservationIsFreshForDispatch(pair.second, nowMillis(), 3_000L)) {
            failure = "capture_stale"
            return@withTimeoutOrNull null
          }
          val consensus = TicketVisualObservationConsensus()
          consensus.offer(pair.first, allowUnknown = true)
          consensus.offer(pair.second, allowUnknown = true)?.let {
            failure = if (it.state == TicketVisualPhoneState.UNKNOWN) "screen_unknown" else ""
            return@withTimeoutOrNull it
          }
          failure = if (pair.second.state == TicketVisualPhoneState.UNKNOWN) "screen_unknown" else "capture_disagreed"
          delay(TicketCaptureCadenceScheduler.TRANSITION_RECHECK_MILLIS)
        }
        failure = "authority_changed"
        null
      }
      if (waitingForCapture && failure != "screen_unknown") failure = when (samples) {
        0 -> "capture_timeout"
        else -> "capture_disagreed"
      }
      return result
    } finally {
      elapsedMillis = (nowMillis() - started).coerceAtLeast(0L)
    }
  }

  /**
   * Renewal pair observation. One fresh consensus is held across the native two-picture
   * batches of this call; both validated samples of every batch are offered in order,
   * and acceptance requires the agreeing captures to start at least minimumSpanUs
   * apart and strictly after the requested boundary cutoff. Watermarks stay
   * monotonic across calls within this observer instance (one episode, one salt).
   */
  suspend fun stablePair(timeoutMillis: Long, minimumCaptureStartUs: Long, minimumSpanUs: Long,
    acceptStable: (TicketVisualActionObservation) -> Boolean = { true }):
    Pair<TicketVisualActionObservation, TicketVisualActionObservation>? {
    attempts = 0
    samples = 0
    elapsedMillis = 0L
    budgetMillis = timeoutMillis
    failure = "capture_timeout"
    val started = nowMillis()
    val consensus = TicketVisualObservationConsensus()
    var waitingForCapture = false
    try {
      val result = withTimeoutOrNull(timeoutMillis) {
        while (allowed()) {
          attempts++
          waitingForCapture = true
          val pair = capture().also { waitingForCapture = false }
            ?: run { failure = "capture_missing"; return@withTimeoutOrNull null }
          samples += 2
          for (sample in listOf(pair.first, pair.second)) {
            failure = when {
              !allowed() -> "authority_changed"
              sample.captureGeneration != generation -> "source_changed"
              sample.probeId <= lastProbe || sample.captureStartUs <= lastCaptureUs -> "capture_replayed"
              sample.captureStartUs <= minimumCaptureStartUs -> "capture_before_boundary"
              else -> ""
            }
            if (failure.isNotBlank()) return@withTimeoutOrNull null
            lastProbe = sample.probeId
            lastCaptureUs = sample.captureStartUs
            if (!ticketVisualObservationIsFreshForDispatch(sample, nowMillis(), 3_000L)) {
              failure = "capture_stale"
              return@withTimeoutOrNull null
            }
            consensus.offer(sample, allowUnknown = true, acceptStable = acceptStable,
              minimumPairSpanMillis = minimumSpanUs / 1_000L)?.let { accepted ->
              if (accepted.state == TicketVisualPhoneState.UNKNOWN) {
                failure = "screen_unknown"
                return@withTimeoutOrNull null
              }
              val first = consensus.acceptedPair(accepted)?.first
              failure = ""
              return@withTimeoutOrNull first?.let { it to accepted }
            }
          }
          delay(maxOf(100L, consensus.nextCaptureDelayMillis(nowMillis())))
        }
        failure = "authority_changed"
        null
      }
      if (waitingForCapture && failure != "screen_unknown") failure = when (samples) {
        0 -> "capture_timeout"
        else -> "capture_disagreed"
      }
      return result
    } finally {
      elapsedMillis = (nowMillis() - started).coerceAtLeast(0L)
    }
  }
}
