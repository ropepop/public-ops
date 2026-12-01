package lv.jolkins.pixelorchestrator.app.ticket

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

internal data class TicketVisualRenewalPair(
  val first: TicketVisualActionObservation,
  val last: TicketVisualActionObservation
)

internal enum class TicketVisualRenewalTap(val destination: TicketVisualPhoneState) {
  CLOSE_DETAIL(TicketVisualPhoneState.TICKET_LIST),
  OPEN_REGISTRATION(TicketVisualPhoneState.UNACTIVATED_DETAIL)
}

internal fun ticketVisualRenewalDay(): Long = LocalDate.now(ZoneId.of("Europe/Riga")).toEpochDay()

private fun TicketVisualRenewalPair.agreesAfter(previous: TicketVisualRenewalPair?): Boolean =
  first.probeId > 0 && last.probeId > first.probeId && first.captureStartUs > 0 &&
    last.captureStartUs - first.captureStartUs >= 1_000_000L &&
    first.captureGeneration > 0 && last.captureGeneration == first.captureGeneration &&
    (previous == null || first.captureStartUs > previous.last.captureStartUs &&
      first.captureGeneration == previous.last.captureGeneration) &&
    ticketVisualObservationsAgree(first, last)

private fun TicketVisualRenewalPair.detail(
  state: TicketVisualPhoneState, binding: TicketVisualRenewalBinding, day: Long, expectedAnchor: String? = null
): Boolean = listOf(first, last).all {
  it.state == state && it.detailCardAnchor == binding.activatedCardAnchor &&
    (expectedAnchor == null || it.currentAnchor == expectedAnchor) &&
    it.detailValidityCurrent == true && it.detailValidityDay == day && !it.detailPastEnd &&
    ticketViviReauthTerminalReadyObservation(it) &&
    (it.sliderBounds != null) == (state == TicketVisualPhoneState.UNACTIVATED_DETAIL)
}

/** The wide entry opens the slider. ViVi can remove the badge while leaving that entry usable. */
internal fun ticketVisualRegistrationEntry(
  pair: TicketVisualRenewalPair, binding: TicketVisualRenewalBinding, day: Long
): TicketVisualProbeBounds? {
  if (pair.first.state != TicketVisualPhoneState.TICKET_LIST || pair.last.state != TicketVisualPhoneState.TICKET_LIST ||
    pair.first.provedListTab() == null || pair.first.provedListTab() != pair.last.provedListTab()) return null
  fun entry(observation: TicketVisualActionObservation): TicketVisualCardAnchor? {
    val card = if (observation.cards.any { it.activatedDetailBounds != null }) {
      observation.uniqueActivatedDetailCard()
    } else {
      observation.latestRegistrationCard()?.takeIf { remaining ->
        observation.listOpenerClip == null && observation.discoveryBounds == remaining.registrationBounds &&
          observation.cards.all { it === remaining || it.validityDay == day && it.validityCurrent == false && it.pastEnd }
      }
    }
    val opener = observation.uniqueYellowOpener(card) ?: return null
    return card?.takeIf {
      it.anchor == binding.datedCardKey && it.validityCurrent == true && it.validityDay == day && !it.pastEnd &&
        (it.activatedDetailBounds == null || opener.top >= it.activatedDetailBounds.bottom)
    }
  }
  val first = entry(pair.first) ?: return null
  val last = entry(pair.last) ?: return null
  return last.registrationBounds?.takeIf {
    first.bounds == last.bounds && first.registrationBounds == it && first.activatedDetailBounds == last.activatedDetailBounds
  }
}

internal fun ticketPreparationMayReserve(journal: TicketVisualActionJournalState, request: TicketVisualActionRequest,
  step: TicketVisualRenewalTap, key: String): Boolean {
  if (journal == TicketVisualActionJournalState()) return true
  return step == TicketVisualRenewalTap.OPEN_REGISTRATION && journal.phase == "navigation_reconciled" &&
    journal.actionId == request.actionId && journal.target == request.target.wireName && journal.flow == request.flow &&
    journal.commandId == request.commandId && journal.commandRevision == request.commandRevision &&
    journal.refreshActivationAttemptId == request.refreshActivationAttemptId && journal.refreshActivationRevision == request.refreshActivationRevision &&
    journal.navigationFromState in setOf(TicketVisualPhoneState.ACTIVATED_DETAIL.wireName, TicketVisualPhoneState.UNACTIVATED_DETAIL.wireName) &&
    journal.navigationToState == TicketVisualPhoneState.TICKET_LIST.wireName && journal.navigationAnchor.isEmpty() &&
    journal.intendedAnchor == key
}

internal fun TicketVisualActionRequest.waitingForPreparationFinalization() = TicketVisualActionSnapshot(
  actionId = actionId, target = target.wireName, status = "pending", phase = "waiting_for_terminal_finalization",
  reason = "ticket_action_v3_terminal_finalization_pending"
)

/** Redelivery is decided from durable state before acquiring a lease, claiming or tapping. */
internal suspend fun runOrReplayTicketPreparation(request: TicketVisualActionRequest,
  journal: TicketVisualActionJournalState, ticket: String, backend: String, busy: Boolean,
  execute: suspend () -> TicketVisualActionSnapshot): TicketVisualActionSnapshot {
  if (busy || journal.blocksRedelivery(request, ticket, backend)) return request.waitingForPreparationFinalization()
  return retainedTicketVisualTerminalSnapshot(journal, request, 0L, 0L) ?: execute()
}

