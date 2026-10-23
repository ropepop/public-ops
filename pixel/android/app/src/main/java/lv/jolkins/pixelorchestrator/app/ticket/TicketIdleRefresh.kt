package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull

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

/** One app restart, then the existing bounded exact-ticket route. Never resume retained input. */
internal suspend fun refreshCurrentTicket(
  initial: TicketVisualActionObservation,
  retainedDispatch: Boolean,
  begin: suspend () -> Boolean,
  restart: suspend () -> Boolean,
  dispatch: suspend (TicketVisualActionObservation, TicketVisualProbeBounds, String) -> Boolean,
  observe: suspend () -> TicketVisualActionObservation?,
  prepare: suspend (TicketVisualActionObservation, TicketVisualProbeBounds, String) -> Boolean = { _, _, _ -> true },
  reconcile: suspend (TicketVisualActionObservation) -> Boolean = { true }
): TicketIdleRefreshResult {
  fun failed(reason: String) = TicketIdleRefreshResult(reason)
  if (retainedDispatch) return failed("ticket_action_navigation_dispatch_uncertain")
  val original = ticketViviReauthReturnTarget(initial)
    ?: return failed("ticket_action_detail_identity_unproved")
  if (initial.detailCardAnchor.isBlank()) {
    return failed("ticket_action_detail_identity_unproved")
  }
  if (!prepare(initial, requireNotNull(initial.backBounds), "")) {
    return failed("ticket_action_idle_refresh_unavailable")
  }
  if (!begin()) return failed("ticket_action_idle_refresh_cancelled")
  if (!restart()) {
    return failed("ticket_action_navigation_dispatch_uncertain")
  }
  var before = initial
  fun nowMillis() = System.nanoTime() / 1_000_000L
  var pendingTarget: TicketViviNavigationTarget? = null
  var provisionalUnused = false
  val dispatched = mutableSetOf<TicketViviNavigationKind>()
  // Home -> Tickets -> Time tickets -> exact detail: at most three navigation taps.
  repeat(4) { step ->
    val deadline = nowMillis() + 15_000L
    var observation: TicketVisualActionObservation? = null
    while (nowMillis() < deadline) {
      val next = withTimeoutOrNull((deadline - nowMillis()).coerceAtLeast(1L)) { observe() }
        ?.takeIf { it.probeId > before.probeId &&
        it.captureGeneration == initial.captureGeneration }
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
    val current = observation ?: return failed("ticket_action_visual_transition_unproved")
    val restored = ticketViviReauthRestoredTarget(original, current) &&
      current.detailCardAnchor == initial.detailCardAnchor &&
      (!provisionalUnused || ticketVisualDiscoveryDetailAnchor(current) == initial.detailCardAnchor)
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
    if (transitionProved && !reconcile(current)) return failed("ticket_action_navigation_dispatch_uncertain")
    if (restored) return TicketIdleRefreshResult("ticket_action_current_ticket_refreshed", current, true)
    if (current.state in setOf(TicketVisualPhoneState.ACTIVATED_DETAIL,
        TicketVisualPhoneState.UNACTIVATED_DETAIL)) {
      return failed("ticket_action_detail_identity_conflict")
    }
    val target = if (current.state == TicketVisualPhoneState.TICKET_LIST) {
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
    if (step == 3 || !dispatched.add(target.kind)) {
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
