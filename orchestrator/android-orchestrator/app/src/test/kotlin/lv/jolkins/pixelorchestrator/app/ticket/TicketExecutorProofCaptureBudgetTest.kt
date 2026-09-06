package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.*
import org.junit.Test

class TicketExecutorProofCaptureBudgetTest {
  @Test fun explicitOwnerBudgetsSpacingAndWindowExpiry() {
    val budget = TicketExecutorProofCaptureBudget()
    assertFalse(budget.request(1, 1, 0))
    assertTrue(budget.begin(1, 0))
    assertFalse(budget.begin(1, 1))
    assertFalse(budget.begin(2, 1))
    assertTrue(budget.request(1, 1, 0))
    assertTrue(budget.take(1, 1, 0))
    assertFalse(budget.take(1, 1, 0))
    assertFalse(budget.request(1, 1, 1))
    assertTrue(budget.request(1, 2, 1))
    assertEquals(249L, budget.waitMillis(1, 2, 1))
    assertFalse(budget.take(1, 2, 249))
    assertTrue(budget.take(1, 2, 250))
    assertTrue(budget.request(1, 3, 251))
    assertEquals(TicketExecutorProofCaptureBudget.UNAVAILABLE, budget.waitMillis(1, 3, 500))
    assertEquals(TicketExecutorProofCaptureBudget.UNAVAILABLE, budget.waitMillis(1, 3, 1_000))
    assertTrue(budget.request(1, 4, 1_000))
    assertTrue(budget.take(1, 4, 1_000))
  }

  @Test fun eightPerActionAndNoReplayAcrossEndTimeoutOrHelperRestart() {
    val budget = TicketExecutorProofCaptureBudget()
    budget.begin(1, 0)
    repeat(8) { i ->
      val now = (i / 2) * 1_000L + (i % 2) * 250L
      assertTrue(budget.request(1, i + 1L, now))
      assertTrue(budget.take(1, i + 1L, now))
    }
    assertTrue(budget.request(1, 9, 4_000))
    assertFalse(budget.take(1, 9, 4_000))
    budget.end(2)
    assertTrue(budget.active(1, 4_000))
    budget.end(1)
    assertFalse(budget.active(1, 4_001))
    assertFalse(budget.begin(1, 4_001))
    assertTrue(budget.begin(2, 4_001))
    assertFalse(budget.active(2, 94_001))
    assertFalse(budget.request(2, 1, 94_001))
    assertFalse(TicketExecutorProofCaptureBudget().request(2, 1, 0))
  }

  @Test fun ordinaryCaptureSatisfiesProbeAndPrivateCaptureNeverMovesMediaDeadline() {
    val budget = TicketExecutorProofCaptureBudget()
    val media = TicketCaptureCadenceScheduler(0)
    budget.begin(1, 0)
    budget.request(1, 1, 0)
    // The owner's selection checks due media before asking for a private grant.
    assertEquals(0L, media.waitMillis(0, true))
    media.beginCapture(0, true)
    budget.ordinaryCapture(1)
    assertFalse(budget.take(1, 1, 0))
    budget.request(1, 2, 100)
    assertTrue(budget.take(1, 2, 100))
    assertEquals(900L, media.waitMillis(100, true))
    budget.request(1, 3, 350)
    assertTrue(budget.take(1, 3, 350))
    assertEquals(650L, media.waitMillis(350, true))
  }

  @Test fun replacedProbeAndLostOwnerCannotPublishPrivateResult() {
    val budget = TicketExecutorProofCaptureBudget()
    budget.begin(1, 0)
    budget.request(1, 1, 0)
    budget.request(1, 2, 1)
    assertFalse(budget.take(1, 1, 1))
    assertTrue(budget.take(1, 2, 1))
    budget.end(1)
    assertFalse(budget.active(1, 2))
  }
}
