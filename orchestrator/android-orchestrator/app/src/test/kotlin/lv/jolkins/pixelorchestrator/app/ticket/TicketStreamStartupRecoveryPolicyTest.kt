package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketStreamStartupRecoveryPolicyTest {
  private fun waiting(
    active: Boolean = true,
    state: String = "active",
    startAgeMillis: Long? = 3_200L,
    frameAgeMillis: Long? = 100L,
    sourceToServiceMillis: Long? = 3_100L
  ): Boolean = TicketStreamStartupRecoveryPolicy.waitingForFirstUsefulFrame(
    encoderActive = active,
    encoderState = state,
    encoderStartAgeMillis = startAgeMillis,
    lastFrameAgeMillis = frameAgeMillis,
    lastFrameSourceToServiceMillis = sourceToServiceMillis,
    graceMillis = 6_000L,
    sourceUsefulnessMillis = 1_250L
  )

  @Test
  fun staleColdPrimerKeepsCurrentEncoderAliveForFollowingFrame() {
    assertTrue(waiting())
    assertTrue(waiting(active = false, state = "restarting"))
    assertTrue(waiting(frameAgeMillis = null, sourceToServiceMillis = null))
  }

  @Test
  fun usefulCurrentGenerationFrameRestoresNormalStaleRecoveryImmediately() {
    assertFalse(waiting(sourceToServiceMillis = 1_250L))
    assertTrue(
      waiting(
        startAgeMillis = 3_200L,
        frameAgeMillis = 3_201L,
        sourceToServiceMillis = 100L
      )
    )
  }

  @Test
  fun graceIsBoundedAndDoesNotHideADeadEncoder() {
    assertTrue(waiting(startAgeMillis = 5_999L))
    assertFalse(waiting(startAgeMillis = 6_000L))
    assertFalse(waiting(active = false, state = "idle"))
    assertFalse(waiting(startAgeMillis = null))
  }
}
