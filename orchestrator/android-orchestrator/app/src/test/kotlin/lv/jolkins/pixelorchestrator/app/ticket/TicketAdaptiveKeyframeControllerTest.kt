package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketAdaptiveKeyframeControllerTest {
  @Test
  fun requestsOnlyTheTwoSettlingCadenceTransitions() {
    val controller = TicketAdaptiveKeyframeController()

    assertEquals("cadence_downshift_10_to_5", controller.requestForCadenceTransition(10, 5, 1_000L))
    assertNull(controller.requestForCadenceTransition(5, 10, 4_000L))
    assertNull(controller.requestForCadenceTransition(10, 1, 4_000L))
    assertEquals("cadence_downshift_5_to_1", controller.requestForCadenceTransition(5, 1, 4_000L))
  }

  @Test
  fun adaptiveReasonsShareOneTwoSecondRateLimit() {
    val controller = TicketAdaptiveKeyframeController()

    assertEquals("cadence_downshift_10_to_5", controller.requestForCadenceTransition(10, 5, 1_000L))
    assertNull(controller.noteDrain(deltaProgress(31 * 1024), 2_999L))
    assertEquals("large_delta_over_30kb", controller.noteDrain(deltaProgress(31 * 1024), 3_000L))
    assertEquals(2L, controller.adaptiveRequestCount())
  }

  @Test
  fun requestsAfterMoreThanThirtyKilobytesButNotAtTheBoundary() {
    val controller = TicketAdaptiveKeyframeController()

    assertNull(controller.noteDrain(deltaProgress(30 * 1024), 1_000L))
    assertEquals("large_delta_over_30kb", controller.noteDrain(deltaProgress(30 * 1024 + 1), 1_100L))
  }

  @Test
  fun keyframeAgeAndFrameSizesFollowCompletedAccessUnits() {
    val controller = TicketAdaptiveKeyframeController()
    val keyframe = TicketEncoderDrainProgress.fromDequeuedOutput(24_000, 24_000, false, true)

    assertEquals(-1L, controller.keyFrameAgeMillis(900L))
    assertNull(controller.noteDrain(keyframe, 1_000L))
    assertEquals(250L, controller.keyFrameAgeMillis(1_250L))
    assertEquals(24_000, controller.lastKeyFrameBytes())
    controller.noteDrain(deltaProgress(8_000), 1_300L)
    assertEquals(8_000, controller.lastDeltaFrameBytes())
  }

  @Test
  fun aLargeDeltaInAnyCompletedOutputTriggersThePolicy() {
    val controller = TicketAdaptiveKeyframeController()
    val combined = deltaProgress(31 * 1024).plus(deltaProgress(4_000))

    assertEquals("large_delta_over_30kb", controller.noteDrain(combined, 1_000L))
    assertTrue(combined.largestDeltaFrameBytes > TicketAdaptiveKeyframeController.LARGE_DELTA_FRAME_BYTES)
  }

  @Test
  fun mixedDrainStillUpdatesTheMostRecentDeltaSize() {
    val controller = TicketAdaptiveKeyframeController()
    val keyFrame = TicketEncoderDrainProgress.fromDequeuedOutput(24_000, 24_000, false, true)

    assertNull(controller.noteDrain(deltaProgress(31 * 1024).plus(keyFrame), 1_000L))

    assertEquals(31 * 1024, controller.lastDeltaFrameBytes())
    assertEquals(24_000, controller.lastKeyFrameBytes())
  }

  @Test
  fun largeDeltaAfterAKeyframeStillRequestsASettledRefresh() {
    val controller = TicketAdaptiveKeyframeController()
    val keyFrame = TicketEncoderDrainProgress.fromDequeuedOutput(24_000, 24_000, false, true)

    assertEquals(
      "large_delta_over_30kb",
      controller.noteDrain(keyFrame.plus(deltaProgress(31 * 1024)), 1_000L)
    )
  }

  private fun deltaProgress(bytes: Int): TicketEncoderDrainProgress =
    TicketEncoderDrainProgress.fromDequeuedOutput(bytes, bytes, false, false)
}
