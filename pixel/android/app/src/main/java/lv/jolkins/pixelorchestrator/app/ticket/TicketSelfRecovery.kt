package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.Serializable
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import java.time.LocalDate
import java.time.ZoneId

private fun ticketSelfRecoveryDay(): Long = LocalDate.now(ZoneId.of("Europe/Riga")).toEpochDay()

internal data class TicketSelfRecoveryObservation(
  val observation: TicketVisualActionObservation,
  val settleDeadlineReached: Boolean = false
)

internal suspend fun awaitTicketSelfRecoveryTransition(
  state: TicketSelfRecoveryState,
  timeoutMillis: Long,
  nowMillis: () -> Long,
  allowed: () -> Boolean = { true },
  observe: suspend (Long) -> TicketVisualActionObservation?
): TicketSelfRecoveryObservation? {
  val pending = state.pending
  val before = pending?.before
  if (pending?.listScroll == true) return awaitTicketListSwipeTransition(
    pending.before, state.rememberedActivatedCard, pending.listSwipeCompleted, timeoutMillis, nowMillis, allowed,
    allowClippedParking = !state.exactRestoreOnly, observe = observe)
  val deadline = nowMillis() + timeoutMillis
  var latest: TicketVisualActionObservation? = null
  withTimeoutOrNull(timeoutMillis) {
    while (nowMillis() < deadline && allowed()) {
      val observed = observe(deadline - nowMillis())
      if (observed != null) {
        latest = observed
        if (pending?.step == TicketSelfRecoveryStep.NAVIGATION) {
          if (ticketSelfRecoveryNavigationTransition(pending, observed, currentConsensus = true,
              rememberedCard = state.rememberedActivatedCard) ==
            TicketViviReauthRestoreTransitionStatus.PROVED) break
        } else if (observed.state != TicketVisualPhoneState.UNKNOWN &&
          (before == null || !ticketVisualObservationsAgree(before, observed))) break
      }
      if (nowMillis() < deadline && allowed()) delay(100L)
    }
  }
  return latest?.takeIf { allowed() && ticketVisualObservationIsFreshForDispatch(it, nowMillis(), 3_000L) }
    ?.let { TicketSelfRecoveryObservation(it, settleDeadlineReached = nowMillis() >= deadline) }
}

internal suspend fun awaitTicketListSwipeTransition(
  before: TicketVisualActionObservation,
  rememberedCard: String,
  completed: Boolean,
  timeoutMillis: Long,
  nowMillis: () -> Long,
  allowed: () -> Boolean = { true },
  allowClippedParking: Boolean = false,
  observe: suspend (Long) -> TicketVisualActionObservation?
): TicketSelfRecoveryObservation? {
  val deadline = nowMillis() + timeoutMillis
  var latest: TicketVisualActionObservation? = null
  var pairBudgetMillis = 500L
  withTimeoutOrNull(timeoutMillis) {
    while (nowMillis() < deadline && allowed()) {
      val requestedAt = nowMillis()
      val remaining = deadline - requestedAt
      // Leave time for a complete pair. Do not launch a last partial pair over a fresh
      // unchanged result, and do not keep that result once a newer request starts.
      if (completed && remaining <= pairBudgetMillis && latest?.let {
          ticketVisualObservationIsFreshForDispatch(it, deadline, TICKET_CONTROL_OBSERVATION_TTL_MILLIS) &&
            ticketListSwipeOutcome(before, it, rememberedCard) == TicketListSwipeOutcome.UNCHANGED
        } == true) {
        delay(remaining.coerceAtLeast(0L))
        break
      }
      latest = null
      val observed = observe(remaining)
      latest = observed
      if (observed != null) {
        pairBudgetMillis = (nowMillis() - requestedAt + 100L).coerceIn(500L, TICKET_CONTROL_OBSERVATION_TTL_MILLIS)
        if (ticketListSwipeOutcome(before, observed, rememberedCard).advanced ||
          completed && allowClippedParking && ticketListSwipeShiftedOpenerAboveViewport(before, observed, rememberedCard) ||
          ticketSelfRecoveryExactRememberedDetail(observed, rememberedCard)) break
      }
      if (nowMillis() < deadline && allowed()) delay(100L)
    }
  }
  return latest?.takeIf { allowed() && ticketVisualObservationIsFreshForDispatch(it, nowMillis(),
    TICKET_CONTROL_OBSERVATION_TTL_MILLIS) }
    ?.let { TicketSelfRecoveryObservation(it, settleDeadlineReached = nowMillis() >= deadline) }
}

@Serializable
internal data class TicketSelfRecoveryIdentity(
  val state: TicketVisualPhoneState,
  val detailAnchor: String,
  val cardAnchor: String,
  val activatedEarlier: Boolean = state == TicketVisualPhoneState.ACTIVATED_DETAIL
) {
  fun retainActivation(prior: TicketSelfRecoveryIdentity?): TicketSelfRecoveryIdentity =
    if (prior?.activatedEarlier == true && cardAnchor.isNotBlank() && prior.cardAnchor == cardAnchor)
      copy(activatedEarlier = true) else this
}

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

// A date pair can cover more than one purchase. It proves common calendar expiry,
// while only the already-open, same-source visual detail can corroborate a saved selection.
internal fun TicketSelfRecoveryIdentity.provesOpenSelection(observation: TicketVisualActionObservation): Boolean =
  cardAnchor.isNotBlank() && cardAnchor == observation.detailCardAnchor &&
    detailAnchor.isNotBlank() && detailAnchor == observation.currentAnchor &&
    ticketSelfRecoveryCurrentReady(observation)

internal fun TicketSelfRecoveryIdentity.pastCalendarEnd(observation: TicketVisualActionObservation): Boolean {
  if (cardAnchor.isBlank()) return false
  val day = ticketSelfRecoveryDay()
  if (observation.state == TicketVisualPhoneState.TICKET_LIST && observation.provedListTab() != null) {
    val matching = observation.cards.filter { it.anchor == cardAnchor }
    return matching.isNotEmpty() && matching.all { it.validityCurrent == false && it.validityDay == day && it.pastEnd }
  }
  return ticketViviReauthTerminalReadyObservation(observation) && observation.detailCardAnchor == cardAnchor &&
    observation.detailValidityCurrent == false && observation.detailValidityDay == day && observation.detailPastEnd
}

internal fun TicketSelfRecoveryState.permitsPassiveDetail(observation: TicketVisualActionObservation): Boolean =
  original?.takeIf { it.activatedEarlier }?.provesOpenSelection(observation) != false

