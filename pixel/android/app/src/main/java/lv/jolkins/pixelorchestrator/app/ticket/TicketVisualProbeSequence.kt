package lv.jolkins.pixelorchestrator.app.ticket

/** A reserved sibling belongs to its original request and capture source. */
internal class TicketVisualProbeSequence(
  private val nowMillis: () -> Long,
  initialSource: Pair<Long, Long>? = null,
  private val source: () -> Pair<Long, Long>
) {
  private var generation = initialSource ?: source()
  private var pairIssued = false
  private var pairRequestedAt = 0L
  var pendingProbeId: Long? = null
    private set

  fun isCurrent(): Boolean = source() == generation

  fun resetIfSourceChanged(): Boolean {
    val current = source()
    if (current == generation) return false
    generation = current
    pendingProbeId = null
    pairIssued = false
    return true
  }

  fun next(
    single: (Long) -> Long?,
    pair: (Long) -> Pair<Long, Long>?
  ): Pair<Long, Long>? {
    val started = if (pendingProbeId != null) pairRequestedAt else nowMillis()
    val id = pendingProbeId?.also { pendingProbeId = null }
      ?: if (pairIssued) single(started) else pair(started)?.let {
        pairIssued = true
        pairRequestedAt = started
        pendingProbeId = it.second
        it.first
      }
    return id?.let { it to started }
  }
}
