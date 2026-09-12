package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.*
import org.junit.Test

class TicketIdleRefreshTest {
  private val close = TicketVisualProbeBounds(170, 4, 187, 20)
  private val unused = TicketVisualProbeBounds(10, 100, 180, 130)
  private val activated = TicketVisualProbeBounds(145, 75, 185, 95)
  private val anchor = "d_" + "a".repeat(28)
  private fun detail(active: Boolean = false, id: Long = 1) = TicketVisualActionObservation(
    id, if (active) TicketVisualPhoneState.ACTIVATED_DETAIL else TicketVisualPhoneState.UNACTIVATED_DETAIL,
    currentAnchor = anchor, sliderBounds = unused.takeUnless { active }, backBounds = close,
    captureGeneration = 2, detailCardAnchor = "original"
  )
  private fun card(id: String = "original", latest: Boolean = false) = TicketVisualCardAnchor(
    id, TicketVisualProbeBounds(8, 50, 185, 140), unused, activated, latest
  )
  private fun list(vararg cards: TicketVisualCardAnchor) = TicketVisualActionObservation(
    2, TicketVisualPhoneState.TICKET_LIST, cards = cards.toList(), captureGeneration = 2
  )

  @Test fun sameUnusedAndActivatedTicketEachUseOnlyCloseAndCorrectReopenTarget() = runBlocking {
    for (active in listOf(false, true)) {
      val before = detail(active)
      val observations = ArrayDeque(listOf(list(card()), detail(active, 3)))
      val taps = mutableListOf<TicketVisualProbeBounds>()
      var claims = 0
      val result = refreshCurrentTicket(before, false,
        begin = { claims++; true },
        dispatch = { _, bounds, _ -> taps.add(bounds); true },
        observe = { observations.removeFirstOrNull() })
      assertTrue(result.ok)
      assertEquals(1, claims)
      assertEquals(listOf(close, if (active) activated else unused), taps)
      assertEquals(before.currentAnchor, result.observation?.currentAnchor)
      assertEquals(before.state, result.observation?.state)
    }
  }

  @Test fun returningViewerBeforeClaimOrDeniedClaimNeverTaps() = runBlocking {
    var taps = 0
    val result = refreshCurrentTicket(detail(), false, { false },
      { _, _, _ -> taps++; true }, { error("observation after rejected admission") })
    assertFalse(result.ok)
    assertEquals(0, taps)
    assertEquals("ticket_action_idle_refresh_cancelled", result.reason)
  }

  @Test fun viewerReturnAfterCloseStillFinishesButTouchProtectionCanStopReopen() = runBlocking {
    for (physicalTouch in listOf(false, true)) {
      var viewerPresent = false
      var claims = 0
      var attempts = 0
      var taps = 0
      val observations = ArrayDeque(listOf(list(card()), detail(id = 3)))
      val result = refreshCurrentTicket(detail(), false,
        begin = { claims++; !viewerPresent },
        dispatch = { _, _, _ ->
          attempts++
          if (attempts == 2 && physicalTouch) false else { taps++; viewerPresent = true; true }
        }, observe = { observations.removeFirstOrNull() })
      assertEquals(!physicalTouch, result.ok)
      assertEquals(1, claims)
      assertEquals(if (physicalTouch) 1 else 2, taps)
    }
  }

  @Test fun ambiguousOrMissingMatchingCardStopsAfterCloseWithoutNewestFallback() = runBlocking {
    for (cards in listOf(emptyList(), listOf(card("newest", latest = true)), listOf(card(), card()))) {
      var taps = 0
      val result = refreshCurrentTicket(detail(), false, { true },
        { _, _, _ -> taps++; true }, { list(*cards.toTypedArray()) })
      assertFalse(result.ok)
      assertEquals(1, taps)
      assertEquals("ticket_action_visual_target_ambiguous", result.reason)
    }
  }

  @Test fun exactValidityPairSelectsOriginalAmongSeveralAndNeverSubstitutesWhenMissing() {
    val original = detail()
    assertEquals("original", ticketIdleRefreshCard(original, list(card(), card("newest", true)))?.anchor)
    assertNull(ticketIdleRefreshCard(original, list(card("newest", true))))
    assertNull(ticketIdleRefreshCard(original.copy(detailCardAnchor = ""), list(card())))
  }