internal fun TicketViviReauthSnapshot.replacedActivatedSelection(saved: TicketSelfRecoveryState): Boolean =
  saved.original?.activatedEarlier == true && terminal && ok && redetectAfterLogin &&
    proofSource == "phone_visual" && reason == "saved_credentials_latest_ticket_redetected"

internal fun ticketSelfRecoveryRecognized(observation: TicketVisualActionObservation): Boolean =
  observation.state in setOf(TicketVisualPhoneState.VIVI_NOTICE, TicketVisualPhoneState.VIVI_HOME,
    TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
    TicketVisualPhoneState.TICKETS_TIME_EMPTY, TicketVisualPhoneState.UNACTIVATED_DETAIL,
    TicketVisualPhoneState.ACTIVATED_DETAIL)

internal fun ticketSelfRecoveryCurrentReady(observation: TicketVisualActionObservation): Boolean =
  observation.detailValidityCurrent == true &&
    observation.detailValidityDay == ticketSelfRecoveryDay() &&
    ticketViviReauthTerminalReadyObservation(observation)

/** Viewing can reuse immutable validity, while the current picture must remain independently fresh. */
internal fun ticketViewingGoalReady(
  previous: TicketVisualActionObservation?,
  current: TicketVisualActionObservation?,
  full: TicketVisualActionObservation?,
  captureGeneration: Long,
  nowMillis: Long
): Boolean {
  if (previous == null || current == null || captureGeneration <= 0L || current.captureGeneration != captureGeneration ||
    current.captureStartUs <= 0L || nowMillis - current.captureStartUs / 1_000L !in 0L until TICKET_CONTROL_OBSERVATION_TTL_MILLIS ||
    previous.captureStartUs <= 0L || previous.captureStartUs >= current.captureStartUs ||
    nowMillis - previous.captureStartUs / 1_000L !in 0L until TICKET_CONTROL_OBSERVATION_TTL_MILLIS ||
    previous.captureGeneration != current.captureGeneration || !ticketVisualObservationsAgree(previous, current) ||
    !ticketViviReauthTerminalReadyObservation(current)) return false
  return ticketViewingValidityMatches(current, full, captureGeneration)
}

internal fun ticketViewingValidityMatches(current: TicketVisualActionObservation?,
  full: TicketVisualActionObservation?, captureGeneration: Long): Boolean =
  current != null && full != null && captureGeneration > 0L && current.captureGeneration == captureGeneration &&
    full.captureGeneration == captureGeneration && full.state == current.state &&
    full.currentAnchor == current.currentAnchor && ticketViviReauthTerminalReadyObservation(current) &&
    ticketSelfRecoveryCurrentReady(full)

@Serializable
internal enum class TicketSelfRecoveryStep { NOTICE, NAVIGATION, RESTART }

@Serializable
internal data class TicketSelfRecoveryPending(
  val step: TicketSelfRecoveryStep,
  val before: TicketVisualActionObservation,
  val bounds: TicketVisualProbeBounds? = null,
  val navigationKind: TicketViviNavigationKind? = null,
  val selectedAnchor: String = "",
  val listScroll: Boolean = false,
  val exactCard: Boolean = false,
  val listSwipeCompleted: Boolean = false
) {
  val constrained: Boolean get() = listScroll || exactCard
}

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
  val selectedAnchor: String = "",
  val activatedPreferenceReleased: Boolean = false,
  val listScrollCount: Int? = null,
  val parkedListViewport: TicketVisualActionObservation? = null,
  val exactRestoreOnly: Boolean = false
)

private const val MAX_RECOVERY_NAVIGATION_TAPS = 4
internal const val MAX_RECOVERY_LIST_SWIPES = 5
// Stay inside the left card margin, clear of the centered controls.
internal val ticketListScrollBounds = TicketVisualProbeBounds(19, 163, 21, 204)
internal val ticketListRecenterBounds = TicketVisualProbeBounds(19, 65, 21, 195)
internal const val LIST_SWIPE_NO_PROGRESS = "ticket_action_list_swipe_no_progress"
internal const val RECOVERY_BUDGET_EXHAUSTED = "ticket_action_self_recovery_budget_exhausted"

// Older journals counted both steps together. Charge the full tally against the swipe cap.
private val TicketSelfRecoveryState.listSwipesUsed: Int get() = listScrollCount ?: navigationCount
private val TicketSelfRecoveryState.navigationTapsUsed: Int
  get() = navigationCount - if (listScrollCount == null && pending?.listScroll == true) 1 else 0
private val TicketSelfRecoveryState.rememberedActivatedCard: String
  get() = original?.takeIf { it.activatedEarlier && !activatedPreferenceReleased }?.cardAnchor.orEmpty()

internal fun ticketMonitoringMayProveRecovery(
  initial: TicketMonitoringObservation, saved: TicketSelfRecoveryState
): Boolean {
  if (initial.reason == "busy") return false
  if (!saved.completed && (saved.attention || saved.pending != null || saved.interruptedNavigation != null ||
      saved.parkedListViewport != null ||
      saved.ownerId.isNotBlank())) return true
  return initial.status == "not_ready" && initial.reason !in setOf("login", "blocked")
}

private val TicketSelfRecoveryState.validBudget: Boolean
  get() = navigationCount in 0..MAX_RECOVERY_NAVIGATION_TAPS &&
    listSwipesUsed in 0..MAX_RECOVERY_LIST_SWIPES &&
    (pending?.listScroll != true || listSwipesUsed > 0) && dismissedNotices.size <= 2 &&
    dismissedNotices.distinct().size == dismissedNotices.size

private val TicketSelfRecoveryState.settledParkedList: Boolean
  get() = parkedListViewport != null && ownerId.isBlank() && pending == null && interruptedNavigation == null &&
    !completed && !attention && !exactRestoreOnly && !restartNeeded && validBudget

internal fun ticketSelfRecoveryActionBaseline(
  saved: TicketSelfRecoveryState,
  target: TicketVisualActionTarget,
  observation: TicketVisualActionObservation
): TicketSelfRecoveryState? {
  if (ticketSelfRecoveryInputUncertain(saved) || saved.attention || !ticketSelfRecoveryCurrentReady(observation)) return null
  if (!saved.completed && saved != TicketSelfRecoveryState() &&
    !(saved.settledParkedList && observation.detailCardAnchor.isNotBlank() &&
      (target == TicketVisualActionTarget.REDETECT_LATEST && observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL ||
        target == TicketVisualActionTarget.PREPARE_REGISTRATION ||
        saved.original?.activatedEarlier == true && target in setOf(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
          TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER, TicketVisualActionTarget.REGISTER_CURRENT)))) return null
  val identity = ticketSelfRecoveryIdentity(observation) ?: return null
  val selection = if (target == TicketVisualActionTarget.REFRESH_CURRENT_TICKET) {
    if (!saved.permitsPassiveDetail(observation)) return null
    identity.retainActivation(saved.original)
  } else identity
  return TicketSelfRecoveryState(original = selection, completed = true)
}

