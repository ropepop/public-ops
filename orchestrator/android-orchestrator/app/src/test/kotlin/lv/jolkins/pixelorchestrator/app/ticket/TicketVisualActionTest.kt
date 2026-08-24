package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketVisualActionTest {
  private val json = Json

  @Test
  fun parsesAllSevenV3TargetsWithExactActivationIdentity() {
    TicketVisualActionTarget.entries.forEach { target ->
      val actionId = "action-${target.wireName}"
      val expectedRevision = if (target == TicketVisualActionTarget.REGISTER_CURRENT) "revision-7" else ""
      val payload = json.parseToJsonElement(
        """{"version":3,"actionId":"$actionId","target":"${target.wireName}","source":"button","reason":"test","attemptId":"${if (target.activatesTicket) actionId else ""}","expectedInteractionRevision":"$expectedRevision"}"""
      ).jsonObject
      assertEquals(target, parseTicketVisualActionRequest(payload)?.target)
    }
  }

  @Test
  fun rejectsWrongVersionAttemptAndMissingExactRevision() {
    assertNull(parse("""{"version":2,"actionId":"a","target":"redetect_latest"}"""))
    assertNull(parse("""{"version":3,"actionId":"a","target":"open_latest_and_register","attemptId":"b"}"""))
    assertNull(parse("""{"version":3,"actionId":"a","target":"register_current","attemptId":"a"}"""))
  }

  @Test
  fun switchRequiresNewerUnactivatedProofInsideFifteenMinutes() {
    val base = 1_000_000L
    val ready = TicketVisualSwitchAnchors("activated", base, "unused", base + 1)
    assertTrue(ready.switchAvailable(base + 899_999L, 900_000L))
    assertFalse(ready.switchAvailable(base + 900_001L, 900_000L))
    assertTrue(ready.copy(latestUnactivatedAnchor = "activated").switchAvailable(base + 1, 900_000L))
    assertFalse(ready.copy(latestUnactivatedAtMillis = base).switchAvailable(base + 1, 900_000L))
  }

  @Test
  fun listNavigationUsesRegistrationControlOnlyForUnactivatedTargets() {
    val cardBody = TicketVisualProbeBounds(8, 40, 184, 120)
    val registrationControl = TicketVisualProbeBounds(12, 100, 180, 116)
    val card = TicketVisualCardAnchor(
      anchor = "monthly-pass",
      bounds = cardBody,
      registrationBounds = registrationControl,
      latest = true
    )

    assertEquals(registrationControl, card.navigationBoundsFor(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED))
    assertEquals(registrationControl, card.navigationBoundsFor(TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER))
    assertEquals(registrationControl, card.navigationBoundsFor(TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED))
    assertEquals(cardBody, card.navigationBoundsFor(TicketVisualActionTarget.SHOW_RECENT_ACTIVATED))
    assertNull(card.navigationBoundsFor(TicketVisualActionTarget.REGISTER_CURRENT))
    assertNull(card.navigationBoundsFor(TicketVisualActionTarget.REDETECT_LATEST))
    assertNull(card.copy(registrationBounds = null).navigationBoundsFor(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED))
  }

  @Test
  fun duplicateVisualAnchorsFailClosed() {
    val observation = TicketVisualActionObservation(
      probeId = 2,
      state = TicketVisualPhoneState.TICKET_LIST,
      cards = listOf(
        TicketVisualCardAnchor("same", TicketVisualProbeBounds(0, 0, 10, 10), latest = true),
        TicketVisualCardAnchor("same", TicketVisualProbeBounds(0, 20, 10, 30), latest = true)
      )
    )
    assertNull(observation.latestCard())
    assertNull(observation.cardFor(
      TicketVisualActionTarget.SHOW_RECENT_ACTIVATED,
      TicketVisualSwitchAnchors(recentActivatedAnchor = "same")
    ))
  }

  @Test
  fun proveCurrentIsNonActivatingAndNeverSelectsAListCard() {
    val request = parse(
      """{"version":3,"actionId":"proof-a","target":"prove_current","source":"browser_auto_proof","reason":"stream_epoch","attemptId":""}"""
    )!!
    val card = TicketVisualCardAnchor(
      anchor = "opaque-latest",
      bounds = TicketVisualProbeBounds(8, 40, 184, 120),
      registrationBounds = TicketVisualProbeBounds(12, 100, 180, 116),
      latest = true
    )
    val list = TicketVisualActionObservation(
      probeId = 3,
      state = TicketVisualPhoneState.TICKET_LIST,
      cards = listOf(card)
    )

    assertEquals(TicketVisualActionTarget.PROVE_CURRENT, request.target)
    assertFalse(request.target.activatesTicket)
    assertNull(list.cardFor(request.target, TicketVisualSwitchAnchors()))
    assertNull(card.navigationBoundsFor(request.target))
  }

  @Test
  fun activatedCardSelectionPreservesExactIdentityAcrossMultipleCards() {
    val activated = TicketVisualCardAnchor(
      "activated-exact",
      TicketVisualProbeBounds(0, 20, 10, 30)
    )
    val observation = TicketVisualActionObservation(
      probeId = 3,
      state = TicketVisualPhoneState.TICKET_LIST,
      cards = listOf(
        TicketVisualCardAnchor("older", TicketVisualProbeBounds(0, 0, 10, 10)),
        activated,
        TicketVisualCardAnchor(
          "new-unused",
          TicketVisualProbeBounds(0, 40, 10, 50),
          registrationBounds = TicketVisualProbeBounds(0, 48, 10, 55),
          latest = true
        )
      )
    )

    assertEquals(
      activated,
      observation.cardFor(
        TicketVisualActionTarget.SHOW_RECENT_ACTIVATED,
        TicketVisualSwitchAnchors(recentActivatedAnchor = "activated-exact")
      )
    )
  }

  @Test
  fun controlCodeUsesOnlyTheExactRememberedActivatedCardAfterTheShortSwitchWindow() {
    val unactivated = TicketVisualCardAnchor(
      "latest-current",
      TicketVisualProbeBounds(0, 40, 10, 50),
      registrationBounds = TicketVisualProbeBounds(0, 48, 10, 55),
      latest = true
    )
    val activated = TicketVisualCardAnchor("activated", TicketVisualProbeBounds(0, 0, 10, 10))
    val list = TicketVisualActionObservation(
      probeId = 4,
      state = TicketVisualPhoneState.TICKET_LIST,
      cards = listOf(activated, unactivated)
    )

    assertNull(list.activatedCardForControlCode(TicketVisualSwitchAnchors()))
    assertEquals(
      activated,
      list.activatedCardForControlCode(
        TicketVisualSwitchAnchors(recentActivatedAnchor = "activated")
      )
    )
    assertNull(list.copy(cards = listOf(
      activated,
      activated.copy(anchor = "other"),
      unactivated
    )).activatedCardForControlCode(
      TicketVisualSwitchAnchors(recentActivatedAnchor = "missing")
    ))
    assertNull(list.copy(cards = listOf(
      activated,
      activated.copy(bounds = TicketVisualProbeBounds(20, 0, 30, 10)),
      unactivated
    )).activatedCardForControlCode(
      TicketVisualSwitchAnchors(recentActivatedAnchor = "activated")
    ))

    val detailOnlyAnchor = TicketVisualSwitchAnchors(
      recentActivatedAnchor = "d_detail_only_identity",
      recentActivatedAtMillis = 1L
    )
    assertEquals(unactivated, list.activatedCardForControlCode(detailOnlyAnchor))
    assertNull(list.activatedCardForControlCode(detailOnlyAnchor.copy(recentActivatedAtMillis = 0L)))
    assertNull(list.activatedCardForControlCode(
      TicketVisualSwitchAnchors(
        recentActivatedAnchor = "missing-date-card-anchor",
        recentActivatedAtMillis = 1L
      )
    ))
    assertNull(list.copy(cards = listOf(
      activated,
      unactivated,
      unactivated.copy(anchor = "another-latest")
    )).activatedCardForControlCode(detailOnlyAnchor))
  }

  @Test
  fun freshDetailFramesAllowSmallGeometryDriftButRejectConflictingAnchors() {
    val first = TicketVisualActionObservation(
      probeId = 1,
      state = TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "opaque-a",
      sliderBounds = TicketVisualProbeBounds(10, 20, 180, 42),
      backBounds = TicketVisualProbeBounds(165, 2, 184, 20)
    )
    val smallRasterDrift = first.copy(
      probeId = 2,
      currentAnchor = "opaque-a",
      sliderBounds = TicketVisualProbeBounds(11, 19, 181, 43),
      backBounds = TicketVisualProbeBounds(164, 3, 185, 21)
    )

    assertTrue(ticketVisualObservationsAgree(first, smallRasterDrift))
    assertFalse(ticketVisualObservationsAgree(
      first,
      smallRasterDrift.copy(currentAnchor = "")
    ))
    assertFalse(ticketVisualObservationsAgree(
      first,
      smallRasterDrift.copy(currentAnchor = "opaque-b")
    ))
    assertFalse(ticketVisualObservationsAgree(
      first,
      smallRasterDrift.copy(sliderBounds = TicketVisualProbeBounds(20, 19, 181, 43))
    ))
  }

  @Test
  fun freshActivatedDetailAgreementDoesNotRequireBackGeometryForViewing() {
    val first = TicketVisualActionObservation(
      probeId = 1,
      state = TicketVisualPhoneState.ACTIVATED_DETAIL,
      currentAnchor = "opaque-activated"
    )
    val second = first.copy(probeId = 2)

    assertTrue(ticketVisualObservationsAgree(first, second))
    assertFalse(ticketVisualObservationsAgree(
      first,
      second.copy(state = TicketVisualPhoneState.UNKNOWN)
    ))
  }

  @Test
  fun viviHomeAgreementRequiresTheSameTicketsTabGeometry() {
    val first = TicketVisualActionObservation(
      probeId = 1,
      state = TicketVisualPhoneState.VIVI_HOME,
      ticketsTabBounds = TicketVisualProbeBounds(46, 254, 82, 283)
    )
    val settled = first.copy(
      probeId = 2,
      ticketsTabBounds = TicketVisualProbeBounds(45, 255, 83, 282)
    )

    assertTrue(ticketVisualObservationsAgree(first, settled))
    assertFalse(ticketVisualObservationsAgree(
      first,
      settled.copy(ticketsTabBounds = TicketVisualProbeBounds(55, 255, 90, 282))
    ))
    assertFalse(ticketVisualObservationsAgree(first, settled.copy(ticketsTabBounds = null)))
  }

  @Test
  fun emptySingleUseTicketsAgreementRequiresTheSameTimeTabGeometry() {
    val bounds = TicketVisualProbeBounds(114, 22, 164, 33)
    val first = TicketVisualActionObservation(
      probeId = 1,
      state = TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      timeTicketsTabBounds = bounds
    )
    val settled = first.copy(
      probeId = 2,
      timeTicketsTabBounds = TicketVisualProbeBounds(113, 23, 165, 32)
    )

    assertTrue(ticketVisualObservationsAgree(first, settled))
    assertFalse(ticketVisualObservationsAgree(
      first,
      settled.copy(timeTicketsTabBounds = TicketVisualProbeBounds(102, 23, 153, 32))
    ))
    assertFalse(ticketVisualObservationsAgree(first, settled.copy(timeTicketsTabBounds = null)))
  }

  @Test
  fun emptySingleUseTicketsShellAllowsOnlyNavigationTargetsToUseTheTimeTab() {
    val bounds = TicketVisualProbeBounds(114, 22, 164, 33)
    val observation = TicketVisualActionObservation(
      probeId = 1,
      state = TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      timeTicketsTabBounds = bounds
    )
    val allowed = setOf(
      TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
      TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER,
      TicketVisualActionTarget.SHOW_RECENT_ACTIVATED,
      TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED,
      TicketVisualActionTarget.REDETECT_LATEST
    )

    TicketVisualActionTarget.entries.forEach { target ->
      assertEquals(
        if (target in allowed) bounds else null,
        observation.timeTicketsNavigationBoundsFor(target)
      )
    }
    assertNull(observation.copy(state = TicketVisualPhoneState.UNKNOWN)
      .timeTicketsNavigationBoundsFor(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED))
  }

  @Test
  fun ticketListAgreementRequiresTheSameAnchorsLatestChoiceAndGeometry() {
    val card = TicketVisualCardAnchor(
      anchor = "opaque-latest",
      bounds = TicketVisualProbeBounds(8, 40, 184, 120),
      registrationBounds = TicketVisualProbeBounds(12, 100, 180, 116),
      latest = true
    )
    val first = TicketVisualActionObservation(1, TicketVisualPhoneState.TICKET_LIST, cards = listOf(card))
    val second = TicketVisualActionObservation(
      2,
      TicketVisualPhoneState.TICKET_LIST,
      cards = listOf(card.copy(
        bounds = TicketVisualProbeBounds(9, 39, 185, 121),
        registrationBounds = TicketVisualProbeBounds(11, 101, 181, 117)
      ))
    )

    assertTrue(ticketVisualObservationsAgree(first, second))
    assertFalse(ticketVisualObservationsAgree(first, second.copy(cards = emptyList())))
    assertFalse(ticketVisualObservationsAgree(
      first,
      second.copy(cards = listOf(second.cards.single().copy(anchor = "different")))
    ))
  }

  @Test
  fun redetectionAcceptsStableOpaqueIdentityWhileListGeometrySettles() {
    val latest = TicketVisualCardAnchor(
      anchor = "opaque-latest",
      bounds = TicketVisualProbeBounds(8, 40, 184, 120),
      registrationBounds = TicketVisualProbeBounds(12, 100, 180, 116),
      latest = true
    )
    val older = TicketVisualCardAnchor(
      anchor = "opaque-older",
      bounds = TicketVisualProbeBounds(8, 150, 184, 230),
      registrationBounds = null,
      latest = false
    )
    val first = TicketVisualActionObservation(
      1,
      TicketVisualPhoneState.TICKET_LIST,
      cards = listOf(latest, older)
    )
    val settled = TicketVisualActionObservation(
      2,
      TicketVisualPhoneState.TICKET_LIST,
      cards = listOf(
        older.copy(bounds = TicketVisualProbeBounds(8, 143, 184, 223)),
        latest.copy(
          bounds = TicketVisualProbeBounds(8, 33, 184, 113),
          registrationBounds = TicketVisualProbeBounds(12, 93, 180, 109)
        )
      )
    )

    assertFalse(ticketVisualObservationsAgree(first, settled))
    assertTrue(ticketVisualRedetectionObservationsAgree(first, settled))
    assertFalse(ticketVisualRedetectionObservationsAgree(
      first,
      settled.copy(cards = settled.cards.map {
        if (it.anchor == "opaque-latest") it.copy(anchor = "conflict") else it
      })
    ))
    assertFalse(ticketVisualRedetectionObservationsAgree(
      first,
      settled.copy(cards = settled.cards + settled.cards.first())
    ))
    assertFalse(ticketVisualRedetectionObservationsAgree(
      first,
      settled.copy(cards = settled.cards.map {
        if (it.anchor == "opaque-latest") it.copy(registrationBounds = null) else it
      })
    ))
  }

  @Test
  fun registrationProofCannotAuthorizeAVisuallyDifferentTicket() {
    val proof = TicketRegistrationProof(
      status = "unactivated_ready",
      reason = "test",
      interactionRevision = "revision",
      streamEpoch = 1,
      frameSequence = 2,
      phoneDisplayWidth = 1080,
      phoneDisplayHeight = 2400,
      ticketAnchor = "card-a",
      detailAnchor = "detail-a"
    )
    assertTrue(ticketRegistrationProofMatchesVisualAnchor(proof, "card-a"))
    assertFalse(ticketRegistrationProofMatchesVisualAnchor(proof, "card-b"))
    assertTrue(ticketRegistrationProofMatchesVisualDetail(proof, "detail-a"))
    assertFalse(ticketRegistrationProofMatchesVisualDetail(proof, ""))
    assertFalse(ticketRegistrationProofMatchesVisualDetail(proof, "detail-b"))
    assertFalse(ticketRegistrationProofMatchesVisualDetail(proof.copy(ticketAnchor = ""), "detail-a"))
  }

  @Test
  fun delayedRegisterKeepsTheCardAnchorSeparateFromTheDetailSignature() {
    val detail = TicketVisualActionObservation(
      probeId = 2,
      state = TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "d_detail_signature"
    )
    val proof = TicketRegistrationProof(
      status = "unactivated_ready",
      reason = "test",
      interactionRevision = "revision",
      streamEpoch = 7,
      frameSequence = 10,
      phoneDisplayWidth = 1080,
      phoneDisplayHeight = 2400,
      ticketAnchor = "card-a",
      detailAnchor = "d_detail_signature"
    )

    assertEquals("card-a", ticketVisualProvenTicketAnchor(detail, proof))
    assertEquals("d_detail_signature", ticketVisualProvenTicketAnchor(detail, null))
  }

  @Test
  fun registerCurrentRequiresTheSameFreshDetailIdentityAndUsesFreshGeometry() {
    val request = parse(
      """{"version":3,"actionId":"a","target":"register_current","source":"test","reason":"test","attemptId":"a","expectedInteractionRevision":"revision"}"""
    )!!
    val proof = TicketRegistrationProof(
      status = "unactivated_ready",
      reason = "test",
      interactionRevision = "revision",
      streamEpoch = 7,
      frameSequence = 10,
      phoneDisplayWidth = 1080,
      phoneDisplayHeight = 2400,
      provedAtUptimeMillis = 1_000,
      ticketAnchor = "card-a",
      detailAnchor = "detail-a"
      // Prior geometry is intentionally absent. The fresh observation owns gesture geometry.
    )
    val currentDetail = TicketVisualActionObservation(
      probeId = 11,
      state = TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "detail-a",
      sliderBounds = TicketVisualProbeBounds(10, 20, 180, 42)
    )

    assertEquals(
      proof,
      ticketRegistrationProofForCurrentVisualAction(
        proof,
        request,
        currentDetail,
        currentStreamEpoch = 7,
        currentFrameSequence = 12
      )
    )
    assertNull(ticketRegistrationProofForCurrentVisualAction(
      proof,
      request,
      currentDetail.copy(currentAnchor = "different-detail"),
      7,
      12
    ))
    assertNull(ticketRegistrationProofForCurrentVisualAction(
      proof,
      request,
      currentDetail.copy(currentAnchor = ""),
      7,
      12
    ))
    // The old proof contributes only the exact durable revision and opaque ticket identity.
    // A fresh two-frame detail observation and a new encoded watermark provide action-time
    // freshness, so an otherwise idle open view must not make the Register button fail.
    val idleIdentityProof = proof.copy(provedAtUptimeMillis = 1)
    assertEquals(idleIdentityProof, ticketRegistrationProofForCurrentVisualAction(
      idleIdentityProof,
      request,
      currentDetail,
      7,
      12
    ))
    assertNull(ticketRegistrationProofForCurrentVisualAction(
      proof.copy(streamEpoch = 0, frameSequence = 0),
      request,
      currentDetail,
      7,
      12
    ))
  }

  @Test
  fun exactCardSelectionCarriesItsOpaqueIdentityIntoTheTypedDetailView() {
    val detail = TicketVisualActionObservation(
      probeId = 8,
      state = TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "detail-date",
      sliderBounds = TicketVisualProbeBounds(10, 20, 180, 42)
    )
    val selected = ticketVisualObservationAfterCardSelection(detail, "card-date")
    assertEquals("card-date", selected.currentAnchor)
    assertEquals(detail.sliderBounds, selected.sliderBounds)
    assertEquals("detail-date", detail.currentAnchor)
    assertEquals(detail, ticketVisualObservationAfterCardSelection(detail, ""))
    assertEquals(
      "",
      ticketVisualObservationAfterCardSelection(
        TicketVisualActionObservation(9, TicketVisualPhoneState.TICKET_LIST),
        "card-date"
      ).currentAnchor
    )
  }

  @Test
  fun terminalFailureKeepsTheSelectedCardIdentityForReconciliation() {
    val prior = TicketVisualActionJournalState(
      actionId = "a",
      target = "open_latest_unactivated",
      phase = "navigation_reconciled",
      intendedAnchor = "selected-card"
    )
    val conflictingDetail = TicketVisualActionObservation(
      probeId = 10,
      state = TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "unrelated-detail-date"
    )
    assertEquals(
      "selected-card",
      ticketVisualTerminalIntendedAnchor(prior, conflictingDetail)
    )
    assertEquals(
      "unrelated-detail-date",
      ticketVisualTerminalIntendedAnchor(prior.copy(intendedAnchor = ""), conflictingDetail)
    )
  }

  @Test
  fun restartJournalOnlyAcceptsExactPostTapVisualReconciliation() {
    val request = parse(
      """{"version":3,"actionId":"a","target":"open_latest_unactivated","source":"test","reason":"test","attemptId":""}"""
    )!!
    val journal = TicketVisualActionJournalState(
      actionId = "a",
      target = "open_latest_unactivated",
      phase = "navigation_dispatched",
      intendedAnchor = "anchor-a",
      navigationFromState = "ticket_list",
      navigationToState = "unactivated_detail",
      navigationAnchor = "anchor-a"
    )
    val matching = TicketVisualActionObservation(2, TicketVisualPhoneState.UNACTIVATED_DETAIL, "detail-a")
    assertTrue(ticketVisualJournalReconciled(journal, request, matching))
    // The unique persisted list tap is the causal card identity. A separate non-empty salted
    // detail identity proves that a real detail was reached without being mistaken for the card
    // anchor itself; it is retained separately before the executor rebinds the card identity.
    assertFalse(ticketVisualJournalReconciled(journal, request, matching.copy(currentAnchor = "")))
    assertTrue(ticketVisualJournalReconciled(journal, request, matching.copy(currentAnchor = "detail-b")))
    assertFalse(ticketVisualJournalReconciled(journal.copy(actionId = "other"), request, matching))
  }

  @Test
  fun restartJournalReconcilesDetailToListWithoutInventingAnAnchor() {
    val request = parse(
      """{"version":3,"actionId":"a","target":"open_latest_unactivated","source":"test","reason":"test","attemptId":""}"""
    )!!
    val journal = TicketVisualActionJournalState(
      actionId = "a",
      target = "open_latest_unactivated",
      phase = "navigation_dispatched",
      navigationFromState = "activated_detail",
      navigationToState = "ticket_list",
      navigationAnchor = ""
    )
    assertTrue(ticketVisualJournalReconciled(
      journal,
      request,
      TicketVisualActionObservation(3, TicketVisualPhoneState.TICKET_LIST)
    ))
    assertFalse(ticketVisualJournalReconciled(
      journal,
      request,
      TicketVisualActionObservation(4, TicketVisualPhoneState.UNACTIVATED_DETAIL)
    ))
  }

  @Test
  fun restartJournalReconcilesTheOneHomeToTicketsTabTap() {
    val request = parse(
      """{"version":3,"actionId":"a","target":"open_latest_unactivated","source":"test","reason":"test","attemptId":""}"""
    )!!
    val journal = TicketVisualActionJournalState(
      actionId = "a",
      target = "open_latest_unactivated",
      phase = "navigation_dispatched",
      navigationFromState = "vivi_home",
      navigationToState = "ticket_list"
    )

    assertTrue(ticketVisualJournalReconciled(
      journal,
      request,
      TicketVisualActionObservation(3, TicketVisualPhoneState.TICKET_LIST)
    ))
    assertTrue(ticketVisualJournalReconciled(
      journal,
      request,
      TicketVisualActionObservation(4, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY)
    ))
    assertFalse(ticketVisualJournalReconciled(
      journal,
      request,
      TicketVisualActionObservation(5, TicketVisualPhoneState.VIVI_HOME)
    ))
  }

  @Test
  fun restartJournalRequiresARealTicketListAfterTheTimeTabTap() {
    val request = parse(
      """{"version":3,"actionId":"a","target":"open_latest_unactivated","source":"test","reason":"test","attemptId":""}"""
    )!!
    val journal = TicketVisualActionJournalState(
      actionId = "a",
      target = "open_latest_unactivated",
      phase = "navigation_dispatched",
      navigationFromState = "tickets_single_use_empty",
      navigationToState = "ticket_list"
    )

    assertTrue(ticketVisualJournalReconciled(
      journal,
      request,
      TicketVisualActionObservation(3, TicketVisualPhoneState.TICKET_LIST)
    ))
    assertFalse(ticketVisualJournalReconciled(
      journal,
      request,
      TicketVisualActionObservation(4, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY)
    ))
  }

  @Test
  fun captureRecoveryBudgetIsOneShotAndRequiresStarvationOrGenerationChange() {
    val budget = TicketVisualCaptureRecoveryBudget()
    assertFalse(budget.consumeIfCaptureWasInterrupted(5, 5, 2, 2, completedProbeSeen = true))
    assertFalse(budget.consumed)
    assertTrue(budget.consumeIfCaptureWasInterrupted(5, 6, 2, 2, completedProbeSeen = true))
    assertTrue(budget.consumed)
    assertFalse(budget.consumeIfCaptureWasInterrupted(6, 6, 2, 3, completedProbeSeen = true))

    val starved = TicketVisualCaptureRecoveryBudget()
    assertTrue(starved.consumeIfCaptureWasInterrupted(5, 5, 2, 2, completedProbeSeen = false))
  }

  @Test
  fun terminalAckLossRestartReturnsRetainedOutcomeWithoutRedispatchState() {
    val request = parse(
      """{"version":3,"actionId":"a","target":"open_latest_and_register","source":"test","reason":"test","attemptId":"a"}"""
    )!!
    val retained = TicketVisualActionJournalState(
      actionId = "a",
      target = "open_latest_and_register",
      phase = "terminal",
      intendedAnchor = "opaque-anchor",
      streamEpoch = 9,
      frameSequence = 12,
      terminalStatus = "succeeded",
      terminalReason = "ticket_action_registered",
      terminalView = "activated_current",
      interactionRevision = "revision",
      activationRevision = "activation",
      activationAttemptId = "a",
      completedAt = "2026-08-24T00:00:00Z",
      terminalOk = true,
      switchAvailable = true,
      switchExpiresAt = "2026-08-24T00:15:00Z"
    )
    val replay = retainedTicketVisualTerminalSnapshot(retained, request, 9, 12)!!
    assertTrue(replay.terminal)
    assertTrue(replay.ok)
    assertEquals("activation", replay.activationRevision)
    assertTrue(replay.switchAvailable)
    assertEquals("2026-08-24T00:15:00Z", replay.switchExpiresAt)
    assertFalse(retained.navigationDispatchUncertain)
  }

  @Test
  fun restartBetweenTerminalAndGeometryReducerRetainsSafeSliderRegionWithoutRedispatch() {
    val request = parse(
      """{"version":3,"actionId":"proof-a","target":"prove_current","source":"browser_auto_proof","reason":"stream_epoch","attemptId":""}"""
    )!!
    val retained = TicketVisualActionJournalState(
      actionId = "proof-a",
      target = "prove_current",
      phase = "terminal",
      streamEpoch = 9,
      frameSequence = 12,
      terminalStatus = "succeeded",
      terminalReason = "ticket_action_current_unactivated_proved",
      terminalView = "latest_unactivated",
      completedAt = "2026-08-24T00:00:00Z",
      terminalOk = true,
      sliderLeftBasisPoints = 900,
      sliderTopBasisPoints = 5_000,
      sliderRightBasisPoints = 9_100,
      sliderBottomBasisPoints = 6_100
    )

    val replay = retainedTicketVisualTerminalSnapshot(retained, request, 10, 20)!!

    assertTrue(replay.ok)
    assertEquals("proof-a", replay.sliderRegion?.proofActionId)
    assertEquals(9L, replay.sliderRegion?.streamEpoch)
    assertEquals(12L, replay.sliderRegion?.frameSequence)
    assertEquals(900, replay.sliderRegion?.leftBasisPoints)
    assertEquals(6_100, replay.sliderRegion?.bottomBasisPoints)
    assertFalse(retained.navigationDispatchUncertain)
  }

  @Test
  fun retainedSliderRegionFailsClosedForWrongViewTargetOrBounds() {
    val request = parse(
      """{"version":3,"actionId":"proof-a","target":"prove_current","source":"browser_auto_proof","reason":"stream_epoch","attemptId":""}"""
    )!!
    val valid = TicketVisualActionJournalState(
      actionId = "proof-a",
      target = "prove_current",
      phase = "terminal",
      streamEpoch = 9,
      frameSequence = 12,
      terminalStatus = "succeeded",
      terminalReason = "ticket_action_current_unactivated_proved",
      terminalView = "latest_unactivated",
      terminalOk = true,
      sliderLeftBasisPoints = 900,
      sliderTopBasisPoints = 5_000,
      sliderRightBasisPoints = 9_100,
      sliderBottomBasisPoints = 6_100
    )

    assertNull(retainedTicketVisualTerminalSnapshot(
      valid.copy(sliderRightBasisPoints = 900),
      request,
      9,
      12
    )?.sliderRegion)
    assertNull(retainedTicketVisualTerminalSnapshot(
      valid.copy(terminalView = "recent_activated"),
      request,
      9,
      12
    )?.sliderRegion)
  }

  @Test
  fun retainedSuccessWithoutAnEncodedFrameWatermarkFailsClosed() {
    val request = parse(
      """{"version":3,"actionId":"a","target":"open_latest_unactivated","source":"test","reason":"test","attemptId":""}"""
    )!!
    val retained = TicketVisualActionJournalState(
      actionId = "a",
      target = "open_latest_unactivated",
      phase = "terminal",
      terminalStatus = "succeeded",
      terminalReason = "ticket_action_target_visible",
      terminalOk = true,
      switchAvailable = true,
      switchExpiresAt = "2026-08-24T00:15:00Z"
    )

    val replay = retainedTicketVisualTerminalSnapshot(retained, request, 14, 0)!!

    assertFalse(replay.ok)
    assertEquals("needs_attention", replay.status)
    assertEquals("ticket_action_frame_watermark_unproved", replay.reason)
    assertEquals(0, replay.frameSequence)
    assertFalse(replay.switchAvailable)
    assertEquals("", replay.switchExpiresAt)
  }

  @Test
  fun provenCheckpointDoesNotReplaceActivatedAnchorFromDifferentCurrentTicket() {
    val original = TicketVisualSwitchAnchors(
      recentActivatedAnchor = "activated-original",
      recentActivatedAtMillis = 100
    )
    val differentUnused = TicketVisualActionObservation(
      probeId = 4,
      state = TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "unused-different"
    )
    assertFalse(ticketVisualCheckpointMatchesActivatedAnchor(differentUnused, original))
    assertEquals("activated-original", original.recentActivatedAnchor)
    assertTrue(ticketVisualCheckpointMatchesActivatedAnchor(
      differentUnused.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL, currentAnchor = "activated-original"),
      original
    ))
  }

  private fun parse(value: String) = parseTicketVisualActionRequest(json.parseToJsonElement(value).jsonObject)
}
