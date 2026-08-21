package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketEncoderDrainProgressTest {
  @Test
  fun codecConfigurationIsForwardedButDoesNotCountAsAnEncodedFrame() {
    assertFalse(TicketEncoderDrainProgress.isEncodedFrameOutput(128, true))
  }

  @Test
  fun emptyOutputDoesNotCountAsAnEncodedFrame() {
    assertFalse(TicketEncoderDrainProgress.isEncodedFrameOutput(0, false))
  }

  @Test
  fun nonConfigurationMediaOutputCountsAsAnEncodedFrame() {
    assertTrue(TicketEncoderDrainProgress.isEncodedFrameOutput(128, false))
  }
}
