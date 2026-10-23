package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.Serializable
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull

internal suspend fun awaitTicketSelfRecoveryTransition(
  state: TicketSelfRecoveryState,
  timeoutMillis: Long,
  nowMillis: () -> Long,
  allowed: () -> Boolean = { true },
  observe: suspend (Long) -> TicketVisualActionObservation?
): TicketVisualActionObservation? {
  val pending = state.pending
  val before = pending?.before
  val deadline = nowMillis() + timeoutMillis
  var latest: TicketVisualActionObservation? = null
  withTimeoutOrNull(timeoutMillis) {
    while (nowMillis() < deadline && allowed()) {
      val observed = observe(deadline - nowMillis())
      if (observed != null) {
        latest = observed
        if (pending?.step == TicketSelfRecoveryStep.NAVIGATION) {
          if (ticketSelfRecoveryNavigationTransition(pending, observed, currentConsensus = true) ==
            TicketViviReauthRestoreTransitionStatus.PROVED) break
        } else if (observed.state != TicketVisualPhoneState.UNKNOWN &&
          (before == null || !ticketVisualObservationsAgree(before, observed))) break
      }
      if (nowMillis() < deadline && allowed()) delay(100L)
    }
  }
  return latest?.takeIf { allowed() && ticketVisualObservationIsFreshForDispatch(it, nowMillis(), 3_000L) }
}

@Serializable
internal data class TicketSelfRecoveryIdentity(
  val state: TicketVisualPhoneState,
  val detailAnchor: String,
  val cardAnchor: String
)

internal fun ticketSelfRecoveryIdentity(observation: TicketVisualActionObservation?): TicketSelfRecoveryIdentity? =
  observation?.takeIf(::ticketViviReauthTerminalReadyObservation)?.let {
    TicketSelfRecoveryIdentity(it.state, it.currentAnchor, it.detailCardAnchor)
  }

internal fun ticketSelfRecoveryIdentityMatches(
  identity: TicketSelfRecoveryIdentity,
  observation: TicketVisualActionObservation
): Boolean = ticketViviReauthRestoredTarget(
  TicketViviReauthReturnTarget(identity.state, identity.detailAnchor), observation
) && (identity.cardAnchor.isBlank() || observation.detailCardAnchor == identity.cardAnchor)

internal fun ticketSelfRecoveryRecognized(observation: TicketVisualActionObservation): Boolean =
  observation.state in setOf(TicketVisualPhoneState.VIVI_NOTICE, TicketVisualPhoneState.VIVI_HOME,
    TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
    TicketVisualPhoneState.TICKETS_TIME_EMPTY, TicketVisualPhoneState.UNACTIVATED_DETAIL,
    TicketVisualPhoneState.ACTIVATED_DETAIL)

internal fun ticketSelfRecoveryCurrentReady(observation: TicketVisualActionObservation): Boolean =
  observation.detailValidityCurrent == true &&
    observation.detailValidityDay == java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay() &&
    ticketViviReauthTerminalReadyObservation(observation)

@Serializable
internal enum class TicketSelfRecoveryStep { NOTICE, NAVIGATION, RESTART }

@Serializable
internal data class TicketSelfRecoveryPending(
  val step: TicketSelfRecoveryStep,
  val before: TicketVisualActionObservation,
  val bounds: TicketVisualProbeBounds? = null,
  val navigationKind: TicketViviNavigationKind? = null,
  val selectedAnchor: String = ""
)

@Serializable
internal data class TicketSelfRecoveryState(
  val ownerId: String = "",
  val original: TicketSelfRecoveryIdentity? = null,
  val dismissedNotices: List<String> = emptyList(),
  val navigationCount: Int = 0,
  val restartUsed: Boolean = false,
  val restartNeeded: Boolean = false,
  val pending: TicketSelfRecoveryPending? = null,
  val interruptedNavigation: TicketSelfRecoveryPending? = null,
  val attention: Boolean = false,
  val completed: Boolean = false,
  val reason: String = "",
  val selectedAnchor: String = ""
)

