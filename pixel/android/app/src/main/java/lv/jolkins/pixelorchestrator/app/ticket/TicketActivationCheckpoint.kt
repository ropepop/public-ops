package lv.jolkins.pixelorchestrator.app.ticket

import android.content.Context
import android.content.SharedPreferences
import java.time.Instant
import kotlinx.serialization.Serializable
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationPhysicalTouchState
import lv.jolkins.pixelorchestrator.app.phoneautomation.TicketSliderGestureDispatchResult

/**
 * The phone's dispatch checkpoint. A proved stroke also carries its original completion time
 * and opaque dated-card key so a restart can finish the same registration without new input.
 */
@Serializable
internal enum class TicketActivationCheckpointStage(val wireName: String) {
  FRESH_TICKET_PROVEN("fresh_ticket_proven"),
  ACTIVATION_DISPATCHING("activation_dispatching"),
  NO_TRANSITION_PROVEN("no_transition_proven"),
  ACTIVATION_PROVEN("activation_proven"),
  NEEDS_ATTENTION("needs_attention");

  companion object {
    fun fromWireName(value: String?): TicketActivationCheckpointStage? =
      entries.firstOrNull { it.wireName == value?.trim() }
  }
}

internal sealed interface StoredTicketActivationCheckpoint
private object UnreadableTicketActivationCheckpoint : StoredTicketActivationCheckpoint

@Serializable
internal data class TicketActivationCheckpoint(
  val commandId: String,
  val interactionRevision: String,
  val activationAttemptId: String,
  val activationRevision: String = "",
  /** Last ordinal durably admitted for physical dispatch. Zero means no stroke was admitted. */
  val dispatchOrdinal: Int = 0,
  val stage: TicketActivationCheckpointStage,
  val completedAt: String = "",
  val renewalCardKey: String = ""
) : StoredTicketActivationCheckpoint

/** Settle the original command from its durable proof before acquiring any input or capture owner. */
internal fun StoredTicketActivationCheckpoint.savedOutcome(request: TicketVisualActionRequest, completedAt: String): TicketVisualActionSnapshot? {
  if (!request.target.activatesTicket) return null
  val result = TicketVisualActionSnapshot(actionId = request.actionId, target = request.target.wireName,
    status = "needs_attention", phase = "outcome_unknown", reason = "ticket_action_activation_dispatch_uncertain",
    activationAttemptId = request.attemptId, completedAt = completedAt, terminal = true)
  if (this !is TicketActivationCheckpoint) return result
  if (commandId != request.commandId || interactionRevision != request.commandRevision ||
    activationAttemptId != request.attemptId || activationAttemptId != request.actionId) return null
  return when (stage) {
    TicketActivationCheckpointStage.FRESH_TICKET_PROVEN -> if (dispatchOrdinal == 0)
      result.copy(phase = "not_dispatched", reason = "ticket_action_activation_checkpoint_unproved") else result
    TicketActivationCheckpointStage.NO_TRANSITION_PROVEN -> if (dispatchOrdinal in 1..2)
      result.copy(phase = ticketActivationNoTransitionTerminalPhase(this), reason = ticketActivationNoTransitionTerminalReason(this),
        currentView = TicketVisualActionView.LATEST_UNACTIVATED, semanticProof = true) else result
    TicketActivationCheckpointStage.ACTIVATION_PROVEN -> if (activationRevision == ticketActivationRevision(commandId, interactionRevision, activationAttemptId))
      result.copy(status = "succeeded", phase = "activation_proven", reason = "ticket_action_registered",
        currentView = TicketVisualActionView.ACTIVATED_CURRENT, semanticProof = true, ok = true,
        activationRevision = activationRevision, interactionRevision = interactionRevision,
        completedAt = this.completedAt.ifBlank { completedAt },
        publicVisualBinding = TicketVisualRenewalBinding.fromKey(renewalCardKey)) else result
    TicketActivationCheckpointStage.ACTIVATION_DISPATCHING, TicketActivationCheckpointStage.NEEDS_ATTENTION -> result
  }
}

/** A raw-input event watermark; a quick physical down/up changes it even when the final state is idle. */
internal data class TicketActivationPhysicalTouchFence(
  val observedAtUptimeMillis: Long,
  val touchBeginCount: Long = 0L,
  val sourceGeneration: Long = 0L
)

internal fun ticketActivationPhysicalTouchFence(
  state: PhoneAutomationPhysicalTouchState
): TicketActivationPhysicalTouchFence? = state.takeIf { it.available && !it.active }?.let {
  TicketActivationPhysicalTouchFence(it.observedAtUptimeMillis, it.touchBeginCount, it.sourceGeneration)
}

