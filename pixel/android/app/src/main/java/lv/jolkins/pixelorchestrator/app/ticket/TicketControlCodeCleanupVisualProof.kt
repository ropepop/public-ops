package lv.jolkins.pixelorchestrator.app.ticket

internal class TicketControlCodeCleanupVisualProof(
  private val requiredRawTicketSamples: Int
) {
  init {
    require(requiredRawTicketSamples > 0)
  }

  var consecutiveRawTicketSamples: Int = 0
    private set

  private var previous: TicketControlCodeVisualProbe? = null
  private var lastProbeId = 0L
  private var firstCaptureUs = 0L

  fun observe(probe: TicketControlCodeVisualProbe?, nowMillis: Long): Boolean {
    val before = previous
    previous = null
    if (probe == null || probe.probeId <= lastProbeId || probe.captureStartUs <= 0L ||
      probe.captureGeneration <= 0L || nowMillis - probe.captureStartUs / 1_000L !in 0 until 3_000L) {
      consecutiveRawTicketSamples = 0
      return false
    }
    lastProbeId = probe.probeId
    if (probe.result != TicketControlCodeVisualClassifier.RAW_TICKET) {
      consecutiveRawTicketSamples = 0
      return false
    }
    if (before != null && before.captureGeneration == probe.captureGeneration &&
      before.captureStartUs < probe.captureStartUs && nowMillis - firstCaptureUs / 1_000L in 0 until 3_000L) {
      consecutiveRawTicketSamples += 1
    } else {
      consecutiveRawTicketSamples = 1
      firstCaptureUs = probe.captureStartUs
    }
    previous = probe
    return consecutiveRawTicketSamples >= requiredRawTicketSamples
  }
}
