package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketEncoderDrainProgressTest {
  @Test
  fun codecConfigurationIsForwardedButDoesNotCountAsAnEncodedFrame() {
    assertFalse(TicketEncoderDrainProgress.isEncodedFrameOutput(128, true, false))
  }

  @Test
  fun keyFrameWithConfigurationCountsAsAnEncodedFrame() {
    assertTrue(TicketEncoderDrainProgress.isEncodedFrameOutput(128, true, true))
  }

  @Test
  fun emptyOutputDoesNotCountAsAnEncodedFrame() {
    assertFalse(TicketEncoderDrainProgress.isEncodedFrameOutput(0, false, false))
  }

  @Test
  fun nonConfigurationMediaOutputCountsAsAnEncodedFrame() {
    assertTrue(TicketEncoderDrainProgress.isEncodedFrameOutput(128, false, false))
  }

  @Test
  fun partialAndCodecConfigurationBuffersAreProgressWithoutCompleteMedia() {
    val partial = TicketEncoderDrainProgress.fromDequeuedOutput(128, 0, false, false)
    val config = TicketEncoderDrainProgress.fromDequeuedOutput(96, 96, true, false)
    val combined = partial.plus(config)

    assertTrue(partial.madeCodecProgress)
    assertEquals(0, partial.encodedFrameOutputs)
    assertTrue(config.madeCodecProgress)
    assertEquals(0, config.encodedFrameOutputs)
    assertTrue(combined.madeCodecProgress)
    assertEquals(0, combined.encodedFrameOutputs)
  }

  @Test
  fun completedMediaAccumulatesWithEarlierFragmentProgress() {
    val partial = TicketEncoderDrainProgress.fromDequeuedOutput(64, 0, false, false)
    val media = TicketEncoderDrainProgress.fromDequeuedOutput(128, 128, false, false)
    val combined = partial.plus(media)

    assertTrue(combined.madeCodecProgress)
    assertEquals(1, combined.encodedFrameOutputs)
    assertEquals(128, combined.lastEncodedFrameBytes)
    assertFalse(combined.lastEncodedFrameKeyFrame)
    assertEquals(128, combined.largestDeltaFrameBytes)
    assertEquals(128, combined.lastDeltaFrameBytes)
  }

  @Test
  fun completedFrameMetadataTracksTheLastFrameAndLargestDelta() {
    val largeDelta = TicketEncoderDrainProgress.fromDequeuedOutput(40_000, 40_000, false, false)
    val keyFrame = TicketEncoderDrainProgress.fromDequeuedOutput(20_000, 20_000, false, true)
    val combined = largeDelta.plus(keyFrame)

    assertEquals(2, combined.encodedFrameOutputs)
    assertEquals(20_000, combined.lastEncodedFrameBytes)
    assertTrue(combined.lastEncodedFrameKeyFrame)
    assertEquals(40_000, combined.largestDeltaFrameBytes)
    assertEquals(40_000, combined.lastDeltaFrameBytes)
    assertEquals(1, combined.keyFrameOutputs)
    assertEquals(20_000, combined.lastKeyFrameBytes)
  }

  @Test
  fun completedFrameMetadataKeepsTheLastDeltaAcrossMixedDrainOrder() {
    val firstDelta = TicketEncoderDrainProgress.fromDequeuedOutput(40_000, 40_000, false, false)
    val keyFrame = TicketEncoderDrainProgress.fromDequeuedOutput(20_000, 20_000, false, true)
    val lastDelta = TicketEncoderDrainProgress.fromDequeuedOutput(8_000, 8_000, false, false)

    assertEquals(40_000, firstDelta.plus(keyFrame).lastDeltaFrameBytes)
    assertEquals(8_000, keyFrame.plus(lastDelta).lastDeltaFrameBytes)
    assertEquals(8_000, firstDelta.plus(keyFrame).plus(lastDelta).lastDeltaFrameBytes)
  }
}
