package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withTimeoutOrNull

// A relaunch can land on the list. Its card keys contain dates, so they cannot
// establish which of two purchases with equal dates to reopen.
internal fun ticketIdleRefreshSelectionRefusal(saved: TicketSelfRecoveryState,
  current: TicketVisualActionObservation): String? {
  val pinned = saved.original?.takeIf { it.activatedEarlier }
  if (pinned != null && !pinned.provesOpenSelection(current)) return "ticket_action_selected_anchor_unproved"
  if (current.state == TicketVisualPhoneState.ACTIVATED_DETAIL) {
    return if (ticketSelfRecoveryCurrentReady(current) && current.detailCardAnchor.isNotBlank())
      "ticket_action_current_activated" else "ticket_action_detail_identity_unproved"
  }
  return if (pinned != null) "ticket_action_current_unactivated_proved" else null
}

internal fun ticketIdleRefreshCard(
  original: TicketVisualActionObservation,
  list: TicketVisualActionObservation
): TicketVisualCardAnchor? {
  if (list.state != TicketVisualPhoneState.TICKET_LIST || original.detailCardAnchor.isBlank()) return null
  val eligible = list.cards.filter {
    it.anchor.isNotBlank() && when (original.state) {
      TicketVisualPhoneState.UNACTIVATED_DETAIL -> it.registrationBounds != null
      TicketVisualPhoneState.ACTIVATED_DETAIL -> it.activatedDetailBounds != null
      else -> false
    }
  }
  // A lone remaining card may be a replacement for an expired ticket. Never infer identity.
  return eligible.singleOrNull { it.anchor == original.detailCardAnchor }
}

internal data class TicketIdleRefreshResult(
  val reason: String,
  val observation: TicketVisualActionObservation? = null,
  val ok: Boolean = false
)

private const val IDLE_REFRESH_TRANSITION_WINDOW_MILLIS = 15_000L

