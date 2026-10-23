package lv.jolkins.pixelorchestrator.app.ticket

import java.time.Instant
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class TicketPhoneControlStateTest {
  private fun observation(capture: Long, anchor: String = "private-a") = TicketVisualActionObservation(
    probeId = 1, state = TicketVisualPhoneState.UNACTIVATED_DETAIL, currentAnchor = anchor,
    sliderBounds = TicketVisualProbeBounds(20, 168, 180, 196), captureStartUs = capture * 1_000L,
    atMillis = capture + 20
  )

  @Test fun readyUnactivatedSliderPassesPendingRecoveryAndOtherSurfacesDoNot() {
    val ready = observation(100)
    fun admitted(observation: TicketVisualActionObservation) = ticketPhoneControlRegistrationIdentity("pc-test:1", observation)
    assertTrue(ticketRegisterCurrentCanPassPendingRecovery(TicketVisualActionTarget.REGISTER_CURRENT, admitted(ready)))
    assertFalse(ticketRegisterCurrentCanPassPendingRecovery(
      TicketVisualActionTarget.REGISTER_CURRENT, admitted(ready.copy(sliderBounds = null))))
    assertFalse(ticketRegisterCurrentCanPassPendingRecovery(
      TicketVisualActionTarget.REGISTER_CURRENT, admitted(ready.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL))))
    assertFalse(ticketRegisterCurrentCanPassPendingRecovery(TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER, admitted(ready)))
    assertFalse(ticketRegisterCurrentCanPassPendingRecovery(TicketVisualActionTarget.REGISTER_CURRENT, null))
  }

  @Test fun controlRegionUsesClassifierOutputDimensionsRatherThanItsLargerInputProbe() {
    val normalized = ticketPhoneControlBounds(TicketVisualProbeBounds(0, 168, 184, 196))!!
    assertEquals(0, normalized.leftBasisPoints)
    assertEquals(5833, normalized.topBasisPoints)
    assertEquals(9583, normalized.rightBasisPoints)
    assertEquals(6806, normalized.bottomBasisPoints)
  }

  @Test fun repeatedCaptureCannotRenewAndContextSurvivesNewPictures() {
    val state = TicketPhoneControlState("pc-test")
    state.observe(observation(100), false)
    val first = state.updates.value
    state.observe(observation(100), false)
    assertEquals(first, state.updates.value)
    state.observe(observation(200), false)
    assertEquals(first.contextRevision, state.updates.value.contextRevision)
    assertTrue(state.updates.value.sequence > first.sequence)
    assertNotNull(state.exactContext(first.contextRevision, 300))
    assertNull(state.exactContext(first.contextRevision, 3_200))
    state.observe(observation(300, "private-b"), false)
    assertNull(state.exactContext(first.contextRevision, 301))
  }

  @Test fun geometryUnknownAndInterferenceInvalidateOldGestures() {
    val state = TicketPhoneControlState("pc-test")
    state.observe(observation(100), false)
    val first = state.updates.value.contextRevision
    state.observe(observation(200).copy(sliderBounds = TicketVisualProbeBounds(30, 280, 180, 310)), false)
    assertNotEquals(first, state.updates.value.contextRevision)
    val second = state.updates.value.contextRevision
    state.invalidate("physical_touch", busy = true)
    assertNull(state.exactContext(second, 250))
    state.observe(observation(300), false)
    assertNotEquals(first, state.updates.value.contextRevision)
    state.observe(observation(400).copy(state = TicketVisualPhoneState.UNKNOWN, currentAnchor = ""), false)
    assertNull(state.exactContext(state.updates.value.contextRevision, 401))
  }

  @Test fun releasedRecoveryCannotLeaveTheLastBusyPictureLatchedOrRenewItsProof() = runTest {
    for (otherOwnerBusy in listOf(false, true)) for (pending in listOf(false, true)) {
      val state = TicketPhoneControlState("pc-test")
      val transport = Transport()
      val publisher = backgroundScope.launch { TicketPhoneControlPublisher(state, { 200L }).run(transport) }
      runCurrent()
      state.observe(liveObservation(150), busy = true, evidenceFence = evidenceFence)
      runCurrent()
      val busyPicture = state.updates.value
      assertTrue(transport.published.last().first.busy)
      state.releaseRecoveryOwner(cleanupSafe = false, otherOwnerBusy, pending, 200_000L)
      runCurrent()
      assertEquals(busyPicture, state.updates.value)
      state.releaseRecoveryOwner(cleanupSafe = true, otherOwnerBusy, pending, 200_000L)
      runCurrent()
      val released = transport.published.last()
      assertEquals(otherOwnerBusy, released.first.busy)
      assertNull(released.first.observation)
      assertFalse(released.third)
      assertEquals(if (pending) TICKET_PENDING_RECOVERY_REASON else "ticket_recovery_observation_needed", released.first.reason)
      assertNotEquals(busyPicture.contextRevision, released.first.contextRevision)
      assertNull(state.exactContext(busyPicture.contextRevision, 200L))
      assertNull(state.registrationEvidence(busyPicture.contextRevision, evidenceFence, 200L))
      state.observe(liveObservation(190), busy = true, evidenceFence = evidenceFence)
      runCurrent()
      assertEquals(released.first, state.updates.value)
      publisher.cancel()
    }
  }

  @Test fun timestampIncludesNetworkDelayAndNeverUsesPhoneWallClock() {
    val server = Instant.parse("2026-09-06T12:00:00Z").toEpochMilli()
    val clock = TicketPhoneControlClock(server, 500)
    assertEquals(Instant.ofEpochMilli(server - 101).toString(), clock.observedAt(400_000, 600))
    assertNull(clock.observedAt(700_000, 600))
    assertNull(clock.observedAt(400_000, 30_500))
  }

  @Test fun missingInputServiceKeepsVisualHealthButCannotGrantOrRetainActionReadiness() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val transport = Transport()
    var now = 200L
    backgroundScope.launch { TicketPhoneControlPublisher(state, { now }).run(transport) }
    runCurrent()
    state.observe(liveObservation(150), false, evidenceFence, inputAvailable = false)
    runCurrent()
    val unavailable = state.updates.value
    assertEquals("ticket_action_accessibility_unavailable", unavailable.reason)
    assertFalse(transport.published.last().third)
    assertNull(state.exactContext(unavailable.contextRevision, now))
    assertNull(state.registrationEvidence(unavailable.contextRevision, evidenceFence, now))
    assertEquals("not_ready", ticketMonitoringObservation(unavailable.observation!!.state,
      unavailable.busy, unavailable.observation.captureStartUs / 1_000L).status)

    state.invalidate("input_service_connected", capturedThroughUs = 250_000)
    state.observe(liveObservation(240), false, evidenceFence, inputAvailable = true)
    runCurrent()
    assertFalse(transport.published.last().third)
    now = 350
    state.observe(liveObservation(300), false, evidenceFence, inputAvailable = true)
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
    state.observe(liveObservation(400), false, evidenceFence, inputAvailable = false)
    runCurrent()
    assertFalse(transport.published.last().third)
  }

  @Test fun pendingRecoveryPublishesRestrictionWithoutRemovingCurrentRegistrationProof() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val transport = Transport()
    var now = 200L
    backgroundScope.launch { TicketPhoneControlPublisher(state, { now }).run(transport) }
    runCurrent()
    state.observe(liveObservation(150), false, evidenceFence)
    val before = state.updates.value.contextRevision
    now = 400L
    state.observe(liveObservation(300), false, evidenceFence, recoveryPending = true)
    runCurrent()
    val restricted = transport.published.last()
    assertTrue(restricted.third)
    assertEquals("ticket_action_navigation_dispatch_uncertain", restricted.first.reason)
    assertNotEquals(before, restricted.first.contextRevision)
    assertNull(state.exactContext(before, now))
    assertNotNull(state.exactContext(restricted.first.contextRevision, now))
    now = 600L
    state.observe(liveObservation(500), false, evidenceFence, recoveryPending = true)
    runCurrent()
    assertNotNull(state.registrationEvidence(restricted.first.contextRevision, evidenceFence, now))
    now = 800L
    state.observe(liveObservation(700), false, evidenceFence, inputAvailable = false, recoveryPending = true)
    runCurrent()
    assertFalse(transport.published.last().third)
    assertEquals("ticket_action_navigation_dispatch_uncertain", transport.published.last().first.reason)
    now = 1_000L
    state.observe(liveObservation(900), false, evidenceFence)
    runCurrent()
    assertTrue(transport.published.last().third)
    assertEquals("", transport.published.last().first.reason)
    assertNotEquals(restricted.first.contextRevision, state.updates.value.contextRevision)
  }

  @Test fun admittedIdentitySurvivesBusyPreparationButStillRejectsChangedDetail() {
    val state = TicketPhoneControlState("pc-test")
    state.observe(observation(100), false, recoveryPending = true)
    val revision = state.updates.value.contextRevision
    val identity = ticketPhoneControlRegistrationIdentity(revision, state.exactContext(revision, 200))!!
    val request = TicketVisualActionRequest(
      actionId = "register-test", target = TicketVisualActionTarget.REGISTER_CURRENT,
      expectedInteractionRevision = revision, attemptId = "register-test",
      source = "browser_slider", reason = "", scheduleId = "", policyRevision = "", switchExpiresAt = ""
    )
    assertEquals(0L, identity.frameSequence)
    assertNotNull(ticketRegistrationProofForCurrentVisualAction(identity, request, observation(300)).proof)
    assertNull(ticketRegistrationProofForCurrentVisualAction(identity, request, observation(300, "private-b")).proof)
    state.observe(observation(300), true, recoveryPending = true)
    assertNull(state.exactContext(revision, 400))
    assertTrue(ticketRegisterCurrentCanPassPendingRecovery(
      request.target, identity))
    // Owning the action cannot erase the immutable identity already received.
    assertNotNull(ticketRegistrationProofForCurrentVisualAction(identity, request, observation(400)).proof)
    assertNull(ticketPhoneControlRegistrationIdentity(revision, state.exactContext(revision, 400)))
    assertNull(ticketPhoneControlRegistrationIdentity(revision, null))
  }

  private val evidenceFence = TicketRegistrationEvidenceFence(1, 7, 3, 17, 0, 0)
  private fun liveObservation(capture: Long) = observation(capture).copy(probeId = 0, captureGeneration = 7)

  @Test fun freshFastInputEvidenceCannotReplaceCurrentDatedProofBeforeAStroke() {
    val state = TicketPhoneControlState("pc-test")
    val anchor = "d_" + "a".repeat(28)
    state.observe(liveObservation(1_000).copy(currentAnchor = anchor), false, evidenceFence)
    state.observe(liveObservation(2_000).copy(currentAnchor = anchor), false, evidenceFence)
    val revision = state.updates.value.contextRevision
    assertNotNull(state.registrationEvidence(revision, evidenceFence, 2_100))
    val day = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()
    val proof = observation(2_000).copy(captureGeneration = 7, currentAnchor = anchor, atMillis = 1_990,
      backBounds = TicketVisualProbeBounds(170, 4, 187, 20), detailValidityCurrent = true, detailValidityDay = day)
    assertTrue(ticketRegistrationDateProofIsCurrent(proof, proof.currentAnchor, evidenceFence, 2_100))
    for (invalid in listOf(proof.copy(detailValidityCurrent = false), proof.copy(detailValidityCurrent = null),
        proof.copy(detailValidityDay = day - 1), proof.copy(captureGeneration = 8),
        proof.copy(currentAnchor = "private-other"), proof.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL))) {
      assertFalse(ticketRegistrationDateProofIsCurrent(invalid, proof.currentAnchor, evidenceFence, 2_100))
    }
    assertFalse(ticketRegistrationDateProofIsCurrent(proof, proof.currentAnchor, evidenceFence, 5_000))
    assertFalse(ticketRegistrationDateProofIsCurrent(proof, proof.currentAnchor,
      evidenceFence.copy(validAfterMillis = 2_001), 2_100))
    assertFalse(ticketRegistrationDateProofIsCurrent(proof, proof.currentAnchor, null, 2_100))
    state.observe(proof.copy(captureStartUs = 2_200_000L, atMillis = 2_190), true, evidenceFence)
    assertNull(state.exactContext(revision, 2_300))
    assertTrue(ticketRegistrationDateProofIsCurrent(proof, proof.currentAnchor, evidenceFence, 2_100))
  }

  @Test fun slowDateProofReacquiresANewLivePairInsteadOfReusingExpiredInputEvidence() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val anchor = "d_" + "a".repeat(28)
    state.observe(liveObservation(1_000).copy(currentAnchor = anchor), false, evidenceFence)
    state.observe(liveObservation(2_000).copy(currentAnchor = anchor), false, evidenceFence)
    val revision = state.updates.value.contextRevision
    val early = state.registrationEvidence(revision, evidenceFence, 2_100)!!
    advanceTimeBy(4_000)
    val day = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()
    val dated = observation(6_000).copy(currentAnchor = anchor, captureGeneration = 7, atMillis = 5_990,
      backBounds = TicketVisualProbeBounds(170, 4, 187, 20), detailCardAnchor = "dated",
      detailValidityCurrent = true, detailValidityDay = day)
    state.observe(dated.copy(atMillis = 6_020), true, evidenceFence)
    var requests = 0
    val waiting = async {
      state.awaitRegistrationEvidence(revision, { evidenceFence }, { testScheduler.currentTime + 2_100L }, 1_000L) {
        requests++
      }
    }
    runCurrent()
    assertEquals(1, requests)
    assertFalse(waiting.isCompleted)
    advanceTimeBy(150)
    state.observe(liveObservation(6_200).copy(currentAnchor = anchor), true, evidenceFence)
    runCurrent()
    assertFalse(waiting.isCompleted)
    advanceTimeBy(100)
    state.observe(liveObservation(6_300).copy(currentAnchor = anchor), true, evidenceFence)
    runCurrent()
    val prepared = waiting.await()!!
    val now = testScheduler.currentTime + 2_100L
    assertFalse(early.isFresh(now))
    assertEquals(6_200_000L, prepared.first.captureStartUs)
    assertEquals(6_300_000L, prepared.second.captureStartUs)
    assertTrue(state.registrationEvidenceIsCurrent(prepared, evidenceFence, now))
    assertTrue(ticketRegistrationDateProofIsCurrent(dated, anchor, evidenceFence, now))
    assertNull(state.exactContext(revision, now))
  }

  @Test fun registrationReusesTwoDistinctLivePicturesWithoutTurningThemIntoRequestedProbes() {
    val state = TicketPhoneControlState("pc-test")
    state.observe(liveObservation(1_000), false, evidenceFence)
    val revision = state.updates.value.contextRevision
    assertTrue(state.registrationCandidateIsCurrent(revision, evidenceFence, 1_100))
    assertNull(state.registrationEvidence(revision, evidenceFence, 1_100))
    state.observe(liveObservation(1_000), false, evidenceFence)
    state.observe(liveObservation(900), false, evidenceFence)
    assertNull(state.registrationEvidence(revision, evidenceFence, 1_100))
    state.observe(liveObservation(2_000), true, evidenceFence)
    val evidence = state.registrationEvidence(revision, evidenceFence, 2_100)!!
    assertEquals(1_000_000L, evidence.first.captureStartUs)
    assertEquals(2_000_000L, evidence.second.captureStartUs)
    assertNull(state.exactContext(revision, 2_100)) // Public readiness stays busy.
    assertFalse(ticketVisualObservationIsFreshForDispatch(evidence.second, 2_100, 3_000))
    assertTrue(state.registrationEvidenceIsCurrent(evidence, evidenceFence, 3_999))
    assertFalse(state.registrationEvidenceIsCurrent(evidence, evidenceFence, 4_000))
    state.observe(liveObservation(3_000), true, evidenceFence)
    val newer = state.registrationEvidence(revision, evidenceFence, 4_000)!!
    assertEquals(2_000_000L, newer.first.captureStartUs)
    assertEquals(3_000_000L, newer.second.captureStartUs)
    assertNull(state.registrationEvidence(revision, evidenceFence, 2_999)) // Future capture.
  }

  @Test fun warmNavigationRetainsItsAdmittedPairThroughBusyProtectionOnlyUntilTheFirstClose() {
    for (target in listOf(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED, TicketVisualActionTarget.REDETECT_LATEST)) {
      val state = TicketPhoneControlState("pc-test")
      fun picture(at: Long) = liveObservation(at).copy(backBounds = TicketVisualProbeBounds(170, 4, 187, 20))
      state.observe(picture(1_000), false, evidenceFence)
      state.observe(picture(2_000), false, evidenceFence)
      val admitted = state.prepareVisualAction(target, true, evidenceFence, 2_100)!!
      val action = TicketVisualActionSnapshot(target = target.wireName, phase = "starting_visual_stream")
      state.observe(picture(2_200), busy = true, evidenceFence = evidenceFence.takeIf {
        ticketActionMayPrepareLiveEvidence(action, mutationMayHaveDispatched = false)
      })
      assertTrue(state.updates.value.busy)
      assertNull(state.exactContext(admitted.contextRevision, 2_300))
      assertTrue(state.registrationEvidenceIsCurrent(admitted, evidenceFence, 2_300))
      assertEquals(0L, admitted.first.probeId)
      assertEquals(1_000_000L, admitted.first.captureStartUs)
      assertEquals(2_000_000L, admitted.second.captureStartUs)
      assertFalse(state.registrationEvidenceIsCurrent(admitted, evidenceFence, 4_000))
      state.clearRegistrationEvidence()
      assertFalse(state.registrationEvidenceIsCurrent(admitted, evidenceFence, 2_300))
      assertFalse(ticketActionMayPrepareLiveEvidence(action, mutationMayHaveDispatched = true))
    }
  }

  @Test fun protectionCanReplaceAnAgedAdmittedPairOnlyInsideItsOriginalContextAndFence() {
    for (change in listOf("none", "focus", "touch", "source", "identity", "geometry")) {
      val state = TicketPhoneControlState("pc-test")
      fun picture(at: Long) = liveObservation(at).copy(backBounds = TicketVisualProbeBounds(170, 4, 187, 20))
      state.observe(picture(1_000), false, evidenceFence)
      state.observe(picture(2_000), false, evidenceFence)
      val admitted = state.prepareVisualAction(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED, true, evidenceFence, 2_100)!!
      val currentFence = when (change) {
        "focus" -> evidenceFence.copy(windowId = 18)
        "touch" -> evidenceFence.copy(touchGeneration = 1)
        "source" -> evidenceFence.copy(captureGeneration = 8)
        else -> evidenceFence
      }
      fun after(at: Long) = picture(at).copy(
        captureGeneration = currentFence.captureGeneration,
        currentAnchor = if (change == "identity") "different" else admitted.second.currentAnchor,
        backBounds = if (change == "geometry") TicketVisualProbeBounds(150, 4, 165, 20) else admitted.second.backBounds)
      val action = TicketVisualActionSnapshot(target = TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED.wireName, phase = "starting_visual_stream")
      for (at in listOf(3_000L, 4_000L)) state.observe(after(at), busy = true,
        evidenceFence = currentFence.takeIf { ticketActionMayPrepareLiveEvidence(action, false) })
      assertFalse(state.registrationEvidenceIsCurrent(admitted, currentFence, 4_200))
      val refreshed = state.refreshNavigationEvidence(admitted, currentFence, 4_200)
      if (change == "none") {
        assertNotNull(refreshed)
        assertEquals(3_000_000L, refreshed!!.first.captureStartUs)
        assertEquals(4_000_000L, refreshed.second.captureStartUs)
        assertEquals(0L, refreshed.first.probeId)
        assertEquals(admitted.fence, refreshed.fence)
        assertTrue(state.registrationEvidenceIsCurrent(refreshed, currentFence, 4_200))
      } else assertNull(change, refreshed)
    }
  }

  @Test fun fullDateProbesCannotSilentlyReplaceAnAdmittedOrdinaryNavigationPair() {
    for (target in listOf(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED, TicketVisualActionTarget.REDETECT_LATEST)) {
      val state = TicketPhoneControlState("pc-test")
      fun ordinary(at: Long) = liveObservation(at).copy(backBounds = TicketVisualProbeBounds(170, 4, 187, 20))
      state.observe(ordinary(1_000), false, evidenceFence)
      state.observe(ordinary(2_000), false, evidenceFence)
      val admitted = state.prepareVisualAction(target, true, evidenceFence, 2_100)!!
      assertNull(admitted.second.detailValidityDay)
      val action = TicketVisualActionSnapshot(target = target.wireName, phase = "starting_visual_stream")
      assertTrue(ticketActionMayPrepareLiveEvidence(action, false))
      state.observe(ordinary(3_000), true, evidenceFence)
      val refreshed = state.refreshNavigationEvidence(admitted, evidenceFence, 3_100)!!
      assertEquals(2_000_000L, refreshed.first.captureStartUs)
      assertEquals(3_000_000L, refreshed.second.captureStartUs)
      assertTrue(state.registrationEvidenceIsCurrent(refreshed, evidenceFence, 3_100))
      // Full helper probes add date evidence; ordinary current-only pictures deliberately omit it.
      fun full(at: Long, id: Long) = ordinary(at).copy(probeId = id, detailCardAnchor = "v_" + "a".repeat(28),
        detailValidityDay = java.time.LocalDate.of(2026, 10, 23).toEpochDay(), detailValidityCurrent = true)
      state.observe(full(3_500, 11), true, evidenceFence)
      assertNull(state.refreshNavigationEvidence(refreshed, evidenceFence, 3_600))
      state.observe(full(4_000, 12), true, evidenceFence)
      val fullPair = state.registrationEvidence(refreshed.contextRevision, evidenceFence, 4_100)!!
      assertTrue(state.registrationEvidenceIsCurrent(refreshed, evidenceFence, 4_100))
      assertFalse(ticketVisualObservationsAgree(refreshed.second, fullPair.second))
      assertNull(state.refreshNavigationEvidence(refreshed, evidenceFence, 4_100))
      assertTrue(state.updates.value.busy)
      assertFalse(state.registrationEvidenceIsCurrent(refreshed, evidenceFence, 5_000))
    }
  }

  @Test fun navigationAdmissionCannotKeepARestrictedOrIncompletePair() {
    for (restriction in listOf("consuming", "busy", "input", "recovery", "disallowed", "no_close", "null_fence", "changed_fence", "expired")) {
      val state = TicketPhoneControlState("pc-test")
      fun picture(at: Long) = liveObservation(at).copy(backBounds = if (restriction == "no_close") null else TicketVisualProbeBounds(170, 4, 187, 20))
      state.observe(picture(1_000), false, evidenceFence)
      state.observe(picture(2_000), busy = restriction == "busy", evidenceFence = evidenceFence,
        inputAvailable = restriction != "input", recoveryPending = restriction == "recovery")
      val target = if (restriction == "consuming") TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER else TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED
      val fence = when (restriction) {
        "null_fence" -> null
        "changed_fence" -> evidenceFence.copy(windowId = 18)
        else -> evidenceFence
      }
      assertNull(restriction, state.prepareVisualAction(target, restriction != "disallowed", fence,
        if (restriction == "expired") 4_000 else 2_100))
      assertNull(restriction, state.registrationEvidence(state.updates.value.contextRevision, evidenceFence, 2_100))
    }
    val registration = TicketPhoneControlState("pc-test")
    registration.observe(liveObservation(1_000), false, evidenceFence)
    registration.observe(liveObservation(2_000), false, evidenceFence)
    assertNull(registration.prepareVisualAction(TicketVisualActionTarget.REGISTER_CURRENT, true, evidenceFence, 2_100))
    assertNotNull(registration.registrationEvidence(registration.updates.value.contextRevision, evidenceFence, 2_100))
  }

  @Test fun preparedRegistrationCannotCrossFocusTouchOrCaptureBoundaries() {
    val changedFences = listOf(
      evidenceFence.copy(streamEpoch = 2),
      evidenceFence.copy(captureGeneration = 8),
      evidenceFence.copy(inputGeneration = 4),
      evidenceFence.copy(windowId = 18),
      evidenceFence.copy(touchGeneration = 1),
      evidenceFence.copy(validAfterMillis = 1_500)
    )
    for (changed in changedFences) {
      val state = TicketPhoneControlState("pc-test")
      state.observe(liveObservation(1_000), false, evidenceFence)
      state.observe(liveObservation(2_000), false, evidenceFence)
      val revision = state.updates.value.contextRevision
      val prepared = state.registrationEvidence(revision, evidenceFence, 2_100)!!
      assertFalse(state.registrationEvidenceIsCurrent(prepared, changed, 2_100))
      state.observe(liveObservation(2_200), true, changed)
      assertNull(state.registrationEvidence(revision, changed, 2_300))
      assertFalse(state.registrationEvidenceIsCurrent(prepared, evidenceFence, 2_300))
    }
  }

  @Test fun unknownInterferenceAndDispatchClearThePairAndLatePicturesCannotRestoreIt() {
    for (interruption in listOf("unknown", "different_ticket", "touch", "dispatch")) {
      val state = TicketPhoneControlState("pc-test")
      state.observe(liveObservation(1_000), false, evidenceFence)
      state.observe(liveObservation(2_000), false, evidenceFence)
      val revision = state.updates.value.contextRevision
      val prepared = state.registrationEvidence(revision, evidenceFence, 2_100)!!
      when (interruption) {
        "unknown" -> state.observe(liveObservation(2_100).copy(state = TicketVisualPhoneState.UNKNOWN), true, evidenceFence)
        "different_ticket" -> state.observe(liveObservation(2_100).copy(currentAnchor = "private-b"), true, evidenceFence)
        "touch" -> state.invalidate("physical_touch", true, 2_100_000)
        "dispatch" -> state.clearRegistrationEvidence()
      }
      state.observe(liveObservation(1_500), false, evidenceFence)
      assertFalse(state.registrationEvidenceIsCurrent(prepared, evidenceFence, 2_200))
      state.observe(liveObservation(2_200), true, evidenceFence)
      assertNull(state.registrationEvidence(state.updates.value.contextRevision, evidenceFence, 2_300))
      state.observe(liveObservation(2_400), true, evidenceFence)
      assertNotNull(state.registrationEvidence(state.updates.value.contextRevision, evidenceFence, 2_500))
    }
  }

  @Test fun picturesCapturedBeforeAnInputChangeCannotFormPreparedEvidence() {
    val state = TicketPhoneControlState("pc-test")
    val fence = evidenceFence.copy(validAfterMillis = 1_500)
    state.observe(liveObservation(1_000), false, fence)
    state.observe(liveObservation(2_000), false, fence)
    val revision = state.updates.value.contextRevision
    assertNull(state.registrationEvidence(revision, fence, 2_100))
    state.observe(liveObservation(3_000), false, fence)
    assertNotNull(state.registrationEvidence(revision, fence, 3_100))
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

  @Test fun statePublishesWithoutMediaAndReplacedSessionCannotReclaim() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val transport = Transport()
    var now = 200L
    val publisher = TicketPhoneControlPublisher(state, { now })
    val job = backgroundScope.launch { publisher.run(transport) }
    runCurrent()
    state.observe(observation(150), false)
    runCurrent()
    assertTrue(transport.published.single().third)
    job.cancel()
    runCurrent()
    transport.session = TicketPhoneControlSession("pc-replacement", "2026-09-06T12:00:01Z")
    backgroundScope.launch { publisher.run(transport) }
    runCurrent()
    assertEquals("pc-replacement", transport.session?.sessionId)
    assertEquals("phone_session_replaced", state.updates.value.reason)
    now = 400L
    state.observe(observation(350), false)
    runCurrent()
    assertEquals(1, transport.published.size)
  }

  @Test fun slowPublicationIsNotStarvedByNewCaptureAndPendingStateIsConflated() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val backing = Transport()
    val transport = object : TicketPhoneControlTransport by backing {
      override suspend fun publishControlObservation(sessionId: String, state: TicketPhoneControlObservation, observedAt: String, ready: Boolean) {
        delay(1_400)
        backing.publishControlObservation(sessionId, state, observedAt, ready)
      }
    }
    val publisher = TicketPhoneControlPublisher(state, { testScheduler.currentTime })
    backgroundScope.launch { publisher.run(transport) }
    runCurrent()
    advanceTimeBy(100)
    state.observe(observation(100), false)
    runCurrent()
    repeat(8) {
      advanceTimeBy(200)
      state.observe(observation(testScheduler.currentTime), false)
      runCurrent()
    }
    assertEquals(1, backing.published.size)
    assertEquals(1L, backing.published.single().first.sequence)
    advanceTimeBy(1_400)
    runCurrent()
    assertTrue(backing.published.last().first.sequence > 2L)
  }
  @Test fun slowClockRenewalDoesNotInterruptFreshObservationPublication() = runTest {
    val state = TicketPhoneControlState("pc-test")
    val backing = Transport()
    var renewals = 0
    val transport = object : TicketPhoneControlTransport by backing {
      override suspend fun beginControlSession(sessionId: String, expectedPrevious: String) {
        if (++renewals > 1) delay(6_000)
        backing.beginControlSession(sessionId, expectedPrevious)
      }
    }
    val publisher = TicketPhoneControlPublisher(state, { testScheduler.currentTime })
    backgroundScope.launch { publisher.run(transport) }
    runCurrent()
    repeat(23) {
      advanceTimeBy(1_000)
      state.observe(observation(testScheduler.currentTime), false)
      runCurrent()
    }
    assertEquals(23, backing.published.size)
    assertTrue(backing.published.all { it.third })
    assertTrue(renewals >= 2)
  }

}
