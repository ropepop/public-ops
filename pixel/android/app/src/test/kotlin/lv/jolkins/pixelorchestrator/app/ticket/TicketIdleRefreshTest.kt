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

  @Test fun unchangedHomeAndListWaitForTheirSuccessorsWithoutRepeatingInput() = runBlocking {
    val tickets = TicketVisualProbeBounds(30, 260, 70, 280)
    val home = TicketVisualActionObservation(2L, TicketVisualPhoneState.VIVI_HOME,
      ticketsTabBounds = tickets, bottomTab = TicketViviBottomTab.HOME, captureGeneration = 2L)
    val ticketList = list(card()).copy(probeId = 5L, bottomTab = TicketViviBottomTab.TICKETS)
    val observations = ArrayDeque(listOf(home, home.copy(probeId = 3L),
      home.copy(probeId = 4L, state = TicketVisualPhoneState.UNKNOWN),
      ticketList, ticketList.copy(probeId = 6L), detail(id = 7L)))
    val taps = mutableListOf<TicketVisualProbeBounds>()
    var restarts = 0
    val result = refreshCurrentTicket(detail(), false, { true }, { restarts++; true },
      { _, bounds, _ -> taps.add(bounds); true }, { observations.removeFirstOrNull() })
    assertTrue(result.reason, result.ok)
    assertEquals(listOf(tickets, unused), taps)
    assertEquals(1, restarts)
    assertTrue(observations.isEmpty())
  }

  @Test fun sameUnusedAndActivatedTicketEachRestartOnceAndReopenExactCard() = runBlocking {
    for (active in listOf(false, true)) {
      val before = detail(active)
      val observations = ArrayDeque(listOf(list(card()), detail(active, 3)))
      val taps = mutableListOf<TicketVisualProbeBounds>()
      var claims = 0
      var restarts = 0
      val result = refreshCurrentTicket(before, false,
        begin = { claims++; true },
        restart = { restarts++; true },
        dispatch = { _, bounds, _ -> taps.add(bounds); true },
        observe = { observations.removeFirstOrNull() })
      assertTrue(result.ok)
      assertEquals(1, claims)
      assertEquals(1, restarts)
      assertEquals(listOf(if (active) activated else unused), taps)
      assertEquals(before.currentAnchor, result.observation?.currentAnchor)
      assertEquals(before.state, result.observation?.state)
    }
  }

  @Test fun returningViewerBeforeClaimOrDeniedClaimNeverTaps() = runBlocking {
    var taps = 0
    val result = refreshCurrentTicket(detail(), false, { false }, { error("restart after denied admission") },
      { _, _, _ -> taps++; true }, { error("observation after rejected admission") })
    assertFalse(result.ok)
    assertEquals(0, taps)
    assertEquals("ticket_action_idle_refresh_cancelled", result.reason)
  }

  @Test fun exactUnusedRefreshMayProbeOneOpenerButNeverSubstituteItsDetail() = runBlocking {
    val today = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()
    val before = detail().copy(detailValidityCurrent = true, detailValidityDay = today)
    val candidateList = list().copy(discoveryBounds = unused)
    val exact = before.copy(probeId = 3)
    val endings = listOf(exact, exact.copy(currentAnchor = "d_" + "b".repeat(28)),
      exact.copy(detailCardAnchor = "other"), exact.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL, sliderBounds = null),
      exact.copy(detailValidityCurrent = null), exact.copy(detailValidityCurrent = false),
      exact.copy(detailValidityDay = today - 1), exact.copy(detailValidityDay = today + 1))
    for ((index, ending) in endings.withIndex()) {
      val observations = ArrayDeque(listOf(candidateList, ending))
      val taps = mutableListOf<TicketVisualProbeBounds>()
      var restarts = 0
      var prepared = false
      val result = refreshCurrentTicket(before, false, { true }, { restarts++; true },
        dispatch = { _, bounds, expected ->
          assertTrue(prepared)
          assertEquals(before.detailCardAnchor, expected)
          taps += bounds
          true
        }, observe = { observations.removeFirstOrNull() },
        prepare = { observed, _, expected ->
          if (observed.state == TicketVisualPhoneState.TICKET_LIST) {
            assertEquals(before.detailCardAnchor, expected)
            prepared = true
          }
          true
        })
      assertEquals(result.reason, index == 0, result.ok)
      assertEquals(1, restarts)
      assertEquals(listOf(unused), taps)
    }
    for (initial in listOf(before.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL, sliderBounds = null), before)) {
      val result = refreshCurrentTicket(initial, false, { true }, { true },
        { _, _, _ -> fail("Unproved opener must not dispatch"); false },
        { if (initial.state == TicketVisualPhoneState.ACTIVATED_DETAIL) candidateList else list() })
      assertFalse(result.ok)
    }
    assertFalse(refreshCurrentTicket(before, true, { error("Retained dispatch cannot restart") },
      { error("Retained dispatch cannot restart") }, { _, _, _ -> error("Retained dispatch cannot replay") },
      { error("Retained dispatch cannot observe a replacement") }).ok)
  }

  @Test fun viewerReturnAfterRestartStillFinishesButTouchProtectionCanStopReopen() = runBlocking {
    for (physicalTouch in listOf(false, true)) {
      var viewerPresent = false
      var claims = 0
      var taps = 0
      val observations = ArrayDeque(listOf(list(card()), detail(id = 3)))
      val result = refreshCurrentTicket(detail(), false,
        begin = { claims++; !viewerPresent },
        restart = { viewerPresent = true; true },
        dispatch = { _, _, _ ->
          if (physicalTouch) false else { taps++; true }
        }, observe = { observations.removeFirstOrNull() })
      assertEquals(!physicalTouch, result.ok)
      assertEquals(1, claims)
      assertEquals(if (physicalTouch) 0 else 1, taps)
    }
  }

  @Test fun ambiguousOrMissingMatchingCardStopsAfterRestartWithoutNewestFallback() = runBlocking {
    for (cards in listOf(emptyList(), listOf(card("newest", latest = true)), listOf(card(), card()))) {
      var taps = 0
      val result = refreshCurrentTicket(detail(), false, { true }, { true },
        { _, _, _ -> taps++; true }, { list(*cards.toTypedArray()) })
      assertFalse(result.ok)
      assertEquals(0, taps)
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
      val result = refreshCurrentTicket(detail(), false, { true }, { true },
        { _, _, _ -> taps++; true }, { observations.removeFirstOrNull() })
      assertFalse(result.ok)
      assertEquals(1, taps)
      assertEquals("ticket_action_detail_identity_conflict", result.reason)
    }
  }

  @Test fun uncertainTapOrRestartJournalNeverReplays() = runBlocking {
    for (retained in listOf(false, true)) {
      var claims = 0
      var restarts = 0
      val result = refreshCurrentTicket(detail(), retained, { claims++; true },
        { restarts++; false }, { _, _, _ -> error("tap after uncertain restart") },
        { error("observation after uncertain restart") })
      assertFalse(result.ok)
      assertEquals(if (retained) 0 else 1, claims)
      assertEquals(if (retained) 0 else 1, restarts)
    }
  }

  @Test fun nonDetailMissingIdentityAndChangedCaptureCannotAuthorizeExtraNavigation() = runBlocking {
    for (before in listOf(list(card()), detail().copy(currentAnchor = ""), detail().copy(backBounds = null))) {
      assertFalse(refreshCurrentTicket(before, false,
        { error("claim on unknown detail") }, { error("restart on unknown detail") },
        { _, _, _ -> error("tap on unknown detail") }, { null }).ok)
    }
    var taps = 0
    val changedCapture = refreshCurrentTicket(detail(), false, { true }, { true },
      { _, _, _ -> taps++; true }, { list(card()).copy(captureGeneration = 3) })
    assertFalse(changedCapture.ok)
    assertEquals(0, taps)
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

  @Test fun missingValidityIdentityNeverRestartsEvenWhenOnlyOneTicketMightRemain() = runBlocking {
    assertFalse(refreshCurrentTicket(detail().copy(detailCardAnchor = ""), false,
      { error("claim before identity") }, { error("restart before identity") },
      { _, _, _ -> error("tap before identity") }, { list(card()) }).ok)
  }

  @Test fun journalThenClaimThenRestartAndNeverClaimAgainForRestoration() = runBlocking {
    val order = mutableListOf<String>()
    val observations = ArrayDeque(listOf(list(card()), detail(id = 3)))
    val result = refreshCurrentTicket(detail(), false,
      begin = { order.add("claim"); true },
      restart = { order.add("restart"); true },
      dispatch = { _, _, _ -> order.add("tap"); true },
      observe = { observations.removeFirstOrNull() },
      prepare = { _, _, _ -> order.add("prepare_and_journal"); true })
    assertTrue(result.ok)
    assertEquals(listOf("prepare_and_journal", "claim", "restart", "prepare_and_journal", "tap"), order)
    assertFalse(refreshCurrentTicket(detail(), false,
      { error("claim after failed preparation") }, { error("restart") }, { _, _, _ -> error("tap") }, { null },
      prepare = { _, _, _ -> false }).ok)
  }

  @Test fun freshDateIdentityWorksAfterColdStartButExactFinalDetailProofRemainsRequired() = runBlocking {
    val newHelper = detail().copy(currentAnchor = "d_" + "b".repeat(28), captureGeneration = 9)
    val observations = ArrayDeque(listOf(list(card()).copy(captureGeneration = 9), newHelper.copy(probeId = 3)))
    assertTrue(refreshCurrentTicket(newHelper, false, { true }, { true },
      { _, _, _ -> true }, { observations.removeFirstOrNull() }).ok)
    assertFalse(ticketVisualObservationsAgree(newHelper, newHelper.copy(detailCardAnchor = "other")))
  }

  @Test fun appRestoresExactDetailDirectlyWithoutAnyNavigation() = runBlocking {
    for (active in listOf(false, true)) {
      var restarts = 0
      val result = refreshCurrentTicket(detail(active), false, { true }, { restarts++; true },
        { _, _, _ -> error("already restored") }, { detail(active, 2) })
      assertTrue(result.ok)
      assertEquals(1, restarts)
    }
  }

  @Test fun homeRouteReusesNavigationButSelectsOriginalEvenWhenAnotherCardIsLatest() = runBlocking {
    val tickets = TicketVisualProbeBounds(20, 180, 40, 195)
    val time = TicketVisualProbeBounds(100, 25, 180, 40)
    val observations = ArrayDeque(listOf(
      TicketVisualActionObservation(2, TicketVisualPhoneState.VIVI_HOME,
        ticketsTabBounds = tickets, captureGeneration = 2),
      TicketVisualActionObservation(3, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
        timeTicketsTabBounds = time, captureGeneration = 2),
      list(card(), card("newest", true)).copy(probeId = 4), detail(id = 5)))
    val taps = mutableListOf<TicketVisualProbeBounds>()
    val result = refreshCurrentTicket(detail(), false, { true }, { true },
      { _, bounds, _ -> taps.add(bounds); true }, { observations.removeFirstOrNull() })
    assertTrue(result.ok)
    assertEquals(listOf(tickets, time, unused), taps)
  }

  @Test fun provedIdleTabsSettleBeforeAnExactCardSearchFails() = runBlocking {
    for (fault in listOf("none", "unknown", "unchanged", "save")) {
      val tickets = TicketVisualProbeBounds(20, 260, 40, 280)
      val time = TicketVisualProbeBounds(100, 25, 180, 40)
      val home = TicketVisualActionObservation(2, TicketVisualPhoneState.VIVI_HOME,
        ticketsTabBounds = tickets, captureGeneration = 2)
      val observations = ArrayDeque(if (fault == "unchanged") listOf(home, home.copy(probeId = 3)) else listOf(
        home,
        TicketVisualActionObservation(3, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
          timeTicketsTabBounds = time, captureGeneration = 2),
        list().copy(probeId = 4, discoveryBounds = unused,
          state = if (fault == "unknown") TicketVisualPhoneState.UNKNOWN else TicketVisualPhoneState.TICKET_LIST)))
      var journal = TicketVisualActionJournalState()
      val taps = mutableListOf<TicketVisualProbeBounds>()
      val result = refreshCurrentTicket(detail(active = true), false, { true }, { true },
        dispatch = { _, bounds, _ -> taps += bounds; true },
        observe = { observations.removeFirstOrNull() },
        prepare = { _, _, _ ->
          journal = TicketVisualActionJournalState(actionId = "idle", target = "refresh_current_ticket",
            phase = "navigation_dispatched")
          true
        }, reconcile = {
          // Android can publish the new preference in memory even when disk commit fails.
          journal = journal.copy(phase = "navigation_reconciled")
          fault != "save"
        })
      assertFalse(result.ok)
      assertEquals(when (fault) {
        "unknown", "unchanged" -> "ticket_action_visual_transition_unproved"
        "save" -> "ticket_action_navigation_dispatch_uncertain"
        else -> "ticket_action_visual_target_ambiguous"
      }, result.reason)
      assertEquals(when (fault) {
        "save" -> emptyList()
        "unchanged" -> listOf(tickets)
        else -> listOf(tickets, time)
      }, taps)
      assertEquals(if (fault in setOf("none", "save")) "navigation_reconciled" else "navigation_dispatched", journal.phase)
      var recovery = TicketSelfRecoveryState(original = ticketSelfRecoveryIdentity(detail(active = true)), completed = true)
      assertTrue(retainTicketSelfRecoveryBeforeExternalTerminal(recovery, journal,
        TicketVisualActionSnapshot(reason = result.reason), { recovery = it; true }))
      assertEquals(fault != "none", recovery.attention)
      var newTaps = 0
      val today = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()
      val latest = recoverTicket(list().copy(probeId = 5, discoveryBounds = unused),
        ticketSelfRecoveryEpisode(recovery, recovery.original), persist = { recovery = it; true },
        allowed = { true }, dispatch = { _, bounds -> assertEquals(unused, bounds); newTaps++; true },
        restart = { error("New latest discovery never replays the old restart") },
        observe = { detail(id = 6).copy(detailValidityCurrent = true, detailValidityDay = today) },
        reconciliationAllowed = { _, _ -> true })
      assertEquals(fault == "none", latest.ok)
      assertEquals(if (fault == "none") 1 else 0, newTaps)
    }
  }

  @Test fun failedTapUnchangedRouteLoginAndStalePicturesNeverRepeatInput() = runBlocking {
    var attempts = 0
    assertFalse(refreshCurrentTicket(detail(), false, { true }, { true },
      { _, _, _ -> attempts++; false }, { list(card()) }).ok)
    assertEquals(1, attempts)
    for (state in listOf(TicketVisualPhoneState.LOGIN_REQUIRED, TicketVisualPhoneState.UNKNOWN,
        TicketVisualPhoneState.TICKETS_TIME_EMPTY)) {
      assertFalse(refreshCurrentTicket(detail(), false, { true }, { true },
        { _, _, _ -> error("unexpected surface must not receive input") },
        { TicketVisualActionObservation(2, state, captureGeneration = 2) }).ok)
    }
    var probe = 1L
    var taps = 0
    assertFalse(refreshCurrentTicket(detail(), false, { true }, { true },
      { _, _, _ -> taps++; true }, { TicketVisualActionObservation(++probe,
        TicketVisualPhoneState.VIVI_HOME, ticketsTabBounds = unused, captureGeneration = 2) }).ok)
    assertEquals(1, taps)
    assertFalse(refreshCurrentTicket(detail(), false, { true }, { true },
      { _, _, _ -> error("stale image must not receive input") }, { detail() }).ok)
  }

  @Test fun detailValidityBandUsesExactlyTheExistingListCardAnchor() {
    val pixels = dateFixture()
    val recognized = TicketVisualDateGlyphRecognizer.recognize(pixels, 384, 576)
    assertEquals(1, recognized.size)
    assertEquals("2031-04-01", recognized.single().from.toString())
    assertEquals("2031-04-30", recognized.single().until.toString())
    assertEquals(recognized.single().anchor, detailCardAnchor(pixels))
  }

  @Test fun privateValidityUsesInclusiveRigaDaysAndNeverExportsTicketDates() {
    val band = detailValidityBand(dateFixture())
    for ((instant, current) in listOf(
      "2031-03-31T20:59:59Z" to false, "2031-03-31T21:00:00Z" to true,
      "2031-04-30T20:59:59Z" to true, "2031-04-30T21:00:00Z" to false
    )) {
      val result = TicketVisualActionClassifier.classifyCurrent(intArrayOf())
      val at = java.time.Instant.parse(instant)
      TicketVisualActionClassifier.applyDetailValidity(result, band, at)
      assertEquals(current, result.detailValidityCurrent)
      assertEquals(at.atZone(java.time.ZoneId.of("Europe/Riga")).toLocalDate().toEpochDay(), result.detailValidityDay)
      assertFalse(result.wire().contains("01.04.2031"))
      assertFalse(result.wire().contains("2031-04-01"))
      assertTrue(result.wire().contains("detail_valid_current=$current"))
    }
    for (pixels in listOf(dateFixture(text = "01.04.2031"),
        dateFixture(text = "31.04.2031-30.04.2031"), dateFixture(top = 240))) {
      val result = TicketVisualActionClassifier.classifyCurrent(intArrayOf())
      TicketVisualActionClassifier.applyDetailValidity(result, detailValidityBand(pixels), java.time.Instant.parse("2031-04-15T12:00:00Z"))
      assertNull(result.detailValidityCurrent)
      assertEquals("", result.detailCardAnchor)
      assertTrue(result.wire().contains("detail_valid_current=unknown"))
    }
  }

  @Test fun homeNoticeMayResembleTicketGraphicsButRequiresAllFourNavigationGlyphs() {
    val pixels = homePixels()
    paint(pixels, 4, 32, 188, 56, 0xffbf4020.toInt())
    for (y in 56 until 136) for (x in 32 until 160) {
      pixels[y * 192 + x] = if ((x / 4 + y / 4) % 2 == 0) -1 else 0xff202020.toInt()
    }
    val compact = IntArray(48 * 72) { pixels[(it / 48 * 4 + 2) * 192 + it % 48 * 4 + 2] }
    assertEquals(TicketControlCodeVisualClassifier.RAW_TICKET,
      TicketControlCodeVisualClassifier.classifyForActivatedTicket(compact))
    assertEquals("home", TicketVisualActionClassifier.selectedBottomNavigationTab(pixels))
    assertEquals("vivi_home", TicketVisualActionClassifier.classify(pixels).state)
    // A missing peer, competing selected tab, or covered navigation cannot inherit Home authority.
    for ((left, right) in listOf(8 to 38, 46 to 82, 106 to 140, 152 to 186)) {
      val missing = pixels.copyOf()
      paint(missing, left, 258, right, 284, 0xff30353a.toInt())
      assertNotEquals("vivi_home", TicketVisualActionClassifier.classify(missing).state)
    }
    val selectedPeer = pixels.copyOf()
    paint(selectedPeer, 62, 265, 78, 272, 0xffffa000.toInt())
    assertNotEquals("vivi_home", TicketVisualActionClassifier.classify(selectedPeer).state)
  }

  @Test fun realPopupAndLoginStillBlockHomeNavigation() {
    val popup = homePixels()
    // Actual modal input covers a scrimmed Home, with a title, field and action. A plain
    // bright rectangle and orange link on undimmed Home is not independent modal proof.
    for (index in popup.indices) {
      val color = popup[index]
      popup[index] = (0xff000000.toInt() or
        (((color ushr 16 and 255) * 0.45).toInt() shl 16) or
        (((color ushr 8 and 255) * 0.45).toInt() shl 8) or
        ((color and 255) * 0.45).toInt())
    }
    paint(popup, 32, 120, 160, 180, -1)
    paint(popup, 48, 128, 112, 132, 0xff303030.toInt())
    paint(popup, 48, 148, 144, 150, 0xff505050.toInt())
    paint(popup, 124, 156, 168, 176, 0xffffa000.toInt())
    assertNotEquals("home", TicketVisualActionClassifier.selectedBottomNavigationTab(popup))
    for (result in listOf(TicketVisualActionClassifier.classify(popup),
        TicketVisualActionClassifier.classifyCurrent(popup))) {
      assertEquals("blocked", result.state)
      assertNull(result.ticketsTabBounds)
    }
    val login = IntArray(192 * 288) { 0xff30353a.toInt() }
    paint(login, 32, 100, 160, 200, -1)
    paint(login, 32, 204, 160, 224, 0xff0055ff.toInt())
    assertEquals("login_required", TicketVisualActionClassifier.classify(login).state)
  }

  @Test fun changingPublicHomeBodyCannotOverrideProvedTicketsNavigation() {
    for ((color, action) in listOf(0xffffbb00.toInt() to 0xffffa000.toInt(),
        0xffffd040.toInt() to 0xffffa000.toInt(), -1 to 0xffffa000.toInt(),
        -1 to 0xff0055ff.toInt())) {
      val pixels = homePixels()
      // A public information panel and its colored link collide with the coarse input-popup
      // boxes. Navigation, rather than changing announcement content, owns the Home route.
      if (action == 0xff0055ff.toInt()) {
        paint(pixels, 32, 100, 160, 200, color)
        paint(pixels, 32, 204, 160, 224, action)
      } else {
        paint(pixels, 32, 120, 160, 180, color)
        paint(pixels, 124, 156, 168, 176, action)
        val compact = IntArray(48 * 72) { pixels[(it / 48 * 4 + 2) * 192 + it % 48 * 4 + 2] }
        assertEquals(TicketControlCodeVisualClassifier.CONTROL_POPUP,
          TicketControlCodeVisualClassifier.classify(compact))
      }
      assertEquals("home", TicketVisualActionClassifier.selectedBottomNavigationTab(pixels))
      for (frame in listOf(pixels, IntArray(384 * 576) { pixels[it / 384 / 2 * 192 + it % 384 / 2] })) {
        for (result in listOf(TicketVisualActionClassifier.classify(frame),
            TicketVisualActionClassifier.classifyCurrent(frame))) {
          assertEquals("vivi_home", result.state)
          assertNotNull(result.ticketsTabBounds)
          assertNull(result.sliderBounds)
          assertNull(result.controlCodeBounds)
          assertTrue(result.cards.isEmpty())
        }
      }
    }
  }

  @Test fun provedNoticeStillOwnsItsCloseEvenAboveHomeNavigation() {
    val pixels = java.io.DataInputStream(java.util.zip.GZIPInputStream(
      javaClass.getResourceAsStream("/ticket/vivi-public-notice.argb.gz")!!
    )).use { input -> IntArray(384 * 576) { input.readInt() } }
    val home = homePixels()
    for (y in 248 until 288) for (x in 0 until 192) {
      paintProbe(pixels, x, y, x + 1, y + 1, home[y * 192 + x])
    }
    assertEquals("home", TicketVisualActionClassifier.selectedBottomNavigationTab(pixels))
    for (result in listOf(TicketVisualActionClassifier.classify(pixels),
        TicketVisualActionClassifier.classifyCurrent(pixels))) {
      assertEquals("vivi_notice", result.state)
      assertNotNull(result.backBounds)
      assertNull(result.ticketsTabBounds)
      assertNull(result.sliderBounds)
    }
  }

  @Test fun homeNoticeAndSearchButtonMustNotBecomeATicketSlider() {
    val pixels = homePixels()
    // Public notice and Search button geometry from the failed September 14 refresh.
    // No notice text, screenshot, ticket content or identity is retained.
    paint(pixels, 48, 13, 192, 46, 0xffffbb00.toInt())
    paint(pixels, 14, 211, 178, 237, 0xffffbb00.toInt())
    val compact = IntArray(48 * 72) { pixels[(it / 48 * 4 + 2) * 192 + it % 48 * 4 + 2] }
    assertTrue(TicketControlCodeVisualClassifier.registrationSliderBounds(compact).isNotEmpty())
    assertEquals("home", TicketVisualActionClassifier.selectedBottomNavigationTab(pixels))
    assertEquals("vivi_home", TicketVisualActionClassifier.classify(pixels).state)
    for ((left, right) in listOf(8 to 38, 46 to 82, 106 to 140, 152 to 186)) {
      val missing = pixels.copyOf()
      paint(missing, left, 258, right, 284, 0xff30353a.toInt())
      assertNotEquals("vivi_home", TicketVisualActionClassifier.classify(missing).state)
    }
  }

  @Test fun oldTimeTicketListGrantsOnlyTheOppositeTabTarget() {
    val pixels = oldTimeListPixels()
    val oldList = TicketVisualActionClassifier.classify(pixels)
    assertEquals("ticket_list", oldList.state)
    assertNotNull(oldList.ticketsTabBounds)
    assertNull(oldList.timeTicketsTabBounds)
    assertTrue(oldList.cards.isEmpty())
    val selectedHome = pixels.copyOf().also { paintProbe(it, 20, 265, 25, 271, 0xffffa000.toInt()) }
    assertNull(TicketVisualActionClassifier.classify(selectedHome).ticketsTabBounds)
    val ambiguousTabs = pixels.copyOf().also { paintProbe(it, 10, 36, 98, 38, 0xffffa000.toInt()) }
    assertNull(TicketVisualActionClassifier.classify(ambiguousTabs).ticketsTabBounds)
    val coveredTickets = pixels.copyOf().also { paintProbe(it, 46, 262, 84, 284, 0xff30353a.toInt()) }
    assertNull(TicketVisualActionClassifier.classify(coveredTickets).ticketsTabBounds)
  }

  @Test fun activatedOnlyListRetainsItsExactDatedCardForIdleRestoration() {
    val pixels = oldTimeListPixels()
    drawDate(pixels, "23.09.2099-22.10.2099", top = 158, left = 24, color = 0xffc0c0c0.toInt())
    val expected = TicketVisualDateGlyphRecognizer.DateRange(
      java.time.LocalDate.of(2099, 9, 23), java.time.LocalDate.of(2099, 10, 22), 0
    ).anchor
    val result = TicketVisualActionClassifier.classify(pixels)
    assertEquals("ticket_list", result.state)
    val card = result.cards.single()
    assertEquals(expected, card.anchor)
    assertNotNull(card.activatedDetailBounds)
    assertNull(card.registrationBounds)
    assertFalse(card.latest)
    val ambiguousTabs = pixels.copyOf()
    paintProbe(ambiguousTabs, 10, 36, 98, 38, 0xffffa000.toInt())
    assertTrue("Unproved list navigation must not expose an activated target",
      TicketVisualActionClassifier.classify(ambiguousTabs).cards.isEmpty())
  }

  @Test fun mutedThinThreeRecognizesFutureCardWithoutMakingItEligible() {
    val pixels = oldTimeListPixels()
    paintProbe(pixels, 8, 54, 184, 155, -1)
    paintProbe(pixels, 12, 125, 180, 144, 0xffffa000.toInt())
    val muted = 0xffc0c0c0.toInt()
    val newDate = "23.09.2099-22.10.2099"
    drawDate(pixels, newDate, top = 205, left = 24, color = muted)
    for (y in 205 until 214) for (x in 36 until 44) pixels[y * 384 + x] = -1
    val thinThree = listOf(
      "...###..", ".##..###", "##....##", "......##", "...###..",
      "......##", "......##", "##....##", ".######."
    )
    thinThree.forEachIndexed { y, row -> row.forEachIndexed { x, ink ->
      if (ink == '#') pixels[(205 + y) * 384 + 36 + x] = muted
    } }
    val result = TicketVisualActionClassifier.classify(pixels)
    assertEquals("ticket_list", result.state)
    assertEquals(1, result.cards.size)
    assertEquals(0, result.cards.count { it.latest && it.registrationBounds != null })
    assertEquals("2099-09-23", TicketVisualDateGlyphRecognizer.recognize(pixels, 384, 576)
      .first { it.centerY < 300 }.from.toString())

    val missingDate = pixels.copyOf()
    for (y in 205 until 214) for (x in 24 until 300) missingDate[y * 384 + x] = -1
    assertTrue(TicketVisualActionClassifier.classify(missingDate).cards.none { it.latest })
  }

  @Test fun uniqueUnusedListOpenerDoesNotDependOnReadableListDates() {
    val pixels = oldTimeListPixels()
    // Full new unused card, unreadable small validity text, and a partial older card below.
    paintProbe(pixels, 12, 125, 180, 144, 0xffffa000.toInt())
    paintProbe(pixels, 8, 176, 184, 184, 0xffbf4020.toInt())
    for (x in 24 until 140 step 4) paintProbe(pixels, x, 102, x + 1, 104, 0xffc0c0c0.toInt())
    val result = TicketVisualActionClassifier.classify(pixels)
    assertEquals("ticket_list", result.state)
    assertTrue(result.cards.isEmpty())
    assertTrue("A unique proved opener must survive missing list-date OCR", result.wire().contains(" discovery="))
    val multiple = pixels.copyOf()
    paintProbe(multiple, 12, 210, 180, 229, 0xffffa000.toInt())
    assertFalse("Two visible openers remain ambiguous",
      TicketVisualActionClassifier.classify(multiple).wire().contains(" discovery="))
    val partial = pixels.copyOf()
    paintProbe(partial, 12, 125, 180, 144, 0xff30353a.toInt())
    paintProbe(partial, 12, 250, 180, 260, 0xffffa000.toInt())
    assertFalse("A clipped bottom control cannot be opened",
      TicketVisualActionClassifier.classify(partial).wire().contains(" discovery="))
  }

  @Test fun registeredJourneyListKeepsItsSeparateUnusedOpenerDespitePopupLikeCardBody() {
    val pixels = oldTimeListPixels()
    // Synthetic registered-status row, a lower next-journey opener, and partial old card.
    paintProbe(pixels, 6, 59, 185, 212, -1)
    for (x in 24 until 140 step 4) paintProbe(pixels, x, 102, x + 1, 104, 0xffc0c0c0.toInt())
    paintProbe(pixels, 156, 124, 179, 142, 0xffffa000.toInt())
    paintProbe(pixels, 24, 132, 116, 134, 0xff707070.toInt())
    paintProbe(pixels, 12, 148, 180, 167, 0xffffa000.toInt())
    paintProbe(pixels, 8, 220, 184, 228, 0xffbf4020.toInt())
    val compact = IntArray(48 * 72) { index ->
      pixels[(index / 48 * 8 + 4) * 384 + index % 48 * 8 + 4]
    }
    assertEquals(TicketControlCodeVisualClassifier.CONTROL_POPUP,
      TicketControlCodeVisualClassifier.classify(compact))
    val sample = IntArray(192 * 288) { pixels[(it / 192 * 2) * 384 + it % 192 * 2] }
    for (frame in listOf(pixels, sample)) {
      assertEquals("ticket_list", TicketVisualActionClassifier.classifyCurrent(frame).state)
      val result = TicketVisualActionClassifier.classify(frame)
      assertEquals("ticket_list", result.state)
      assertTrue(result.cards.isEmpty())
      assertTrue(result.wire().contains(" discovery="))
      assertNull(result.sliderBounds)
      assertNull(result.controlCodeBounds)
    }
    val coveredTickets = pixels.copyOf()
    paintProbe(coveredTickets, 46, 262, 84, 284, 0xff30353a.toInt())
    assertNotEquals("ticket_list", TicketVisualActionClassifier.classify(coveredTickets).state)
    val popup = pixels.copyOf()
    for (index in popup.indices) {
      val color = popup[index]
      popup[index] = (0xff000000.toInt() or
        (((color ushr 16 and 255) * 0.45).toInt() shl 16) or
        (((color ushr 8 and 255) * 0.45).toInt() shl 8) or
        ((color and 255) * 0.45).toInt())
    }
    paintProbe(popup, 32, 120, 160, 180, -1)
    paintProbe(popup, 48, 128, 112, 132, 0xff303030.toInt())
    paintProbe(popup, 48, 148, 144, 150, 0xff505050.toInt())
    paintProbe(popup, 124, 156, 168, 176, 0xffffa000.toInt())
    val blocked = TicketVisualActionClassifier.classify(popup)
    assertNotEquals("ticket_list", blocked.state)
    assertFalse(blocked.wire().contains(" discovery="))
  }

  private fun oldTimeListPixels(): IntArray {
    val pixels = homePixels()
    for (y in 262 until 284) for (x in 8 until 84) {
      val index = y * 192 + x
      if (x < 40 && pixels[index] == 0xffffa000.toInt()) pixels[index] = -1
      if (x >= 46 && pixels[index] == -1) pixels[index] = 0xffffa000.toInt()
    }
    paint(pixels, 20, 22, 80, 26, -1)
    for (x in 116 until 166 step 3) paint(pixels, x, 22, x + 1, 26, -1)
    paint(pixels, 101, 36, 181, 38, 0xffffa000.toInt())
    paint(pixels, 8, 46, 184, 54, 0xffbf4020.toInt())
    paint(pixels, 154, 88, 164, 93, 0xffffa000.toInt())
    paint(pixels, 2, 258, 190, 259, -1)
    return IntArray(384 * 576) { pixels[(it / 384 / 2) * 192 + it % 384 / 2] }
  }

  private fun paintProbe(pixels: IntArray, left: Int, top: Int, right: Int, bottom: Int, color: Int) {
    for (y in top * 2 until bottom * 2) for (x in left * 2 until right * 2) {
      pixels[y * 384 + x] = color
    }
  }

  private fun paint(pixels: IntArray, left: Int, top: Int, right: Int, bottom: Int, color: Int) {
    for (y in top until bottom) for (x in left until right) pixels[y * 192 + x] = color
  }

  private fun homePixels(): IntArray {
    val pixels = IntArray(192 * 288) { 0xff30353a.toInt() }
    fun glyph(left: Int, top: Int, color: Int, rows: String) {
      rows.split('/').forEachIndexed { y, row -> row.forEachIndexed { x, value ->
        if (value == '#') pixels[(top + y) * 192 + left + x] = color
      } }
    }
    // Synthetic public navigation icons only; no captured page or ticket content.
    glyph(20, 265, 0xffffa000.toInt(), "..#../.#.#./#...#/#.#.#/#.#.#/##.##")
    glyph(62, 265, -1, "##################/#................#/#................#/##..............##/.#..............#./##..............##/#................#/##################")
    glyph(118, 265, -1, "..####../.#....#./.#....#./..####../......../.#....#./#......#/#......#/########")
    glyph(162, 265, -1, "############/............/............/############/............/............/############")
    return pixels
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
    val result = TicketVisualActionClassifier.classifyCurrent(intArrayOf())
    TicketVisualActionClassifier.applyDetailValidity(result, detailValidityBand(pixels), java.time.Instant.now())
    return result.detailCardAnchor
  }

  private fun detailValidityBand(pixels: IntArray): IntArray {
    val bounds = TicketVisualActionClassifier.detailValidityBounds(384, 576)
    val width = TicketVisualActionClassifier.DETAIL_VALIDITY_WIDTH
    val height = TicketVisualActionClassifier.DETAIL_VALIDITY_HEIGHT
    val band = IntArray(width * height) { index ->
      val x = bounds.left + index % width * (bounds.right - bounds.left) / width
      val y = bounds.top + index / width * (bounds.bottom - bounds.top) / height
      pixels[y * 384 + x]
    }
    return band
  }

  private fun dateFixture(text: String = "01.04.2031-30.04.2031", top: Int = 308): IntArray =
    IntArray(384 * 576) { 0xffffffff.toInt() }.also { drawDate(it, text, top) }

  private fun drawDate(pixels: IntArray, text: String, top: Int, left: Int = 12,
    color: Int = 0xff000000.toInt()) {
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
        if (pixel == '#') pixels[(top + y) * 384 + left + index * 12 + x] = color
      } }
    }
  }

}