  @Test fun wrongTicketOrChangedActivationStateCannotBecomeSuccess() = runBlocking {
    for (wrong in listOf(detail(id = 3).copy(currentAnchor = "d_" + "b".repeat(28)), detail(true, 3))) {
      var taps = 0
      val observations = ArrayDeque(listOf(list(card()), wrong))
      val result = refreshCurrentTicket(detail(), false, { true },
        { _, _, _ -> taps++; true }, { observations.removeFirstOrNull() })
      assertFalse(result.ok)
      assertEquals(2, taps)
      assertEquals("ticket_action_detail_identity_conflict", result.reason)
    }
  }

  @Test fun uncertainTapOrRestartJournalNeverReplays() = runBlocking {
    for (retained in listOf(false, true)) {
      var claims = 0
      var taps = 0
      val result = refreshCurrentTicket(detail(), retained, { claims++; true },
        { _, _, _ -> taps++; false }, { error("no observation or second tap after uncertain input") })
      assertFalse(result.ok)
      assertEquals(if (retained) 0 else 1, claims)
      assertEquals(if (retained) 0 else 1, taps)
    }
  }

  @Test fun nonDetailMissingIdentityAndChangedCaptureCannotAuthorizeExtraNavigation() = runBlocking {
    for (before in listOf(list(card()), detail().copy(currentAnchor = ""), detail().copy(backBounds = null))) {
      assertFalse(refreshCurrentTicket(before, false,
        { error("claim on unknown detail") }, { _, _, _ -> error("tap on unknown detail") }, { null }).ok)
    }
    var taps = 0
    val changedCapture = refreshCurrentTicket(detail(), false, { true },
      { _, _, _ -> taps++; true }, { list(card()).copy(captureGeneration = 3) })
    assertFalse(changedCapture.ok)
    assertEquals(1, taps)
  }

  @Test fun refreshPayloadIsInternalAndRetainedSuccessAcceptsBothTicketStates() {
    val payload = """{"version":3,"actionId":"idle-action","target":"refresh_current_ticket","source":"ticket_remote_idle_refresh","flow":"idle_ticket_refresh"}"""
    assertNotNull(parseTicketVisualActionRequest(Json.parseToJsonElement(payload).jsonObject))
    assertNull(parseTicketVisualActionRequest(Json.parseToJsonElement(payload.replace("ticket_remote_idle_refresh", "browser")).jsonObject))
    assertNull(parseTicketVisualActionRequest(Json.parseToJsonElement(payload.replace("idle_ticket_refresh", "")).jsonObject))
    for (view in listOf(TicketVisualActionView.LATEST_UNACTIVATED, TicketVisualActionView.ACTIVATED_CURRENT)) {
      assertTrue(ticketVisualTerminalViewCompatible(TicketVisualActionTarget.REFRESH_CURRENT_TICKET, view))
    }
    assertFalse(ticketVisualTerminalViewCompatible(TicketVisualActionTarget.REFRESH_CURRENT_TICKET, TicketVisualActionView.UNKNOWN))
  }

  @Test fun missingValidityIdentityNeverClosesEvenWhenOnlyOneTicketMightRemain() = runBlocking {
    assertFalse(refreshCurrentTicket(detail().copy(detailCardAnchor = ""), false,
      { error("claim before identity") }, { _, _, _ -> error("tap before identity") }, { list(card()) }).ok)
  }

  @Test fun claimRunsAfterPreparationAndJournalAndOnlyForFirstTap() = runBlocking {
    val order = mutableListOf<String>()
    val observations = ArrayDeque(listOf(list(card()), detail(id = 3)))
    val result = refreshCurrentTicket(detail(), false,
      begin = { order.add("claim"); true },
      dispatch = { _, _, _ -> order.add("tap"); true },
      observe = { observations.removeFirstOrNull() },
      prepare = { _, _, _ -> order.add("prepare_and_journal"); true })
    assertTrue(result.ok)
    assertEquals(listOf("prepare_and_journal", "claim", "tap", "prepare_and_journal", "tap"), order)
    assertFalse(refreshCurrentTicket(detail(), false,
      { error("claim after failed preparation") }, { _, _, _ -> error("tap") }, { null },
      prepare = { _, _, _ -> false }).ok)
  }