/** One claim and at most two taps. A fresh list left by a previous close needs only the opener. */
internal suspend fun prepareRegistrationView(
  request: TicketVisualActionRequest, binding: TicketVisualRenewalBinding, previouslyPrepared: Boolean,
  observe: suspend (minimumCaptureStartUs: Long, accept: (TicketVisualActionObservation) -> Boolean) -> TicketVisualRenewalPair?,
  claim: suspend () -> Boolean,
  sliderUsable: (TicketVisualProbeBounds) -> Boolean,
  tapOnce: suspend (TicketVisualRenewalPair, TicketVisualRenewalTap) -> Boolean?,
  reconcile: suspend (TicketVisualRenewalPair, TicketVisualRenewalTap) -> Boolean,
  stillOwner: () -> Boolean
): TicketVisualActionSnapshot {
  fun failed(reason: String, status: String = "failed") = TicketVisualActionSnapshot(actionId = request.actionId,
    target = request.target.wireName, status = status, phase = status, reason = reason,
    completedAt = Instant.now().toString(), terminal = true)
  fun deferred() = failed("activation_refresh_deferred")
  fun ambiguous() = failed("ticket_action_visual_target_ambiguous")
  fun transitionUnproved() = failed("ticket_action_visual_transition_unproved", "needs_attention")
  // Navigation may initially leave the predecessor on screen or draw the next
  // detail before its dates and slider settle. Wait inside the same observation
  // deadline. A different recognized surface or key is returned for rejection.
  suspend fun read(previous: TicketVisualRenewalPair?, destination: TicketVisualPhoneState? = null) =
    observe(previous?.last?.captureStartUs ?: 0L) { seen ->
      when {
        destination != null && seen.state != destination -> seen.state != previous?.last?.state
        seen.state !in setOf(TicketVisualPhoneState.ACTIVATED_DETAIL, TicketVisualPhoneState.UNACTIVATED_DETAIL) -> true
        seen.detailCardAnchor.isNotBlank() && seen.detailCardAnchor != binding.activatedCardAnchor -> true
        else -> seen.detailCardAnchor.isNotBlank() && seen.detailValidityCurrent != null &&
          ticketViviReauthTerminalReadyObservation(seen) && (seen.sliderBounds?.let(sliderUsable) != false)
      }
    }?.takeIf { it.agreesAfter(previous) && stillOwner() }
  suspend fun tap(pair: TicketVisualRenewalPair, kind: TicketVisualRenewalTap): TicketVisualActionSnapshot? =
    if (!stillOwner()) deferred() else when (tapOnce(pair, kind)) {
      null -> failed("ticket_action_navigation_journal_unproved")
      false -> failed("ticket_action_navigation_dispatch_uncertain", "needs_attention")
      true -> null
    }

  val day = ticketVisualRenewalDay()
  val initial = read(null) ?: return deferred()
  val startsOnList = initial.last.state == TicketVisualPhoneState.TICKET_LIST
  val parked = previouslyPrepared && initial.last.state == TicketVisualPhoneState.UNACTIVATED_DETAIL
  val startingDetail = if (parked) TicketVisualPhoneState.UNACTIVATED_DETAIL else TicketVisualPhoneState.ACTIVATED_DETAIL
  // The detail signature is comparable within this capture episode, including after the round trip.
  val parkedAnchor = initial.last.currentAnchor.takeIf { parked }
  if (startsOnList) {
    if (ticketVisualRegistrationEntry(initial, binding, day) == null) return ambiguous()
  } else if (!initial.detail(startingDetail, binding, day)) {
    return failed("ticket_action_selected_anchor_unproved")
  }
  if (!stillOwner() || !claim()) return deferred()
  val confirmed = read(initial) ?: return deferred()
  val list = if (startsOnList) confirmed else {
    if (!confirmed.detail(startingDetail, binding, day, parkedAnchor)) return failed("ticket_action_selected_anchor_unproved")
    tap(confirmed, TicketVisualRenewalTap.CLOSE_DETAIL)?.let { return it }
    val closed = read(confirmed, TicketVisualPhoneState.TICKET_LIST) ?: return transitionUnproved()
    if (closed.last.state != TicketVisualPhoneState.TICKET_LIST ||
      !reconcile(closed, TicketVisualRenewalTap.CLOSE_DETAIL)) return transitionUnproved()
    closed
  }
  if (ticketVisualRegistrationEntry(list, binding, day) == null) return ambiguous()
  tap(list, TicketVisualRenewalTap.OPEN_REGISTRATION)?.let { return it }
  val ready = read(list, TicketVisualPhoneState.UNACTIVATED_DETAIL) ?: return transitionUnproved()
  if (!ready.detail(TicketVisualPhoneState.UNACTIVATED_DETAIL, binding, day, parkedAnchor) ||
    !listOf(ready.first, ready.last).all { it.sliderBounds?.let(sliderUsable) == true } ||
    !reconcile(ready, TicketVisualRenewalTap.OPEN_REGISTRATION) || !stillOwner()) return transitionUnproved()
  return TicketVisualActionSnapshot(actionId = request.actionId, target = request.target.wireName,
    status = "succeeded", phase = "registration_ready", currentView = TicketVisualActionView.UNACTIVATED_DETAIL,
    reason = "ticket_action_registration_ready", completedAt = Instant.now().toString(), terminal = true, ok = true,
    semanticProof = true, registrationListObservation = list.last.captureStartUs / 1_000L,
    registrationReadyObservation = ready.last.captureStartUs / 1_000L, proofObservation = ready.last)
}
