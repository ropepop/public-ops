package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketCaptureCadenceSchedulerTest {
  @Test fun privateNavigationPicturesCannotEncodeEarlyOrConsumeViewerDemand() {
    val cadence = TicketCaptureCadenceScheduler(1_000)
    cadence.parkOrdinaryCapture()
    assertTrue(cadence.beginCapture(1_000, true, false))
    cadence.restartPeriodFrom(1_003, true)
    assertEquals(3L, cadence.waitMillis(1_500, true, true))
    assertEquals(503L, cadence.waitMillis(1_500, true))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(6_000, 1_500))
    assertEquals(false, cadence.beginCapture(1_503, true, true))
    cadence.restartPeriodFrom(1_506, false)
    assertEquals(500L, cadence.waitMillis(1_506, false))
    assertEquals(0L, cadence.waitMillis(2_006, true, true))
    assertTrue(cadence.beginCapture(2_006, true, true))
    cadence.restartPeriodFrom(2_006, true)
    assertEquals(-1L, cadence.waitMillis(2_506, false))
    assertEquals(500L, cadence.waitMillis(2_506, true))
    assertEquals(false, cadence.beginCapture(2_506, true, true))
    cadence.restartPeriodFrom(2_506, false)
    assertEquals(-1L, cadence.waitMillis(3_006, false))
    assertEquals(0L, cadence.waitMillis(3_006, true))
    assertTrue(cadence.beginCapture(3_006, true, false))
  }

  @Test fun proofConsumesDemandWithoutCatchUpOrAnExtraCapture() {
    val cadence = TicketCaptureCadenceScheduler(1000)
    cadence.parkOrdinaryCapture()
    assertEquals(-1L, cadence.waitMillis(1000, false))
    assertEquals(0L, cadence.waitMillis(1000, true))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(6000, 1000))
    cadence.beginCapture(1000, true)
    assertEquals(-1L, cadence.waitMillis(1001, false))
    assertEquals(999L, cadence.waitMillis(1001, true))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(6000, 1001))
    assertTrue(cadence.notePictureEmitted(1002))
    assertEquals(-1L, cadence.waitMillis(2000, false))
    cadence.beginCapture(5000, true)
    assertEquals(1000L, cadence.waitMillis(5000, true))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(6000, 5999))
    assertEquals(0L, cadence.waitMillis(6000, false))
    assertEquals(-1L, cadence.waitMillis(6001, false))
  }
}