  @Test fun freshDateIdentityWorksAfterColdStartButExactFinalDetailProofRemainsRequired() = runBlocking {
    val newHelper = detail().copy(currentAnchor = "d_" + "b".repeat(28), captureGeneration = 9)
    val observations = ArrayDeque(listOf(list(card()).copy(captureGeneration = 9), newHelper.copy(probeId = 3)))
    assertTrue(refreshCurrentTicket(newHelper, false, { true },
      { _, _, _ -> true }, { observations.removeFirstOrNull() }).ok)
    assertFalse(ticketVisualObservationsAgree(newHelper, newHelper.copy(detailCardAnchor = "other")))
  }

  @Test fun detailValidityBandUsesExactlyTheExistingListCardAnchor() {
    val pixels = dateFixture()
    val recognized = TicketVisualDateGlyphRecognizer.recognize(pixels, 384, 576)
    assertEquals(1, recognized.size)
    assertEquals("2031-04-01", recognized.single().from.toString())
    assertEquals("2031-04-30", recognized.single().until.toString())
    assertEquals(recognized.single().anchor, detailCardAnchor(pixels))
  }

  @Test fun detailValidityRejectsMissingPartialAmbiguousAndOutOfBandPairs() {
    assertEquals("", detailCardAnchor(dateFixture(text = "01.04.2031")))
    assertEquals("", detailCardAnchor(dateFixture(text = "31.04.2031-30.04.2031")))
    assertEquals("", detailCardAnchor(dateFixture(top = 240)))
    assertEquals("", detailCardAnchor(dateFixture(top = 360)))
    val ambiguous = dateFixture(top = 285)
    drawDate(ambiguous, "01.04.2031-30.04.2031", top = 310)
    assertEquals("", detailCardAnchor(ambiguous))
  }

  @Test fun otherTicketNumbersOutsideValidityBandCannotChangeCardIdentity() {
    val pixels = dateFixture()
    val expected = detailCardAnchor(pixels)
    assertTrue(expected.isNotBlank())
    drawDate(pixels, "22.05.2031-30.05.2031", top = 150)
    drawDate(pixels, "22.05.2031-30.05.2031", top = 370)
    drawDate(pixels, "4600", top = 312, left = 304)
    assertEquals(expected, detailCardAnchor(pixels))
  }

  private fun detailCardAnchor(pixels: IntArray): String {
    val bounds = TicketVisualActionClassifier.detailValidityBounds(384, 576)
    val width = TicketVisualActionClassifier.DETAIL_VALIDITY_WIDTH
    val height = TicketVisualActionClassifier.DETAIL_VALIDITY_HEIGHT
    val band = IntArray(width * height) { index ->
      val x = bounds.left + index % width * (bounds.right - bounds.left) / width
      val y = bounds.top + index / width * (bounds.bottom - bounds.top) / height
      pixels[y * 384 + x]
    }
    return TicketVisualActionClassifier.detailCardAnchor(band)
  }

  private fun dateFixture(text: String = "01.04.2031-30.04.2031", top: Int = 308): IntArray =
    IntArray(384 * 576) { 0xffffffff.toInt() }.also { drawDate(it, text, top) }

  private fun drawDate(pixels: IntArray, text: String, top: Int, left: Int = 12) {
    // Seven-pixel source digits match the ordinary probe's date scale; the bounded native strip
    // preserves fourteen-pixel digits. Keep the fixture at that scale rather than enlarging it twice.
    val digits = listOf(
      ".###./##.##/##.##/##.##/##.##/##.##/.###.",
      "..##./.###./..##./..##./..##./..##./.####",
      ".###./##.##/...##/..##./.##../##.../#####",
      "####./...##/...##/.###./...##/...##/####.",
      "...##/..###/.#.##/##.##/#####/...##/...##",
      "#####/##.../##.../####./...##/...##/####.",
      ".###./##.../##.../####./##.##/##.##/.###.",
      "#####/...##/...##/..##./..##./.##../.##..",
      ".###./##.##/##.##/.###./##.##/##.##/.###.",
      ".###./##.##/##.##/.####/...##/...##/.###."
    )
    text.forEachIndexed { index, character ->
      val rows = if (character.isDigit()) digits[character.digitToInt()].split('/') else emptyList()
      rows.forEachIndexed { y, row -> row.forEachIndexed { x, pixel ->
        if (pixel == '#') pixels[(top + y) * 384 + left + index * 12 + x] = 0xff000000.toInt()
      } }
    }
  }

}