internal fun ticketActivationPhysicalTouchFenceIsCurrent(
  fence: TicketActivationPhysicalTouchFence,
  state: PhoneAutomationPhysicalTouchState
): Boolean = state.available && !state.active &&
  state.observedAtUptimeMillis == fence.observedAtUptimeMillis &&
  state.touchBeginCount == fence.touchBeginCount && state.sourceGeneration == fence.sourceGeneration

internal fun ticketActivationNoTransitionTerminalPhase(
  checkpoint: TicketActivationCheckpoint
): String {
  require(checkpoint.stage == TicketActivationCheckpointStage.NO_TRANSITION_PROVEN)
  return if (checkpoint.dispatchOrdinal >= 2) "no_transition" else "retry_not_dispatched"
}

internal fun ticketActivationNoTransitionTerminalReason(
  checkpoint: TicketActivationCheckpoint
): String = if (ticketActivationNoTransitionTerminalPhase(checkpoint) == "no_transition") {
  "ticket_action_gesture_completed_no_transition"
} else {
  "ticket_action_retry_not_dispatched"
}

/** Navigation taps never establish that the separate registration stroke was dispatched. */
internal fun ticketActivationFailureTerminalPhase(
  checkpoint: TicketActivationCheckpoint?,
  provisionalPhase: String = ""
): String = when {
  checkpoint?.stage == TicketActivationCheckpointStage.NO_TRANSITION_PROVEN ->
    ticketActivationNoTransitionTerminalPhase(checkpoint)
  checkpoint?.dispatchOrdinal?.let { it > 0 } == true ||
    provisionalPhase == "outcome_unknown" -> "outcome_unknown"
  else -> "not_dispatched"
}

/**
 * A server-finalized terminal may retire only a checkpoint whose local stage proves the same
 * conclusive outcome. Dispatch uncertainty and generic attention remain as durable replay fences.
 */
internal fun ticketActivationCheckpointSafeToClearAfterTerminalFinalization(
  checkpoint: StoredTicketActivationCheckpoint,
  commandId: String,
  action: TicketVisualActionSnapshot
): Boolean {
  if (checkpoint !is TicketActivationCheckpoint || checkpoint.commandId != commandId ||
    checkpoint.activationAttemptId != action.activationAttemptId ||
    action.activationAttemptId != action.actionId ||
    !action.terminal || action.completedAt.isBlank()
  ) return false
  return when (checkpoint.stage) {
    TicketActivationCheckpointStage.FRESH_TICKET_PROVEN ->
      checkpoint.dispatchOrdinal == 0 && !action.ok &&
        action.status == "needs_attention" && action.phase == "not_dispatched" &&
        action.activationRevision.isBlank()
    TicketActivationCheckpointStage.NO_TRANSITION_PROVEN ->
      checkpoint.dispatchOrdinal in 1..2 && !action.ok && action.status == "needs_attention" &&
        action.phase == ticketActivationNoTransitionTerminalPhase(checkpoint) &&
        action.reason == ticketActivationNoTransitionTerminalReason(checkpoint) &&
        action.currentView == TicketVisualActionView.LATEST_UNACTIVATED &&
        action.activationRevision.isBlank()
    TicketActivationCheckpointStage.ACTIVATION_PROVEN ->
      action.ok && action.status == "succeeded" && action.phase == "activation_proven" &&
        action.reason == "ticket_action_registered" &&
        action.currentView == TicketVisualActionView.ACTIVATED_CURRENT &&
        action.interactionRevision == checkpoint.interactionRevision &&
        action.activationRevision.isNotBlank() &&
        action.activationRevision == checkpoint.activationRevision
    TicketActivationCheckpointStage.ACTIVATION_DISPATCHING,
    TicketActivationCheckpointStage.NEEDS_ATTENTION -> false
  }
}


internal interface TicketActivationCheckpointBackend {
  fun load(): StoredTicketActivationCheckpoint?
  fun save(checkpoint: TicketActivationCheckpoint): Boolean
  fun clear(): Boolean
}