internal fun ticketSelfRecoveryCanRearm(saved: TicketSelfRecoveryState): Boolean =
  !saved.completed && saved.attention && saved.reason in setOf(
    "ticket_action_recovery_owner_failed", "ticket_action_visual_unproved",
    "ticket_action_self_recovery_interrupted", "ticket_action_self_recovery_screen_protected",
    "ticket_action_visual_target_ambiguous", "ticket_action_recovery_timeout", "ticket_action_recovery_failed"
  ) && saved.pending == null && saved.interruptedNavigation == null &&
    saved.dismissedNotices.isEmpty() && saved.navigationCount == 0 &&
    !saved.restartUsed && !saved.restartNeeded && saved.selectedAnchor.isBlank()

internal fun retainTicketSelfRecoveryBeforeExternalTerminal(
  saved: TicketSelfRecoveryState,
  journal: TicketVisualActionJournalState,
  terminal: TicketVisualActionSnapshot,
  persist: (TicketSelfRecoveryState) -> Boolean
): Boolean {
  if (terminal.ok || !journal.navigationDispatchUncertain &&
    terminal.reason != "ticket_action_navigation_dispatch_uncertain") return true
  return persist(saved.copy(attention = true, completed = false,
    reason = "ticket_action_navigation_dispatch_uncertain"))
}

private fun ticketExternalNavigationUncertain(saved: TicketSelfRecoveryState): Boolean =
  saved.pending == null && saved.interruptedNavigation == null && saved.attention && !saved.completed &&
    saved.reason == "ticket_action_navigation_dispatch_uncertain"

internal fun ticketSelfRecoveryInputUncertain(
  saved: TicketSelfRecoveryState,
  allowPendingRegistration: Boolean = false
): Boolean = ticketExternalNavigationUncertain(saved) ||
  saved.interruptedNavigation != null ||
  saved.pending != null && !allowPendingRegistration

internal fun ticketSelfRecoveryStateForWrite(
  prior: TicketSelfRecoveryState,
  next: TicketSelfRecoveryState
): TicketSelfRecoveryState = if (ticketExternalNavigationUncertain(prior) && !next.completed)
  next.copy(attention = true, reason = prior.reason) else next

internal fun ticketExternalPhoneInputUncertain(
  recovery: TicketSelfRecoveryState,
  action: TicketVisualActionJournalState
): Boolean = ticketSelfRecoveryInputUncertain(recovery) || action.navigationDispatchUncertain

internal class TicketSelfRecoveryObservationGate {
  private var key = ""
  private var nextObservationAt = 0L

  @Synchronized fun admit(nextKey: String, now: Long, reconcileSettled: Boolean = false): Boolean {
    if (key == nextKey && now < nextObservationAt &&
      !(reconcileSettled && nextObservationAt == Long.MAX_VALUE)) return false
    key = nextKey
    nextObservationAt = now + 15_000L
    return true
  }

  @Synchronized fun settled(nextKey: String) { key = nextKey; nextObservationAt = Long.MAX_VALUE }
  @Synchronized fun invalidate() { key = ""; nextObservationAt = 0L }
}

internal suspend fun prepareTicketSelfRecoveryEpisode(
  saved: TicketSelfRecoveryState,
  remembered: TicketSelfRecoveryIdentity?,
  externalOwnersClear: () -> Boolean,
  releaseProtection: suspend () -> Boolean,
  acquireProtection: suspend () -> Boolean
): TicketSelfRecoveryState? {
  if (ticketSelfRecoveryCanRearm(saved) &&
    (!externalOwnersClear() || !releaseProtection() || !externalOwnersClear() ||
      !acquireProtection() || !externalOwnersClear())) return null
  return ticketSelfRecoveryEpisode(saved, remembered)
}

// Preserve an unfinished episode until its pending effect is settled or superseded.
// The caller must prove external owners are clear and protection cleanup before rearming.
internal fun ticketSelfRecoveryEpisode(
  saved: TicketSelfRecoveryState,
  remembered: TicketSelfRecoveryIdentity?
): TicketSelfRecoveryState = when {
  ticketSelfRecoveryCanRearm(saved) -> TicketSelfRecoveryState(original = remembered ?: saved.original)
  saved.completed -> TicketSelfRecoveryState(original = remembered ?: saved.original)
  saved == TicketSelfRecoveryState() -> saved.copy(original = remembered)
  else -> saved
}

