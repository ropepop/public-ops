package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class TicketPhoneControlStateTest {
  private fun observation(capture: Long, anchor: String = "d_" + "a".repeat(28)) = TicketVisualActionObservation(
    probeId = 1, state = TicketVisualPhoneState.UNACTIVATED_DETAIL, currentAnchor = anchor,
    sliderBounds = TicketVisualProbeBounds(20, 168, 180, 196), captureStartUs = capture * 1_000L,
    captureGeneration = evidenceFence.captureGeneration, atMillis = capture + 20
  )

  @Test fun missingInputServiceKeepsVisualHealthButCannotGrantOrRetainActionReadiness() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val transport = Transport()
    var now = 200L
    backgroundScope.launch { TicketPhoneControlPublisher(state, { now }).run(transport) }
    runCurrent()
    state.observeDated(liveObservation(150), false, evidenceFence, inputAvailable = false)
    runCurrent()
    val unavailable = state.updates.value
    assertEquals("ticket_action_accessibility_unavailable", unavailable.reason)
    assertFalse(transport.published.last().third)
    assertNull(state.exactContext(unavailable.contextRevision, now))
    assertNull(state.registrationEvidence(unavailable.contextRevision, evidenceFence, now))
    assertEquals("not_ready", ticketMonitoringObservation(unavailable.observation!!.state,
      unavailable.busy, unavailable.observation.captureStartUs / 1_000L).status)

    state.invalidate("input_service_connected", capturedThroughUs = 250_000)
    state.observeDated(liveObservation(240), false, evidenceFence, inputAvailable = true)
    runCurrent()
    assertFalse(transport.published.last().third)
    now = 350
    state.observeDated(liveObservation(300), false, evidenceFence, inputAvailable = true)
    runCurrent()
    val restored = state.updates.value.contextRevision
    assertTrue(transport.published.last().third)
    assertNotEquals(unavailable.contextRevision, restored)
    assertNotNull(state.exactContext(restored, now))
    state.invalidate("ticket_action_accessibility_unavailable", capturedThroughUs = 360_000)
    runCurrent()
    assertFalse(transport.published.last().third)
    assertNull(state.exactContext(restored, 370))
    now = 450
    state.observeDated(liveObservation(400), false, evidenceFence, inputAvailable = false)
    runCurrent()
    assertFalse(transport.published.last().third)
  }

  @Test fun publicationAndAdmissionRequireTheSameInputFenceAndAnEpochChangeRevokesTheOldSlide() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val transport = Transport()
    backgroundScope.launch { TicketPhoneControlPublisher(state, { 500L }).run(transport) }
    runCurrent()
    state.observeDated(liveObservation(100), false, null, streamEpoch = 1)
    runCurrent()
    assertFalse("missing focused input fence", transport.published.last().third)
    state.observeDated(liveObservation(200), false, evidenceFence, streamEpoch = 1)
    runCurrent()
    val revision = state.updates.value.contextRevision
    assertTrue(transport.published.last().third)
    state.observeDated(liveObservation(300), false, evidenceFence.copy(streamEpoch = 2), streamEpoch = 2)
    assertNull("old epoch", state.exactContext(revision, 500L))
  }

  @Test fun verifiedViewerStopsDatePreparationWhileARequestCanStillPrepareFreshProof() {
    val state = TicketPhoneControlState("pc-test")
    val touch = TicketActivationPhysicalTouchFence(observedAtUptimeMillis = 100L)
    state.observe(liveObservation(100), false, evidenceFence)
    assertNotNull(state.registrationCandidateBinding(evidenceFence, touch, 0L, 120L, forViewerVerification = true))

    state.observeDated(liveObservation(200), false, evidenceFence)
    state.observe(liveObservation(4_100), false, evidenceFence)
    assertNull(state.registrationCandidateBinding(evidenceFence, touch, 0L, 4_120L, forViewerVerification = true))
    assertNotNull(state.registrationCandidateBinding(evidenceFence, touch, 0L, 4_120L))

    val changedWindow = evidenceFence.copy(inputGeneration = 4, windowId = 18)
    state.observe(liveObservation(4_200), false, changedWindow)
    assertNotNull(state.registrationCandidateBinding(changedWindow, touch, 0L, 4_220L, forViewerVerification = true))
  }

  private fun TicketPhoneControlState.observeDated(
    observation: TicketVisualActionObservation, busy: Boolean, evidenceFence: TicketRegistrationEvidenceFence? = null,
    inputAvailable: Boolean = true, recoveryPending: Boolean = false, inputFence: TicketRegistrationEvidenceFence? = evidenceFence,
    streamEpoch: Long = inputFence?.streamEpoch ?: 0L
  ) {
    val dated = observation.copy(probeId = 1, atMillis = observation.captureStartUs / 1_000L,
      detailValidityCurrent = true, detailValidityDay = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay(),
      backBounds = TicketVisualProbeBounds(170, 4, 187, 20))
    recordFullObservation(dated, inputFence)
    observe(observation, busy, evidenceFence, inputAvailable, recoveryPending, inputFence, streamEpoch)
  }

  private val evidenceFence = TicketRegistrationEvidenceFence(1, 7, 3, 17, 0, 0)

  private fun liveObservation(capture: Long) = observation(capture).copy(probeId = 0, captureGeneration = 7)

  @Test fun aCaptureRestartImmediatelyClosesTheLastSlideEvenBeforeAnotherFrameArrives() = runTest {
    val state = TicketPhoneControlState("pc-test", pictureNowUs = { 1_100_000L })
    val transport = Transport()
    backgroundScope.launch { TicketPhoneControlPublisher(state, { 1_150L }).run(transport) }
    runCurrent()
    state.observeDated(liveObservation(1_000), false, evidenceFence)
    runCurrent()
    assertTrue(transport.published.last().third)
    val revision = state.updates.value.contextRevision
    state.invalidateCapture()
    runCurrent()
    assertFalse("revoked before a new frame", transport.published.last().third)
    assertNull(state.exactContext(revision, 1_150))
    state.observeDated(liveObservation(1_050), false, evidenceFence)
    runCurrent()
    assertFalse("a late old frame cannot reopen the gate", transport.published.last().third)
  }

  private class Transport : TicketPhoneControlTransport {
    var session: TicketPhoneControlSession? = null
    val published = mutableListOf<Triple<TicketPhoneControlObservation, String, Boolean>>()
    override suspend fun readControlSession() = session
    override suspend fun beginControlSession(sessionId: String, expectedPrevious: String) {
      check(session == null || session!!.sessionId == sessionId || session!!.sessionId == expectedPrevious)
      session = TicketPhoneControlSession(sessionId, "2026-09-06T12:00:00Z")
    }
    override suspend fun publishControlObservation(sessionId: String, state: TicketPhoneControlObservation, observedAt: String, ready: Boolean) {
      check(session?.sessionId == sessionId)
      published += Triple(state, observedAt, ready)
    }
  }
}
