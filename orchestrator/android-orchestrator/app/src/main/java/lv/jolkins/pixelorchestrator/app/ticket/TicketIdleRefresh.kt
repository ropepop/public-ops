package lv.jolkins.pixelorchestrator.app.ticket

/** A previously proved list-to-detail association, valid only while the detail signature matches. */
internal data class TicketVisualCardIdentity(val stableDetailAnchor: String, val cardAnchor: String)

/** Called only after the existing gesture owner proves activation of this unchanged ticket. */
internal fun ticketVisualCardIdentityAfterActivation(
  before: TicketVisualActionObservation,
  after: TicketVisualActionObservation,
  identity: TicketVisualCardIdentity?
): TicketVisualCardIdentity? = identity?.takeIf {
  before.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
    before.stableDetailAnchor.isNotBlank() && before.stableDetailAnchor == it.stableDetailAnchor &&
    after.state == TicketVisualPhoneState.ACTIVATED_DETAIL && after.stableDetailAnchor.isNotBlank() &&
    after.captureGeneration == before.captureGeneration
}?.copy(stableDetailAnchor = after.stableDetailAnchor)

internal fun ticketIdleRefreshCard(
  original: TicketVisualActionObservation,
  list: TicketVisualActionObservation,
  identity: TicketVisualCardIdentity?
): TicketVisualCardAnchor? {
  if (list.state != TicketVisualPhoneState.TICKET_LIST) return null
  val eligible = list.cards.filter {
    it.anchor.isNotBlank() && when (original.state) {
      TicketVisualPhoneState.UNACTIVATED_DETAIL -> it.registrationBounds != null
      TicketVisualPhoneState.ACTIVATED_DETAIL -> it.activatedDetailBounds != null
      else -> false
    }
  }
  val exact = identity?.takeIf { it.stableDetailAnchor.isNotBlank() &&
    it.stableDetailAnchor == original.stableDetailAnchor } ?: return null
  // A lone remaining card may be a replacement for an expired ticket. Never infer identity.
  return eligible.singleOrNull { it.anchor == exact.cardAnchor }
}

internal data class TicketIdleRefreshResult(
  val reason: String,
  val observation: TicketVisualActionObservation? = null,
  val ok: Boolean = false
)

/** Two bounded navigation attempts. A persisted dispatch is never resumed after process restart. */
internal suspend fun refreshCurrentTicket(
  initial: TicketVisualActionObservation,
  retainedDispatch: Boolean,
  identity: TicketVisualCardIdentity?,
  begin: suspend () -> Boolean,
  dispatch: suspend (TicketVisualActionObservation, TicketVisualProbeBounds, String) -> Boolean,
  observe: suspend () -> TicketVisualActionObservation?,
  prepare: suspend (TicketVisualActionObservation, TicketVisualProbeBounds, String) -> Boolean = { _, _, _ -> true }
): TicketIdleRefreshResult {
  fun failed(reason: String) = TicketIdleRefreshResult(reason)
  if (retainedDispatch) return failed("ticket_action_navigation_dispatch_uncertain")
  val original = ticketViviReauthReturnTarget(initial)
    ?: return failed("ticket_action_detail_identity_unproved")
  if (identity == null || initial.stableDetailAnchor.isBlank() ||
    identity.stableDetailAnchor != initial.stableDetailAnchor || identity.cardAnchor.isBlank()) {
    return failed("ticket_action_detail_identity_unproved")
  }
  if (!prepare(initial, requireNotNull(initial.backBounds), "")) {
    return failed("ticket_action_idle_refresh_unavailable")
  }
  if (!begin()) return failed("ticket_action_idle_refresh_cancelled")
  if (!dispatch(initial, requireNotNull(initial.backBounds), "")) {
    return failed("ticket_action_navigation_dispatch_uncertain")
  }
  val list = observe()?.takeIf { it.probeId > initial.probeId &&
    it.captureGeneration == initial.captureGeneration }
    ?: return failed("ticket_action_visual_transition_unproved")
  val card = ticketIdleRefreshCard(initial, list, identity)
    ?: return failed("ticket_action_visual_target_ambiguous")
  val bounds = if (original.state == TicketVisualPhoneState.ACTIVATED_DETAIL) {
    card.activatedDetailBounds
  } else card.registrationBounds
  // The first dispatch owns safe completion even if a viewer returned. The input owner still
  // independently rejects touch, stale geometry, lost foreground, or a changed capture source.
  if (!prepare(list, requireNotNull(bounds), card.anchor) || !dispatch(list, bounds, card.anchor)) {
    return failed("ticket_action_navigation_dispatch_uncertain")
  }
  val restored = observe()?.takeIf { it.probeId > list.probeId &&
    it.captureGeneration == initial.captureGeneration && it.stableDetailAnchor == initial.stableDetailAnchor &&
    ticketViviReauthRestoredTarget(original, it) }
    ?: return failed("ticket_action_detail_identity_conflict")
  return TicketIdleRefreshResult("ticket_action_current_ticket_refreshed", restored, true)
}
