package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.withTimeoutOrNull

/** One coalesced maintenance job; product work and deadline selection remain service-owned. */
internal suspend fun runTicketViewerMaintenanceLoop(
  stopping: () -> Boolean,
  activeDemandUntilMillis: () -> Long?,
  maintain: suspend (Long?) -> Unit,
  nowMillis: () -> Long,
  nextWakeMillis: (Long, Long) -> Long,
  wake: ReceiveChannel<Unit>
) {
  while (!stopping()) {
    val until = activeDemandUntilMillis()
    maintain(until)
    val now = nowMillis()
    val deadline = activeDemandUntilMillis()
    if (deadline == null) {
      // Expiry during this pass still needs the normal inactive-demand cleanup pass.
      if (until != null) continue
      wake.receive()
    } else {
      val next = nextWakeMillis(deadline, now)
      withTimeoutOrNull((next - now).coerceAtLeast(1L)) { wake.receive() }
    }
  }
}