internal class TicketActivationCheckpointStore internal constructor(
  private val backend: TicketActivationCheckpointBackend
) {
  constructor(context: Context) : this(
    SharedPreferencesTicketActivationCheckpointBackend(
      context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    )
  )

  fun load(): StoredTicketActivationCheckpoint? = backend.load()

  fun loadFor(
    commandId: String,
    interactionRevision: String,
    activationAttemptId: String
  ): TicketActivationCheckpoint? {
    val checkpoint = backend.load() as? TicketActivationCheckpoint ?: return null
    return checkpoint.takeIf {
      it.commandId == commandId.trim() &&
        it.interactionRevision == interactionRevision.trim() &&
        it.activationAttemptId == activationAttemptId.trim()
    }
  }

  fun recordFreshTicketProven(
    commandId: String,
    interactionRevision: String,
    activationAttemptId: String
  ): TicketActivationCheckpoint? {
    // A different unresolved activation owns this single durable slot. Never overwrite its
    // at-most-once history merely because the server normally serializes phone commands.
    if (backend.load() != null) return null
    return save(
      TicketActivationCheckpoint(
        commandId = commandId.trim(),
        interactionRevision = interactionRevision.trim(),
        activationAttemptId = activationAttemptId.trim(),
        stage = TicketActivationCheckpointStage.FRESH_TICKET_PROVEN
      )
    )
  }

  fun recordActivationDispatching(
    checkpoint: TicketActivationCheckpoint,
    ordinal: Int
  ): TicketActivationCheckpoint? {
    require(ordinal in 1..2) { "activation dispatch ordinal must be one or two" }
    require(ordinal > checkpoint.dispatchOrdinal) { "activation dispatch ordinal must advance" }
    require(
      ordinal == 1 && checkpoint.stage == TicketActivationCheckpointStage.FRESH_TICKET_PROVEN ||
        ordinal == 2 && checkpoint.stage == TicketActivationCheckpointStage.NO_TRANSITION_PROVEN
    ) { "activation dispatch stage does not admit ordinal $ordinal" }
    return save(
      checkpoint.copy(
        dispatchOrdinal = ordinal,
        stage = TicketActivationCheckpointStage.ACTIVATION_DISPATCHING
      )
    )
  }

  fun recordActivationProven(
    checkpoint: TicketActivationCheckpoint,
    activationRevision: String,
    completedAt: String,
    binding: TicketVisualRenewalBinding
  ): TicketActivationCheckpoint? {
    if (checkpoint.stage != TicketActivationCheckpointStage.ACTIVATION_DISPATCHING || backend.load() != checkpoint ||
      TicketVisualRenewalBinding.fromKey(binding.datedCardKey) != binding || runCatching { Instant.parse(completedAt) }.isFailure) return null
    return save(
      checkpoint.copy(
        activationRevision = activationRevision.trim(),
        completedAt = completedAt,
        renewalCardKey = binding.datedCardKey,
        stage = TicketActivationCheckpointStage.ACTIVATION_PROVEN
      )
    )
  }

  fun recordNoTransitionProven(checkpoint: TicketActivationCheckpoint): TicketActivationCheckpoint? {
    return save(checkpoint.copy(stage = TicketActivationCheckpointStage.NO_TRANSITION_PROVEN))
  }

  fun recordNeedsAttention(checkpoint: TicketActivationCheckpoint): TicketActivationCheckpoint? {
    if (checkpoint.stage == TicketActivationCheckpointStage.FRESH_TICKET_PROVEN ||
      checkpoint.stage == TicketActivationCheckpointStage.NO_TRANSITION_PROVEN
    ) {
      // These stages already prove a stronger, conclusive boundary: respectively no admitted
      // stroke, or a completed stroke with the exact ticket still unactivated. Do not replace
      // that certainty with the generic attention state.
      return checkpoint.takeIf { backend.load() == checkpoint }
    }
    return save(checkpoint.copy(stage = TicketActivationCheckpointStage.NEEDS_ATTENTION))
  }

  fun recordUncompletedStroke(dispatching: TicketActivationCheckpoint, result: TicketSliderGestureDispatchResult): String {
    require(result != TicketSliderGestureDispatchResult.COMPLETED)
    if (result == TicketSliderGestureDispatchResult.REJECTED) {
      val restored = recordDispatchCancelledBeforeInput(dispatching) ?: return "outcome_unknown"
      return ticketActivationFailureTerminalPhase(restored)
    }
    recordNeedsAttention(dispatching)
    return "outcome_unknown"
  }

  /** Only the executor's final pre-input rejection may undo an admitted, unsent stroke. */
  fun recordDispatchCancelledBeforeInput(checkpoint: TicketActivationCheckpoint): TicketActivationCheckpoint? {
    if (backend.load() != checkpoint) return null
    require(checkpoint.stage == TicketActivationCheckpointStage.ACTIVATION_DISPATCHING &&
      checkpoint.dispatchOrdinal in 1..2) { "only an unsent admitted stroke may be cancelled" }
    val previous = checkpoint.dispatchOrdinal - 1
    return save(checkpoint.copy(
      dispatchOrdinal = previous,
      stage = if (previous == 0) TicketActivationCheckpointStage.FRESH_TICKET_PROVEN
        else TicketActivationCheckpointStage.NO_TRANSITION_PROVEN
    ))
  }

  fun clearIfMatches(commandId: String, activationAttemptId: String): Boolean {
    val current = backend.load() as? TicketActivationCheckpoint ?: return false
    if (current.commandId != commandId.trim() || current.activationAttemptId != activationAttemptId.trim()) {
      return false
    }
    return backend.clear() && backend.load() == null
  }

  private fun save(checkpoint: TicketActivationCheckpoint): TicketActivationCheckpoint? {
    require(checkpoint.commandId.isNotBlank()) { "activation checkpoint command id is required" }
    require(checkpoint.interactionRevision.isNotBlank()) { "activation checkpoint interaction revision is required" }
    require(checkpoint.activationAttemptId.isNotBlank()) { "activation checkpoint attempt id is required" }
    if (backend.load() === UnreadableTicketActivationCheckpoint || !backend.save(checkpoint)) return null
    return checkpoint.takeIf { backend.load() == checkpoint }
  }

  private companion object {
    const val PREFS_NAME = "ticket_activation_checkpoint"
  }
}

