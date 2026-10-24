package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.runTest
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor
import lv.jolkins.pixelorchestrator.rootexec.RootResult
import kotlin.time.Duration
import org.junit.Assert.*
import org.junit.Test

class TicketCaptureOnlyObservationTest {
  @Test fun monitoringDecodeFailuresReportOnlyTheFixedStageAndNeverHelperOutput() = runTest {
    val engine = engine(this)
    val failures = mutableListOf<String>()
    for (invalid in listOf(
      RootResult(0, "private fixture output", "private fixture error", "private fixture command", 0L),
      response("MONITOR_OBSERVATION capture_start_us=invalid result=vivi_home"),
      response("MONITOR_OBSERVATION capture_start_us=10100000 result=invalid")
    )) {
      assertNull(engine.decodeMonitoringOnce(invalid, 10_500L, failures::add))
    }
    assertEquals(listOf("decode", "decode", "decode"), failures)
    assertNotNull(engine.decodeMonitoringOnce(response(line(10_100, 10_200)), 10_500L, failures::add))
    assertEquals(3, failures.size)
    for (stage in failures) assertEquals("root_capture_monitoring_${stage}_failed",
      TicketTracePrivacy.eventName("root_capture_monitoring_${stage}_failed"))
  }

  @OptIn(ExperimentalCoroutinesApi::class)
  @Test fun oneColdInvocationProvidesBothRequestedFramesInsideTheInitialBudget() = runTest {
    val engine = engine(this)
    fun now() = 10_000L + testScheduler.currentTime
    var requests = 0
    val observer = TicketCaptureOnlyObservation(7L, ::now, { true }) {
      requests++
      val requestedAt = now()
      delay(3_100L)
      engine.decodeTicketActionPair(response(line(now() - 200, now() - 150), line(now() - 100, now() - 50)),
        requestedAt, now(), requests * 2L - 1L, 7L)
    }
    val result = observer.stable(5_000L)
    assertNotNull(result)
    assertEquals(2L, result!!.probeId)
    assertEquals(13_000_000L, result.captureStartUs)
    assertEquals(1, requests)
    assertEquals(mapOf("count" to "1", "private_samples" to "2", "elapsed_ms" to "3100", "timeout_ms" to "5000"),
      TicketTracePrivacy.allowlistedFields(observer.failureDetail()))
    assertEquals(4L, observer.stable(5_000L)!!.probeId)
    assertEquals(2, requests)
  }

  private fun engine(scope: CoroutineScope) = TicketRootHardwareH264CaptureEngine(scope,
    object : RootExecutor {
      override suspend fun isRootAvailable(): Boolean = error("No root operation expected")
      override suspend fun run(command: String, timeout: Duration): RootResult = error("No root operation expected")
      override suspend fun runScript(script: String, timeout: Duration): RootResult = error("No root operation expected")
    }, onFrame = { error("No public media expected") }, onObservation = { error("Private proof must not publish control state") })

  private fun line(captured: Long, complete: Long, state: String = "vivi_home") =
    "MONITOR_OBSERVATION result=$state method=ticket_action_visual_probe capture_start_us=${captured * 1000} " +
      "sample_complete_us=${complete * 1000}"

  private fun response(vararg lines: String) = RootResult(0, lines.joinToString("\n"), "", "", 0L)

  @Test fun sharedConsensusRequiresDistinctAdvancingCapturesInsideOneSource() {
    val before = TicketVisualActionObservation(2L, TicketVisualPhoneState.VIVI_HOME,
      captureGeneration = 7L, atMillis = 10_000L, captureStartUs = 10_000_000L)
    val after = before.copy(probeId = 3L, atMillis = 10_001L, captureStartUs = 10_001_000L)
    for (invalid in listOf(after.copy(captureGeneration = 8L),
        after.copy(captureStartUs = before.captureStartUs),
        after.copy(captureStartUs = before.captureStartUs - 1L),
        after.copy(probeId = before.probeId), after.copy(probeId = 1L), after.copy(probeId = 0L),
        after.copy(captureGeneration = 0L))) {
      val consensus = TicketVisualObservationConsensus()
      assertNull(consensus.offer(before))
      assertNull(consensus.offer(invalid))
    }
    val consensus = TicketVisualObservationConsensus()
    assertNull(consensus.offer(before))
    val replacement = after.copy(captureGeneration = 8L)
    assertNull(consensus.offer(replacement))
    val next = replacement.copy(probeId = 4L, captureStartUs = 10_002_000L)
    assertEquals(next, consensus.offer(next))
  }

