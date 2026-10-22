package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test

class TicketCaptureOnlyObservationTest {
  @Test fun sharedConsensusRequiresDistinctAdvancingCapturesInsideOneSource() {
    val before = TicketVisualActionObservation(2L, TicketVisualPhoneState.VIVI_HOME,
      captureGeneration = 7L, atMillis = 10_000L, captureStartUs = 10_000_000L)
    val after = before.copy(probeId = 3L, atMillis = 10_001L, captureStartUs = 10_001_000L)
    for (invalid in listOf(after.copy(captureGeneration = 8L),
        after.copy(captureStartUs = before.captureStartUs),
        after.copy(captureStartUs = before.captureStartUs - 1L),
        after.copy(probeId = before.probeId), after.copy(probeId = 1L), after.copy(probeId = 0L),
        after.copy(captureGeneration = 0L))) {
      val consensus = TicketVisualObservationConsensus()
      assertNull(consensus.offer(before))
      assertNull(consensus.offer(invalid))
    }
    val consensus = TicketVisualObservationConsensus()
    assertNull(consensus.offer(before))
    val replacement = after.copy(captureGeneration = 8L)
    assertNull(consensus.offer(replacement))
    val next = replacement.copy(probeId = 4L, captureStartUs = 10_002_000L)
    assertEquals(next, consensus.offer(next))
  }

  @Test fun requestedConsensusRejectsReplayedStaleAndChangedSourceOrAuthority() = runBlocking {
    for (fault in listOf("none", "slow_second", "probe", "time", "stale", "generation", "authority", "missing")) {
      var now = 10_000L
      var requests = 0
      var allowed = true
      val observer = TicketCaptureOnlyObservation(7L, { now }, { allowed }) {
        requests++
        now += if (requests == 2 && fault == "slow_second") 3_100L else 10L
        if (requests == 2 && fault == "missing") null else TicketVisualActionObservation(
          probeId = if (requests == 2 && fault == "probe") 1L else requests.toLong(),
          state = TicketVisualPhoneState.VIVI_HOME,
          captureGeneration = if (requests == 2 && fault == "generation") 8L else 7L,
          atMillis = now - 1L,
          captureStartUs = (if (requests == 2 && fault == "time") 10_010L
            else if (fault == "stale") now - 4_000L else now) * 1_000L
        ).also { if (requests == 2 && fault == "authority") allowed = false }
      }
      val result = observer.stable(1_000L)
      if (fault == "none" || fault == "slow_second") {
        assertNotNull(result)
        assertEquals(if (fault == "slow_second") 3L else 2L, result!!.probeId)
      } else assertNull(fault, result)
      assertTrue(requests <= if (fault == "slow_second") 3 else 2)
    }
  }

  @Test fun captureRecoveryGetsTheSameAbsoluteBudgetAtEitherBoundary() {
    for (early in listOf(true, false)) {
      val deadline = TicketVisualObservationDeadline(1_000L, 5_000L, 8_000L, 15_000L)
      val recovery = TicketVisualCaptureRecoveryBudget()
      assertEquals(6_000L, deadline.until)
      assertTrue(deadline.extend { early && recovery.consumeIfCaptureWasInterrupted(1L, 2L, 0L, 0L, true) })
      if (!early) {
        assertEquals(14_000L, deadline.until)
        assertTrue(deadline.extend { recovery.consumeIfCaptureWasInterrupted(1L, 2L, 0L, 0L, true) })
      }
      assertEquals("early=$early", 16_000L, deadline.until)
      assertFalse(deadline.extend { recovery.consumeIfCaptureWasInterrupted(1L, 2L, 0L, 0L, true) })
      assertEquals(16_000L, deadline.until)
    }
  }
}
