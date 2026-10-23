package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference
import org.junit.Test

class TicketCaptureCadenceSchedulerTest {
  @Test fun completedNavigationReservesOrdinaryWorkUntilTheNextProofOrItsOriginalDeadline() {
    val cadence = TicketCaptureCadenceScheduler(1_000L)
    cadence.parkOrdinaryCapture()
    assertTrue(cadence.beginCapture(1_000L, true, true, 3_500L))
    assertFalse(cadence.beginCapture(1_500L, true, true, 3_500L))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(6_000L, 1_700L))
    // Ordinary work used to take 2,000, delaying the next post-input proof until 2,500.
    assertEquals(1_501L, cadence.waitMillis(2_000L, false, false, 3_500L))
    try {
      cadence.beginCapture(2_000L, false, false, 3_500L)
      throw AssertionError("ordinary capture stole the navigation slot")
    } catch (_: IllegalStateException) { }
    assertEquals(0L, cadence.waitMillis(2_050L, true, true, 4_550L))
    assertTrue(cadence.beginCapture(2_050L, true, true, 4_550L))
    assertEquals(500L, cadence.waitMillis(2_050L, true, true, 4_550L))
    assertFalse(cadence.beginCapture(2_550L, true, true, 4_550L))
    assertEquals(-1L, cadence.waitMillis(3_050L, false, false, 4_550L))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(6_000L, 3_050L))
    assertEquals(1_501L, cadence.waitMillis(3_050L, false, false, 4_550L))
    assertEquals(0L, cadence.waitMillis(4_551L, false, false, 4_550L))
    assertTrue(cadence.beginCapture(4_551L, false, false, 4_550L))
    // Startup/keyframe and replacement non-navigation proof keep their original admission.
    assertEquals(1_000L, cadence.waitMillis(4_551L, true, false, 7_051L))
    assertTrue(cadence.beginCapture(5_551L, true, false, 7_051L))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(9_000L, 5_552L))
    assertEquals(0L, cadence.waitMillis(6_551L, false, false, 0L))
    assertTrue(cadence.beginCapture(6_551L, false, false, 0L))
    assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(7_000L, 6_552L))
    assertEquals(-1L, cadence.waitMillis(9_000L, false, false, 9_051L))
    val replacement = TicketCaptureCadenceScheduler(9_000L)
    assertTrue(replacement.beginCapture(9_000L, true, false))
  }

  @Test fun aReservedSiblingOwnsTheNextCaptureBeforeTheHostCanRequestIt() {
    val main = TicketRootHardwareH264CaptureMain::class.java
    val requestType = Class.forName(main.name + "\$ControlCodeVisualProbeRequest")
    val parse = main.getDeclaredMethod("visualProbeRequest", String::class.java, java.lang.Long.TYPE)
      .apply { isAccessible = true }
    val complete = main.getDeclaredMethod("completeNavigationProbe", AtomicReference::class.java,
      requestType, java.lang.Long.TYPE).apply { isAccessible = true }
    fun request(command: String, at: Long = 1_500L): Any? = parse.invoke(null, command, at)
    fun field(value: Any, name: String): Any = requireNotNull(requestType.getDeclaredField(name)
      .apply { isAccessible = true }.get(value))
    fun until(value: Any) = (field(value, "untilMillis") as AtomicLong).get()
    fun secondCaptureAt(paired: Boolean): Long {
      val cadence = TicketCaptureCadenceScheduler(1_000)
      cadence.parkOrdinaryCapture()
      assertTrue(cadence.beginCapture(1_000, true, false))
      assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(5_000, 1_500))
      assertFalse(cadence.beginCapture(1_500, true, true))
      val first = requireNotNull(request(if (paired) "ticket_navigation_visual_probe_pair:1:2"
        else "ticket_navigation_visual_probe:1"))
      val current = AtomicReference(first)
      complete.invoke(null, current, first, 1_988L)
      val sibling = current.get()
      val reserved = until(sibling) >= 2_000L
      assertEquals(paired, reserved)
      assertEquals(0L, cadence.waitMillis(2_000, reserved, reserved))
      assertTrue(cadence.beginCapture(2_000, reserved, reserved))
      if (paired) {
        assertEquals(2L, field(sibling, "id"))
        assertEquals(4_000L, until(sibling))
        complete.invoke(null, current, sibling, 2_420L)
        assertEquals(0L, until(current.get()))
        assertTrue(cadence.enableDemandGateAndLatchOrdinaryCapture(6_000L, 2_420L))
        val retainedDeadline = field(current.get(), "deadlineMillis") as Long
        assertEquals(1_001L, cadence.waitMillis(3_000L, false, false, retainedDeadline))
        assertEquals(0L, cadence.waitMillis(4_001L, false, false, retainedDeadline))
        return 2_000L
      }
      // The host's next request arrives after ordinary work has already taken the slot.
      assertEquals(472L, cadence.waitMillis(2_028, true, true))
      assertFalse(cadence.beginCapture(2_500, true, true))
      return 2_500L
    }
    assertEquals(1_000L, secondCaptureAt(false) - 1_500L)
    assertEquals(500L, secondCaptureAt(true) - 1_500L)
    for (command in listOf("ticket_navigation_visual_probe_pair:0:1", "ticket_navigation_visual_probe_pair:1:1",
        "ticket_navigation_visual_probe_pair:1:3", "ticket_navigation_visual_probe_pair:1:2:3",
        "ticket_navigation_visual_probe_pair:9223372036854775807:-9223372036854775808")) assertNull(request(command))
    for (replacement in listOf(false, true)) {
      val first = requireNotNull(request("ticket_navigation_visual_probe_pair:7:8"))
      val other = requireNotNull(request("ticket_action_visual_probe:9"))
      val current = AtomicReference(if (replacement) other else first)
      complete.invoke(null, current, first, if (replacement) 1_988L else 4_001L)
      assertTrue(current.get() === if (replacement) other else first)
      assertEquals(if (replacement) 4_000L else 0L, until(current.get()))
    }
    for (command in listOf("control_code_visual_probe", "control_code_submit_visual_probe",
        "control_code_cleanup_visual_probe", "ticket_action_visual_probe", "ticket_current_visual_probe")) {
      val legacy = requireNotNull(request("$command:10"))
      assertEquals(0L, field(legacy, "nextId"))
      assertEquals(4_000L, until(legacy))
    }
    val continuation = requireNotNull(request("ticket_navigation_visual_probe:11"))
    assertEquals(true, field(continuation, "navigationProof"))
    assertEquals(0L, field(continuation, "nextId"))
    val current = AtomicReference(continuation)
    complete.invoke(null, current, continuation, 2_420L)
    assertTrue(current.get() === continuation)
    assertEquals(0L, until(continuation))
  }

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