internal data class TicketSelfRecoveryResult(
  val reason: String,
  val observation: TicketVisualActionObservation,
  val state: TicketSelfRecoveryState,
  val ok: Boolean
)

internal suspend fun ticketSelfRecoveryReconciliationAllowed(
  first: TicketVisualActionObservation,
  next: TicketVisualActionObservation,
  authority: suspend (TicketVisualActionObservation) -> Boolean,
  current: suspend (TicketVisualActionObservation) -> Boolean,
  protection: suspend () -> Boolean
): Boolean = authority(first) && current(next) && protection() && authority(first) && current(next)

internal suspend fun finalizeTicketSelfRecoveryObservation(
  before: TicketVisualActionObservation,
  releasePanel: suspend () -> Boolean,
  observeStable: suspend () -> TicketVisualActionObservation?,
  current: suspend (TicketVisualActionObservation) -> Boolean,
  releaseCapture: suspend () -> Boolean = { true },
  authorityAfterCleanup: suspend (TicketVisualActionObservation) -> Boolean = current
): TicketVisualActionObservation? {
  val identity = ticketSelfRecoveryIdentity(before) ?: return null
  if (!releasePanel()) return null
  val after = observeStable() ?: return null
  if (!ticketSelfRecoveryIdentityMatches(identity, after) || !ticketSelfRecoveryCurrentReady(after) ||
    !current(after)) return null
  if (!releaseCapture() || !authorityAfterCleanup(after) || !ticketSelfRecoveryCurrentReady(after)) return null
  return after
}

@Serializable
data class TicketCurrentAdoptionReceipt(
  val runId: String = "",
  val status: String = "idle",
  val reason: String = ""
)

@Serializable
internal data class TicketSupersededRecovery(
  val runId: String,
  val disposition: String = "SUPERSEDED",
  val episode: TicketSelfRecoveryState
)

internal data class TicketCurrentAdoptionTransition(
  val baseline: TicketSelfRecoveryState,
  val superseded: TicketSupersededRecovery,
  val receipt: TicketCurrentAdoptionReceipt
)

internal fun ticketCurrentAdoptionEligible(saved: TicketSelfRecoveryState): Boolean =
  !saved.completed && saved.attention && saved.pending?.step == TicketSelfRecoveryStep.NAVIGATION &&
    saved.pending.before.state == TicketVisualPhoneState.TICKET_LIST &&
    saved.pending.navigationKind in setOf(TicketViviNavigationKind.UNUSED_DETAIL, TicketViviNavigationKind.ACTIVATED_DETAIL)

internal fun ticketCurrentAdoptionTransition(
  runId: String,
  saved: TicketSelfRecoveryState,
  first: TicketVisualActionObservation,
  next: TicketVisualActionObservation
): TicketCurrentAdoptionTransition? {
  if (!runId.matches(Regex("[A-Za-z0-9._:-]{1,96}")) || !ticketCurrentAdoptionEligible(saved) ||
    first.state != TicketVisualPhoneState.UNACTIVATED_DETAIL ||
    !ticketViviReauthTerminalReadyObservation(first) || first.detailCardAnchor.isBlank() ||
    next.state != TicketVisualPhoneState.UNACTIVATED_DETAIL ||
    !ticketViviReauthTerminalReadyObservation(next) || next.detailCardAnchor != first.detailCardAnchor ||
    next.probeId <= first.probeId || next.captureGeneration != first.captureGeneration ||
    first.captureStartUs <= 0L || next.captureStartUs <= first.captureStartUs ||
    !ticketVisualObservationsAgree(first, next)) return null
  val identity = ticketSelfRecoveryIdentity(next) ?: return null
  return TicketCurrentAdoptionTransition(
    TicketSelfRecoveryState(original = identity, completed = true,
      reason = "ticket_action_current_adopted"),
    TicketSupersededRecovery(runId, episode = saved),
    TicketCurrentAdoptionReceipt(runId, "succeeded", "ticket_current_adopted")
  )
}

