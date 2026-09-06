package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.*
import org.junit.Test

class TicketPreparationCaptureWindowTest {
  @Test fun oneWindowAllowsOnlyTwoSpacedUniqueSamples() {
    val window = TicketPreparationCaptureWindow()
    window.request(1, 1, 0)
    assertFalse(window.take(1, 1, 0))
    assertTrue(window.begin(1, 0))
    assertFalse(window.begin(1, 0))
    assertFalse(window.begin(2, 0))
    window.request(1, 1, 0)
    assertTrue(window.take(1, 1, 0))
    window.request(1, 1, 1)
    assertFalse(window.take(1, 1, 1))
    window.request(1, 2, 1)
    assertEquals(249L, window.waitMillis(1, 2, 1))
    assertFalse(window.take(1, 2, 249))
    assertTrue(window.take(1, 2, 250))
    window.request(1, 3, 500)
    assertFalse(window.take(1, 3, 500))
  }

  @Test fun timeoutAndOwnerEndNeverRenewOrReplayTheWindow() {
    val window = TicketPreparationCaptureWindow()
    window.begin(1, 0)
    window.request(1, 1, 999)
    assertTrue(window.active(1, 999))
    assertFalse(window.active(1, 1000))
    assertFalse(window.take(1, 1, 1000))
    assertFalse(window.begin(1, 1001))
    assertTrue(window.begin(2, 1001))
    window.request(2, 1, 1001)
    window.end(1)
    assertTrue(window.active(2, 1001))
    window.end(2)
    assertFalse(window.active(2, 1002))
    assertFalse(window.take(2, 1, 1002))
    assertFalse(window.begin(2, 1002))
    assertFalse(TicketPreparationCaptureWindow().active(2, 1002))
  }

  @Test fun ordinaryCaptureSatisfiesProbeAndPrivateWorkDoesNotMoveMediaDeadline() {
    val media = TicketCaptureCadenceScheduler(0)
    val window = TicketPreparationCaptureWindow()
    media.beginCapture(0)
    window.begin(1, 100)
    window.request(1, 1, 100)
    assertEquals(900L, media.waitMillis(100, true))
    assertTrue(window.take(1, 1, 100))
    assertEquals(900L, media.waitMillis(100, true))
    window.request(1, 2, 900)
    // The owner prioritizes the due ordinary capture over private work.
    media.beginCapture(1000, true)
    window.ordinaryCapture(2)
    assertFalse(window.take(1, 2, 1000))
    assertEquals(1000L, media.waitMillis(1000, true))
  }

  @Test fun replacedProbeCannotConsumeTheNewProbeCredit() {
    val window = TicketPreparationCaptureWindow()
    window.begin(1, 0)
    window.request(1, 1, 0)
    window.request(1, 2, 1)
    assertFalse(window.take(1, 1, 1))
    assertTrue(window.take(1, 2, 1))
    window.end(1)
    assertFalse(window.active(1, 2))
  }
}
