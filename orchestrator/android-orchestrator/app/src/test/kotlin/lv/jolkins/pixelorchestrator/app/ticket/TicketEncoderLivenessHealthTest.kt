package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor
import lv.jolkins.pixelorchestrator.rootexec.RootResult
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.time.Duration

class TicketEncoderLivenessHealthTest {
  @Test
  fun helperStderrIngestionConsumesLivenessDetailAndUpdatesBoundedHealth() {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
    try {
      val engine = TicketRootHardwareH264CaptureEngine(
        scope = scope,
        rootExecutor = UnusedRootExecutor,
        onFrame = {},
        onStateChanged = {}
      )

      engine.ingestStderrLine("ordinary helper warning", nowMillis = 850L)
      engine.ingestStderrLine(
        "ENCODER_LIVENESS state=waiting raw_detail=must_not_be_retained",
        nowMillis = 900L
      )
      engine.ingestStderrLine("OTHER state=sync_requested", nowMillis = 950L)
      var health = engine.snapshot(nowMillis = 1_000L)
      assertEquals(0L, health.encoderLivenessRecoveryCount)
      assertNull(health.lastEncoderLivenessRecoveryAgoMillis)
      assertTrue(health.stderrTail.contains("ordinary helper warning"))
      assertTrue(health.stderrTail.contains("OTHER state=sync_requested"))
      assertFalse(health.stderrTail.contains("ENCODER_LIVENESS"))
      assertFalse(health.stderrTail.contains("raw_detail"))

      engine.ingestStderrLine(
        "ENCODER_LIVENESS state=sync_requested fps_target=1 consecutive_empty_drains=2 raw_detail=first",
        nowMillis = 1_100L
      )
      engine.ingestStderrLine(
        "ENCODER_LIVENESS state=sync_requested fps_target=1 consecutive_empty_drains=2 raw_detail=second",
        nowMillis = 1_300L
      )
      health = engine.snapshot(nowMillis = 1_425L)

      assertEquals(2L, health.encoderLivenessRecoveryCount)
      assertEquals(125L, health.lastEncoderLivenessRecoveryAgoMillis)
      val healthJson = Json.encodeToString(health)
      assertTrue(healthJson.contains("\"encoderLivenessRecoveryCount\":2"))
      assertTrue(healthJson.contains("\"lastEncoderLivenessRecoveryAgoMillis\":125"))
      assertFalse(healthJson.contains("ENCODER_LIVENESS"))
      assertFalse(healthJson.contains("consecutive_empty_drains"))
      assertFalse(healthJson.contains("raw_detail"))

      engine.resetEncoderLivenessRecoveryMetrics()
      health = engine.snapshot(nowMillis = 1_450L)
      assertEquals(0L, health.encoderLivenessRecoveryCount)
      assertNull(health.lastEncoderLivenessRecoveryAgoMillis)

      val staleSourceGeneration = engine.advanceCaptureGeneration()
      engine.ingestStderrLine(
        "ENCODER_LIVENESS state=sync_requested fps_target=1 consecutive_empty_drains=2",
        nowMillis = 1_500L,
        sourceGeneration = staleSourceGeneration
      )
      health = engine.snapshot(nowMillis = 1_525L)
      assertEquals(1L, health.encoderLivenessRecoveryCount)
      assertEquals(25L, health.lastEncoderLivenessRecoveryAgoMillis)
      assertFalse(health.stderrTail.contains("ENCODER_LIVENESS"))

      val currentSourceGeneration = engine.advanceCaptureGeneration()
      engine.resetEncoderLivenessRecoveryMetrics()
      engine.ingestStderrLine(
        "ENCODER_LIVENESS state=sync_requested raw_detail=stale_process",
        nowMillis = 1_600L,
        sourceGeneration = staleSourceGeneration
      )
      health = engine.snapshot(nowMillis = 1_625L)
      assertEquals(0L, health.encoderLivenessRecoveryCount)
      assertNull(health.lastEncoderLivenessRecoveryAgoMillis)
      assertFalse(health.stderrTail.contains("stale_process"))

      engine.ingestStderrLine(
        "ENCODER_LIVENESS state=sync_requested fps_target=1 consecutive_empty_drains=2",
        nowMillis = 1_700L,
        sourceGeneration = currentSourceGeneration
      )
      health = engine.snapshot(nowMillis = 1_725L)
      assertEquals(1L, health.encoderLivenessRecoveryCount)
      assertEquals(25L, health.lastEncoderLivenessRecoveryAgoMillis)
    } finally {
      scope.cancel()
    }
  }

  private object UnusedRootExecutor : RootExecutor {
    override suspend fun isRootAvailable(): Boolean = false

    override suspend fun run(command: String, timeout: Duration): RootResult = unused(command)

    override suspend fun runScript(script: String, timeout: Duration): RootResult = unused(script)

    private fun unused(command: String) = RootResult(
      exitCode = 1,
      stdout = "",
      stderr = "unused",
      command = command,
      durationMs = 0L
    )
  }
}
