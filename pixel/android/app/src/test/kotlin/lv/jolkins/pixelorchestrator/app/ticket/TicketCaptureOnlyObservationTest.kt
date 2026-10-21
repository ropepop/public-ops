package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test

class TicketCaptureOnlyObservationTest {
  @Test fun requestedConsensusRejectsReplayedStaleAndChangedSourceOrAuthority() = runBlocking {
    for (fault in listOf("none", "probe", "time", "stale", "generation", "authority", "missing")) {
      var now = 10_000L
      var requests = 0
      var allowed = true
      val observer = TicketCaptureOnlyObservation(7L, { now }, { allowed }) {
        requests++
        now += 10L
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
      if (fault == "none") {
        assertNotNull(result)
        assertEquals(2L, result!!.probeId)
      } else assertNull(fault, result)
      assertTrue(requests <= 2)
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
