package lv.jolkins.pixelorchestrator.app.ticket

import android.content.SharedPreferences
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

internal class TicketVisualActionJournalStore(private val preferences: SharedPreferences, private val json: Json,
  private val renewalSelection: TicketPublicRenewalSelectionStore,
  private val onTerminal: () -> Unit) {
  fun finish(request: TicketVisualActionRequest, snapshot: TicketVisualActionSnapshot,
    beforeCommit: (TicketVisualActionJournalState) -> Boolean): Boolean {
    val prior = load()
    val sameActionPrior = prior.takeIf {
      it.actionId == request.actionId && it.target == request.target.wireName
    } ?: TicketVisualActionJournalState()
    val terminalJournal = TicketVisualActionJournalState(
      commandId = request.commandId,
      commandRevision = request.commandRevision,
      flow = request.flow,
      refreshActivationAttemptId = request.refreshActivationAttemptId,
      refreshActivationRevision = request.refreshActivationRevision,
      actionId = request.actionId,
      target = request.target.wireName,
      phase = "terminal",
      intendedAnchor = ticketVisualTerminalIntendedAnchor(sameActionPrior, snapshot.proofObservation),
      navigationFromState = sameActionPrior.navigationFromState,
      navigationToState = sameActionPrior.navigationToState,
      navigationAnchor = sameActionPrior.navigationAnchor,
      streamEpoch = snapshot.streamEpoch,
      frameSequence = snapshot.frameSequence,
      terminalStatus = snapshot.status,
      terminalPhase = snapshot.phase,
      terminalReason = snapshot.reason,
      terminalView = snapshot.currentView.wireName,
      interactionRevision = snapshot.interactionRevision,
      activationRevision = snapshot.activationRevision,
      activationAttemptId = snapshot.activationAttemptId,
      completedAt = snapshot.completedAt,
      terminalOk = snapshot.ok,
      semanticProof = snapshot.semanticProof,
      registrationListObservation = snapshot.registrationListObservation,
      registrationReadyObservation = snapshot.registrationReadyObservation
    )
    if (prior.hasRetainedTerminal) return prior == terminalJournal
    if (!beforeCommit(sameActionPrior)) return false
    // persist() can wake the publisher immediately. A replayed checkpoint takes this same path.
    if (snapshot.ok && request.target.activatesTicket &&
      !renewalSelection.saveRegistration(snapshot, snapshot.publicVisualBinding)) return false
    return persist(terminalJournal)
  }

  fun load(): TicketVisualActionJournalState {
    return TicketVisualActionJournalState(
      commandId = preferences.getString("command_id", "").orEmpty(),
      commandRevision = preferences.getString("command_revision", "").orEmpty(),
      flow = preferences.getString("flow", "").orEmpty(),
      refreshActivationAttemptId = preferences.getString("refresh_activation_attempt_id", "").orEmpty(),
      refreshActivationRevision = preferences.getString("refresh_activation_revision", "").orEmpty(),
      actionId = preferences.getString("action_id", "").orEmpty(),
      target = preferences.getString("target", "").orEmpty(),
      phase = preferences.getString("phase", "").orEmpty(),
      intendedAnchor = preferences.getString("intended_anchor", "").orEmpty(),
      navigationFromState = preferences.getString("navigation_from_state", "").orEmpty(),
      navigationToState = preferences.getString("navigation_to_state", "").orEmpty(),
      navigationAnchor = preferences.getString("navigation_anchor", "").orEmpty(),
      redetectRecenterUsed = preferences.ticketRedetectRecenterUsed(),
      idleRefreshSearch = preferences.getString("idle_refresh_search", null)?.let { encoded ->
        runCatching { json.decodeFromString<TicketSelfRecoveryState>(encoded) }.getOrNull()
      },
      streamEpoch = preferences.getLong("stream_epoch", 0L),
      frameSequence = preferences.getLong("frame_sequence", 0L),
      terminalStatus = preferences.getString("terminal_status", "").orEmpty(),
      terminalPhase = preferences.getString("terminal_phase", "").orEmpty(),
      terminalReason = preferences.getString("terminal_reason", "").orEmpty(),
      terminalView = preferences.getString("terminal_view", "").orEmpty(),
      interactionRevision = preferences.getString("interaction_revision", "").orEmpty(),
      activationRevision = preferences.getString("activation_revision", "").orEmpty(),
      activationAttemptId = preferences.getString("activation_attempt_id", "").orEmpty(),
      completedAt = preferences.getString("completed_at", "").orEmpty(),
      terminalOk = preferences.getBoolean("terminal_ok", false),
      semanticProof = preferences.getBoolean("semantic_proof", false),
      registrationListObservation = preferences.getLong("registration_list_observation", 0L),
      registrationReadyObservation = preferences.getLong("registration_ready_observation", 0L),
      sliderLeftBasisPoints = preferences.getInt("slider_left_basis_points", -1),
      sliderTopBasisPoints = preferences.getInt("slider_top_basis_points", -1),
      sliderRightBasisPoints = preferences.getInt("slider_right_basis_points", -1),
      sliderBottomBasisPoints = preferences.getInt("slider_bottom_basis_points", -1)
    )
  }

  fun persist(value: TicketVisualActionJournalState): Boolean {
    val persisted = ticketVisualActionJournalWriteProved(
      value = value,
      commit = {
        preferences.edit()
          .putString("command_id", value.commandId)
          .putString("command_revision", value.commandRevision)
          .putString("flow", value.flow)
          .putString("refresh_activation_attempt_id", value.refreshActivationAttemptId)
          .putString("refresh_activation_revision", value.refreshActivationRevision)
          .putString("action_id", value.actionId)
          .putString("target", value.target)
          .putString("phase", value.phase)
          .putString("intended_anchor", value.intendedAnchor)
          .putString("navigation_from_state", value.navigationFromState)
          .putString("navigation_to_state", value.navigationToState)
          .putString("navigation_anchor", value.navigationAnchor)
          .putTicketRedetectRecenterUsed(value.redetectRecenterUsed)
          .putString("idle_refresh_search", value.idleRefreshSearch?.let { json.encodeToString(it) })
          .putLong("stream_epoch", value.streamEpoch)
          .putLong("frame_sequence", value.frameSequence)
          .putString("terminal_status", value.terminalStatus)
          .putString("terminal_phase", value.terminalPhase)
          .putString("terminal_reason", value.terminalReason)
          .putString("terminal_view", value.terminalView)
          .putString("interaction_revision", value.interactionRevision)
          .putString("activation_revision", value.activationRevision)
          .putString("activation_attempt_id", value.activationAttemptId)
          .putString("completed_at", value.completedAt)
          .putBoolean("terminal_ok", value.terminalOk)
          .putBoolean("semantic_proof", value.semanticProof)
          .putLong("registration_list_observation", value.registrationListObservation)
          .putLong("registration_ready_observation", value.registrationReadyObservation)
          .putInt("slider_left_basis_points", value.sliderLeftBasisPoints)
          .putInt("slider_top_basis_points", value.sliderTopBasisPoints)
          .putInt("slider_right_basis_points", value.sliderRightBasisPoints)
          .putInt("slider_bottom_basis_points", value.sliderBottomBasisPoints)
          .commit()
      },
      readBack = ::load
    )
    if (persisted && value.hasRetainedTerminal) onTerminal()
    return persisted
  }

  fun clear(actionId: String): Boolean {
    if (preferences.getString("action_id", "") != actionId) return true
    return preferences.edit().clear().commit() &&
      preferences.getString("action_id", "").isNullOrBlank()
  }
}