internal fun ticketSelfRecoveryNavigationTransition(
  pending: TicketSelfRecoveryPending,
  observation: TicketVisualActionObservation,
  currentConsensus: Boolean = false
): TicketViviReauthRestoreTransitionStatus {
  val kind = pending.navigationKind ?: return TicketViviReauthRestoreTransitionStatus.REJECTED
  if (kind == TicketViviNavigationKind.UNUSED_DETAIL || kind == TicketViviNavigationKind.ACTIVATED_DETAIL) {
    return if (ticketSelfRecoveryCurrentReady(observation)) TicketViviReauthRestoreTransitionStatus.PROVED
    else if (observation.state == pending.before.state)
      TicketViviReauthRestoreTransitionStatus.WAITING else TicketViviReauthRestoreTransitionStatus.REJECTED
  }
  val target = TicketViviNavigationTarget(kind, requireNotNull(pending.bounds), pending.selectedAnchor)
  return if (currentConsensus) ticketViviNavigationPostcondition(TicketViviNavigationMode.LATEST, null, target, pending.before, observation)
    else ticketViviNavigationTransition(TicketViviNavigationMode.LATEST, null, target, pending.before, observation)
}

/** The caller owns fresh consensus, physical-touch admission and durable write/readback. */
internal suspend fun recoverTicket(
  initial: TicketVisualActionObservation,
  retained: TicketSelfRecoveryState,
  persist: suspend (TicketSelfRecoveryState) -> Boolean,
  allowed: suspend (TicketVisualActionObservation) -> Boolean,
  dispatch: suspend (TicketVisualActionObservation, TicketVisualProbeBounds) -> Boolean,
  restart: suspend (TicketVisualActionObservation) -> Boolean,
  observe: suspend () -> TicketVisualActionObservation?,
  reconciliationAllowed: suspend (TicketVisualActionObservation, TicketVisualActionObservation) -> Boolean,
  dismissOnly: Boolean = false,
  finalize: suspend (TicketVisualActionObservation) -> TicketVisualActionObservation? = { it }
): TicketSelfRecoveryResult {
  var state = retained
  var observation = initial

  suspend fun save(next: TicketSelfRecoveryState): Boolean {
    if (!persist(next)) return false
    state = next
    return true
  }
  suspend fun failed(reason: String): TicketSelfRecoveryResult {
    val observationOnly = state == retained && retained.pending?.step == TicketSelfRecoveryStep.NAVIGATION
    state = state.copy(attention = true, completed = false, reason = reason)
    if (!observationOnly) persist(state)
    return TicketSelfRecoveryResult(reason, observation, state, false)
  }
  fun restored(): Boolean = if (dismissOnly) state.original?.let {
    ticketSelfRecoveryIdentityMatches(it, observation)
  } == true else ticketSelfRecoveryCurrentReady(observation)
  suspend fun finished(noticeOnly: Boolean = false, superseded: Boolean = false): TicketSelfRecoveryResult {
    val reason = when {
      noticeOnly -> "ticket_action_notice_cleared"
      superseded -> "ticket_action_current_adopted"
      else -> "ticket_action_self_recovered"
    }
    observation = finalize(observation) ?: return failed("ticket_action_recovery_finalization_unproved")
    if (!noticeOnly && !restored()) return failed("ticket_action_visual_unproved")
    if (!save(state.copy(pending = null, interruptedNavigation = null, restartNeeded = false,
        original = if (noticeOnly) state.original else ticketSelfRecoveryIdentity(observation),
        completed = !noticeOnly, attention = false, reason = reason))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
    return TicketSelfRecoveryResult(reason, observation, state, true)
  }
  fun fresh(after: TicketVisualActionObservation, before: TicketVisualActionObservation): Boolean =
    after.probeId > before.probeId && after.captureGeneration == before.captureGeneration

  fun transition(pending: TicketSelfRecoveryPending, currentConsensus: Boolean = false): TicketViviReauthRestoreTransitionStatus =
    ticketSelfRecoveryNavigationTransition(pending, observation, currentConsensus)

  suspend fun adoptCurrent(): TicketSelfRecoveryResult {
    val first = observation
    if (!allowed(first)) return failed("ticket_action_self_recovery_interrupted")
    val next = observe() ?: return failed("ticket_action_navigation_dispatch_uncertain")
    if (!fresh(next, first) || first.captureStartUs <= 0L || next.captureStartUs <= first.captureStartUs ||
      !ticketVisualObservationsAgree(first, next) || !ticketSelfRecoveryCurrentReady(next) ||
      !reconciliationAllowed(first, next)) return failed("ticket_action_navigation_dispatch_uncertain")
    observation = next
    return finished(superseded = true)
  }

  if (state.dismissedNotices.size > 2 || state.dismissedNotices.distinct().size != state.dismissedNotices.size ||
    state.navigationCount !in 0..4) return failed("ticket_action_self_recovery_budget_exhausted")
  if (!dismissOnly && restored()) {
    if (!allowed(observation)) return failed("ticket_action_self_recovery_interrupted")
    if (state.pending?.step == TicketSelfRecoveryStep.NAVIGATION) {
      return adoptCurrent()
    }
    if (state.pending == null) return finished()
  }
  state.pending?.let { pending ->
    // Retained coordinates can settle a fresh successor, but can never authorize another physical effect.
    if (fresh(observation, pending.before) && restored()) return finished()
    if (pending.step == TicketSelfRecoveryStep.NOTICE && fresh(observation, pending.before) &&
      ticketSelfRecoveryRecognized(observation) && observation.state != TicketVisualPhoneState.VIVI_NOTICE) {
      if (state.original == null && state.selectedAnchor.isBlank()) {
        val reason = "ticket_action_self_recovery_target_unproved"
        if (!save(state.copy(pending = null, attention = true, completed = false, reason = reason))) {
          return failed("ticket_action_self_recovery_journal_failed")
        }
        return TicketSelfRecoveryResult(reason, observation, state, false)
      }
      if (dismissOnly) return finished(noticeOnly = true)
    }
    if (pending.step == TicketSelfRecoveryStep.NAVIGATION) {
      val first = observation
      val currentConsensus = !fresh(first, pending.before)
      if (currentConsensus) {
        if (!allowed(first)) return failed("ticket_action_navigation_dispatch_uncertain")
        val next = observe() ?: return failed("ticket_action_navigation_dispatch_uncertain")
        if (!fresh(next, first) || first.captureStartUs <= 0L || next.captureStartUs <= first.captureStartUs ||
          !ticketVisualObservationsAgree(first, next)) {
          return failed("ticket_action_navigation_dispatch_uncertain")
        }
        observation = next
      }
      if (transition(pending, currentConsensus) != TicketViviReauthRestoreTransitionStatus.PROVED) {
        return failed("ticket_action_navigation_dispatch_uncertain")
      }
      if (currentConsensus && !reconciliationAllowed(first, observation)) {
        return failed("ticket_action_navigation_dispatch_uncertain")
      }
      if (!dismissOnly && restored()) return adoptCurrent()
      if (!save(state.copy(pending = null, attention = false))) {
        return failed("ticket_action_self_recovery_journal_failed")
      }
    } else return failed("ticket_action_navigation_dispatch_uncertain")
  }
  if (state.attention) return TicketSelfRecoveryResult(state.reason, observation, state, false)
  if (state.completed) state = state.copy(completed = false)

  // Two notices, four navigation taps and one restart; the durable counters survive reconnects.
  repeat(8) {
    if (!ticketSelfRecoveryRecognized(observation)) return failed("ticket_action_self_recovery_screen_protected")
    if (dismissOnly && observation.state != TicketVisualPhoneState.VIVI_NOTICE) return finished(noticeOnly = true)
    if (!dismissOnly && restored()) return finished()
    if (observation.state in setOf(TicketVisualPhoneState.UNACTIVATED_DETAIL, TicketVisualPhoneState.ACTIVATED_DETAIL) &&
      (observation.detailValidityCurrent == null ||
        observation.detailValidityDay != java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay())) return failed("ticket_action_visual_unproved")
    if (!allowed(observation)) return failed("ticket_action_self_recovery_interrupted")

    val pending: TicketSelfRecoveryPending
    val next: TicketSelfRecoveryState
    if (state.restartNeeded) {
      if (dismissOnly || state.restartUsed) return failed("ticket_action_self_recovery_no_progress")
      pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.RESTART, observation)
      next = state.copy(restartUsed = true, restartNeeded = false, interruptedNavigation = null)
    } else if (observation.state == TicketVisualPhoneState.VIVI_NOTICE) {
      val bounds = observation.backBounds
      if (bounds == null || bounds.width <= 0 || bounds.height <= 0 || observation.currentAnchor.isBlank()) {
        return failed("ticket_action_visual_target_ambiguous")
      }
      if (observation.currentAnchor in state.dismissedNotices || state.dismissedNotices.size >= 2) {
        return failed("ticket_action_self_recovery_budget_exhausted")
      }
      pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.NOTICE, observation, bounds)
      next = state.copy(dismissedNotices = state.dismissedNotices + observation.currentAnchor)
    } else {
      val target = ticketViviNavigationTarget(TicketViviNavigationMode.LATEST, null, observation)
        ?: return failed("ticket_action_visual_target_ambiguous")
      if (state.navigationCount >= 4) return failed("ticket_action_self_recovery_budget_exhausted")
      pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.NAVIGATION, observation,
        target.bounds, target.kind, target.selectedAnchor)
      next = state.copy(navigationCount = state.navigationCount + 1,
        selectedAnchor = target.selectedAnchor.ifBlank { state.selectedAnchor })
    }
    if (!save(next.copy(pending = pending, reason = "ticket_action_self_recovery_dispatching"))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
    if (!allowed(observation)) {
      state = state.copy(pending = null)
      return failed("ticket_action_self_recovery_interrupted")
    }
    val dispatched = if (pending.step == TicketSelfRecoveryStep.RESTART) restart(observation)
      else dispatch(observation, requireNotNull(pending.bounds))
    if (!dispatched && pending.step != TicketSelfRecoveryStep.NAVIGATION) {
      return failed("ticket_action_navigation_dispatch_uncertain")
    }
    val after = observe()?.takeIf { fresh(it, observation) }
      ?: return failed(if (dispatched) "ticket_action_visual_transition_unproved"
        else "ticket_action_navigation_dispatch_uncertain")
    observation = after
    if (!dispatched && transition(pending) != TicketViviReauthRestoreTransitionStatus.PROVED) {
      return failed("ticket_action_navigation_dispatch_uncertain")
    }
    if (!ticketSelfRecoveryRecognized(observation)) return failed("ticket_action_self_recovery_screen_protected")
    var interrupted = if (pending.step == TicketSelfRecoveryStep.NAVIGATION &&
        observation.state == TicketVisualPhoneState.VIVI_NOTICE) pending else state.interruptedNavigation
    if (!dismissOnly && restored()) return finished()
    var restartNeeded = false
    if (observation.state == TicketVisualPhoneState.VIVI_NOTICE) {
      if (pending.step == TicketSelfRecoveryStep.NOTICE &&
        observation.currentAnchor == pending.before.currentAnchor) restartNeeded = true
      else if (pending.step == TicketSelfRecoveryStep.RESTART &&
        observation.currentAnchor in state.dismissedNotices) return failed("ticket_action_self_recovery_no_progress")
    } else {
      val navigation = if (pending.step == TicketSelfRecoveryStep.NAVIGATION) pending else interrupted
      if (navigation != null) {
        when (transition(navigation)) {
          TicketViviReauthRestoreTransitionStatus.REJECTED -> return failed("ticket_action_visual_transition_unproved")
          TicketViviReauthRestoreTransitionStatus.WAITING -> restartNeeded = true
          TicketViviReauthRestoreTransitionStatus.PROVED -> Unit
        }
        interrupted = null
      }
    }
    // Clearing a dispatch and deciding its next step is one durable transition, including no-progress.
    if (!save(state.copy(pending = null, interruptedNavigation = interrupted, restartNeeded = restartNeeded))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
  }
  return failed("ticket_action_self_recovery_budget_exhausted")
}
