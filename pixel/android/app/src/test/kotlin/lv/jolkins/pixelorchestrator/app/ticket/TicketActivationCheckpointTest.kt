package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import lv.jolkins.pixelorchestrator.app.phoneautomation.TicketSliderGestureDispatchResult
import org.junit.Test

class TicketActivationCheckpointTest {

  @Test fun nativeRefusalBeforeInputRetiresOnlyThatOrdinalAndAnUncertainReplyRemainsFenced() {
    val store = TicketActivationCheckpointStore(InMemoryTicketActivationCheckpointBackend())
    val fresh = requireNotNull(store.recordFreshTicketProven("command", "revision", "attempt"))
    val first = requireNotNull(store.recordActivationDispatching(fresh, 1))
    assertEquals("not_dispatched", store.recordUncompletedStroke(first, TicketSliderGestureDispatchResult.REJECTED))
    assertEquals(fresh, store.load())
    val firstAgain = requireNotNull(store.recordActivationDispatching(fresh, 1))
    val unchanged = requireNotNull(store.recordNoTransitionProven(firstAgain))
    val retry = requireNotNull(store.recordActivationDispatching(unchanged, 2))
    assertEquals("retry_not_dispatched", store.recordUncompletedStroke(retry, TicketSliderGestureDispatchResult.REJECTED))
    assertEquals(unchanged, store.load())
    val uncertain = requireNotNull(store.recordActivationDispatching(unchanged, 2))
    assertEquals("outcome_unknown", store.recordUncompletedStroke(uncertain, TicketSliderGestureDispatchResult.UNKNOWN))
    assertEquals(TicketActivationCheckpointStage.NEEDS_ATTENTION, store.loadFor("command", "revision", "attempt")?.stage)
  }

  @Test
  fun lostDispatchAcknowledgementKeepsTheDurableReplayFenceAfterRestart() {
    var retained: TicketActivationCheckpoint? = null
    val backend = object : TicketActivationCheckpointBackend {
      override fun load() = retained
      override fun save(checkpoint: TicketActivationCheckpoint): Boolean {
        retained = checkpoint
        return checkpoint.stage != TicketActivationCheckpointStage.ACTIVATION_DISPATCHING
      }
      override fun clear(): Boolean { retained = null; return true }
    }
    val store = TicketActivationCheckpointStore(backend)
    val fresh = requireNotNull(store.recordFreshTicketProven("command", "revision", "attempt"))
    assertNull(store.recordActivationDispatching(fresh, 1))
    val restarted = TicketActivationCheckpointStore(backend)
    val dispatching = requireNotNull(restarted.loadFor("command", "revision", "attempt"))
    assertEquals(TicketActivationCheckpointStage.ACTIVATION_DISPATCHING, dispatching.stage)
    assertThrows(IllegalArgumentException::class.java) { restarted.recordActivationDispatching(dispatching, 1) }
    assertThrows(IllegalArgumentException::class.java) { restarted.recordActivationDispatching(dispatching, 2) }
    assertNull(restarted.recordFreshTicketProven("replacement", "revision", "replacement"))
    assertEquals("outcome_unknown", ticketActivationFailureTerminalPhase(dispatching))
    assertFalse(ticketActivationCheckpointSafeToClearAfterTerminalFinalization(dispatching, "command",
      activationTerminal("needs_attention", "outcome_unknown", "ticket_action_activation_outcome_unknown",
        TicketVisualActionView.UNKNOWN, false)))
  }
  @Test
  fun failedDurableCommitNeverAdmitsDispatchingCheckpoint() {
    val backend = InMemoryTicketActivationCheckpointBackend(commitSucceeds = false)
    val store = TicketActivationCheckpointStore(backend)
    val fresh = checkpoint(TicketActivationCheckpointStage.FRESH_TICKET_PROVEN)

    assertNull(store.recordActivationDispatching(fresh, 1))
    assertNull(store.load())
  }
  @Test
  fun successfulCommitWithoutMatchingReadbackIsStillUnproved() {
    val backend = InMemoryTicketActivationCheckpointBackend(persistCommittedValue = false)
    val store = TicketActivationCheckpointStore(backend)
    val fresh = checkpoint(TicketActivationCheckpointStage.FRESH_TICKET_PROVEN)

    assertNull(store.recordActivationDispatching(fresh, 1))
    assertNull(store.load())
  }

  @Test
  fun retryRequiresConclusiveNoTransitionAndNeitherOrdinalCanReplay() {
    val store = TicketActivationCheckpointStore(InMemoryTicketActivationCheckpointBackend())
    val fresh = requireNotNull(store.recordFreshTicketProven("command", "revision", "attempt"))
    val first = requireNotNull(store.recordActivationDispatching(fresh, 1))
    assertThrows(IllegalArgumentException::class.java) {
      store.recordActivationDispatching(first, 1)
    }
    assertThrows(IllegalArgumentException::class.java) {
      store.recordActivationDispatching(first, 2)
    }
    val noTransition = requireNotNull(store.recordNoTransitionProven(first))
    val second = requireNotNull(store.recordActivationDispatching(noTransition, 2))
    assertThrows(IllegalArgumentException::class.java) {
      store.recordActivationDispatching(second, 2)
    }
  }
  private fun checkpoint(
    stage: TicketActivationCheckpointStage,
    activationRevision: String = "",
    dispatchOrdinal: Int = 0
  ) = TicketActivationCheckpoint(
    commandId = "command",
    interactionRevision = "revision",
    activationAttemptId = "attempt",
    activationRevision = activationRevision,
    dispatchOrdinal = dispatchOrdinal,
    stage = stage
  )

  private fun activationTerminal(
    status: String,
    phase: String,
    reason: String,
    view: TicketVisualActionView,
    ok: Boolean,
    interactionRevision: String = "",
    activationRevision: String = ""
  ) = TicketVisualActionSnapshot(
    actionId = "attempt",
    target = TicketVisualActionTarget.REGISTER_CURRENT.wireName,
    status = status,
    phase = phase,
    currentView = view,
    reason = reason,
    completedAt = "2026-09-03T00:00:00Z",
    interactionRevision = interactionRevision,
    activationRevision = activationRevision,
    activationAttemptId = "attempt",
    terminal = true,
    ok = ok
  )
}

private class InMemoryTicketActivationCheckpointBackend(
  var commitSucceeds: Boolean = true,
  private val persistCommittedValue: Boolean = true
) : TicketActivationCheckpointBackend {
  private var value: TicketActivationCheckpoint? = null

  override fun load(): TicketActivationCheckpoint? = value

  override fun save(checkpoint: TicketActivationCheckpoint): Boolean {
    if (commitSucceeds && persistCommittedValue) value = checkpoint
    return commitSucceeds
  }

  override fun clear(): Boolean {
    if (commitSucceeds) value = null
    return commitSucceeds
  }
}