internal fun ticketSelfRecoveryCanRearm(saved: TicketSelfRecoveryState): Boolean {
  if (saved.completed || saved.pending != null || saved.interruptedNavigation != null || saved.parkedListViewport != null ||
    !saved.validBudget || saved.restartNeeded && saved.restartUsed) return false
  if (!saved.attention) return saved.ownerId.isNotBlank() &&
    saved.reason in setOf("ticket_action_self_recovery_dispatching", "ticket_action_notice_cleared")
  if (saved.reason == "ticket_action_recovery_finalization_unproved") {
    return saved.original?.activatedEarlier == true && saved.original.cardAnchor.isNotBlank() &&
      saved.navigationCount == 0 && saved.listSwipesUsed == 0 &&
      saved.dismissedNotices.isEmpty() && !saved.restartUsed && !saved.restartNeeded &&
      saved.selectedAnchor.isBlank() && !saved.activatedPreferenceReleased
  }
  return saved.reason in setOf(
    "ticket_action_recovery_owner_failed", "ticket_action_visual_unproved",
    "ticket_action_self_recovery_interrupted", "ticket_action_self_recovery_screen_protected",
    "ticket_action_visual_target_ambiguous", "ticket_action_recovery_timeout", "ticket_action_recovery_failed"
  )
}

internal fun retainTicketSelfRecoveryBeforeExternalTerminal(
  saved: TicketSelfRecoveryState,
  journal: TicketVisualActionJournalState,
  terminal: TicketVisualActionSnapshot,
  persist: (TicketSelfRecoveryState) -> Boolean
): Boolean {
  if (terminal.ok) return true
  val uncertain = journal.navigationDispatchUncertain || terminal.reason == "ticket_action_navigation_dispatch_uncertain"
  val search = journal.idleRefreshSearch.takeIf { saved.pending == null && saved.interruptedNavigation == null }
  if (search != null && !uncertain) return persist(search)
  if (!uncertain) return true
  return persist((search ?: saved).copy(attention = true, completed = false,
    reason = "ticket_action_navigation_dispatch_uncertain"))
}

private fun ticketExternalNavigationUncertain(saved: TicketSelfRecoveryState): Boolean =
  saved.pending == null && saved.interruptedNavigation == null && saved.attention && !saved.completed &&
    saved.reason == "ticket_action_navigation_dispatch_uncertain"

internal fun ticketSelfRecoveryInputUncertain(saved: TicketSelfRecoveryState): Boolean =
  ticketExternalNavigationUncertain(saved) || saved.interruptedNavigation != null || saved.pending != null

internal fun ticketSelfRecoveryStateForWrite(
  prior: TicketSelfRecoveryState,
  next: TicketSelfRecoveryState
): TicketSelfRecoveryState = if (ticketExternalNavigationUncertain(prior) && !next.completed)
  next.copy(attention = true, reason = prior.reason) else next

internal fun ticketExternalPhoneInputUncertain(
  recovery: TicketSelfRecoveryState,
  action: TicketVisualActionJournalState
): Boolean = recovery.attention || ticketSelfRecoveryInputUncertain(recovery) || action.navigationDispatchUncertain

internal class TicketSelfRecoveryObservationGate {
  private var key = ""
  // A safely finalized episode parks both the passive/current-only trigger key and the
  // requested full-proof key; passive and full observations populate different fields,
  // so parking only one let the other re-admit the same unchanged screen forever.
  // Deliberate reconciliation can still force one re-check of the newest parked key.
  private val settledKeys = LinkedHashSet<String>()
  private var nextObservationAt = 0L

  @Synchronized fun admit(nextKey: String, now: Long, reconcileSettled: Boolean = false): Boolean {
    // A parked key blocks passive re-admission, but a deliberate reconciliation may
    // force one re-check of ANY parked key (the passive trigger is never the newest
    // key after a park, and the key history can span many screens).
    val parked = nextKey in settledKeys && !reconcileSettled
    if (parked || key == nextKey && now < nextObservationAt &&
      !(reconcileSettled && nextObservationAt == Long.MAX_VALUE)) return false
    key = nextKey
    nextObservationAt = now + 15_000L
    return true
  }

  @Synchronized fun settled(vararg keys: String) {
    for (nextKey in keys) {
      key = nextKey
      // Re-settling refreshes the key's position so the bounded history evicts
      // the least recently settled key, not an actively maintained one.
      settledKeys.remove(nextKey)
      settledKeys.add(nextKey)
    }
    while (settledKeys.size > 16) { val oldest = settledKeys.iterator(); oldest.next(); oldest.remove() }
    nextObservationAt = Long.MAX_VALUE
  }
  @Synchronized fun invalidate() { key = ""; settledKeys.clear(); nextObservationAt = 0L }
}

internal fun prepareTicketSelfRecoveryEpisode(
  saved: TicketSelfRecoveryState,
  remembered: TicketSelfRecoveryIdentity?,
  canRearm: () -> Boolean
): TicketSelfRecoveryState? {
  if (ticketSelfRecoveryCanRearm(saved) && !canRearm()) return null
  return ticketSelfRecoveryEpisode(saved, remembered)
}

