package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketEncoderOutputLivenessTest {
  @Test
  fun secondSteadyStaticMissRequestsExactlyOneRecoveryUntilOutputResumes() {
    val liveness = TicketEncoderOutputLiveness()

    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertTrue(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))

    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 1))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertTrue(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
  }

  @Test
  fun startupAndHigherCadenceMissesNeverRequestStaticRecovery() {
    val liveness = TicketEncoderOutputLiveness()

    repeat(3) {
      assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, false, 0))
      assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.MODERATE_FPS, true, 0))
      assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.ACTIVE_FPS, true, 0))
    }

    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertTrue(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
  }

  @Test
  fun armedRecoverySurvivesCadenceChangesUntilCompleteMediaOutput() {
    val liveness = TicketEncoderOutputLiveness()

    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertTrue(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.MODERATE_FPS, true, 0))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.ACTIVE_FPS, true, 0))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, false, 0))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))

    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.MODERATE_FPS, true, 1))
    assertFalse(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
    assertTrue(liveness.noteDrain(TicketCaptureCadenceScheduler.STATIC_FPS, true, 0))
  }
}
