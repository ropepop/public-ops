package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class TicketSharedCaptureOwnershipTest {
  @Test
  fun recognitionCompletionKeepsResourcesAliveForEncoder() {
    var released = 0
    val frame = TicketSharedFrameLifetime { released++ }
    frame.retain()
    frame.close()
    assertEquals(0, released)
    frame.close()
    assertEquals(1, released)
    assertThrows(IllegalStateException::class.java) { frame.retain() }
  }

  @Test
  fun replacementReleasesOnlyThePendingFrame() {
    val releases = mutableListOf<Int>()
    val queue = TicketNewestFrameHandoff<AutoCloseable>()
    queue.offer(AutoCloseable { releases += 1 })
    val inFlight = queue.take()
    queue.offer(AutoCloseable { releases += 2 })
    queue.offer(AutoCloseable { releases += 3 })
    assertEquals(listOf(2), releases)
    queue.close()
    assertEquals(listOf(2, 3), releases)
    inFlight.close()
    assertEquals(listOf(2, 3, 1), releases)
  }

  @Test
  fun finishDrainsFinalPictureAndRejectsLaterOffersWithoutRetainingThem() {
    var releases = 0
    val queue = TicketNewestFrameHandoff<AutoCloseable>()
    queue.offer(AutoCloseable { releases++ })
    queue.finish()
    queue.offer(AutoCloseable { releases++ })
    assertEquals(1, releases)
    queue.take().close()
    assertEquals(2, releases)
    assertNull(queue.take())
    queue.close()
    assertEquals(2, releases)
  }

  @Test
  fun encoderFailureAndRecognitionFailureReleaseOnceInEitherOrder() {
    for (encoderFirst in listOf(false, true)) {
      var releases = 0
      val frame = TicketSharedFrameLifetime { releases++ }
      frame.retain()
      val recognition = AutoCloseable { frame.close() }
      val encoder = AutoCloseable { frame.close() }
      val first = if (encoderFirst) encoder else recognition
      val last = if (encoderFirst) recognition else encoder
      try {
        throw IllegalStateException("simulated owner failure")
      } catch (_: IllegalStateException) {
        first.close()
      }
      assertEquals(0, releases)
      last.close()
      assertEquals(1, releases)
    }
  }
}