/** Relaunch once, then prove the same ticket on the new screen. */
internal suspend fun refreshCurrentTicket(
  initial: TicketVisualActionObservation,
  retainedDispatch: Boolean,
  begin: suspend () -> Boolean,
  restart: suspend () -> Boolean,
  dispatch: suspend (TicketVisualActionObservation, TicketVisualProbeBounds, String) -> Boolean,
  observe: suspend (Long) -> TicketVisualActionObservation?,
  prepare: suspend (TicketVisualActionObservation, TicketVisualProbeBounds, String) -> Boolean = { _, _, _ -> true },
  reconcile: suspend (TicketVisualActionObservation, String?) -> Boolean = { _, _ -> true },
  remembered: TicketSelfRecoveryIdentity? = null,
  scroll: suspend (TicketVisualActionObservation, Int) -> Boolean = { _, _ -> false },
  nowMillis: () -> Long = { System.nanoTime() / 1_000_000L },
  readyToBegin: suspend () -> Boolean = { true }
): TicketIdleRefreshResult {
  fun failed(reason: String) = TicketIdleRefreshResult(reason)
  if (retainedDispatch) return failed("ticket_action_navigation_dispatch_uncertain")
  val original = ticketViviReauthReturnTarget(initial)
    ?: return failed("ticket_action_detail_identity_unproved")
  if (initial.detailCardAnchor.isBlank()) {
    return failed("ticket_action_detail_identity_unproved")
  }
  val activated = initial.state == TicketVisualPhoneState.ACTIVATED_DETAIL
  val activatedEarlier = remembered?.activatedEarlier == true && remembered.cardAnchor == initial.detailCardAnchor
  val datedRestore = (activated || activatedEarlier) && ticketSelfRecoveryCurrentReady(initial)
  if (!readyToBegin()) return failed("ticket_action_idle_refresh_unavailable")
  if (!begin()) return failed("ticket_action_idle_refresh_cancelled")
  currentCoroutineContext().ensureActive()
  if (!prepare(initial, requireNotNull(initial.backBounds), "")) {
    return failed("ticket_action_idle_refresh_unavailable")
  }
  if (!restart()) {
    return failed("ticket_action_navigation_dispatch_uncertain")
  }
  var before = initial
  var pendingTarget: TicketViviNavigationTarget? = null
  var provisionalUnused = false
  val dispatched = mutableSetOf<TicketViviNavigationKind>()
  // Home -> Tickets -> Time tickets -> exact detail: at most three navigation taps.
  var swipes = 0
  var afterSwipe = false
  repeat(4 + MAX_RECOVERY_LIST_SWIPES) {
    var observation: TicketVisualActionObservation? = null
    suspend fun successor(remaining: Long) = observe(remaining)?.takeIf {
      it.probeId > before.probeId && it.captureGeneration == initial.captureGeneration
    }
    if (afterSwipe) {
      val proof = awaitTicketListSwipeTransition(before, initial.detailCardAnchor, completed = true,
        IDLE_REFRESH_TRANSITION_WINDOW_MILLIS, nowMillis) { remaining ->
        successor(remaining)?.takeIf { before.captureStartUs > 0L && it.captureStartUs > before.captureStartUs }
      } ?: return failed("ticket_action_navigation_dispatch_uncertain")
      observation = proof.observation
      val outcome = ticketListSwipeOutcome(before, observation, initial.detailCardAnchor)
      val parkReason = when {
        proof.settleDeadlineReached && outcome == TicketListSwipeOutcome.UNCHANGED -> LIST_SWIPE_NO_PROGRESS
        outcome == TicketListSwipeOutcome.ADVANCED && swipes == MAX_RECOVERY_LIST_SWIPES -> RECOVERY_BUDGET_EXHAUSTED
        else -> null
      }
      if (parkReason != null) {
        return failed(if (reconcile(observation, parkReason)) parkReason else "ticket_action_navigation_dispatch_uncertain")
      }
      if (!outcome.advanced && !ticketSelfRecoveryExactRememberedDetail(observation, initial.detailCardAnchor)) {
        return failed("ticket_action_navigation_dispatch_uncertain")
      }
    } else {
      val deadline = nowMillis() + IDLE_REFRESH_TRANSITION_WINDOW_MILLIS
      while (nowMillis() < deadline) {
        val remaining = (deadline - nowMillis()).coerceAtLeast(1L)
        val next = withTimeoutOrNull(remaining) { successor(remaining) }
          ?: return failed("ticket_action_visual_transition_unproved")
        val target = pendingTarget
        if (target == null || ticketViviNavigationPostcondition(
          TicketViviNavigationMode.EXACT, original, target, before, next
        ) == TicketViviReauthRestoreTransitionStatus.PROVED ||
          next.state != TicketVisualPhoneState.UNKNOWN && next.state != before.state) {
          observation = next
          break
        }
        delay(90L)
      }
    }
    val current = observation ?: return failed("ticket_action_visual_transition_unproved")
    val restored = if (datedRestore) {
      ticketSelfRecoveryExactRememberedDetail(current, initial.detailCardAnchor)
    } else {
      ticketViviReauthRestoredTarget(original, current) && current.detailCardAnchor == initial.detailCardAnchor &&
        (!provisionalUnused || ticketVisualDiscoveryDetailAnchor(current) == initial.detailCardAnchor)
    }
    afterSwipe = false
    val transitionProved = when (pendingTarget?.kind) {
      null -> restored || current.state in setOf(TicketVisualPhoneState.VIVI_HOME,
        TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
        TicketVisualPhoneState.TICKETS_TIME_EMPTY)
      TicketViviNavigationKind.TICKETS_TAB -> before.state == TicketVisualPhoneState.VIVI_HOME &&
        current.state in setOf(TicketVisualPhoneState.TICKET_LIST,
          TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY, TicketVisualPhoneState.TICKETS_TIME_EMPTY)
      TicketViviNavigationKind.TIME_TAB -> before.state == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY &&
        current.state in setOf(TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.TICKETS_TIME_EMPTY)
      TicketViviNavigationKind.UNUSED_DETAIL, TicketViviNavigationKind.ACTIVATED_DETAIL -> restored
      else -> false
    }
    // A proved tab settles its input even if the exact card search that follows cannot succeed.
    if (transitionProved && !reconcile(current, null)) return failed("ticket_action_navigation_dispatch_uncertain")
    if (restored) return TicketIdleRefreshResult("ticket_action_current_ticket_refreshed", current, true)
    if (current.state in setOf(TicketVisualPhoneState.ACTIVATED_DETAIL,
        TicketVisualPhoneState.UNACTIVATED_DETAIL)) {
      return failed("ticket_action_detail_identity_conflict")
    }
    val target = if (datedRestore && current.state == TicketVisualPhoneState.TICKET_LIST) {
      val card = current.rememberedListCard(initial.detailCardAnchor)
      if (current.provedListTab() == null || card?.validityCurrent == false)
        return failed("ticket_action_visual_target_ambiguous")
      val opener = current.uniqueYellowOpener(card?.takeIf { it.validityCurrent == true })
      if (opener == null) {
        if (swipes >= MAX_RECOVERY_LIST_SWIPES || current.cards.none { it.anchor.isNotBlank() })
          return failed("ticket_action_visual_target_ambiguous")
        if (!scroll(current, swipes + 1))
          return failed("ticket_action_navigation_dispatch_uncertain")
        swipes++
        before = current
        pendingTarget = null
        afterSwipe = true
        return@repeat
      }
      TicketViviNavigationTarget(TicketViviNavigationKind.UNUSED_DETAIL, opener, initial.detailCardAnchor)
    } else if (current.state == TicketVisualPhoneState.TICKET_LIST) {
      val card = ticketIdleRefreshCard(initial, current)
      if (card == null) {
        val bounds = current.discoveryBounds.takeIf { original.state == TicketVisualPhoneState.UNACTIVATED_DETAIL }
          ?: return failed("ticket_action_visual_target_ambiguous")
        provisionalUnused = true
        TicketViviNavigationTarget(TicketViviNavigationKind.UNUSED_DETAIL, bounds, initial.detailCardAnchor)
      } else if (original.state == TicketVisualPhoneState.ACTIVATED_DETAIL) {
        TicketViviNavigationTarget(TicketViviNavigationKind.ACTIVATED_DETAIL,
          requireNotNull(card.activatedDetailBounds), card.anchor)
      } else TicketViviNavigationTarget(TicketViviNavigationKind.UNUSED_DETAIL,
        requireNotNull(card.registrationBounds), card.anchor)
    } else ticketViviNavigationTarget(TicketViviNavigationMode.EXACT, original, current)
      ?: return failed("ticket_action_visual_target_ambiguous")
    if (dispatched.size == 3 || !dispatched.add(target.kind)) {
      return failed("ticket_action_visual_transition_unproved")
    }
    // Admission owns restoration after a viewer returns; every new input still rechecks touch.
    if (!prepare(current, target.bounds, target.selectedAnchor) ||
      !dispatch(current, target.bounds, target.selectedAnchor)
    ) return failed("ticket_action_navigation_dispatch_uncertain")
    before = current
    pendingTarget = target
  }
  return failed("ticket_action_visual_transition_unproved")
}
