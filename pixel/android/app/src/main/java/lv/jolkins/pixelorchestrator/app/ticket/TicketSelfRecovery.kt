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
          if (ticketSelfRecoveryNavigationTransition(state, pending, observed, currentConsensus = true) ==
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

// New observations cannot change the target of an unfinished recovery.
internal fun ticketSelfRecoveryEpisode(
  saved: TicketSelfRecoveryState,
  remembered: TicketSelfRecoveryIdentity?
): TicketSelfRecoveryState = when {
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

private fun ticketSelfRecoveryRestored(
  state: TicketSelfRecoveryState,
  observation: TicketVisualActionObservation
): Boolean = state.original?.let { ticketSelfRecoveryIdentityMatches(it, observation) }
  ?: (state.selectedAnchor.isNotBlank() &&
    observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
    ticketViviReauthTerminalReadyObservation(observation) &&
    observation.detailCardAnchor == state.selectedAnchor)

internal fun ticketSelfRecoveryNavigationTransition(
  state: TicketSelfRecoveryState,
  pending: TicketSelfRecoveryPending,
  observation: TicketVisualActionObservation,
  currentConsensus: Boolean = false
): TicketViviReauthRestoreTransitionStatus {
  val kind = pending.navigationKind ?: return TicketViviReauthRestoreTransitionStatus.REJECTED
  if (kind == TicketViviNavigationKind.UNUSED_DETAIL || kind == TicketViviNavigationKind.ACTIVATED_DETAIL) {
    return if (ticketSelfRecoveryRestored(state, observation)) TicketViviReauthRestoreTransitionStatus.PROVED
    else if (observation.state == pending.before.state)
      TicketViviReauthRestoreTransitionStatus.WAITING else TicketViviReauthRestoreTransitionStatus.REJECTED
  }
  // ORIGINAL validates intermediate route edges; exact identity is enforced separately at list and detail.
  val mode = if (state.original == null) TicketViviNavigationMode.LATEST else TicketViviNavigationMode.ORIGINAL
  val original = state.original?.let { TicketViviReauthReturnTarget(it.state, it.detailAnchor) }
  val target = TicketViviNavigationTarget(kind, requireNotNull(pending.bounds), pending.selectedAnchor)
  return if (currentConsensus) ticketViviNavigationPostcondition(mode, original, target, pending.before, observation)
    else ticketViviNavigationTransition(mode, original, target, pending.before, observation)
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
  finalize: suspend () -> Boolean = { true }
): TicketSelfRecoveryResult {
  var state = retained
  var observation = initial

  suspend fun save(next: TicketSelfRecoveryState): Boolean {
    if (!persist(next)) return false
    state = next
    return true
  }
  suspend fun failed(reason: String): TicketSelfRecoveryResult {
    state = state.copy(attention = true, completed = false, reason = reason)
    persist(state)
    return TicketSelfRecoveryResult(reason, observation, state, false)
  }
  fun restored(): Boolean = ticketSelfRecoveryRestored(state, observation)
  suspend fun finished(noticeOnly: Boolean = false): TicketSelfRecoveryResult {
    val reason = if (noticeOnly) "ticket_action_notice_cleared" else "ticket_action_self_recovered"
    if (!finalize()) return failed("ticket_action_recovery_finalization_unproved")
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
    ticketSelfRecoveryNavigationTransition(state, pending, observation, currentConsensus)

  if (state.dismissedNotices.size > 2 || state.dismissedNotices.distinct().size != state.dismissedNotices.size ||
    state.navigationCount !in 0..4) return failed("ticket_action_self_recovery_budget_exhausted")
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
      if (!save(state.copy(pending = null, attention = false))) {
        return failed("ticket_action_self_recovery_journal_failed")
      }
    } else return failed("ticket_action_navigation_dispatch_uncertain")
  }
  if (state.attention) return TicketSelfRecoveryResult(state.reason, observation, state, false)
  if (state.completed) return if (restored()) finished()
    else failed("ticket_action_detail_identity_conflict")

  // Two notices, four navigation taps and one restart; the durable counters survive reconnects.
  repeat(8) {
    if (!ticketSelfRecoveryRecognized(observation)) return failed("ticket_action_self_recovery_screen_protected")
    if (dismissOnly && observation.state != TicketVisualPhoneState.VIVI_NOTICE) return finished(noticeOnly = true)
    if (!dismissOnly && restored()) return finished()
    if ((state.original != null || state.selectedAnchor.isNotBlank()) && observation.state in setOf(
        TicketVisualPhoneState.UNACTIVATED_DETAIL, TicketVisualPhoneState.ACTIVATED_DETAIL)) {
      return failed("ticket_action_detail_identity_conflict")
    }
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
      val original = state.original
      val target = if (original != null && observation.state == TicketVisualPhoneState.TICKET_LIST) {
        val card = ticketIdleRefreshCard(TicketVisualActionObservation(0, original.state,
          detailCardAnchor = original.cardAnchor), observation)
          ?: return failed("ticket_action_visual_target_ambiguous")
        if (original.state == TicketVisualPhoneState.ACTIVATED_DETAIL) {
          TicketViviNavigationTarget(TicketViviNavigationKind.ACTIVATED_DETAIL,
            requireNotNull(card.activatedDetailBounds), card.anchor)
        } else TicketViviNavigationTarget(TicketViviNavigationKind.UNUSED_DETAIL,
          requireNotNull(card.registrationBounds), card.anchor)
      } else ticketViviNavigationTarget(
        if (original == null) TicketViviNavigationMode.LATEST else TicketViviNavigationMode.EXACT,
        original?.let { TicketViviReauthReturnTarget(it.state, it.detailAnchor) }, observation
      ) ?: return failed("ticket_action_visual_target_ambiguous")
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