  @OptIn(ExperimentalCoroutinesApi::class)
  @Test fun requestedConsensusRejectsReplayedStaleAndChangedSourceOrAuthority() = runTest {
    val engine = engine(this)
    for (fault in listOf("none", "probe", "time", "stale", "generation", "authority", "missing", "timeout", "cross_batch")) {
      val started = testScheduler.currentTime
      fun now() = 10_000L + testScheduler.currentTime - started
      var requests = 0
      var allowed = true
      val observer = TicketCaptureOnlyObservation(7L, ::now, { allowed }) {
        requests++
        val requestedAt = now()
        delay(if (fault == "timeout") 6_000L else 10L)
        if (fault == "cross_batch" && requests > 2) null else {
          val firstState = if (fault == "cross_batch" && requests == 2) "ticket_list" else "vivi_home"
          val secondState = if (fault == "cross_batch") {
            if (requests == 1) "ticket_list" else "vivi_profile"
          } else "vivi_home"
          val pair = engine.decodeTicketActionPair(response(line(now() - 8, now() - 6, firstState),
            line(now() - 4, now() - 2, secondState)), requestedAt, now(), requests * 2L - 1L, 7L)!!
          if (fault == "stale") delay(4_000L)
          if (fault == "authority") allowed = false
          when (fault) {
            "probe" -> pair.first to pair.second.copy(probeId = pair.first.probeId)
            "time" -> pair.first to pair.second.copy(captureStartUs = pair.first.captureStartUs)
            "generation" -> pair.first to pair.second.copy(captureGeneration = 8L)
            "missing" -> null
            else -> pair
          }
        }
      }
      val result = observer.stable(5_000L)
      if (fault == "none") {
        assertNotNull(result)
        assertEquals(2L, result!!.probeId)
        assertTrue(ticketVisualObservationIsFreshForDispatch(result, now(), 3_000L))
      } else assertNull(fault, result)
      assertEquals(if (fault == "cross_batch") 3 else 1, requests)
    }
  }

  @Test fun privatePairDecoderRequiresCompleteOrderedFreshRecordsAndLeavesMonitoringSingle() = runTest {
    val engine = engine(this)
    val first = line(10_100, 10_200)
    val second = line(10_300, 10_400)
    val valid = response(first, second)
    assertNotNull(engine.decodeTicketActionPair(valid, 10_000, 10_500, 1, 7))
    // Buffered delivery never renews timestamps or expires a first sample that was fresh at completion.
    assertNotNull(engine.decodeTicketActionPair(response(first, line(14_300, 14_400)), 10_000, 14_500, 1, 7))
    for (invalid in listOf(response(), response(first), response(first, second, second), response(first, first),
        response(second, first), response(first.replace(" sample_complete_us=10200000", ""), second),
        response(line(10_100, 10_000), second),
        valid.copy(exitCode = 1))) {
      assertNull(engine.decodeTicketActionPair(invalid, 10_000, 10_500, 1, 7))
    }
    assertNull(engine.decodeTicketActionPair(response(line(10_100, 13_200), line(13_300, 13_400)), 10_000, 13_500, 1, 7))
    assertNull(engine.decodeTicketActionPair(valid, 10_250, 10_500, 1, 7))
    assertNull(engine.decodeTicketActionPair(valid, 10_000, 10_300, 1, 7))
    assertNull(engine.decodeTicketActionPair(valid, 10_000, 14_500, 1, 7))
    assertNull(engine.decodeTicketActionPair(valid, 10_000, 10_500, 0, 7))
    assertNull(engine.decodeTicketActionPair(valid, 10_000, 10_500, 1, 0))
    val oldMonitor = response(first.replace(" sample_complete_us=10200000", ""))
    assertNotNull(engine.decodeMonitoringOnce(oldMonitor, 10_500))
    assertNull(engine.decodeMonitoringOnce(valid, 10_500))
  }

  @Test fun captureRecoveryGetsTheSameAbsoluteBudgetAtEitherBoundary() {
    for (early in listOf(true, false)) {
      val deadline = TicketVisualObservationDeadline(1_000L, 5_000L, 8_000L, 15_000L)
      val recovery = TicketVisualCaptureRecoveryBudget()
      assertEquals(6_000L, deadline.until)
      assertTrue(deadline.extend { early && recovery.consumeIfCaptureWasInterrupted(1L, 2L, 0L, 0L, true) })
      if (!early) {
        assertEquals(14_000L, deadline.until)
        assertTrue(deadline.extend { recovery.consumeIfCaptureWasInterrupted(1L, 2L, 0L, 0L, true) })
      }
      assertEquals("early=$early", 16_000L, deadline.until)
      assertFalse(deadline.extend { recovery.consumeIfCaptureWasInterrupted(1L, 2L, 0L, 0L, true) })
      assertEquals(16_000L, deadline.until)
    }
  }
}
