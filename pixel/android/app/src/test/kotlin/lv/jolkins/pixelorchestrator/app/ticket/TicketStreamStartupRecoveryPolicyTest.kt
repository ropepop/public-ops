package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketStreamStartupRecoveryPolicyTest {
  @Test fun firstUsefulFrameGraceRequiresCurrentTimelyFrameEvidence() {
    fun pending(active: Boolean = true, state: String = "active", start: Long? = 1000,
      frame: Long? = null, source: Long? = null) =
      TicketStreamStartupRecoveryPolicy.waitingForFirstUsefulFrame(active, state, start,
        frame, source, 5000, 3000)
    assertTrue(pending())
    assertTrue(pending(frame = 1001, source = 0))
    assertTrue(pending(frame = 1000, source = 3001))
    assertFalse(pending(frame = 1000, source = 3000))
    assertFalse(pending(start = 5000))
    assertFalse(pending(start = -1))
    assertFalse(pending(start = null))
    assertFalse(pending(active = false, state = "idle"))
    assertTrue(pending(active = false, state = "starting"))
    assertTrue(pending(active = false, state = "restarting"))
  }

  private fun canContinue(expected: Boolean, demandAge: Long?, active: Boolean = true): Boolean =
    TicketStreamStartupRecoveryPolicy.canContinueCurrentEncoder(
      encoderActive = active,
      encoderState = if (active) "active" else "idle",
      ordinaryCaptureDemandGated = true,
      captureFrameExpected = expected,
      captureFrameExpectedAgoMillis = demandAge,
      firstUsefulFramePending = false,
      frameAgeMillis = 1_400_000,
      encoderStartAgeMillis = 1_500_000,
      liveFrameMaxAgeMillis = 3000,
      startupWaitMillis = 5000
    )

  @Test fun parkedEncoderSurvivesAnExpiredPicture() {
    assertTrue(canContinue(false, null))
  }

  @Test fun returningViewerGetsAFullDemandWindowBeforeRecovery() {
    assertTrue(canContinue(true, 0))
    assertTrue(canContinue(true, 4999))
    assertFalse(canContinue(true, 5000))
  }

  @Test fun DeadEncoderCannotBorrowTheDemandGrace() {
    assertFalse(canContinue(true, 0, active = false))
  }
}
