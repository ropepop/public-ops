package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import org.junit.Assert.*
import org.junit.Test

class TicketSelfRecoveryTest {
  private val close = TicketVisualProbeBounds(170, 4, 187, 20)
  private val unused = TicketVisualProbeBounds(10, 100, 180, 130)
  private val activated = TicketVisualProbeBounds(145, 75, 185, 95)
  private val tickets = TicketVisualProbeBounds(30, 260, 70, 280)
  private val time = TicketVisualProbeBounds(100, 25, 180, 40)
  private val anchor = "d_" + "a".repeat(28)

  private fun detail(id: Long, active: Boolean = false, card: String = "original") =
    TicketVisualActionObservation(id,
      if (active) TicketVisualPhoneState.ACTIVATED_DETAIL else TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = anchor, backBounds = close, sliderBounds = unused.takeUnless { active },
      detailCardAnchor = card, captureGeneration = 2, captureStartUs = id * 100_000L,
      detailValidityCurrent = true, detailValidityDay = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay())

  private fun notice(id: Long, anchor: String = "notice_1") = TicketVisualActionObservation(
    id, TicketVisualPhoneState.VIVI_NOTICE, currentAnchor = anchor, backBounds = close, captureGeneration = 2)

  private fun home(id: Long) = TicketVisualActionObservation(id, TicketVisualPhoneState.VIVI_HOME,
    ticketsTabBounds = tickets, bottomTab = TicketViviBottomTab.HOME, captureGeneration = 2)

  private fun card(anchor: String = "original", latest: Boolean = true) = TicketVisualCardAnchor(
    anchor, TicketVisualProbeBounds(8, 50, 185, 140), unused, activated, latest)

  private fun list(id: Long, vararg cards: TicketVisualCardAnchor) = TicketVisualActionObservation(
    id, TicketVisualPhoneState.TICKET_LIST, cards = cards.toList(),
    bottomTab = TicketViviBottomTab.TICKETS, captureGeneration = 2)

  private fun state(active: Boolean = false) = TicketSelfRecoveryState(
    ownerId = "viewing", original = ticketSelfRecoveryIdentity(detail(0, active)))

  @Test fun failedOwnerWithoutAnyRecoveryEffectCanRecoverFromHome() = runBlocking {
    for (owner in listOf("", "ticket_monitor_recovery")) {
      var saved = state().copy(ownerId = owner, attention = true, reason = "ticket_action_recovery_owner_failed")
      val gate = TicketSelfRecoveryObservationGate()
      val taps = mutableListOf<TicketVisualProbeBounds>()
      var probes = 0
      var runs = 0
      suspend fun attempt(now: Long, proof: TicketVisualActionObservation?, cleanup: Boolean = true): TicketSelfRecoveryResult? {
        if (!gate.admit("home::today", now)) return null
        probes++
        val fresh = proof ?: return null
        val episode = prepareTicketSelfRecoveryEpisode(saved, null,
          externalOwnersClear = { true }, releaseProtection = { cleanup }, acquireProtection = { true }) ?: return null
        val h = Harness(list(2, card()), detail(3))
        runs++
        return h.run(fresh, episode.copy(ownerId = owner)).also {
          saved = it.state
          taps += h.taps
          assertEquals(0, h.restarts)
          if (it.ok) gate.settled("detail:current:today")
        }
      }
      assertNull(attempt(1_000L, null))
      assertNull(attempt(15_999L, home(1)))
      assertEquals(1, probes)
      assertNull(attempt(16_000L, home(1), cleanup = false))
      assertEquals(0, runs)
      assertTrue(taps.isEmpty())
      assertEquals("ticket_action_recovery_owner_failed", saved.reason)
      assertTrue(requireNotNull(attempt(31_000L, home(1))).ok)
      assertEquals(listOf(tickets, unused), taps)
      assertTrue(requireNotNull(attempt(31_001L, home(1))).ok)
      assertEquals(listOf(tickets, unused, tickets, unused), taps)
      assertEquals(2, runs)
      assertEquals(2, saved.navigationCount)
    }
  }

