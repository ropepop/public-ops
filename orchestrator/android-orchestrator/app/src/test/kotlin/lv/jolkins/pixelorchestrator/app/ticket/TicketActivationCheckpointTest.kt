package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketActivationCheckpointTest {
  @Test
  fun anAlreadyProvenScreenCanBeCommittedWhenNoOldCheckpointExists() {
    assertEquals(
      TicketActivationRecoveryAction.COMMIT_PROVEN_RESULT,
      ticketActivationRecoveryAction(null, TicketActivationRecoveryScreen.ACTIVATED)
    )
    assertEquals(
      TicketActivationRecoveryAction.NONE,
      ticketActivationRecoveryAction(null, TicketActivationRecoveryScreen.UNUSED)
    )
  }

  @Test
  fun freshProofResumesOnlyOnTheSameUnusedAction() {
    val checkpoint = checkpoint(TicketActivationCheckpointStage.FRESH_TICKET_PROVEN)
    assertEquals(
      TicketActivationRecoveryAction.RESUME_ACTIVATION,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.UNUSED)
    )
    assertEquals(
      TicketActivationRecoveryAction.COMMIT_PROVEN_RESULT,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.ACTIVATED)
    )
    assertEquals(
      TicketActivationRecoveryAction.NEEDS_ATTENTION,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.AMBIGUOUS)
    )
  }

  @Test
  fun dispatchingGestureNeverRetriesOnAnUnusedOrAmbiguousScreen() {
    val checkpoint = checkpoint(TicketActivationCheckpointStage.ACTIVATION_DISPATCHING)
    assertEquals(
      TicketActivationRecoveryAction.COMMIT_PROVEN_RESULT,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.ACTIVATED)
    )
    assertEquals(
      TicketActivationRecoveryAction.NEEDS_ATTENTION,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.UNUSED)
    )
    assertEquals(
      TicketActivationRecoveryAction.NEEDS_ATTENTION,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.AMBIGUOUS)
    )
  }

  @Test
  fun provenResultCommitsWithoutASecondGesture() {
    val checkpoint = checkpoint(
      stage = TicketActivationCheckpointStage.ACTIVATION_PROVEN,
      activationRevision = "activation-revision"
    )
    assertEquals(
      TicketActivationRecoveryAction.COMMIT_PROVEN_RESULT,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.ACTIVATED)
    )
    assertEquals(
      TicketActivationRecoveryAction.NEEDS_ATTENTION,
      ticketActivationRecoveryAction(checkpoint, TicketActivationRecoveryScreen.UNUSED)
    )
  }

  @Test
  fun committedResultOnlyAcknowledgesAndNeedsAttentionIsTerminal() {
    assertEquals(
      TicketActivationRecoveryAction.ACKNOWLEDGE_ONLY,
      ticketActivationRecoveryAction(
        checkpoint(TicketActivationCheckpointStage.ACTIVATION_COMMITTED),
        TicketActivationRecoveryScreen.AMBIGUOUS
      )
    )
    assertEquals(
      TicketActivationRecoveryAction.NEEDS_ATTENTION,
      ticketActivationRecoveryAction(
        checkpoint(TicketActivationCheckpointStage.NEEDS_ATTENTION),
        TicketActivationRecoveryScreen.ACTIVATED
      )
    )
  }

  @Test
  fun storeKeepsOnlyOpaqueCheckpointAndClearsMatchingAction() {
    val backend = InMemoryTicketActivationCheckpointBackend()
    val store = TicketActivationCheckpointStore(backend)
    val fresh = store.recordFreshTicketProven("command", "revision", "attempt")
    val dispatching = store.recordActivationDispatching(fresh)
    val proven = store.recordActivationProven(dispatching, "activation")
    assertEquals(proven, store.loadFor("command", "revision", "attempt"))
    assertNull(store.loadFor("other-command", "revision", "attempt"))
    assertFalse(store.clearIfMatches("command", "other-attempt"))
    assertTrue(store.clearIfMatches("command", "attempt"))
    assertNull(store.load())
  }

  private fun checkpoint(
    stage: TicketActivationCheckpointStage,
    activationRevision: String = ""
  ) = TicketActivationCheckpoint(
    commandId = "command",
    interactionRevision = "revision",
    activationAttemptId = "attempt",
    activationRevision = activationRevision,
    stage = stage
  )
}

private class InMemoryTicketActivationCheckpointBackend : TicketActivationCheckpointBackend {
  private var value: TicketActivationCheckpoint? = null

  override fun load(): TicketActivationCheckpoint? = value

  override fun save(checkpoint: TicketActivationCheckpoint) {
    value = checkpoint
  }

  override fun clear() {
    value = null
  }
}

class TicketSliderGestureContractTest {
  @Test
  fun activationStartsAtThumbAndReleasesAtTheMatchingUsableEnd() {
    val contract = ticketSliderGestureContract(
      TicketViviGraphicBounds(left = 100, top = 400, right = 500, bottom = 500),
      durationMillis = 800L
    )
    assertEquals(150, contract.startX)
    assertEquals(450, contract.endX)
    assertEquals(800L, contract.durationMillis)
    assertTrue(contract.endX > contract.startX)
  }

  @Test
  fun narrowBoundsStillProduceAValidSingleTrack() {
    val contract = ticketSliderGestureContract(
      TicketViviGraphicBounds(left = 10, top = 20, right = 30, bottom = 80)
    )
    assertEquals(40, contract.startX)
    assertEquals(40, contract.endX)
    assertTrue(contract.durationMillis > 0L)
  }
}