internal class SharedPreferencesTicketActivationCheckpointBackend(
  private val preferences: SharedPreferences
) : TicketActivationCheckpointBackend {
  override fun load(): StoredTicketActivationCheckpoint? {
    val fields = preferences.all
    if (fields.isEmpty()) return null
    val commandId = (fields[KEY_COMMAND_ID] as? String)?.trim().orEmpty()
    val revision = (fields[KEY_INTERACTION_REVISION] as? String)?.trim().orEmpty()
    val attemptId = (fields[KEY_ATTEMPT_ID] as? String)?.trim().orEmpty()
    val stage = TicketActivationCheckpointStage.fromWireName(fields[KEY_STAGE] as? String)
    val activationRevision = fields[KEY_ACTIVATION_REVISION] ?: ""
    val ordinal = fields[KEY_DISPATCH_ORDINAL] ?: 0
    val completedAt = fields[KEY_COMPLETED_AT] ?: ""
    val renewalKey = fields[KEY_RENEWAL_CARD] ?: ""
    // Earlier checkpoints lack both renewal fields. A damaged slot still owns the phone.
    if (commandId.isBlank() || revision.isBlank() || attemptId.isBlank() || stage == null ||
      activationRevision !is String || ordinal !is Int || ordinal !in 0..2 ||
      completedAt !is String || renewalKey !is String) return UnreadableTicketActivationCheckpoint
    if ((completedAt.isNotEmpty() || renewalKey.isNotEmpty()) &&
      (stage != TicketActivationCheckpointStage.ACTIVATION_PROVEN || TicketVisualRenewalBinding.fromKey(renewalKey) == null ||
        runCatching { Instant.parse(completedAt) }.isFailure)) return UnreadableTicketActivationCheckpoint
    return TicketActivationCheckpoint(commandId, revision, attemptId, activationRevision.trim(), ordinal, stage, completedAt, renewalKey)
  }

  override fun save(checkpoint: TicketActivationCheckpoint): Boolean {
    return preferences.edit()
      .putString(KEY_COMMAND_ID, checkpoint.commandId)
      .putString(KEY_INTERACTION_REVISION, checkpoint.interactionRevision)
      .putString(KEY_ATTEMPT_ID, checkpoint.activationAttemptId)
      .putString(KEY_ACTIVATION_REVISION, checkpoint.activationRevision)
      .putString(KEY_COMPLETED_AT, checkpoint.completedAt)
      .putString(KEY_RENEWAL_CARD, checkpoint.renewalCardKey)
      .putInt(KEY_DISPATCH_ORDINAL, checkpoint.dispatchOrdinal)
      .putString(KEY_STAGE, checkpoint.stage.wireName)
      .commit()
  }

  override fun clear(): Boolean = preferences.edit().clear().commit()

  private companion object {
    const val KEY_COMMAND_ID = "command_id"
    const val KEY_INTERACTION_REVISION = "interaction_revision"
    const val KEY_ATTEMPT_ID = "activation_attempt_id"
    const val KEY_ACTIVATION_REVISION = "activation_revision"
    const val KEY_COMPLETED_AT = "completed_at"
    const val KEY_RENEWAL_CARD = "renewal_card_key"
    const val KEY_DISPATCH_ORDINAL = "dispatch_ordinal"
    const val KEY_STAGE = "stage"
  }
}