// Preserve an unfinished episode until its pending effect is settled or superseded.
// The caller must prove external owners are clear and its touch boundary is current before rearming.
internal fun ticketSelfRecoveryEpisode(
  saved: TicketSelfRecoveryState,
  remembered: TicketSelfRecoveryIdentity?
): TicketSelfRecoveryState = when {
  ticketSelfRecoveryCanRearm(saved) -> saved.copy(ownerId = "", original = saved.original ?: remembered,
    attention = false, reason = "")
  saved.completed && saved.original == null && saved.activatedPreferenceReleased -> TicketSelfRecoveryState()
  saved.completed && saved.original?.activatedEarlier == true -> TicketSelfRecoveryState(original = saved.original)
  saved.completed -> TicketSelfRecoveryState(original = if (remembered?.cardAnchor.isNullOrBlank())
    saved.original ?: remembered else remembered?.retainActivation(saved.original))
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
  inputCurrent: () -> Boolean,
  observeStable: suspend () -> TicketVisualActionObservation?,
  current: suspend (TicketVisualActionObservation) -> Boolean,
  releaseCapture: suspend () -> Boolean = { true },
  authorityAfterCleanup: suspend (TicketVisualActionObservation) -> Boolean = current
): TicketVisualActionObservation? {
  val identity = ticketSelfRecoveryIdentity(before) ?: return null
  if (!inputCurrent()) return null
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
    !saved.pending.constrained &&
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
  currentConsensus: Boolean = false,
  rememberedCard: String = ""
): TicketViviReauthRestoreTransitionStatus {
  if (pending.listScroll) {
    if (ticketListSwipeOutcome(pending.before, observation, rememberedCard).advanced) {
      return TicketViviReauthRestoreTransitionStatus.PROVED
    }
    return if (observation.state == TicketVisualPhoneState.TICKET_LIST || observation.state == TicketVisualPhoneState.UNKNOWN)
      TicketViviReauthRestoreTransitionStatus.WAITING else TicketViviReauthRestoreTransitionStatus.REJECTED
  }
  val kind = pending.navigationKind ?: return TicketViviReauthRestoreTransitionStatus.REJECTED
  if (kind == TicketViviNavigationKind.UNUSED_DETAIL || kind == TicketViviNavigationKind.ACTIVATED_DETAIL) {
    val proved = if (pending.exactCard) ticketSelfRecoveryExactDatedDetail(pending, observation)
      else ticketSelfRecoveryCurrentReady(observation)
    return if (proved) TicketViviReauthRestoreTransitionStatus.PROVED
    else if (observation.state == pending.before.state)
      TicketViviReauthRestoreTransitionStatus.WAITING else TicketViviReauthRestoreTransitionStatus.REJECTED
  }
  val target = TicketViviNavigationTarget(kind, requireNotNull(pending.bounds), pending.selectedAnchor)
  return if (currentConsensus) ticketViviNavigationPostcondition(TicketViviNavigationMode.LATEST, null, target, pending.before, observation)
    else ticketViviNavigationTransition(TicketViviNavigationMode.LATEST, null, target, pending.before, observation)
}

private fun ticketSelfRecoveryExactDatedDetail(pending: TicketSelfRecoveryPending,
  observation: TicketVisualActionObservation): Boolean =
  pending.selectedAnchor.isNotBlank() && observation.detailCardAnchor == pending.selectedAnchor &&
    when (pending.navigationKind) {
      TicketViviNavigationKind.ACTIVATED_DETAIL -> observation.state == TicketVisualPhoneState.ACTIVATED_DETAIL
      TicketViviNavigationKind.UNUSED_DETAIL -> observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL ||
        observation.state == TicketVisualPhoneState.ACTIVATED_DETAIL
      else -> false
    } && observation.detailValidityCurrent != null && observation.detailValidityDay == ticketSelfRecoveryDay() &&
    ticketViviReauthTerminalReadyObservation(observation)

internal fun TicketVisualActionObservation.provedListTab(): TicketVisualProbeBounds? =
  if (state == TicketVisualPhoneState.TICKET_LIST &&
    bottomTab in setOf(TicketViviBottomTab.TICKETS, TicketViviBottomTab.NONE) &&
    (ticketsTabBounds == null) != (timeTicketsTabBounds == null)) ticketsTabBounds ?: timeTicketsTabBounds else null

internal fun TicketVisualActionObservation.uniqueYellowOpener(card: TicketVisualCardAnchor?): TicketVisualProbeBounds? =
  card?.registrationBounds?.takeIf { bounds -> cards.count { it.registrationBounds == bounds } == 1 }

internal enum class TicketListSwipeOutcome {
  EXACT_OPENER, EXACT_EXPIRED, ADVANCED, UNCHANGED, UNPROVED;
  val advanced: Boolean get() = this == EXACT_OPENER || this == EXACT_EXPIRED || this == ADVANCED
}

private fun samePinnedList(before: TicketVisualActionObservation, after: TicketVisualActionObservation): Boolean =
  before.provedListTab()?.let { after.provedListTab() == it &&
    (before.ticketsTabBounds == null) == (after.ticketsTabBounds == null) } == true

private fun ticketListSwipeShiftedOpenerAboveViewport(before: TicketVisualActionObservation,
  after: TicketVisualActionObservation, rememberedCard: String): Boolean =
  rememberedCard.isNotBlank() && before.listOpenerClip == null && after.listOpenerClip == TicketListClippedEdge.TOP &&
    samePinnedList(before, after) && before.latestRegistrationCard()?.let { card ->
      card.anchor.isNotBlank() && card.anchor != rememberedCard && card.validityCurrent == true &&
        before.uniqueYellowOpener(card) != null && before.cards.count { it.registrationBounds != null } == 1
    } == true && after.cards.none { it.registrationBounds != null }

internal fun TicketVisualActionObservation.rememberedListCard(anchor: String): TicketVisualCardAnchor? =
  if (anchor.isBlank()) null else cards.singleOrNull { it.anchor == anchor }?.takeIf { it.validityDay == ticketSelfRecoveryDay() }

internal fun ticketSelfRecoveryExactRememberedDetail(observation: TicketVisualActionObservation, anchor: String): Boolean =
  anchor.isNotBlank() && observation.detailCardAnchor == anchor && ticketSelfRecoveryCurrentReady(observation)

private fun ticketSelfRecoveryRememberedDetailOutOfDate(observation: TicketVisualActionObservation, anchor: String): Boolean =
  anchor.isNotBlank() && observation.detailCardAnchor == anchor && observation.detailValidityCurrent == false &&
    observation.detailValidityDay == ticketSelfRecoveryDay() && ticketViviReauthTerminalReadyObservation(observation)

private fun ticketSelfRecoveryParkedUnusedRestored(state: TicketSelfRecoveryState,
  observation: TicketVisualActionObservation): Boolean = state.settledParkedList &&
  state.original?.let { original ->
    // The dated identity survives capture restarts. The current visual anchor is proved anew.
    original.state == TicketVisualPhoneState.UNACTIVATED_DETAIL && !original.activatedEarlier &&
      observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
      ticketSelfRecoveryExactRememberedDetail(observation, original.cardAnchor)
  } == true

