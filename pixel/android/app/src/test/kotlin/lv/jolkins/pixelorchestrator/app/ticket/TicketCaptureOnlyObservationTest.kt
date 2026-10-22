package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.runTest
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

  @OptIn(ExperimentalCoroutinesApi::class)
  @Test fun requestedConsensusRejectsReplayedStaleAndChangedSourceOrAuthority() = runTest {
    for (fault in listOf("none", "slow_second", "slow_each", "probe", "time", "stale", "generation", "authority", "missing")) {
      val started = testScheduler.currentTime
      fun now() = 10_000L + testScheduler.currentTime - started
      var requests = 0
      var allowed = true
      val observer = TicketCaptureOnlyObservation(7L, ::now, { allowed }) {
        requests++
        delay(when (fault) {
          "slow_second" -> if (requests == 1) 700L else 2_400L
          "slow_each" -> 2_800L
          else -> 10L
        })
        val capturedAt = now()
        if (fault.startsWith("slow_")) delay(300L)
        if (requests == 2 && fault == "missing") null else TicketVisualActionObservation(
          probeId = if (requests == 2 && fault == "probe") 1L else requests.toLong(),
          state = TicketVisualPhoneState.VIVI_HOME,
          captureGeneration = if (requests == 2 && fault == "generation") 8L else 7L,
          atMillis = capturedAt - 1L,
          captureStartUs = (if (requests == 2 && fault == "time") 10_010L
            else if (fault == "stale") capturedAt - 4_000L else capturedAt) * 1_000L
        ).also { if (requests == 2 && fault == "authority") allowed = false }
      }
      val budget = when (fault) { "slow_second" -> 5_000L; "slow_each" -> 13_000L; else -> 1_000L }
      val result = observer.stable(budget)
      if (fault == "none" || fault.startsWith("slow_")) {
        assertNotNull(result)
        assertEquals(2L, result!!.probeId)
        assertTrue(ticketVisualObservationIsFreshForDispatch(result, now(), 3_000L))
        if (fault == "slow_second") assertEquals(3_800L, testScheduler.currentTime - started)
      } else assertNull(fault, result)
      assertTrue(requests <= 2)
      if (fault == "slow_each") {
        assertEquals(6_300L, testScheduler.currentTime - started)
        val next = observer.stable(budget)
        assertEquals(4L, next!!.probeId)
        assertEquals(4, requests)
        assertTrue(ticketVisualObservationIsFreshForDispatch(next, now(), 3_000L))
      }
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
