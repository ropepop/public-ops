package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import org.junit.Assert.*
import org.junit.Test

class TicketSelfRecoveryTest {
  private val close = TicketVisualProbeBounds(170, 4, 187, 20)
  private val unused = TicketVisualProbeBounds(10, 100, 180, 130)
  private val activated = TicketVisualProbeBounds(145, 75, 185, 95)
  private val tickets = TicketVisualProbeBounds(30, 260, 70, 280)
  private val anchor = "d_" + "a".repeat(28)

  private fun detail(id: Long, active: Boolean = false, card: String = "original") =
    TicketVisualActionObservation(id,
      if (active) TicketVisualPhoneState.ACTIVATED_DETAIL else TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = anchor, backBounds = close, sliderBounds = unused.takeUnless { active },
      detailCardAnchor = card, captureGeneration = 2, captureStartUs = id * 100_000L,
      detailValidityCurrent = true, detailValidityDay = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay())

  private fun notice(id: Long, anchor: String = "notice_1") = TicketVisualActionObservation(
    id, TicketVisualPhoneState.VIVI_NOTICE, currentAnchor = anchor, backBounds = close, captureGeneration = 2)

  private fun home(id: Long) = TicketVisualActionObservation(id, TicketVisualPhoneState.VIVI_HOME,
    ticketsTabBounds = tickets, bottomTab = TicketViviBottomTab.HOME, captureGeneration = 2)

  private fun card(anchor: String = "original", latest: Boolean = true) = TicketVisualCardAnchor(
    anchor, TicketVisualProbeBounds(8, 50, 185, 140), unused, activated, latest)

  private fun list(id: Long, vararg cards: TicketVisualCardAnchor) = TicketVisualActionObservation(
    id, TicketVisualPhoneState.TICKET_LIST, cards = cards.toList(),
    bottomTab = TicketViviBottomTab.TICKETS, captureGeneration = 2)

  private fun state(active: Boolean = false) = TicketSelfRecoveryState(
    ownerId = "viewing", original = ticketSelfRecoveryIdentity(detail(0, active)))

  private inner class Harness(vararg next: TicketVisualActionObservation) {
    private val observations = ArrayDeque(next.toList())
    val taps = mutableListOf<TicketVisualProbeBounds>()
    var restarts = 0
    var stored: TicketSelfRecoveryState? = null
    var persistAllowed = true
    var admission: (TicketVisualActionObservation) -> Boolean = { true }
    var refuseAtInputBoundary = false
    var crashOnDispatch = false

    suspend fun run(initial: TicketVisualActionObservation, retained: TicketSelfRecoveryState = state()) =
      recoverTicket(initial, retained,
        persist = { next ->
          if (persistAllowed) {
            val saved = ticketSelfRecoveryStateForWrite(stored ?: retained, next)
            stored = Json.decodeFromString<TicketSelfRecoveryState>(Json.encodeToString(saved))
          }
          persistAllowed
        },
        allowed = { admission(it) },
        dispatch = { observation, bounds ->
          assertEquals(observation, stored?.pending?.before)
          assertEquals(bounds, stored?.pending?.bounds)
          if (crashOnDispatch) throw InterruptedException("process ended after boundary was saved")
          if (refuseAtInputBoundary) null else taps.add(bounds)
        },
        restart = { restarts++; true },
        observe = { observations.removeFirstOrNull()?.let { TicketSelfRecoveryObservation(it, true) } },
        reconciliationAllowed = { _, _ -> true })
  }

  @Test fun deniedTouchOrJournalNeverDispatchesAndTouchIsRecheckedAfterJournal() = runBlocking {
    val h = Harness()
    h.admission = { h.stored == null }
    assertFalse(h.run(notice(1)).ok)
    assertTrue(h.taps.isEmpty())
    assertNull(h.stored?.pending)
    assertEquals("denied before dispatch", emptyList<String>(), h.stored?.dismissedNotices)
    val resumed = Harness(detail(3))
    val episode = prepareTicketSelfRecoveryEpisode(requireNotNull(h.stored), null,
      canRearm = { true })
    assertTrue(resumed.run(notice(2), requireNotNull(episode)).ok)
    assertEquals(listOf(close), resumed.taps)
    val lateRefusal = Harness().apply { refuseAtInputBoundary = true }
    val refused = lateRefusal.run(home(1), state().copy(navigationCount = 2))
    assertEquals("ticket_action_self_recovery_interrupted", refused.reason)
    assertEquals(2, lateRefusal.stored?.navigationCount)
    assertNull(lateRefusal.stored?.pending)
    assertTrue(lateRefusal.taps.isEmpty())
    val journalFailure = Harness()
    journalFailure.persistAllowed = false
    assertFalse(journalFailure.run(notice(1)).ok)
    assertTrue(journalFailure.taps.isEmpty())
    val touchMidway = Harness(list(2, card()))
    touchMidway.admission = { it.probeId == 1L }
    assertFalse(touchMidway.run(notice(1)).ok)
    assertEquals(listOf(close), touchMidway.taps)
  }

  @Test fun processExitAfterPersistNeverReplaysPendingInput() = runBlocking {
    val crashed = Harness()
    crashed.crashOnDispatch = true
    try {
      crashed.run(list(1, card()))
      fail("expected process exit")
    } catch (_: InterruptedException) { }
    val retained = requireNotNull(crashed.stored)
    assertNotNull(retained.pending)
    for (initial in listOf(list(2, card()), detail(2), detail(2).copy(captureGeneration = 9))) {
      val resumed = Harness(initial.copy(probeId = initial.probeId + 1, captureStartUs = initial.captureStartUs + 100_000L))
      val result = resumed.run(initial, retained)
      assertEquals(initial.state == TicketVisualPhoneState.UNACTIVATED_DETAIL, result.ok)
      assertTrue(resumed.taps.isEmpty())
      assertEquals(0, resumed.restarts)
    }
  }
}