internal fun ticketListSwipeOutcome(before: TicketVisualActionObservation, after: TicketVisualActionObservation,
  rememberedCard: String): TicketListSwipeOutcome {
  if (!samePinnedList(before, after)) return TicketListSwipeOutcome.UNPROVED
  val reached = after.rememberedListCard(rememberedCard)
  if (reached?.validityCurrent == true && after.uniqueYellowOpener(reached) != null) {
    return TicketListSwipeOutcome.EXACT_OPENER
  }
  val hasDatedGeometry = before.cards.any { card -> card.anchor.isNotBlank() &&
    card.bounds.width > 0 && card.bounds.height > 0 && before.cards.count { it.anchor == card.anchor } == 1 }
  val newlyReached = hasDatedGeometry && reached != null && reached.bounds.width > 0 && reached.bounds.height > 0 &&
    before.cards.none { it.anchor == rememberedCard }
  if (newlyReached && reached?.validityCurrent == false && reached.pastEnd) return TicketListSwipeOutcome.EXACT_EXPIRED
  val moved = before.cards.any { card ->
    if (card.anchor.isBlank() || before.cards.count { it.anchor == card.anchor } != 1) return@any false
    val moved = after.cards.singleOrNull { it.anchor == card.anchor }?.bounds ?: return@any false
    val old = card.bounds
    moved.left == old.left && moved.right == old.right && moved.top <= old.top && moved.bottom <= old.bottom &&
      (old.top - moved.top > 3 || old.bottom - moved.bottom > 3)
  }
  if (moved) return TicketListSwipeOutcome.ADVANCED
  if (newlyReached && reached?.validityCurrent == true && reached.registrationBounds == null) {
    return TicketListSwipeOutcome.ADVANCED
  }
  return if (hasDatedGeometry && ticketVisualObservationsAgree(before, after)) TicketListSwipeOutcome.UNCHANGED
    else TicketListSwipeOutcome.UNPROVED
}

internal fun ticketSelfRecoveryMayLeaveParkedList(state: TicketSelfRecoveryState,
  observation: TicketVisualActionObservation): Boolean {
  val viewport = state.parkedListViewport ?: return true
  if (state.pending != null) return true
  val remembered = state.rememberedActivatedCard
  if (state.original?.takeIf { it.activatedEarlier }?.pastCalendarEnd(observation) == true) return true
  if (ticketSelfRecoveryExactRememberedDetail(observation, remembered)) return true
  if (ticketSelfRecoveryParkedUnusedRestored(state, observation)) return true
  if (state.exactRestoreOnly && ticketSelfRecoveryRememberedDetailOutOfDate(observation, remembered)) return true
  if (samePinnedList(viewport, observation) &&
    observation.rememberedListCard(remembered)?.validityCurrent == false) {
    return true
  }
  return when (ticketListSwipeOutcome(viewport, observation, remembered)) {
    TicketListSwipeOutcome.EXACT_OPENER, TicketListSwipeOutcome.EXACT_EXPIRED -> true
    TicketListSwipeOutcome.ADVANCED -> state.listSwipesUsed < MAX_RECOVERY_LIST_SWIPES
    else -> false
  }
}