  @Test fun rearmingRequiresClearOwnersAndSafeCleanupAndRetainsEveryEffectFence() = runBlocking {
    val saved = state().copy(attention = true, reason = "ticket_action_recovery_owner_failed")
    for (failure in 0..3) {
      var checks = 0
      assertNull(prepareTicketSelfRecoveryEpisode(saved, null,
        externalOwnersClear = { checks++; failure != 0 && (failure != 3 || checks == 1) },
        releaseProtection = { failure != 1 }, acquireProtection = { failure != 2 }))
    }
    val pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.NAVIGATION, home(1), tickets,
      TicketViviNavigationKind.TICKETS_TAB)
    val blocked = listOf(saved.copy(navigationCount = 1), saved.copy(dismissedNotices = listOf("notice")),
      saved.copy(restartUsed = true), saved.copy(restartNeeded = true), saved.copy(selectedAnchor = "selected"),
      saved.copy(pending = pending), saved.copy(interruptedNavigation = pending),
      saved.copy(reason = "ticket_action_recovery_finalization_unproved"),
      saved.copy(reason = "ticket_action_recovery_journal_unproved"),
      saved.copy(reason = "ticket_action_self_recovery_budget_exhausted"))
    for (retained in blocked) {
      val episode = prepareTicketSelfRecoveryEpisode(retained, null,
        externalOwnersClear = { fail("Blocked episodes must not rearm"); false },
        releaseProtection = { fail("Blocked episodes must not release protection"); false },
        acquireProtection = { fail("Blocked episodes must not reacquire protection"); false })
      assertEquals(retained, episode)
      val h = Harness()
      assertFalse(h.run(home(2), requireNotNull(episode)).ok)
      assertTrue(h.taps.isEmpty())
      assertEquals(0, h.restarts)
    }
  }

  @Test fun unchangedHomeCanBeObservedAgainAfterFailedProbeButHealthyDetailStaysDeduplicated() {
    val gate = TicketSelfRecoveryObservationGate()
    assertTrue(gate.admit("home::today", 1_000L))
    assertFalse(gate.admit("home::today", 15_999L))
    assertTrue(gate.admit("home::today", 16_000L))
    gate.settled("detail:current:today")
    assertFalse(gate.admit("detail:current:today", 100_000L))
    assertTrue(gate.admit("detail:current:today", 100_001L, reconcileSettled = true))
    assertFalse(gate.admit("detail:current:today", 115_000L, reconcileSettled = true))
    assertTrue(gate.admit("detail:current:today", 115_001L, reconcileSettled = true))
    gate.settled("detail:current:today")
    assertFalse(gate.admit("detail:current:today", 200_000L))
    assertTrue(gate.admit("home::today", 100_000L))
    gate.settled("detail:current:today")
    assertTrue(gate.admit("detail:current:tomorrow", 100_001L))
  }

  @Test fun finalizingExternalUncertainNavigationCannotRearmOldEffectFreeOwner() = runBlocking {
    val saved = state().copy(attention = true, reason = "ticket_action_recovery_owner_failed")
    val journal = TicketVisualActionJournalState(actionId = "open-action", phase = "navigation_dispatched")
    val terminal = TicketVisualActionSnapshot(actionId = "open-action", status = "needs_attention",
      reason = "ticket_action_navigation_dispatch_uncertain", terminal = true)
    var retained = saved
    assertTrue(retainTicketSelfRecoveryBeforeExternalTerminal(saved, journal, terminal) {
      retained = Json.decodeFromString<TicketSelfRecoveryState>(Json.encodeToString(it)); true
    })
    val h = Harness()
    assertFalse(h.run(home(2), ticketSelfRecoveryEpisode(retained, null)).ok)
    assertTrue(h.taps.isEmpty())
    assertFalse(retainTicketSelfRecoveryBeforeExternalTerminal(saved, journal, terminal) { false })
    assertTrue("A failed uncertainty transfer still fences other owners through the original journal",
      ticketExternalPhoneInputUncertain(saved, journal))
    assertTrue(retainTicketSelfRecoveryBeforeExternalTerminal(saved, journal, terminal.copy(ok = true)) {
      fail("A proved terminal does not create uncertainty"); false
    })

    // Model terminal-journal retirement; the actual Android preferences ACK remains an integration gate.
    val terminalJournal = journal.copy(commandId = "command", commandRevision = "revision", phase = "terminal",
      target = "open_latest_unactivated", terminalStatus = terminal.status, terminalReason = terminal.reason,
      completedAt = "2026-10-24T00:00:00Z")
    assertNotNull(ticketActionFinalizationEnvelope(terminalJournal))
    val retiredJournal = TicketVisualActionJournalState()
    assertNull(ticketActionFinalizationEnvelope(retiredJournal))
    retained = Json.decodeFromString(Json.encodeToString(retained))
    assertTrue(ticketSelfRecoveryInputUncertain(retained))
    assertTrue("The register-current pending exception cannot bypass external uncertainty",
      ticketSelfRecoveryInputUncertain(retained, allowPendingRegistration = true))

    fun agreeingCurrent(first: Long): TicketVisualActionObservation {
      val consensus = TicketVisualObservationConsensus()
      assertNull(consensus.offer(detail(first)))
      return requireNotNull(consensus.offer(detail(first + 5)))
    }
    for (failure in listOf("cleanup", "missing_proof", "authority")) {
      val recovery = Harness().apply {
        finalizer = { before -> finalizeTicketSelfRecoveryObservation(before,
          releasePanel = { failure != "cleanup" },
          observeStable = { agreeingCurrent(20).takeUnless { failure == "missing_proof" } },
          current = { failure != "authority" }) }
      }
      assertFalse(recovery.run(agreeingCurrent(10), retained).ok)
      val reconnected = Json.decodeFromString<TicketSelfRecoveryState>(Json.encodeToString(requireNotNull(recovery.stored)))
      assertEquals("ticket_action_navigation_dispatch_uncertain", reconnected.reason)
      assertTrue(ticketSelfRecoveryInputUncertain(reconnected))
      assertTrue(ticketSelfRecoveryInputUncertain(reconnected, allowPendingRegistration = true))
      assertTrue(recovery.taps.isEmpty())
      assertEquals(0, recovery.restarts)
    }
    for (reason in listOf("ticket_action_visual_unproved", "ticket_action_recovery_timeout", "ticket_action_recovery_failed")) {
      val failedWrite = ticketSelfRecoveryStateForWrite(retained, retained.copy(attention = false, reason = reason))
      assertTrue(ticketSelfRecoveryInputUncertain(Json.decodeFromString(Json.encodeToString(failedWrite))))
      assertFalse(ticketSelfRecoveryCanRearm(failedWrite))
    }
    val reconciled = Harness().apply {
      finalizer = { before -> finalizeTicketSelfRecoveryObservation(before, releasePanel = { true },
        observeStable = { agreeingCurrent(20) }, current = { true }) }
    }
    assertTrue(reconciled.run(agreeingCurrent(10), retained).ok)
    assertFalse(ticketSelfRecoveryInputUncertain(requireNotNull(reconciled.stored)))
    assertTrue(reconciled.taps.isEmpty())
    assertEquals(0, reconciled.restarts)

    val pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.NAVIGATION, home(1), tickets, TicketViviNavigationKind.TICKETS_TAB)
    assertTrue(ticketSelfRecoveryInputUncertain(state().copy(pending = pending)))
    assertFalse(ticketSelfRecoveryInputUncertain(state().copy(pending = pending), allowPendingRegistration = true))
    assertFalse(ticketSelfRecoveryInputUncertain(state().copy(pending = pending, attention = true,
      reason = "ticket_action_navigation_dispatch_uncertain"), allowPendingRegistration = true))
    assertTrue(ticketSelfRecoveryInputUncertain(state().copy(interruptedNavigation = pending), allowPendingRegistration = true))
  }

  @Test fun alreadyOpenCurrentTicketDoesNotNeedToMatchRememberedTicket() = runBlocking {
    for (active in listOf(false, true)) {
      val current = detail(2, active, "current").copy(currentAnchor = "d_" + "b".repeat(28))
      val h = Harness()
      val result = h.run(current)
      assertTrue(result.reason, result.ok)
      assertEquals(ticketSelfRecoveryIdentity(current), result.state.original)
      assertTrue(h.taps.isEmpty())
      assertEquals(0, h.restarts)
    }
  }

  @Test fun retainedNavigationRequiresCurrentConsensusAndFinalizationBeforeSuperseding() = runBlocking {
    val uncertain = Harness().apply { dispatchResult = false }
    val retained = uncertain.run(list(1, card())).state
    val first = detail(2, true, "current").copy(currentAnchor = "d_" + "b".repeat(28), captureGeneration = 9)
    val next = first.copy(probeId = 3, captureStartUs = 300_000L)
    val good = Harness(next)
    val accepted = good.run(first, retained)
    assertTrue(accepted.reason, accepted.ok)
    assertEquals("ticket_action_current_adopted", accepted.reason)
    assertEquals(ticketSelfRecoveryIdentity(next), accepted.state.original)
    assertNull(accepted.state.pending)
    assertNotNull(retained.pending)
    val failures = listOf(
      Harness(), Harness(next.copy(detailValidityCurrent = null)), Harness(next.copy(detailValidityCurrent = false)),
      Harness(next.copy(detailValidityDay = next.detailValidityDay!! - 1)),
      Harness(next.copy(probeId = first.probeId)), Harness(next.copy(captureStartUs = first.captureStartUs)),
      Harness(next.copy(captureGeneration = 10)), Harness(next.copy(currentAnchor = anchor)),
      Harness(next).apply { admission = { false } },
      Harness(next).apply { reconciliationAdmission = { _, _ -> false } },
      Harness(next).apply { finalizer = { null } }, Harness(next).apply { persistAllowed = false }
    )
    for (h in failures) {
      val result = h.run(first, retained)
      assertFalse(result.reason, result.ok)
      assertEquals(retained.pending, result.state.pending)
      assertEquals(retained.original, result.state.original)
      assertFalse(result.state.completed)
      assertNull("Observation-only failure must retain the old journal verbatim", h.stored)
      assertTrue(h.taps.isEmpty())
      assertEquals(0, h.restarts)
    }
    assertTrue(good.taps.isEmpty())
    assertEquals(0, good.restarts)
  }

  @Test fun expiredDetailCanOpenAnEligibleTicketButUnknownOrPreviousDayProofCannotNavigate() = runBlocking {
    val invalid = detail(1).copy(detailValidityCurrent = false)
    val h = Harness(list(2, card("eligible")), detail(3, card = "eligible"))
    assertTrue(h.run(invalid).ok)
    assertEquals(listOf(close, unused), h.taps)
    assertEquals(0, h.restarts)
    for (unproved in listOf(invalid.copy(detailValidityCurrent = null),
        detail(1).copy(detailValidityDay = invalid.detailValidityDay!! - 1))) {
      val stopped = Harness()
      assertFalse(stopped.run(unproved).ok)
      assertTrue(stopped.taps.isEmpty())
      assertEquals(0, stopped.restarts)
    }
  }

  private inner class Harness(vararg observations: TicketVisualActionObservation) {
    val observations = ArrayDeque(observations.toList())
    val taps = mutableListOf<TicketVisualProbeBounds>()
    var restarts = 0
    var stored: TicketSelfRecoveryState? = null
    var persistAllowed = true
    var admission: (TicketVisualActionObservation) -> Boolean = { true }
    var reconciliationAdmission: (TicketVisualActionObservation, TicketVisualActionObservation) -> Boolean = { _, _ -> true }
    var dispatchResult = true
    var restartResult = true
    var crashOnDispatch = false
    var crashAfterNoProgress = false
    var finalizer: suspend (TicketVisualActionObservation) -> TicketVisualActionObservation? = { it }

    suspend fun run(initial: TicketVisualActionObservation, retained: TicketSelfRecoveryState = state(),
      dismissOnly: Boolean = false): TicketSelfRecoveryResult = recoverTicket(initial, retained,
      persist = {
        if (!persistAllowed) false else {
          stored = Json.decodeFromString<TicketSelfRecoveryState>(Json.encodeToString(ticketSelfRecoveryStateForWrite(stored ?: retained, it)))
          if (crashAfterNoProgress && it.pending == null && it.interruptedNavigation == null &&
            it.navigationCount > 0 && !it.completed) {
            throw InterruptedException("process ended after no-progress was saved")
          }
          true
        }
      },
      allowed = { admission(it) },
      dispatch = { observation, bounds ->
        // Read the durable snapshot at the physical boundary, rather than granting a receipt in the fixture.
        assertEquals(observation, stored?.pending?.before)
        assertEquals(bounds, stored?.pending?.bounds)
        if (crashOnDispatch) throw InterruptedException("process ended after boundary was saved")
        taps.add(bounds)
        dispatchResult
      },
      restart = { observation ->
        assertEquals(observation, stored?.pending?.before)
        assertEquals(TicketSelfRecoveryStep.RESTART, stored?.pending?.step)
        assertTrue(stored!!.restartUsed)
        restarts++
        restartResult
      },
      observe = { observations.removeFirstOrNull() },
      reconciliationAllowed = { first, next -> reconciliationAdmission(first, next) },
      dismissOnly = dismissOnly, finalize = finalizer)
  }

  @Test fun provisionalUnusedOpenerRecoversOnceAndRetainedDispatchNeverReplays() = runBlocking {
    val initial = list(1).copy(discoveryBounds = unused)
    val h = Harness(detail(2))
    assertTrue(h.run(initial).ok)
    assertEquals(listOf(unused), h.taps)
    assertEquals(0, h.restarts)
    assertTrue(h.stored!!.completed)
    val interrupted = Harness().apply { crashOnDispatch = true }
    assertTrue(runCatching { interrupted.run(initial) }.exceptionOrNull() is InterruptedException)
    val saved = requireNotNull(interrupted.stored)
    assertEquals(initial.discoveryBounds, saved.pending?.before?.discoveryBounds)
    assertEquals("", saved.pending?.selectedAnchor)
    val resumed = Harness(detail(3))
    assertTrue(resumed.run(detail(2), saved).ok)
    assertTrue(resumed.taps.isEmpty())
    for (invalid in listOf(detail(2).copy(detailValidityCurrent = false),
        detail(2).copy(detailValidityCurrent = null), detail(2).copy(detailValidityDay = 0))) {
      val rejected = Harness(invalid)
      assertFalse(rejected.run(initial).ok)
      assertEquals(listOf(unused), rejected.taps)
      assertNotNull(rejected.stored?.pending)
    }
  }

  @Test fun protectedRecoveryCommitsCompletionOnlyAfterSafeFinalization() = runBlocking {
    for (safe in listOf(false, true)) {
      val h = Harness(list(2, card()), detail(3))
      var finalized = false
      h.finalizer = { observation ->
        assertFalse(h.stored?.completed == true)
        assertNotNull(h.stored?.pending)
        finalized = true
        observation.takeIf { safe }
      }
      val result = h.run(home(1))
      assertTrue(finalized)
      assertEquals(safe, result.ok)
      assertEquals(safe, h.stored?.completed)
      assertEquals(!safe, h.stored?.attention)
      assertEquals(listOf(tickets, unused), h.taps)
      assertEquals(0, h.restarts)
    }
  }

  @OptIn(ExperimentalCoroutinesApi::class)
  @Test fun retainedNavigationSettlesAfterSerialCaptureOnlyWithCurrentAuthorityAndLatestProof() = runTest {
    val retained = Harness().apply { dispatchResult = false }.run(list(1, card())).state
    for (fault in listOf("none", "touch", "source", "fence", "protection", "latest_stale",
      "post_touch", "post_source", "post_fence")) {
      var touch = false
      var generation = 2L
      var fence = true
      fun now() = 10_000L + testScheduler.currentTime
      fun authority(proof: TicketVisualActionObservation) = !touch && fence && proof.captureGeneration == generation
      fun current(proof: TicketVisualActionObservation) = authority(proof) &&
        ticketVisualObservationIsFreshForDispatch(proof, now(), 3_000L)
      val first = detail(2).copy(atMillis = now() - 1L, captureStartUs = now() * 1_000L)
      var stored: TicketSelfRecoveryState? = null
      var effects = 0
      val result = recoverTicket(first, retained, persist = { stored = it; true },
        allowed = { current(it) }, dispatch = { _, _ -> effects++; false }, restart = { effects++; false },
        observe = {
          delay(4_000L)
          when (fault) { "touch" -> touch = true; "source" -> generation++; "fence" -> fence = false }
          first.copy(probeId = 3L, atMillis = now() - 1L, captureStartUs = now() * 1_000L)
        },
        reconciliationAllowed = { before, next ->
          ticketSelfRecoveryReconciliationAllowed(before, next, { authority(it) }, { current(it) }) {
            when (fault) {
              "post_touch" -> touch = true
              "post_source" -> generation++
              "post_fence" -> fence = false
              "latest_stale" -> delay(4_000L)
            }
            fault != "protection"
          }
        })
      assertEquals(fault, fault == "none", result.ok)
      assertEquals(0, effects)
      if (result.ok) {
        assertTrue(stored?.completed == true)
        assertNull(stored?.pending)
        assertTrue(current(result.observation))
      } else {
        assertNull(stored)
        assertEquals(retained.pending, result.state.pending)
        assertEquals(retained.original, result.state.original)
      }
    }
  }

  @OptIn(ExperimentalCoroutinesApi::class)
  @Test fun slowCleanupUsesFreshFinalConsensusAndPreservesOldNavigationOnFailure() = runTest {
    val uncertain = Harness().apply { dispatchResult = false }
    val retained = uncertain.run(list(1, card())).state
    for (failure in listOf("none", "identity", "day", "touch", "source", "panel", "capture_release",
      "cleanup_touch", "cleanup_source", "cleanup_fence", "cleanup_day")) {
      val started = testScheduler.currentTime
      fun now() = testScheduler.currentTime - started + 1_200L
      val before = detail(2).copy(captureStartUs = 1_000_000L, atMillis = 990)
      val next = before.copy(probeId = 3, captureStartUs = 1_100_000L, atMillis = 1_090)
      var probe = 3L
      var captureHeld = true
      var panelReleased = false
      var touchCount = 0L
      var generation = 2L
      var inputFenceCurrent = true
      var currentDay = before.detailValidityDay
      var lastCaptureUs = 0L
      fun authorityCurrent(proof: TicketVisualActionObservation): Boolean =
        proof.captureGeneration == generation && touchCount == 0L && inputFenceCurrent &&
          proof.detailValidityDay == currentDay
      val observer = TicketCaptureOnlyObservation(2L, ::now, { captureHeld }) {
        val first = detail(++probe).copy(captureStartUs = now() * 1_000L, atMillis = now() - 1L,
          currentAnchor = if (failure == "identity") "d_" + "b".repeat(28) else anchor,
          detailValidityDay = before.detailValidityDay!! - if (failure == "day") 1 else 0,
          captureGeneration = if (failure == "source") 3 else 2)
        delay(100L)
        lastCaptureUs = now() * 1_000L
        first to first.copy(probeId = ++probe, captureStartUs = lastCaptureUs, atMillis = now() - 1L)
      }
      val h = Harness(next)
      h.finalizer = { chosen -> finalizeTicketSelfRecoveryObservation(chosen,
        releasePanel = {
          delay(4_000L)
          panelReleased = true
          failure != "panel"
        },
        observeStable = {
          assertTrue(panelReleased)
          assertTrue(captureHeld)
          observer.stable(1_000L).also { if (failure == "touch") touchCount++ }
        },
        current = { proof -> authorityCurrent(proof) &&
          ticketVisualObservationIsFreshForDispatch(proof, now(), 3_000L) },
        releaseCapture = {
          delay(4_000L)
          captureHeld = false
          when (failure) {
            "cleanup_touch" -> touchCount++
            "cleanup_source" -> generation++
            "cleanup_fence" -> inputFenceCurrent = false
            "cleanup_day" -> currentDay = requireNotNull(currentDay) + 1L
          }
          failure != "capture_release"
        },
        authorityAfterCleanup = 2001:db8::1uthorityCurrent) }
      val result = h.run(before, retained)
      assertFalse(ticketVisualObservationIsFreshForDispatch(before, now(), 3_000L))
      assertEquals(failure == "none", result.ok)
      assertTrue(h.taps.isEmpty())
      assertEquals(0, h.restarts)
      if (result.ok) {
        assertFalse(ticketVisualObservationIsFreshForDispatch(result.observation, now(), 3_000L))
        assertEquals(lastCaptureUs, result.observation.captureStartUs)
        assertTrue(ticketVisualObservationIsFreshForDispatch(result.observation, now(), 30_000L))
        assertTrue(result.observation.captureStartUs > next.captureStartUs)
        assertEquals(ticketSelfRecoveryIdentity(result.observation), h.stored?.original)
        assertTrue(h.stored?.completed == true)
        assertFalse(captureHeld)
      } else {
        assertNull(h.stored)
        assertEquals(retained.pending, result.state.pending)
        assertEquals(retained.original, result.state.original)
      }
    }
  }

  @Test fun successorWaitKeepsItsDeadlineAcrossMissingAndUnchangedSamples() = runBlocking {
    var now = 10_000L
    var calls = 0
    val before = home(1)
    val saved = state().copy(pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.NAVIGATION,
      before, tickets, TicketViviNavigationKind.TICKETS_TAB))
    val result = awaitTicketSelfRecoveryTransition(saved, 13_000L, { now }) { remaining ->
      calls++
      if (calls == 1) {
        assertEquals(13_000L, remaining)
        now += 5_000L
        null
      } else {
        now += 100L
        (if (calls == 2) home(calls.toLong()) else list(calls.toLong(), card()))
          .copy(atMillis = now - 1L, captureStartUs = now * 1_000L)
      }
    }
    assertEquals(3, calls)
    assertEquals(TicketVisualPhoneState.TICKET_LIST, result?.state)
    var allowed = true
    calls = 0
    assertNull(awaitTicketSelfRecoveryTransition(saved, 13_000L, { now }, { allowed }) {
      calls++
      allowed = false
      null
    })
    assertEquals(1, calls)
    var cancelled = false
    assertNull(awaitTicketSelfRecoveryTransition(saved, 20L, { now }) {
      try { kotlinx.coroutines.CompletableDeferred<TicketVisualActionObservation>().await() }
      finally { cancelled = true }
    })
    assertTrue("The absolute window cancels a blocked probe", cancelled)
  }

  @Test fun noticeRecoversAnEligibleTicketWithoutRestoringRememberedActivation() = runBlocking {
    for (active in listOf(false, true)) {
      val h = Harness(home(2), list(3, card(latest = false), card("newest", true)), detail(4, card = "newest"))
      val result = h.run(notice(1), state(active))
      assertTrue(result.ok)
      assertEquals(listOf(close, tickets, unused), h.taps)
      assertEquals(0, h.restarts)
      assertEquals(anchor, result.observation.currentAnchor)
      assertEquals("newest", result.observation.detailCardAnchor)
      assertTrue(result.state.completed)
    }
  }

  @Test fun noKnownTicketSelectsLatestUnusedWithoutRegistration() = runBlocking {
    val h = Harness(list(2, card(latest = false), card("latest", true)), detail(3, card = "latest"))
    val result = h.run(notice(1), ticketSelfRecoveryEpisode(TicketSelfRecoveryState(), null))
    assertTrue(result.ok)
    assertEquals(listOf(close, unused), h.taps)
    assertEquals("latest", result.state.selectedAnchor)
    assertEquals(anchor, result.observation.currentAnchor)
  }

  @Test fun laterRecoverySelectsAnEligibleTicketRatherThanFixatingOnOldSelection() = runBlocking {
    val first = Harness(list(2, card("selected_a", true)), detail(3, card = "selected_a"))
    assertTrue(first.run(home(1), TicketSelfRecoveryState()).ok)
    val saved = Json.decodeFromString<TicketSelfRecoveryState>(Json.encodeToString(requireNotNull(first.stored)))
    val newerBounds = TicketVisualProbeBounds(10, 150, 180, 180)
    val newer = card("newer_b", true).copy(registrationBounds = newerBounds)
    val next = Harness(list(5, card("selected_a", false), newer), detail(6, card = "newer_b"))

    val result = next.run(home(4), ticketSelfRecoveryEpisode(saved, null))

    assertTrue(result.reason, result.ok)
    assertEquals("newer_b", result.observation.detailCardAnchor)
    assertEquals(listOf(tickets, newerBounds), next.taps)
    assertEquals(ticketSelfRecoveryIdentity(result.observation), next.stored?.original)
    assertEquals(0, next.restarts)
  }

  @Test fun validOpenTicketSupersedesUnfinishedSelectionWithoutReplayingNavigation() = runBlocking {
    val uncertain = Harness()
    uncertain.dispatchResult = false
    val saved = uncertain.run(list(1, card("selected_a", true)), TicketSelfRecoveryState()).state
    val detailB = detail(2, card = "remembered_b").copy(currentAnchor = "d_" + "b".repeat(28))
    val remembered = ticketSelfRecoveryIdentity(detailB)
    for (unfinished in listOf(saved, saved.copy(pending = null, attention = false))) {
      val episode = ticketSelfRecoveryEpisode(unfinished, remembered)
      val wrong = Harness(detailB.copy(probeId = 3, captureStartUs = 300_000L))
      assertTrue(wrong.run(detailB, episode).ok)
      assertTrue(wrong.taps.isEmpty())
      assertEquals(0, wrong.restarts)
      val exact = Harness(detail(3, card = "selected_a"))
      val result = exact.run(detail(2, card = "selected_a"), episode)
      assertTrue(result.ok)
      assertEquals("selected_a", result.observation.detailCardAnchor)
      assertTrue(exact.taps.isEmpty())
      assertEquals(0, exact.restarts)
    }
  }

  @Test fun explicitCurrentAdoptionPreservesUncertainOldEpisodeAndRequiresReadyCurrentPair() = runBlocking {
    val uncertain = Harness().apply { dispatchResult = false }
    val saved = uncertain.run(list(1, card())).state
    val first = detail(2, card = "chosen_current").copy(
      currentAnchor = "d_" + "b".repeat(28), captureGeneration = 1, captureStartUs = 200_000L)
    val next = first.copy(probeId = 3, captureStartUs = 300_000L)
    val transition = ticketCurrentAdoptionTransition("operator-choice-1", saved, first, next)!!
    assertEquals(ticketSelfRecoveryIdentity(next), transition.baseline.original)
    assertTrue(transition.baseline.completed)
    assertFalse(transition.baseline.attention)
    assertNull(transition.baseline.pending)
    assertEquals("SUPERSEDED", transition.superseded.disposition)
    assertEquals(saved, transition.superseded.episode)
    assertTrue(transition.superseded.episode.attention)
    assertFalse(transition.superseded.episode.completed)
    assertNotNull(transition.superseded.episode.pending)
    assertEquals(TicketCurrentAdoptionReceipt("operator-choice-1", "succeeded", "ticket_current_adopted"), transition.receipt)
    assertNull(ticketCurrentAdoptionTransition("operator-choice-1", saved.copy(completed = true), first, next))
    assertNull(ticketCurrentAdoptionTransition("operator-choice-1", saved.copy(pending = saved.pending!!.copy(
      step = TicketSelfRecoveryStep.RESTART)), first, next))
    for (unproved in listOf(next.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL, sliderBounds = null),
        next.copy(sliderBounds = null), next.copy(detailCardAnchor = ""),
        next.copy(detailCardAnchor = "other"), next.copy(currentAnchor = anchor),
        next.copy(captureGeneration = 2), next.copy(probeId = first.probeId),
        next.copy(captureStartUs = first.captureStartUs))) {
      assertNull(ticketCurrentAdoptionTransition("operator-choice-1", saved, first, unproved))
    }
    assertNull(ticketCurrentAdoptionTransition("operator-choice-1", saved, first.copy(detailCardAnchor = ""), next))
    assertEquals(listOf(unused), uncertain.taps)
    assertEquals(0, uncertain.restarts)
  }

  @Test fun newEpisodeUsesNewestRememberedTicketAndRetainsSavedIdentityWhenMemoryIsAbsent() = runBlocking {
    val detailB = detail(3, card = "remembered_b").copy(currentAnchor = "d_" + "b".repeat(28))
    val remembered = ticketSelfRecoveryIdentity(detailB)
    val completed = state().copy(completed = true, navigationCount = 4, restartUsed = true,
      dismissedNotices = listOf("notice_1", "notice_2"))
    for (saved in listOf(TicketSelfRecoveryState(), completed)) {
      val h = Harness(list(2, card("remembered_b", false), card("newest", true)), detailB)
      val result = h.run(notice(1), ticketSelfRecoveryEpisode(saved, remembered))
      assertTrue(result.ok)
      assertEquals("remembered_b", result.observation.detailCardAnchor)
      assertEquals(listOf(close, unused), h.taps)
      assertEquals(0, h.restarts)
    }
    val h = Harness(list(2, card(latest = false), card("newest", true)), detail(3))
    assertTrue(h.run(notice(1), ticketSelfRecoveryEpisode(completed, null)).ok)
    assertEquals(listOf(close, unused), h.taps)
  }

  @Test fun ambiguousOrMissingEligibleCardStopsButOldIdentityDoesNotForceSelection() = runBlocking {
    for (cards in listOf(listOf(card(), card()), emptyList())) {
      val h = Harness()
      assertFalse(h.run(list(1, *cards.toTypedArray())).ok)
      assertTrue(h.taps.isEmpty())
      assertEquals(0, h.restarts)
    }
    val partial = ticketSelfRecoveryIdentity(detail(0).copy(detailCardAnchor = ""))
    assertNotNull(partial)
    val h = Harness(detail(2, card = "newest"))
    assertTrue(h.run(list(1, card("newest", true)), state().copy(original = partial)).ok)
    assertEquals(listOf(unused), h.taps)
    assertTrue(ticketSelfRecoveryIdentityMatches(partial!!, detail(2)))
  }

  @Test fun noticeDuringNavigationKeepsExpectedSuccessorAndTwoNoticeBudget() = runBlocking {
    val h = Harness(notice(2), notice(3, "notice_2"), list(4, card()), detail(5))
    val result = h.run(home(1))
    assertTrue(result.ok)
    assertEquals(listOf(tickets, close, close, unused), h.taps)
    assertEquals(listOf("notice_1", "notice_2"), result.state.dismissedNotices)
    assertEquals(2, result.state.navigationCount)
    assertNull(result.state.interruptedNavigation)
  }

  @Test fun unknownDatesCannotBecomeHealthyFromIdentityOrActivationAlone() = runBlocking {
    for (wrong in listOf(detail(2).copy(currentAnchor = "d_" + "b".repeat(28)),
        detail(2, true), detail(2, card = "other")).map { it.copy(detailValidityCurrent = null) }) {
      val h = Harness(wrong)
      val result = h.run(list(1, card()))
      assertFalse(result.ok)
      assertTrue(result.state.attention)
      assertEquals(listOf(unused), h.taps)
      assertEquals(0, h.restarts)
    }
    val h = Harness(detail(2, card = "wrong"))
    assertTrue(h.run(list(1, card("latest", true)), TicketSelfRecoveryState()).ok)
    assertEquals(listOf(unused), h.taps)
  }

  @Test fun completedNoProgressDispatchAllowsOneRestartAndPreservesCounters() = runBlocking {
    val h = Harness(home(2), list(3, card()), detail(4))
    val result = h.run(home(1))
    assertTrue(result.ok)
    assertEquals(listOf(tickets, unused), h.taps)
    assertEquals(1, h.restarts)
    assertTrue(result.state.restartUsed)
    assertEquals(2, result.state.navigationCount)
  }

  @Test fun failedNoticeDismissalCannotRepeatAndOnlyOneRestartIsAllowed() = runBlocking {
    val h = Harness(notice(2), notice(3))
    val result = h.run(notice(1))
    assertFalse(result.ok)
    assertEquals(listOf(close), h.taps)
    assertEquals(1, h.restarts)
    val afterReconnect = Harness(detail(4))
    assertFalse(afterReconnect.run(notice(4), result.state).ok)
    assertTrue(afterReconnect.taps.isEmpty())
    assertEquals(0, afterReconnect.restarts)
  }

  @Test fun noticeAndNavigationBudgetsSurviveReentry() = runBlocking {
    val h = Harness(notice(2, "notice_2"), notice(3, "notice_3"))
    val result = h.run(notice(1))
    assertFalse(result.ok)
    assertEquals(listOf(close, close), h.taps)
    assertEquals(0, h.restarts)
    for (used in listOf(4, 5)) {
      val exhausted = Harness()
      assertFalse(exhausted.run(home(4), state().copy(navigationCount = used)).ok)
      assertTrue(exhausted.taps.isEmpty())
    }
  }

  @Test fun fourStepLatestRouteCompletesButRestartCannotResetNavigationBudget() = runBlocking {
    val single = TicketVisualActionObservation(3, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      timeTicketsTabBounds = time, bottomTab = TicketViviBottomTab.TICKETS, captureGeneration = 2)
    val timeEmpty = single.copy(probeId = 2, state = TicketVisualPhoneState.TICKETS_TIME_EMPTY,
      ticketsTabBounds = tickets)
    val h = Harness(timeEmpty, single, list(4, card("latest", true)), detail(5, card = "latest"))
    val result = h.run(home(1), TicketSelfRecoveryState())
    assertTrue(result.ok)
    assertEquals(4, result.state.navigationCount)
    assertEquals(listOf(tickets, tickets, time, unused), h.taps)

    val exhausted = Harness(home(2), home(3))
    val stopped = exhausted.run(home(1), state().copy(navigationCount = 3))
    assertFalse(stopped.ok)
    assertEquals(4, stopped.state.navigationCount)
    assertEquals(listOf(tickets), exhausted.taps)
    assertEquals(1, exhausted.restarts)

    val deniedRestart = Harness(home(2), detail(3))
    deniedRestart.restartResult = false
    assertFalse(deniedRestart.run(home(1)).ok)
    assertEquals(1, deniedRestart.restarts)
    assertEquals(1, deniedRestart.observations.size)
  }

  @Test fun deniedTouchOrJournalNeverDispatchesAndTouchIsRecheckedAfterJournal() = runBlocking {
    val h = Harness()
    h.admission = { h.stored == null }
    assertFalse(h.run(notice(1)).ok)
    assertTrue(h.taps.isEmpty())
    assertNull(h.stored?.pending)
    val journalFailure = Harness()
    journalFailure.persistAllowed = false
    assertFalse(journalFailure.run(notice(1)).ok)
    assertTrue(journalFailure.taps.isEmpty())
    val touchMidway = Harness(list(2, card()))
    touchMidway.admission = { it.probeId == 1L }
    assertFalse(touchMidway.run(notice(1)).ok)
    assertEquals(listOf(close), touchMidway.taps)
  }

  @Test fun uncertainDispatchAndChangedOrStaleCaptureCannotAuthorizeRestartOrFurtherTap() = runBlocking {
    val uncertain = Harness(detail(2))
    uncertain.dispatchResult = false
    val result = uncertain.run(notice(1))
    assertFalse(result.ok)
    assertNotNull(result.state.pending)
    assertEquals(0, uncertain.restarts)
    assertEquals(1, uncertain.observations.size)
    for (after in listOf(detail(1), detail(2).copy(captureGeneration = 3))) {
      val h = Harness(after)
      assertFalse(h.run(notice(1)).ok)
      assertEquals(listOf(close), h.taps)
      assertEquals(0, h.restarts)
    }
    for (after in listOf(home(2), home(2).copy(state = TicketVisualPhoneState.UNKNOWN),
        home(2).copy(state = TicketVisualPhoneState.LOGIN_REQUIRED),
        list(1, card()), list(2, card()).copy(captureGeneration = 3))) {
      val h = Harness(after)
      h.dispatchResult = false
      val stopped = h.run(home(1))
      assertFalse(stopped.ok)
      assertNotNull(stopped.state.pending)
      assertTrue(stopped.state.attention)
      assertEquals(listOf(tickets), h.taps)
      assertEquals(0, h.restarts)
      val resumed = Harness()
      assertFalse(resumed.run(after, stopped.state).ok)
      assertTrue(resumed.taps.isEmpty())
      assertEquals(0, resumed.restarts)
    }
  }

  @Test fun lostNavigationAcknowledgementAcceptsTypedSuccessorWithoutRepeatingInput() = runBlocking {
    val single = TicketVisualActionObservation(2, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      timeTicketsTabBounds = time, bottomTab = TicketViviBottomTab.TICKETS, captureGeneration = 2)
    for (retained in listOf(false, true)) {
      val h: Harness
      val result: TicketSelfRecoveryResult
      if (retained) {
        val uncertain = Harness()
        uncertain.dispatchResult = false
        val saved = uncertain.run(home(1)).state
        h = Harness(list(3, card(latest = false), card("newest", true)), detail(4))
        h.dispatchResult = false
        result = h.run(single, saved)
      } else {
        h = Harness(single, list(3, card(latest = false), card("newest", true)), detail(4))
        h.dispatchResult = false
        result = h.run(home(1))
      }
      assertTrue(result.ok)
      assertEquals(if (retained) listOf(time, unused) else listOf(tickets, time, unused), h.taps)
      assertEquals(state().original, result.state.original)
      assertEquals(3, result.state.navigationCount)
      assertFalse(result.state.restartUsed)
      assertEquals(0, h.restarts)
      assertNull(result.state.pending)
      assertFalse(result.state.attention)
      assertEquals("original", result.observation.detailCardAnchor)
    }
  }

  @Test fun recreatedCaptureOwnerReconcilesSavedNavigationUsingCurrentConsensus() = runBlocking {
    val uncertain = Harness()
    uncertain.dispatchResult = false
    val saved = uncertain.run(home(571).copy(captureGeneration = 88)).state
    val current = TicketVisualActionObservation(2, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      timeTicketsTabBounds = time, bottomTab = TicketViviBottomTab.TICKETS,
      captureGeneration = 1, captureStartUs = 200_000)
    val h = Harness(current.copy(probeId = 3, captureStartUs = 300_000),
      list(4, card(latest = false), card("newest", true)).copy(captureGeneration = 1),
      detail(5).copy(captureGeneration = 1))
    h.reconciliationAdmission = { first, next ->
      assertEquals(current, first)
      assertEquals(3L, next.probeId)
      assertEquals(1L, next.captureGeneration)
      true
    }
    val result = h.run(current, saved)
    assertTrue(result.ok)
    assertEquals(listOf(time, unused), h.taps)
    assertEquals(saved.original, result.state.original)
    assertEquals(3, result.state.navigationCount)
    assertEquals(saved.restartUsed, result.state.restartUsed)
    assertEquals(0, h.restarts)
    assertNull(result.state.pending)
    assertEquals("original", result.observation.detailCardAnchor)
    assertEquals(571L, saved.pending!!.before.probeId)
    assertEquals(88L, saved.pending.before.captureGeneration)
  }

  @Test fun navigationPostconditionRequiresExactReadyDetail() = runBlocking {
    val partial = detail(2).copy(detailCardAnchor = "", sliderBounds = null)
    val ready = detail(3)
    assertEquals(partial.currentAnchor, ready.currentAnchor)
    val uncertain = Harness()
    uncertain.dispatchResult = false
    val saved = uncertain.run(list(1, card())).state
    val pending = requireNotNull(saved.pending)
    assertEquals(TicketViviReauthRestoreTransitionStatus.REJECTED,
      ticketSelfRecoveryNavigationTransition(pending, partial, currentConsensus = true))
    assertEquals(TicketViviReauthRestoreTransitionStatus.PROVED,
      ticketSelfRecoveryNavigationTransition(pending, ready, currentConsensus = true))
  }

  @Test fun recreatedCaptureOwnerCannotReconcileUnprovedConsensusAuthorityOrJournal() = runBlocking {
    val uncertain = Harness()
    uncertain.dispatchResult = false
    val saved = uncertain.run(home(571).copy(captureGeneration = 88)).state
    val current = TicketVisualActionObservation(2, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      timeTicketsTabBounds = time, bottomTab = TicketViviBottomTab.TICKETS,
      captureGeneration = 1, captureStartUs = 200_000)
    val next = current.copy(probeId = 3, captureStartUs = 300_000)
    val blocked = listOf(
      Harness(next.copy(state = TicketVisualPhoneState.UNKNOWN)),
      Harness(next.copy(state = TicketVisualPhoneState.TICKETS_TIME_EMPTY)),
      Harness(next.copy(captureGeneration = 2)), Harness(next.copy(probeId = 2)),
      Harness(next.copy(captureStartUs = 200_000)),
      Harness(next).also { it.admission = { false } },
      Harness(next).also { it.reconciliationAdmission = { _, _ -> false } },
      Harness(next).also { it.persistAllowed = false }
    )
    for (h in blocked) {
      val result = h.run(current, saved)
      assertFalse(result.ok)
      assertTrue(result.state.attention)
      assertEquals(saved.pending, result.state.pending)
      assertEquals(saved.original, result.state.original)
      assertEquals(saved.navigationCount, result.state.navigationCount)
      assertEquals(saved.restartUsed, result.state.restartUsed)
      assertTrue(h.taps.isEmpty())
      assertEquals(0, h.restarts)
    }
  }

  @Test fun processExitAfterPersistNeverReplaysPendingInput() = runBlocking {
    val crashed = Harness()
    crashed.crashOnDispatch = true
    try {
      crashed.run(list(1, card()))
      fail("expected process exit")
    } catch (_: InterruptedException) { }
    val retained = requireNotNull(crashed.stored)
    assertNotNull(retained.pending)
    for (initial in listOf(list(2, card()), detail(2), detail(2).copy(captureGeneration = 9))) {
      val resumed = Harness(initial.copy(probeId = initial.probeId + 1, captureStartUs = initial.captureStartUs + 100_000L))
      val result = resumed.run(initial, retained)
      assertEquals(initial.state == TicketVisualPhoneState.UNACTIVATED_DETAIL, result.ok)
      assertTrue(resumed.taps.isEmpty())
      assertEquals(0, resumed.restarts)
    }
  }

  @Test fun lostAcknowledgementSupersedesOldNavigationWithFreshCurrentConsensus() = runBlocking {
    val uncertain = Harness()
    uncertain.dispatchResult = false
    val retained = uncertain.run(list(1, card())).state
    assertTrue(retained.attention)
    assertNotNull(retained.pending)
    for (initial in listOf(detail(2), detail(1), detail(2).copy(captureGeneration = 9),
        detail(2, card = "replacement"))) {
      val resumed = Harness(initial.copy(probeId = initial.probeId + 1, captureStartUs = initial.captureStartUs + 100_000L))
      val result = resumed.run(initial, retained)
      val settles = true
      assertEquals("ticket_action_current_adopted", result.reason)
      assertEquals(settles, result.ok)
      assertEquals(!settles, result.state.attention)
      assertEquals(settles, result.state.pending == null)
      assertEquals(result.state, resumed.stored)
      assertTrue(resumed.taps.isEmpty())
      assertEquals(0, resumed.restarts)
    }
  }

  @Test fun unknownTargetNoticeSuccessorOnlyClearsUncertaintyWithoutResumingInput() = runBlocking {
    val uncertain = Harness()
    uncertain.dispatchResult = false
    val retained = uncertain.run(notice(1), TicketSelfRecoveryState()).state
    for (dismissOnly in listOf(false, true)) {
      for (initial in listOf(home(2), list(2, card("latest", true)), detail(2), notice(2),
          home(1), home(2).copy(captureGeneration = 9),
          home(2).copy(state = TicketVisualPhoneState.LOGIN_REQUIRED))) {
        val resumed = Harness()
        val result = resumed.run(initial, retained, dismissOnly)
        val reconciled = initial.state in setOf(TicketVisualPhoneState.VIVI_HOME,
          TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.UNACTIVATED_DETAIL) &&
          initial.probeId == 2L && initial.captureGeneration == 2L
        val healthy = !dismissOnly && reconciled && initial.state == TicketVisualPhoneState.UNACTIVATED_DETAIL
        assertEquals(healthy, result.ok)
        assertEquals(!healthy, result.state.attention)
        assertEquals(healthy, result.state.completed)
        assertEquals(reconciled, result.state.pending == null)
        assertEquals(result.state, resumed.stored)
        assertTrue(resumed.taps.isEmpty())
        assertEquals(0, resumed.restarts)
      }
    }
  }

  @Test fun processExitAfterNoProgressCannotReplayNavigationBeforeRestart() = runBlocking {
    for (interruptedByNotice in listOf(false, true)) {
      val crashed = if (interruptedByNotice) Harness(notice(2), home(3)) else Harness(home(2))
      crashed.crashAfterNoProgress = true
      try {
        crashed.run(home(1))
        fail("expected process exit")
      } catch (_: InterruptedException) { }
      val retained = requireNotNull(crashed.stored)
      assertTrue(retained.restartNeeded)
      assertNull(retained.pending)
      assertNull(retained.interruptedNavigation)
      val resumed = Harness(detail(5))
      val result = resumed.run(home(4), retained)
      assertTrue(result.ok)
      assertTrue(resumed.taps.isEmpty())
      assertEquals(1, resumed.restarts)
      assertEquals(1, result.state.navigationCount)
      val wrongTicket = Harness()
      assertTrue(wrongTicket.run(detail(4, card = "replacement"), retained).ok)
      assertTrue(wrongTicket.taps.isEmpty())
      assertEquals(0, wrongTicket.restarts)
    }
  }

  @Test fun protectedUnknownAndUnprovedCloseNeverReceiveInput() = runBlocking {
    val protected = listOf(TicketVisualPhoneState.LOGIN_REQUIRED, TicketVisualPhoneState.BLOCKED,
      TicketVisualPhoneState.UNKNOWN, TicketVisualPhoneState.VIVI_PROFILE, TicketVisualPhoneState.VIVI_OTHER_TAB)
    for (initial in protected.map { home(1).copy(state = it) } +
        listOf(notice(1).copy(backBounds = null), notice(1).copy(currentAnchor = ""))) {
      val h = Harness()
      assertFalse(h.run(initial).ok)
      assertTrue(h.taps.isEmpty())
      assertEquals(0, h.restarts)
    }
    val h = Harness(home(2).copy(state = TicketVisualPhoneState.LOGIN_REQUIRED))
    assertFalse(h.run(notice(1)).ok)
    assertEquals(listOf(close), h.taps)
    assertEquals(0, h.restarts)
  }

  @Test fun activeRequestDismissesOnlyAndKeepsBudgetWithoutNavigatingOrRestarting() = runBlocking {
    val h = Harness(notice(2, "notice_2"), list(3, card()))
    val result = h.run(notice(1), state().copy(ownerId = "request_1"), dismissOnly = true)
    assertTrue(result.ok)
    assertFalse(result.state.completed)
    assertEquals("request_1", result.state.ownerId)
    assertEquals(listOf(close, close), h.taps)
    assertEquals(0, result.state.navigationCount)
    val exhausted = Harness()
    assertFalse(exhausted.run(notice(4, "notice_3"), result.state, dismissOnly = true).ok)
    assertTrue(exhausted.taps.isEmpty())
    val unchanged = Harness(notice(2))
    assertFalse(unchanged.run(notice(1), dismissOnly = true).ok)
    assertEquals(0, unchanged.restarts)
    assertEquals(listOf(close), unchanged.taps)
  }
}
