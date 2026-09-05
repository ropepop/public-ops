package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class TicketVisualTerminalOwnershipTest {
  private val action = TicketVisualActionSnapshot(
    actionId = "test-action", target = "open_latest_and_register", status = "needs_attention",
    phase = "outcome_unknown", currentView = TicketVisualActionView.UNKNOWN,
    streamEpoch = 7L, frameSequence = 68L, reason = "ticket_action_frame_watermark_unproved",
    completedAt = "2026-09-05T07:22:49.945123999Z", activationAttemptId = "test-action",
    terminal = true, ok = false
  )
  private val retained = TicketActionFinalizationEnvelope(
    "test-command", "test-revision", "reset_and_activate", "", "", action
  )
  private val durable = action.copy(phase = "not_dispatched",
    currentView = TicketVisualActionView.LATEST_UNACTIVATED,
    completedAt = "2026-09-05T07:22:49.945123Z")

  @Test
  fun navigationOnlyCannotChangeRegistrationNotDispatchedToUnknown() {
    assertEquals("not_dispatched", ticketActivationFailureTerminalPhase(null, "not_dispatched"))
    val fresh = TicketActivationCheckpoint("test-command", "test-revision", "test-action",
      stage = TicketActivationCheckpointStage.FRESH_TICKET_PROVEN)
    assertEquals("not_dispatched", ticketActivationFailureTerminalPhase(fresh, "not_dispatched"))
  }

  @Test
  fun checkpointDispatchAndExplicitUncertaintyNeverBecomeNoDispatch() {
    val checkpoint = TicketActivationCheckpoint("test-command", "test-revision", "test-action",
      dispatchOrdinal = 1, stage = TicketActivationCheckpointStage.ACTIVATION_DISPATCHING)
    assertEquals("outcome_unknown", ticketActivationFailureTerminalPhase(checkpoint, "not_dispatched"))
    assertEquals("outcome_unknown", ticketActivationFailureTerminalPhase(null, "outcome_unknown"))
    val unchanged = checkpoint.copy(stage = TicketActivationCheckpointStage.NO_TRANSITION_PROVEN)
    assertEquals("retry_not_dispatched", ticketActivationFailureTerminalPhase(unchanged))
    assertEquals("no_transition", ticketActivationFailureTerminalPhase(unchanged.copy(dispatchOrdinal = 2)))
  }

  @Test
  fun legacyAcknowledgmentUsesOnlyTheAlreadySettledServerResult() {
    val acknowledgment = ticketVisualLegacyTerminalAcknowledgment(retained, durable)
    assertEquals(retained.copy(action = durable), acknowledgment)
    assertEquals("outcome_unknown", retained.action.phase)
    // The existing worker completes the original retained envelope only after server ack.
    // Its uncertain checkpoint must survive that local acknowledgment.
    val uncertain = TicketActivationCheckpoint("test-command", "test-revision", "test-action",
      dispatchOrdinal = 1, stage = TicketActivationCheckpointStage.NEEDS_ATTENTION)
    assertFalse(ticketActivationCheckpointSafeToClearAfterTerminalFinalization(
      uncertain, retained.commandId, retained.action))
  }

  @Test
  fun changedResultIdentityTimingWatermarkOrMeaningCannotAcknowledgeLegacyJournal() {
    listOf(
      durable.copy(actionId = "other-action"), durable.copy(target = "register_current"),
      durable.copy(status = "failed"), durable.copy(phase = "outcome_unknown"),
      durable.copy(currentView = TicketVisualActionView.ACTIVATED_CURRENT),
      durable.copy(reason = "ticket_action_visual_unproved"),
      durable.copy(streamEpoch = 8L), durable.copy(frameSequence = 69L),
      durable.copy(completedAt = "2026-09-05T07:22:49.946Z"),
      durable.copy(completedAt = "2026-09-05T07:22:49.945124Z"),
      durable.copy(completedAt = "invalid"), durable.copy(activationAttemptId = "other-action"),
      durable.copy(activationRevision = "test-activation"), durable.copy(ok = true),
      durable.copy(terminal = false)
    ).forEach { assertNull(ticketVisualLegacyTerminalAcknowledgment(retained, it)) }
  }

  @Test
  fun onlyTheKnownFailedCombinedShapeMayUseLegacyAcknowledgment() {
    listOf(
      action.copy(target = "register_current"), action.copy(phase = "not_dispatched"),
      action.copy(phase = "no_transition"), action.copy(reason = "ticket_action_visual_unproved"),
      action.copy(activationAttemptId = "other-action"), action.copy(activationRevision = "revision"),
      action.copy(streamEpoch = 0L), action.copy(frameSequence = 0L),
      action.copy(currentView = TicketVisualActionView.LATEST_UNACTIVATED),
      action.copy(ok = true), action.copy(terminal = false)
    ).forEach { assertNull(ticketVisualLegacyTerminalAcknowledgment(retained.copy(action = it), durable)) }
  }
}