/** The caller owns fresh consensus, physical-touch admission and durable write/readback. */
internal suspend fun recoverTicket(
  initial: TicketVisualActionObservation,
  retained: TicketSelfRecoveryState,
  persist: suspend (TicketSelfRecoveryState) -> Boolean,
  allowed: suspend (TicketVisualActionObservation) -> Boolean,
  dispatch: suspend (TicketVisualActionObservation, TicketVisualProbeBounds) -> Boolean?,
  restart: suspend (TicketVisualActionObservation) -> Boolean?,
  observe: suspend () -> TicketSelfRecoveryObservation?,
  reconciliationAllowed: suspend (TicketVisualActionObservation, TicketVisualActionObservation) -> Boolean,
  dismissOnly: Boolean = false,
  finalize: suspend (TicketVisualActionObservation) -> TicketVisualActionObservation? = { it },
  scroll: suspend (TicketVisualActionObservation, TicketVisualProbeBounds) -> Boolean? = { _, _ -> null }
): TicketSelfRecoveryResult {
  var state = retained
  var observation = initial

  suspend fun save(next: TicketSelfRecoveryState): Boolean {
    if (!persist(next)) return false
    state = next
    return true
  }
  suspend fun failed(reason: String): TicketSelfRecoveryResult {
    if (state.parkedListViewport != null && state.pending == null) {
      return TicketSelfRecoveryResult(reason, observation, state, false)
    }
    val observationOnly = state == retained && retained.pending?.step == TicketSelfRecoveryStep.NAVIGATION
    state = state.copy(attention = true, completed = false, reason = reason)
    if (!observationOnly) persist(state)
    return TicketSelfRecoveryResult(reason, observation, state, false)
  }
  fun exactRememberedDetail(candidate: TicketVisualActionObservation = observation) =
    ticketSelfRecoveryExactRememberedDetail(candidate, state.rememberedActivatedCard) && state.permitsPassiveDetail(candidate)
  fun restored(): Boolean = if (dismissOnly) state.original?.let {
    ticketSelfRecoveryIdentityMatches(it, observation)
  } == true else state.permitsPassiveDetail(observation) && ticketSelfRecoveryCurrentReady(observation) &&
    (!state.exactRestoreOnly && state.parkedListViewport == null || exactRememberedDetail() ||
      ticketSelfRecoveryParkedUnusedRestored(state, observation)) &&
    listOfNotNull(state.pending, state.interruptedNavigation).all { !it.constrained ||
      it.listScroll && exactRememberedDetail() || it.exactCard && ticketSelfRecoveryExactDatedDetail(it, observation) }
  suspend fun finished(noticeOnly: Boolean = false, superseded: Boolean = false): TicketSelfRecoveryResult {
    val reason = when {
      noticeOnly -> "ticket_action_notice_cleared"
      superseded -> "ticket_action_current_adopted"
      else -> "ticket_action_self_recovered"
    }
    observation = finalize(observation) ?: return failed("ticket_action_recovery_finalization_unproved")
    if (!noticeOnly && !restored()) return failed("ticket_action_visual_unproved")
    val parkedViewport = state.parkedListViewport.takeIf { noticeOnly }
    val parkedReason = if (state.listSwipesUsed >= MAX_RECOVERY_LIST_SWIPES) RECOVERY_BUDGET_EXHAUSTED
      else LIST_SWIPE_NO_PROGRESS
    if (!save(state.copy(ownerId = if (parkedViewport != null || !noticeOnly && state.exactRestoreOnly) "" else state.ownerId,
        pending = null, exactRestoreOnly = noticeOnly && state.exactRestoreOnly,
        interruptedNavigation = null, parkedListViewport = parkedViewport, restartNeeded = false,
        original = if (noticeOnly || state.original?.activatedEarlier == true) state.original else ticketSelfRecoveryIdentity(observation),
        completed = !noticeOnly, attention = false, reason = if (parkedViewport != null) parkedReason else reason))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
    return TicketSelfRecoveryResult(reason, observation, state, true)
  }
  fun fresh(after: TicketVisualActionObservation, before: TicketVisualActionObservation,
    constrained: Boolean = false): Boolean = after.probeId > before.probeId &&
    after.captureGeneration == before.captureGeneration && (!constrained || before.captureStartUs > 0L &&
      after.captureStartUs > before.captureStartUs)

  fun transition(pending: TicketSelfRecoveryPending, currentConsensus: Boolean = false): TicketViviReauthRestoreTransitionStatus =
    ticketSelfRecoveryNavigationTransition(pending, observation, currentConsensus, state.rememberedActivatedCard)

  suspend fun parkList(reason: String, releaseActivatedPreference: Boolean = false): TicketSelfRecoveryResult {
    if (!save(state.copy(ownerId = "", pending = null, parkedListViewport = observation, attention = false,
        navigationCount = state.navigationTapsUsed, listScrollCount = state.listSwipesUsed,
        original = if (releaseActivatedPreference && state.original?.pastCalendarEnd(observation) == true) null else state.original,
        exactRestoreOnly = state.exactRestoreOnly && reason != "ticket_action_selected_anchor_unproved",
        activatedPreferenceReleased = state.activatedPreferenceReleased || releaseActivatedPreference,
        completed = false, reason = reason))) return failed("ticket_action_self_recovery_journal_failed")
    return TicketSelfRecoveryResult(reason, observation, state, false)
  }

  fun provedCloseIntoClippedList(pending: TicketSelfRecoveryPending): Boolean =
    pending.navigationKind == TicketViviNavigationKind.CLOSE_DETAIL && !dismissOnly && !state.exactRestoreOnly &&
      state.interruptedNavigation == null && observation.listOpenerClip != null && observation.provedListTab() != null &&
      observation.cards.none { it.activatedDetailBounds != null && it.validityCurrent == true }

  fun mayParkCompletedSwipe(pending: TicketSelfRecoveryPending): Boolean =
    !dismissOnly && !state.exactRestoreOnly && pending.listScroll && pending.listSwipeCompleted &&
      ticketListSwipeShiftedOpenerAboveViewport(pending.before, observation, state.rememberedActivatedCard)

  fun shouldParkExpiredCard(outcome: TicketListSwipeOutcome): Boolean =
    outcome == TicketListSwipeOutcome.EXACT_EXPIRED &&
      (state.original?.activatedEarlier != true || state.original?.pastCalendarEnd(observation) == true) && !dismissOnly && !state.exactRestoreOnly &&
      observation.latestRegistrationCard()?.validityCurrent != true && observation.discoveryBounds == null

  suspend fun adoptCurrent(superseded: Boolean = true): TicketSelfRecoveryResult {
    val first = observation
    if (!allowed(first)) return failed("ticket_action_self_recovery_interrupted")
    val next = observe()?.observation ?: return failed("ticket_action_navigation_dispatch_uncertain")
    if (!fresh(next, first) || first.captureStartUs <= 0L || next.captureStartUs <= first.captureStartUs ||
      !ticketVisualObservationsAgree(first, next) || !ticketSelfRecoveryCurrentReady(next) ||
      !reconciliationAllowed(first, next)) return failed("ticket_action_navigation_dispatch_uncertain")
    observation = next
    return finished(superseded = superseded)
  }

  suspend fun keepSelection(): TicketSelfRecoveryResult {
    if (ticketSelfRecoveryInputUncertain(state) || state.attention) return failed("ticket_action_navigation_dispatch_uncertain")
    val reason = "ticket_action_selected_anchor_unproved"
    if (observation.state == TicketVisualPhoneState.TICKET_LIST) return parkList(reason)
    if (!save(state.copy(ownerId = "", completed = true, restartNeeded = false, reason = reason))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
    return TicketSelfRecoveryResult(reason, observation, state, false)
  }

  if (!state.validBudget) return failed(RECOVERY_BUDGET_EXHAUSTED)
  // Matching route/date artwork after an old card-opening tap cannot identify the purchase it opened.
  if (state.original?.activatedEarlier == true && listOfNotNull(state.pending, state.interruptedNavigation).any {
      it.navigationKind in setOf(TicketViviNavigationKind.UNUSED_DETAIL, TicketViviNavigationKind.ACTIVATED_DETAIL)
    } && ticketViviReauthTerminalReadyObservation(observation)) return failed("ticket_action_navigation_dispatch_uncertain")
  if (state.parkedListViewport != null && state.pending == null && !dismissOnly) {
    if (!ticketSelfRecoveryMayLeaveParkedList(state, observation)) {
      return TicketSelfRecoveryResult(state.reason, observation, state, false)
    }
    if (exactRememberedDetail() || ticketSelfRecoveryParkedUnusedRestored(state, observation)) {
      return adoptCurrent(superseded = false)
    }
  }
  if (!dismissOnly && restored() && state.pending?.constrained != true) {
    if (!allowed(observation)) return failed("ticket_action_self_recovery_interrupted")
    if (state.pending?.step == TicketSelfRecoveryStep.NAVIGATION) {
      return adoptCurrent()
    }
    if (state.pending == null) return finished()
  }
  state.pending?.let { pending ->
    // Retained coordinates can settle a fresh successor, but can never authorize another physical effect.
    if (!pending.constrained && fresh(observation, pending.before) && restored()) return finished()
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
      if (state.original?.activatedEarlier == true && pending.navigationKind in setOf(
          TicketViviNavigationKind.UNUSED_DETAIL, TicketViviNavigationKind.ACTIVATED_DETAIL) &&
        !state.permitsPassiveDetail(observation)) return failed("ticket_action_navigation_dispatch_uncertain")
      if (pending.listScroll && !dismissOnly && exactRememberedDetail()) return adoptCurrent()
      val first = observation
      val currentConsensus = !fresh(first, pending.before, pending.constrained)
      if ((currentConsensus || pending.constrained) && !allowed(first)) {
        return failed("ticket_action_navigation_dispatch_uncertain")
      }
      val assessUnchanged = pending.listScroll && pending.listSwipeCompleted &&
        ticketListSwipeOutcome(pending.before, first, state.rememberedActivatedCard) == TicketListSwipeOutcome.UNCHANGED
      var proof: TicketSelfRecoveryObservation? = null
      if (currentConsensus || assessUnchanged) {
        proof = observe() ?: return failed("ticket_action_navigation_dispatch_uncertain")
        val next = proof.observation
        val exactDetail = pending.listScroll && !dismissOnly && exactRememberedDetail(next)
        if (!fresh(next, first) || first.captureStartUs <= 0L || next.captureStartUs <= first.captureStartUs ||
          currentConsensus && !exactDetail && !ticketVisualObservationsAgree(first, next)) {
          return failed("ticket_action_navigation_dispatch_uncertain")
        }
        observation = next
        if (exactDetail) {
          if (!reconciliationAllowed(first, next)) return failed("ticket_action_navigation_dispatch_uncertain")
          return finished(superseded = true)
        }
      }
      if (assessUnchanged && proof?.settleDeadlineReached == true &&
        ticketListSwipeOutcome(pending.before, observation, state.rememberedActivatedCard) == TicketListSwipeOutcome.UNCHANGED) {
        if (!reconciliationAllowed(first, observation)) return failed("ticket_action_navigation_dispatch_uncertain")
        return parkList(LIST_SWIPE_NO_PROGRESS)
      }
      if (mayParkCompletedSwipe(pending)) {
        if (!reconciliationAllowed(first, observation)) return failed("ticket_action_navigation_dispatch_uncertain")
        return parkList("ticket_action_visual_target_ambiguous")
      }
      if (transition(pending, currentConsensus) != TicketViviReauthRestoreTransitionStatus.PROVED) {
        return failed("ticket_action_navigation_dispatch_uncertain")
      }
      if ((currentConsensus || pending.constrained) && !reconciliationAllowed(first, observation)) {
        return failed("ticket_action_navigation_dispatch_uncertain")
      }
      if (pending.listScroll && shouldParkExpiredCard(ticketListSwipeOutcome(pending.before, observation, state.rememberedActivatedCard))) {
        return parkList("ticket_action_visual_target_ambiguous", releaseActivatedPreference = true)
      }
      if (provedCloseIntoClippedList(pending)) {
        if (!allowed(observation)) return failed("ticket_action_navigation_dispatch_uncertain")
        return parkList("ticket_action_visual_target_ambiguous")
      }
      if (!dismissOnly && restored()) return if (pending.exactCard) finished() else adoptCurrent()
      if (!save(state.copy(pending = null, attention = false,
          navigationCount = state.navigationTapsUsed, listScrollCount = state.listSwipesUsed,
          activatedPreferenceReleased = state.activatedPreferenceReleased ||
          state.original?.activatedEarlier != true && pending.exactCard && !state.exactRestoreOnly))) {
        return failed("ticket_action_self_recovery_journal_failed")
      }
    } else return failed("ticket_action_navigation_dispatch_uncertain")
  }
  if (state.attention && state.parkedListViewport == null) return TicketSelfRecoveryResult(state.reason, observation, state, false)
  if (state.completed) state = state.copy(completed = false)

  // The durable counters survive reconnects. Leave another iteration to verify the terminal view.
  repeat(MAX_RECOVERY_NAVIGATION_TAPS + MAX_RECOVERY_LIST_SWIPES + 4) {
    val selected = state.original?.takeIf { it.activatedEarlier && !dismissOnly }
    if (selected != null && !ticketSelfRecoveryInputUncertain(state)) {
      if (selected.pastCalendarEnd(observation)) {
        if (!allowed(observation)) return failed("ticket_action_self_recovery_interrupted")
        val exact = state.exactRestoreOnly
        val reason = if (exact) "ticket_action_idle_refresh_exact_card_out_of_date" else state.reason
        if (!save(state.copy(original = null, activatedPreferenceReleased = true, exactRestoreOnly = false,
            parkedListViewport = null, completed = exact, ownerId = if (exact) "" else state.ownerId, reason = reason))) {
          return failed("ticket_action_self_recovery_journal_failed")
        }
        if (exact) return TicketSelfRecoveryResult(reason, observation, state, false)
      } else if (observation.state == TicketVisualPhoneState.TICKET_LIST &&
        observation.cards.any { it.anchor == selected.cardAnchor && it.registrationBounds != null }) {
        return keepSelection()
      } else if (!selected.provesOpenSelection(observation) &&
        (state.restartNeeded || observation.state in setOf(TicketVisualPhoneState.ACTIVATED_DETAIL,
          TicketVisualPhoneState.UNACTIVATED_DETAIL))) {
        return keepSelection()
      }
    }
    if (selected != null && state.interruptedNavigation != null && observation.state != TicketVisualPhoneState.VIVI_NOTICE) {
      return failed("ticket_action_navigation_dispatch_uncertain")
    }
    if (!ticketSelfRecoveryRecognized(observation)) return failed("ticket_action_self_recovery_screen_protected")
    if (dismissOnly && observation.state != TicketVisualPhoneState.VIVI_NOTICE) return finished(noticeOnly = true)
    if (!dismissOnly && restored()) return finished()
    if (observation.state in setOf(TicketVisualPhoneState.UNACTIVATED_DETAIL, TicketVisualPhoneState.ACTIVATED_DETAIL) &&
      (observation.detailValidityCurrent == null ||
        observation.detailValidityDay != ticketSelfRecoveryDay())) return failed("ticket_action_visual_unproved")
    if (!allowed(observation)) return failed("ticket_action_self_recovery_interrupted")
    if (!dismissOnly && state.exactRestoreOnly && state.interruptedNavigation == null) {
      val remembered = state.rememberedActivatedCard
      if (state.original?.activatedEarlier != true && (ticketSelfRecoveryRememberedDetailOutOfDate(observation, remembered) ||
        observation.provedListTab() != null && observation.rememberedListCard(remembered)?.validityCurrent == false)) {
        val reason = "ticket_action_idle_refresh_exact_card_out_of_date"
        if (!save(state.copy(ownerId = "", completed = true, parkedListViewport = null,
            exactRestoreOnly = false, attention = false, reason = reason))) {
          return failed("ticket_action_self_recovery_journal_failed")
        }
        return TicketSelfRecoveryResult(reason, observation, state, false)
      }
    }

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
        return failed(RECOVERY_BUDGET_EXHAUSTED)
      }
      pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.NOTICE, observation, bounds)
      next = state.copy(dismissedNotices = state.dismissedNotices + observation.currentAnchor)
    } else {
      val remembered = state.rememberedActivatedCard
      val day = ticketSelfRecoveryDay()
      val exact = observation.rememberedListCard(remembered)
      val released = exact?.validityCurrent == false
      if (state.original?.activatedEarlier == true && released) return keepSelection()
      if (state.exactRestoreOnly && (observation.state != TicketVisualPhoneState.TICKET_LIST ||
          remembered.isBlank())) return parkList("ticket_action_visual_target_ambiguous")
      val currentActivated = observation.cards.filter { it.anchor.isNotBlank() && it.activatedDetailBounds != null &&
        it.validityDay == day && it.validityCurrent == true }
      val card = when {
        state.activatedPreferenceReleased || released -> null
        remembered.isNotBlank() -> exact?.takeIf { it.validityCurrent == true }
        currentActivated.isEmpty() -> null
        else -> currentActivated.singleOrNull()?.takeIf { candidate ->
          observation.cards.count { it.anchor == candidate.anchor } == 1 && observation.provedListTab() != null
        } ?: return failed("ticket_action_visual_target_ambiguous")
      }
      val yellowBounds = observation.uniqueYellowOpener(card)
      val exactBounds = yellowBounds ?: card?.activatedDetailBounds?.takeIf { remembered.isBlank() }
      val search = observation.state == TicketVisualPhoneState.TICKET_LIST && remembered.isNotBlank() && !released
      pending = when {
        observation.provedListTab() != null && exactBounds != null -> TicketSelfRecoveryPending(
          TicketSelfRecoveryStep.NAVIGATION, observation, exactBounds,
          if (yellowBounds == null) TicketViviNavigationKind.ACTIVATED_DETAIL else TicketViviNavigationKind.UNUSED_DETAIL,
          requireNotNull(card).anchor, exactCard = true)
        !dismissOnly && !state.exactRestoreOnly && state.interruptedNavigation == null &&
          observation.redetectRecenterEdge(TicketVisualActionTarget.REDETECT_LATEST, used = false) != null -> {
          // The viewport can also arrive from a manual close. Leave the scroll to explicit Redetect.
          val first = observation
          val next = observe()?.observation ?: return failed("ticket_action_visual_unproved")
          if (!fresh(next, first, constrained = true) || !ticketVisualObservationsAgree(first, next) ||
            !reconciliationAllowed(first, next)) return failed("ticket_action_visual_unproved")
          observation = next
          return parkList("ticket_action_visual_target_ambiguous")
        }
        search && observation.provedListTab() != null && observation.cards.any { it.anchor.isNotBlank() } ->
          TicketSelfRecoveryPending(TicketSelfRecoveryStep.NAVIGATION, observation,
            ticketListScrollBounds, listScroll = true)
        search -> return failed("ticket_action_visual_target_ambiguous")
        else -> {
          val target = ticketViviNavigationTarget(TicketViviNavigationMode.LATEST, null, observation)
            ?: return failed("ticket_action_visual_target_ambiguous")
          TicketSelfRecoveryPending(TicketSelfRecoveryStep.NAVIGATION, observation,
            target.bounds, target.kind, target.selectedAnchor)
        }
      }
      if (pending.listScroll && state.listSwipesUsed >= MAX_RECOVERY_LIST_SWIPES) return parkList(RECOVERY_BUDGET_EXHAUSTED)
      if (!pending.listScroll && state.navigationTapsUsed >= MAX_RECOVERY_NAVIGATION_TAPS) return failed(RECOVERY_BUDGET_EXHAUSTED)
      next = state.copy(navigationCount = state.navigationTapsUsed + if (pending.listScroll) 0 else 1,
        listScrollCount = state.listSwipesUsed + if (pending.listScroll) 1 else 0,
        activatedPreferenceReleased = state.activatedPreferenceReleased || released,
        selectedAnchor = pending.selectedAnchor.ifBlank { state.selectedAnchor })
    }
    // A list match proves dates only. No supported list control identifies the saved purchase.
    if (!dismissOnly && state.original?.activatedEarlier == true && pending.navigationKind in setOf(
        TicketViviNavigationKind.UNUSED_DETAIL, TicketViviNavigationKind.ACTIVATED_DETAIL)) return keepSelection()
    val beforeReservation = state
    if (!save(next.copy(pending = pending, parkedListViewport = state.parkedListViewport.takeIf { dismissOnly }, attention = false,
        reason = "ticket_action_self_recovery_dispatching"))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
    val dispatched = when {
      !allowed(observation) -> null
      pending.step == TicketSelfRecoveryStep.RESTART -> restart(observation)
      pending.listScroll -> scroll(observation, requireNotNull(pending.bounds))
      else -> dispatch(observation, requireNotNull(pending.bounds))
    }
    if (dispatched == null) {
      val reason = "ticket_action_self_recovery_interrupted"
      if (!save(beforeReservation.copy(attention = true, completed = false, reason = reason))) {
        return failed("ticket_action_self_recovery_journal_failed")
      }
      return TicketSelfRecoveryResult(reason, observation, state, false)
    }
    if (!dispatched && pending.step != TicketSelfRecoveryStep.NAVIGATION) {
      return failed("ticket_action_navigation_dispatch_uncertain")
    }
    if (pending.listScroll && dispatched && !save(state.copy(pending = pending.copy(listSwipeCompleted = true)))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
    val proof = observe()?.takeIf { fresh(it.observation, observation, pending.constrained) }
      ?: return failed(if (dispatched) "ticket_action_visual_transition_unproved"
        else "ticket_action_navigation_dispatch_uncertain")
    observation = proof.observation
    if (pending.listScroll) {
      if (!dismissOnly && exactRememberedDetail()) {
        if (!reconciliationAllowed(pending.before, observation)) return failed("ticket_action_navigation_dispatch_uncertain")
        return finished(superseded = true)
      }
      val outcome = ticketListSwipeOutcome(pending.before, observation, state.rememberedActivatedCard)
      val settledUnchanged = dispatched && proof.settleDeadlineReached && outcome == TicketListSwipeOutcome.UNCHANGED
      val settledClipped = state.pending?.let(::mayParkCompletedSwipe) == true
      if ((!outcome.advanced && !settledUnchanged && !settledClipped) || !reconciliationAllowed(pending.before, observation)) {
        return failed("ticket_action_navigation_dispatch_uncertain")
      }
      if (settledUnchanged) return parkList(LIST_SWIPE_NO_PROGRESS)
      if (settledClipped) return parkList("ticket_action_visual_target_ambiguous")
      if (shouldParkExpiredCard(outcome)) return parkList("ticket_action_visual_target_ambiguous", releaseActivatedPreference = true)
    }
    if (pending.exactCard && transition(pending) != TicketViviReauthRestoreTransitionStatus.PROVED) {
      return failed("ticket_action_navigation_dispatch_uncertain")
    }
    if (!dispatched && !pending.listScroll && transition(pending) != TicketViviReauthRestoreTransitionStatus.PROVED) {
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
          TicketViviReauthRestoreTransitionStatus.PROVED -> if (provedCloseIntoClippedList(navigation)) {
            if (!allowed(observation)) return failed("ticket_action_navigation_dispatch_uncertain")
            return parkList("ticket_action_visual_target_ambiguous")
          }
        }
        interrupted = null
      }
    }
    // Clearing a dispatch and deciding its next step is one durable transition, including no-progress.
    if (!save(state.copy(pending = null, interruptedNavigation = interrupted, restartNeeded = restartNeeded,
        activatedPreferenceReleased = state.activatedPreferenceReleased ||
          state.original?.activatedEarlier != true && pending.exactCard && !state.exactRestoreOnly))) {
      return failed("ticket_action_self_recovery_journal_failed")
    }
  }
  return failed(RECOVERY_BUDGET_EXHAUSTED)
}
