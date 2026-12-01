package lv.jolkins.pixelorchestrator.app.ticket

import android.content.SharedPreferences
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive
import java.time.Instant

internal enum class TicketVisualActionTarget(val wireName: String, val activatesTicket: Boolean = false) {
  OPEN_LATEST_UNACTIVATED("open_latest_unactivated"),
  OPEN_LATEST_AND_REGISTER("open_latest_and_register", activatesTicket = true),
  REGISTER_CURRENT("register_current", activatesTicket = true),
  SHOW_RECENT_ACTIVATED("show_recent_activated"),
  RETURN_TO_LATEST_UNACTIVATED("return_to_latest_unactivated"),
  REDETECT_LATEST("redetect_latest"),
  PREPARE_REGISTRATION("prepare_registration"),
  REFRESH_CURRENT_TICKET("refresh_current_ticket");

  val usesNavigationProofCadence: Boolean
    get() = this == OPEN_LATEST_UNACTIVATED || this == OPEN_LATEST_AND_REGISTER || this == REDETECT_LATEST

  val executable: Boolean
    get() = this != SHOW_RECENT_ACTIVATED && this != RETURN_TO_LATEST_UNACTIVATED

  companion object {
    fun fromWireName(value: String): TicketVisualActionTarget? = entries.firstOrNull {
      it.wireName == value.trim().lowercase()
    }
  }
}

internal const val TICKET_ACTIVATION_REFRESH = "activation_ticket_refresh"

internal enum class TicketVisualActionView(val wireName: String) {
  LATEST_UNACTIVATED("latest_unactivated"),
  RECENT_ACTIVATED("recent_activated"),
  UNACTIVATED_DETAIL("unactivated_detail"),
  ACTIVATED_CURRENT("activated_current"),
  UNKNOWN("unknown")
}

@Serializable
internal data class TicketVisualActionRequest(
  val actionId: String,
  val target: TicketVisualActionTarget,
  val source: String,
  val reason: String,
  val attemptId: String,
  val expectedInteractionRevision: String,
  val scheduleId: String,
  /** Opaque Spacetime policy revision that admitted a context-switch command. */
  val policyRevision: String,
  /** Spacetime-owned business deadline validated when decoding an admitted command. */
  val switchExpiresAt: String,
  val flow: String = "",
  val refreshActivationAttemptId: String = "",
  val refreshActivationRevision: String = "",
  val commandId: String = "",
  val commandRevision: String = ""
)

@Serializable
internal data class TicketVisualActionSnapshot(
  val actionId: String = "",
  val target: String = "",
  val status: String = "idle",
  val phase: String = "idle",
  val currentView: TicketVisualActionView = TicketVisualActionView.UNKNOWN,
  val streamEpoch: Long = 0L,
  val frameSequence: Long = 0L,
  val reason: String = "",
  val completedAt: String = "",
  val interactionRevision: String = "",
  val activationRevision: String = "",
  val activationAttemptId: String = "",
  /** Typed unencoded observation was verified on the phone; video is presentation only. */
  val semanticProof: Boolean = false,
  val terminal: Boolean = false,
  val ok: Boolean = false,
  /** In-memory private proof carried to the action owner; never part of the wire result. */
  @kotlinx.serialization.Transient val proofObservation: TicketVisualActionObservation? = null,
  /** Visual renewal identity captured around the proved stroke; never part of the wire result. */
  @kotlinx.serialization.Transient val publicVisualBinding: TicketVisualRenewalBinding? = null,
  val registrationListObservation: Long = 0L,
  val registrationReadyObservation: Long = 0L
)

/** Only an old terminal journal may echo geometry into its original settlement fingerprint. */
@Serializable
internal data class RetainedTicketSliderGeometry(
  val leftBasisPoints: Int,
  val topBasisPoints: Int,
  val rightBasisPoints: Int,
  val bottomBasisPoints: Int
)

/** Durable phone-local handoff for one idempotent server settlement. */
@Serializable
internal data class TicketActionFinalizationEnvelope(
  val commandId: String,
  val commandRevision: String,
  val flow: String,
  val refreshActivationAttemptId: String,
  val refreshActivationRevision: String,
  val action: TicketVisualActionSnapshot,
  val retainedGeometry: RetainedTicketSliderGeometry? = null
)

@Serializable
internal data class TicketVisualActionJournalState(
  val commandId: String = "",
  val commandRevision: String = "",
  val flow: String = "",
  val refreshActivationAttemptId: String = "",
  val refreshActivationRevision: String = "",
  val actionId: String = "",
  val target: String = "",
  val phase: String = "",
  val intendedAnchor: String = "",
  /** The typed transition surrounding the last physical navigation input. */
  val navigationFromState: String = "",
  val navigationToState: String = "",
  /** Binds a detail opener to its card or a list recenter to the selected ticket tab. */
  val navigationAnchor: String = "",
  val redetectRecenterUsed: Boolean = false,
  val idleRefreshSearch: TicketSelfRecoveryState? = null,
  /** Exact encoded-frame watermark attached to a successful terminal visual proof. */
  val streamEpoch: Long = 0L,
  val frameSequence: Long = 0L,
  val terminalStatus: String = "",
  val terminalPhase: String = "",
  val terminalReason: String = "",
  val terminalView: String = "",
  val interactionRevision: String = "",
  val activationRevision: String = "",
  val activationAttemptId: String = "",
  val completedAt: String = "",
  val terminalOk: Boolean = false,
  val semanticProof: Boolean = false,
  /** Storage compatibility only: preserve an old terminal's exact settlement fingerprint. */
  val sliderLeftBasisPoints: Int = -1,
  val sliderTopBasisPoints: Int = -1,
  val sliderRightBasisPoints: Int = -1,
  val sliderBottomBasisPoints: Int = -1,
  val registrationListObservation: Long = 0L,
  val registrationReadyObservation: Long = 0L
) {
  val navigationDispatchUncertain: Boolean
    get() = actionId.isNotBlank() && phase == "navigation_dispatched"

  val hasRetainedTerminal: Boolean
    get() = actionId.isNotBlank() && phase == "terminal" && terminalStatus.isNotBlank()
}

internal fun TicketVisualActionJournalState.blocksRedelivery(
  request: TicketVisualActionRequest, ticketId: String, backendId: String
): Boolean {
  if (actionId.isBlank()) return false
  if (actionId != request.actionId || target != request.target.wireName) return true
  if (flow == TICKET_ACTIVATION_REFRESH || request.flow == TICKET_ACTIVATION_REFRESH) {
    return flow != request.flow || commandId != request.commandId || commandRevision != request.commandRevision ||
      refreshActivationAttemptId != request.refreshActivationAttemptId || refreshActivationRevision != request.refreshActivationRevision
  }
  if (commandId.isNotBlank() || commandRevision.isNotBlank()) {
    return commandId != request.commandId || commandRevision != request.commandRevision
  }
  // Earlier navigation journals stored only the action, target and typed successor.
  val revision = when {
    request.target == TicketVisualActionTarget.REGISTER_CURRENT -> request.expectedInteractionRevision
    request.source == "ticket_remote_schedule" && request.scheduleId == actionId -> "schedule:$actionId"
    else -> actionId
  }
  return phase !in setOf("navigation_dispatched", "navigation_reconciled") ||
    request.commandId != "$ticketId:$backendId:ticket_action_v3:$actionId" || request.commandRevision != revision
}

internal fun ticketRideExpiryRefusal(
  request: TicketVisualActionRequest,
  retained: TicketVisualActionJournalState
): String? {
  if (request.flow != "activation_expiry_reset") return null
  return if (retained.navigationDispatchUncertain) "ticket_action_navigation_dispatch_uncertain"
    else "ticket_action_visual_unproved"
}

internal fun ticketVisualActionJournalWriteProved(
  value: TicketVisualActionJournalState,
  commit: () -> Boolean,
  readBack: () -> TicketVisualActionJournalState
): Boolean {
  if (!commit()) return false
  return readBack() == value
}

private const val REDETECT_RECENTER_USED = "redetect_recenter_used"

internal fun SharedPreferences.ticketRedetectRecenterUsed(): Boolean = getBoolean(REDETECT_RECENTER_USED, false)

internal fun SharedPreferences.Editor.putTicketRedetectRecenterUsed(used: Boolean): SharedPreferences.Editor =
  putBoolean(REDETECT_RECENTER_USED, used)

/**
 * A retained success only acknowledges an already proved terminal view. An older navigation
 * journal cannot reintroduce list-only success after the target's terminal contract changes.
 */
internal fun ticketVisualTerminalViewCompatible(
  target: TicketVisualActionTarget,
  view: TicketVisualActionView
): Boolean = when (target) {
  TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
  TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED,
  TicketVisualActionTarget.REDETECT_LATEST -> view == TicketVisualActionView.LATEST_UNACTIVATED
  TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER,
  TicketVisualActionTarget.REGISTER_CURRENT -> view == TicketVisualActionView.ACTIVATED_CURRENT
  TicketVisualActionTarget.PREPARE_REGISTRATION -> view == TicketVisualActionView.UNACTIVATED_DETAIL
  TicketVisualActionTarget.SHOW_RECENT_ACTIVATED -> view == TicketVisualActionView.RECENT_ACTIVATED
  TicketVisualActionTarget.REFRESH_CURRENT_TICKET -> view in setOf(
    TicketVisualActionView.LATEST_UNACTIVATED, TicketVisualActionView.ACTIVATED_CURRENT
  )
}

internal fun retainedTicketVisualTerminalSnapshot(
  journal: TicketVisualActionJournalState,
  request: TicketVisualActionRequest,
  streamEpoch: Long,
  frameSequence: Long
): TicketVisualActionSnapshot? {
  if (!journal.hasRetainedTerminal || journal.actionId != request.actionId ||
    TicketVisualActionTarget.fromWireName(journal.target) != request.target
  ) return null
  val expectedNegativeCandidate = journal.target == TicketVisualActionTarget.REDETECT_LATEST.wireName &&
    journal.terminalReason == "ticket_action_latest_not_detected"
  val expectedNegativeValid = !expectedNegativeCandidate ||
    ticketVisualLatestNotDetectedJournalHasBoundProof(journal)
  val storedWatermarkRequired = journal.terminalOk || expectedNegativeCandidate
  val successfulWatermarkValid = !storedWatermarkRequired ||
    journal.semanticProof || (journal.streamEpoch > 0L && journal.frameSequence > 0L)
  val retainedView = TicketVisualActionView.entries.firstOrNull {
    it.wireName == journal.terminalView
  } ?: TicketVisualActionView.UNKNOWN
  // Failure journals are already terminal safety decisions and must be replayed unchanged. Only a
  // retained success needs the target/view compatibility gate.
  val renewal = journal.flow == TICKET_ACTIVATION_REFRESH
  val successfulViewValid = !journal.terminalOk || if (renewal) {
    journal.terminalStatus == "succeeded" && request.target == TicketVisualActionTarget.PREPARE_REGISTRATION && journal.terminalPhase == "registration_ready" &&
      journal.terminalReason == "ticket_action_registration_ready" && retainedView == TicketVisualActionView.UNACTIVATED_DETAIL &&
      journal.semanticProof && journal.registrationListObservation > 0L && journal.registrationReadyObservation - journal.registrationListObservation >= 1_000L &&
      journal.streamEpoch == 0L && journal.frameSequence == 0L
  } else ticketVisualTerminalViewCompatible(request.target, retainedView)
  val retainedTerminalValid = successfulWatermarkValid && successfulViewValid &&
    expectedNegativeValid
  val retainedStreamEpoch = if (renewal || expectedNegativeCandidate && !expectedNegativeValid) {
    0L
  } else {
    journal.streamEpoch.takeIf { it > 0L } ?: streamEpoch
  }
  val retainedFrameSequence = if (renewal || expectedNegativeCandidate && !expectedNegativeValid) {
    0L
  } else {
    journal.frameSequence.takeIf { it > 0L } ?: frameSequence
  }
  return TicketVisualActionSnapshot(
    actionId = journal.actionId,
    target = journal.target,
    status = when {
      !retainedTerminalValid -> "needs_attention"
      request.target.activatesTicket && !journal.terminalOk -> "needs_attention"
      else -> journal.terminalStatus
    },
    phase = if (retainedTerminalValid && journal.terminalPhase.isNotBlank()) {
      journal.terminalPhase
    } else if (retainedTerminalValid && request.target.activatesTicket) {
      if (journal.terminalOk) "activation_proven" else "outcome_unknown"
    } else if (journal.terminalOk && retainedTerminalValid) {
      "complete"
    } else if (retainedTerminalValid) {
      journal.terminalStatus
    } else {
      "needs_attention"
    },
    currentView = retainedView,
    streamEpoch = retainedStreamEpoch,
    frameSequence = retainedFrameSequence,
    reason = when {
      expectedNegativeCandidate && !expectedNegativeValid ->
        "ticket_action_frame_watermark_unproved"
      !successfulWatermarkValid -> "ticket_action_frame_watermark_unproved"
      !successfulViewValid -> "ticket_action_terminal_view_unproved"
      else -> journal.terminalReason
    },
    completedAt = journal.completedAt,
    interactionRevision = journal.interactionRevision,
    activationRevision = journal.activationRevision,
    activationAttemptId = journal.activationAttemptId,
    semanticProof = journal.semanticProof,
    registrationListObservation = journal.registrationListObservation,
    registrationReadyObservation = journal.registrationReadyObservation,
    terminal = true,
    ok = journal.terminalOk && retainedTerminalValid
  )
}

internal fun ticketVisualLatestNotDetectedJournalHasBoundProof(
  journal: TicketVisualActionJournalState
): Boolean = journal.actionId.isNotBlank() && journal.hasRetainedTerminal &&
  journal.target == TicketVisualActionTarget.REDETECT_LATEST.wireName &&
  journal.terminalStatus == "failed" &&
  journal.terminalReason == "ticket_action_latest_not_detected" &&
  journal.terminalView == TicketVisualActionView.UNKNOWN.wireName &&
  !journal.terminalOk && (journal.semanticProof || (journal.streamEpoch > 0L && journal.frameSequence > 0L)) &&
  journal.sliderLeftBasisPoints == -1 && journal.sliderTopBasisPoints == -1 &&
  journal.sliderRightBasisPoints == -1 && journal.sliderBottomBasisPoints == -1

private fun TicketVisualActionJournalState.retainedSliderGeometry(): RetainedTicketSliderGeometry? {
  if (!terminalOk || terminalView != TicketVisualActionView.LATEST_UNACTIVATED.wireName ||
    target !in setOf(
      TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED.wireName,
      TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED.wireName,
      TicketVisualActionTarget.REDETECT_LATEST.wireName
    ) || streamEpoch <= 0L || frameSequence <= 0L ||
    sliderLeftBasisPoints !in 0..10_000 || sliderTopBasisPoints !in 0..10_000 ||
    sliderRightBasisPoints !in 0..10_000 || sliderBottomBasisPoints !in 0..10_000 ||
    sliderLeftBasisPoints >= sliderRightBasisPoints ||
    sliderTopBasisPoints >= sliderBottomBasisPoints
  ) return null
  return RetainedTicketSliderGeometry(
    leftBasisPoints = sliderLeftBasisPoints,
    topBasisPoints = sliderTopBasisPoints,
    rightBasisPoints = sliderRightBasisPoints,
    bottomBasisPoints = sliderBottomBasisPoints
  )
}

internal fun ticketFinalizationMayRetireNavigationUncertainty(
  journal: TicketVisualActionJournalState,
  envelope: TicketActionFinalizationEnvelope,
  recovery: TicketSelfRecoveryState
): Boolean = ticketActionFinalizationEnvelope(journal) == envelope && envelope.action.ok &&
  journal.semanticProof && !ticketExternalPhoneInputUncertain(recovery, journal)

internal fun ticketActionFinalizationEnvelope(
  journal: TicketVisualActionJournalState
): TicketActionFinalizationEnvelope? {
  if (!journal.hasRetainedTerminal || journal.commandId.isBlank() ||
    journal.commandRevision.isBlank() || journal.completedAt.isBlank()
  ) return null
  val view = TicketVisualActionView.entries.firstOrNull {
    it.wireName == journal.terminalView
  } ?: TicketVisualActionView.UNKNOWN
  val activatesTicket = journal.target in setOf(
    "REGISTER_CURRENT", "OPEN_LATEST_AND_REGISTER", "register_current", "open_latest_and_register"
  )
  return TicketActionFinalizationEnvelope(
    commandId = journal.commandId,
    commandRevision = journal.commandRevision,
    flow = journal.flow,
    refreshActivationAttemptId = journal.refreshActivationAttemptId,
    refreshActivationRevision = journal.refreshActivationRevision,
    action = TicketVisualActionSnapshot(
      actionId = journal.actionId,
      target = journal.target,
      status = if (activatesTicket && !journal.terminalOk) {
        "needs_attention"
      } else {
        journal.terminalStatus
      },
      phase = journal.terminalPhase.ifBlank {
        when {
          activatesTicket && journal.terminalOk -> "activation_proven"
          activatesTicket -> "outcome_unknown"
          journal.terminalOk -> "complete"
          else -> journal.terminalStatus
        }
      },
      currentView = view,
      streamEpoch = journal.streamEpoch,
      frameSequence = journal.frameSequence,
      reason = journal.terminalReason,
      completedAt = journal.completedAt,
      interactionRevision = journal.interactionRevision,
      activationRevision = journal.activationRevision.takeIf { journal.terminalOk }.orEmpty(),
      activationAttemptId = journal.activationAttemptId,
      semanticProof = journal.semanticProof,
      registrationListObservation = journal.registrationListObservation,
      registrationReadyObservation = journal.registrationReadyObservation,
      terminal = true,
      ok = journal.terminalOk
    ),
    retainedGeometry = journal.retainedSliderGeometry()
  )
}

internal fun ticketVisualJournalReconciled(
  journal: TicketVisualActionJournalState,
  request: TicketVisualActionRequest,
  observation: TicketVisualActionObservation
): Boolean {
  if (!journal.navigationDispatchUncertain || journal.actionId != request.actionId ||
    TicketVisualActionTarget.fromWireName(journal.target) != request.target
  ) return false
  if (journal.navigationToState == TICKET_ACTION_LIST_TO_DISCOVERY_DETAIL) {
    return journal.navigationFromState == TicketVisualPhoneState.TICKET_LIST.wireName &&
      journal.navigationAnchor.isBlank() &&
      request.target in setOf(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
        TicketVisualActionTarget.REDETECT_LATEST) &&
      ticketVisualDiscoveryDetailAnchor(observation) != null
  }
  if (request.target == TicketVisualActionTarget.REDETECT_LATEST) {
    val recenterEdge = TicketListClippedEdge.entries.firstOrNull { it.navigationDestination == journal.navigationToState }
    if (recenterEdge != null) {
      val previousOpeners = journal.navigationAnchor.substringAfter('|', "")
        .split(',').filter { it.isNotEmpty() }
      val newlyDatedOpener = observation.cards.any {
        it.registrationBounds != null && it.validityCurrent != null && it.anchor !in previousOpeners
      }
      return journal.redetectRecenterUsed &&
        journal.navigationFromState == TicketVisualPhoneState.TICKET_LIST.wireName &&
        observation.ticketListSelection() == journal.navigationAnchor.substringBefore('|') &&
        observation.listOpenerClip == null && (previousOpeners.isEmpty() || newlyDatedOpener) &&
        (observation.latestRegistrationCard()?.validityCurrent == true || observation.redetectDiscoveryBounds() != null)
    }
    if (journal.navigationToState == TICKET_ACTION_LIST_TO_SINGLE_USE) {
      return observation.state in setOf(TicketVisualPhoneState.TICKET_LIST,
        TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY) &&
        observation.timeTicketsTabBounds != null && observation.ticketsTabBounds == null
    }
    if (journal.navigationToState == TICKET_ACTION_LIST_TO_TIME) {
      return observation.state in setOf(TicketVisualPhoneState.TICKET_LIST,
        TicketVisualPhoneState.TICKETS_TIME_EMPTY) &&
        observation.ticketsTabBounds != null && observation.timeTicketsTabBounds == null
    }
  }
  val recordedToState = TicketVisualPhoneState.fromWireName(journal.navigationToState)
  if (recordedToState != TicketVisualPhoneState.UNKNOWN) {
    if (recordedToState == TicketVisualPhoneState.TICKET_LIST &&
      journal.navigationFromState == TicketVisualPhoneState.VIVI_HOME.wireName &&
      observation.state == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY
    ) return true
    if (recordedToState == TicketVisualPhoneState.TICKET_LIST &&
      journal.navigationFromState == TicketVisualPhoneState.VIVI_HOME.wireName &&
      request.target == TicketVisualActionTarget.REDETECT_LATEST &&
      observation.state == TicketVisualPhoneState.TICKETS_TIME_EMPTY
    ) return true
    if (recordedToState == TicketVisualPhoneState.TICKET_LIST &&
      journal.navigationFromState == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY.wireName &&
      request.target == TicketVisualActionTarget.REDETECT_LATEST &&
      observation.state == TicketVisualPhoneState.TICKETS_TIME_EMPTY
    ) return true
    if (recordedToState == TicketVisualPhoneState.TICKET_LIST &&
      journal.navigationFromState == TicketVisualPhoneState.TICKETS_TIME_EMPTY.wireName &&
      request.target == TicketVisualActionTarget.REDETECT_LATEST &&
      observation.state == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY
    ) return true
    if (observation.state != recordedToState) return false
    if (recordedToState == TicketVisualPhoneState.TICKET_LIST &&
      request.target == TicketVisualActionTarget.REDETECT_LATEST
    ) {
      if (journal.navigationFromState == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY.wireName &&
        observation.ticketsTabBounds == null) return false
      if (journal.navigationFromState == TicketVisualPhoneState.TICKETS_TIME_EMPTY.wireName &&
        observation.timeTicketsTabBounds == null) return false
    }
    return when (recordedToState) {
      TicketVisualPhoneState.TICKET_LIST -> true
      TicketVisualPhoneState.UNACTIVATED_DETAIL,
      TicketVisualPhoneState.ACTIVATED_DETAIL ->
        journal.navigationAnchor.isNotBlank() &&
          observation.currentAnchor.isNotBlank()
      else -> false
    }
  }

  // Backward compatibility for the pre-transition journal. That journal could only describe
  // list-to-detail taps and always required the intended card identity.
  if (journal.intendedAnchor.isBlank()) return false
  val expectedState = when (request.target) {
    TicketVisualActionTarget.SHOW_RECENT_ACTIVATED -> TicketVisualPhoneState.ACTIVATED_DETAIL
    TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
    TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER,
    TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED -> TicketVisualPhoneState.UNACTIVATED_DETAIL
    else -> return false
  }
  return observation.state == expectedState && observation.currentAnchor == journal.intendedAnchor
}

internal class TicketVisualObservationDeadline(
  private val startedAt: Long,
  private val initialTimeout: Long,
  private val convergence: Long,
  private val recoveryTimeout: Long
) {
  var until = startedAt + initialTimeout
    private set
  private var convergenceExtended = convergence == 0L

  fun extend(recover: () -> Boolean): Boolean {
    if (!convergenceExtended) {
      convergenceExtended = true
      until += convergence
      if (recover()) until = maxOf(until, startedAt + recoveryTimeout)
      return true
    }
    if (!recover()) return false
    val replacement = startedAt + maxOf(initialTimeout + convergence, recoveryTimeout)
    if (replacement <= until) return false
    until = replacement
    return true
  }
}

internal class TicketVisualCaptureRecoveryBudget {
  var consumed: Boolean = false
    private set

  fun consumeIfCaptureWasInterrupted(
    baselineStreamEpoch: Long,
    currentStreamEpoch: Long,
    baselineRestartCount: Long,
    currentRestartCount: Long,
    completedProbeSeen: Boolean
  ): Boolean {
    if (consumed) return false
    val interrupted = !completedProbeSeen ||
      currentRestartCount > baselineRestartCount ||
      baselineStreamEpoch > 0L && currentStreamEpoch > 0L &&
      currentStreamEpoch != baselineStreamEpoch
    if (!interrupted) return false
    consumed = true
    return true
  }
}

internal fun parseTicketVisualActionRequest(payload: JsonObject): TicketVisualActionRequest? {
  val versionValue = payload["version"]
  require(versionValue == null || versionValue is JsonPrimitive) { "action version is not a primitive" }
  val version = (versionValue as? JsonPrimitive)?.intOrNull ?: return null
  if (version != 3) return null
  val actionId = payload.string("actionId").trim()
  val target = TicketVisualActionTarget.fromWireName(payload.string("target")) ?: return null
  val attemptId = payload.string("attemptId").trim()
  val expectedRevision = payload.string("expectedInteractionRevision").trim()
  val policyRevision = payload.string("policyRevision").trim()
  val switchExpiresAt = payload.string("switchExpiresAt").trim()
  val flow = payload.string("flow").trim()
  val refreshActivationAttemptId = payload.string("activationAttemptId").trim()
  val refreshActivationRevision = payload.string("activationRevision").trim()
  if (actionId.isBlank() || actionId.length > 128) return null
  val renewalSource = payload.string("source") == "ticket_remote_activation_refresh"
  if (target == TicketVisualActionTarget.PREPARE_REGISTRATION || flow == TICKET_ACTIVATION_REFRESH || renewalSource || payload.string("reason") == "activation_refresh_requested") {
    if (flow != TICKET_ACTIVATION_REFRESH || !renewalSource || target != TicketVisualActionTarget.PREPARE_REGISTRATION ||
      payload.string("reason") != "activation_refresh_requested" || attemptId.isNotBlank() || expectedRevision.isNotBlank() ||
      policyRevision.isNotBlank() || switchExpiresAt.isNotBlank() || payload.string("scheduleId").isNotBlank() ||
      refreshActivationAttemptId.isBlank() || refreshActivationRevision.isBlank()) return null
  } else if (target == TicketVisualActionTarget.REFRESH_CURRENT_TICKET &&
    (flow != "idle_ticket_refresh" || payload.string("source") != "ticket_remote_idle_refresh" ||
      attemptId.isNotBlank() || expectedRevision.isNotBlank())
  ) return null
  if (target.activatesTicket && attemptId != actionId) return null
  if (target == TicketVisualActionTarget.REGISTER_CURRENT && expectedRevision.isBlank()) return null
  val switchesView = target in setOf(
    TicketVisualActionTarget.SHOW_RECENT_ACTIVATED,
    TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED
  )
  if (switchesView && (policyRevision.isBlank() || switchExpiresAt.isBlank())) return null
  if (policyRevision.length > 128 || switchExpiresAt.length > 64) return null
  if (switchExpiresAt.isNotBlank() && runCatching { Instant.parse(switchExpiresAt) }.isFailure) return null
  if (flow.length > 64 || refreshActivationAttemptId.length > 128 ||
    refreshActivationRevision.length > 128
  ) return null
  if (flow == "activation_expiry_reset" && (
      target != TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED ||
        refreshActivationAttemptId.isBlank() || refreshActivationRevision.isBlank()
    )
  ) return null
  return TicketVisualActionRequest(
    actionId = actionId,
    target = target,
    source = payload.string("source").take(64),
    reason = payload.string("reason").take(160),
    attemptId = attemptId,
    expectedInteractionRevision = expectedRevision.take(128),
    scheduleId = payload.string("scheduleId").take(128),
    policyRevision = policyRevision,
    switchExpiresAt = switchExpiresAt,
    flow = flow,
    refreshActivationAttemptId = refreshActivationAttemptId,
    refreshActivationRevision = refreshActivationRevision
  )
}

private fun JsonObject.string(key: String): String {
  val value = this[key]
  require(value == null || value is JsonPrimitive) { "action field is not a primitive" }
  val text = (value as? JsonPrimitive)?.contentOrNull.orEmpty()
  require(java.nio.charset.StandardCharsets.UTF_8.newEncoder().canEncode(text)) { "invalid action input" }
  return text
}

@Serializable
internal data class TicketVisualProbeBounds(
  val left: Int,
  val top: Int,
  val right: Int,
  val bottom: Int
) {
  val width: Int get() = (right - left).coerceAtLeast(0)
  val height: Int get() = (bottom - top).coerceAtLeast(0)
  val centerX: Int get() = (left + right) / 2
  val centerY: Int get() = (top + bottom) / 2
}

@Serializable
internal data class TicketVisualCardAnchor(
  val anchor: String,
  val bounds: TicketVisualProbeBounds,
  val registrationBounds: TicketVisualProbeBounds? = null,
  /** Registered-status strip that opens the already-activated Aztec detail. */
  val activatedDetailBounds: TicketVisualProbeBounds? = null,
  val latest: Boolean = false,
  val validityCurrent: Boolean? = null,
  val validityDay: Long? = null,
  val pastEnd: Boolean = false
) {
  fun navigationBoundsFor(target: TicketVisualActionTarget): TicketVisualProbeBounds? = when (target) {
    TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
    TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER,
    TicketVisualActionTarget.REDETECT_LATEST -> registrationBounds
    else -> null
  }

}

internal enum class TicketVisualPhoneState(val wireName: String) {
  ACTIVATED_DETAIL("activated_detail"),
  UNACTIVATED_DETAIL("unactivated_detail"),
  TICKET_LIST("ticket_list"),
  TICKETS_SINGLE_USE_EMPTY("tickets_single_use_empty"),
  TICKETS_TIME_EMPTY("tickets_time_empty"),
  VIVI_HOME("vivi_home"),
  VIVI_NOTICE("vivi_notice"),
  VIVI_PROFILE("vivi_profile"),
  VIVI_OTHER_TAB("vivi_other_tab"),
  LOGIN_REQUIRED("login_required"),
  BLOCKED("blocked"),
  UNKNOWN("unknown");

  companion object {
    fun fromWireName(value: String): TicketVisualPhoneState = entries.firstOrNull {
      it.wireName == value
    } ?: UNKNOWN
  }
}

internal enum class TicketViviBottomTab(val wireName: String) {
  HOME("home"),
  TICKETS("tickets"),
  PROFILE("profile"),
  MENU("menu"),
  NONE("");

  companion object {
    fun fromWireName(value: String): TicketViviBottomTab = entries.firstOrNull {
      it.wireName == value
    } ?: NONE
  }
}

@Serializable
internal data class TicketVisualActionObservation(
  val probeId: Long,
  val state: TicketVisualPhoneState,
  val currentAnchor: String = "",
  val sliderBounds: TicketVisualProbeBounds? = null,
  val controlCodeBounds: TicketVisualProbeBounds? = null,
  val backBounds: TicketVisualProbeBounds? = null,
  val ticketsTabBounds: TicketVisualProbeBounds? = null,
  val timeTicketsTabBounds: TicketVisualProbeBounds? = null,
  val bottomTab: TicketViviBottomTab = TicketViviBottomTab.NONE,
  val cards: List<TicketVisualCardAnchor> = emptyList(),
  val atMillis: Long = 0L,
  val captureStartUs: Long = 0L,
  /** Optional native capture-call completion; timing only, never an input authority. */
  val captureCompleteUs: Long = 0L,
  /** Local helper generation; never supplied by a browser or persisted in a result. */
  val captureGeneration: Long = 0L,
  /** Exact validity-pair card identity from a full action probe, never an input freshness proof. */
  val detailCardAnchor: String = "",
  /** Private full-probe verdict only; missing or ambiguous date pairs remain unknown. */
  val detailValidityCurrent: Boolean? = null,
  val detailValidityDay: Long? = null,
  /** Private provisional opener; no list-date identity or activation authority. */
  val discoveryBounds: TicketVisualProbeBounds? = null,
  val listOpenerClip: TicketListClippedEdge? = null,
  /** Requested classifier detail identity, before action-local card selection rewrites currentAnchor. */
  @kotlinx.serialization.Transient val classifiedDetailAnchor: String = "",
  val detailPastEnd: Boolean = false,
  /** Helper acceptance time on the second capture of a requested pair, on the capture clock. */
  @kotlinx.serialization.Transient val pairRequestedAtMillis: Long = 0L
) {
  /** Bounded work counters for this private capture. Excluded from equality and wire state. */
  @kotlinx.serialization.Transient
  var captureOnlyDiagnostics: Map<String, String> = emptyMap()

  fun timeTicketsNavigationBoundsFor(target: TicketVisualActionTarget): TicketVisualProbeBounds? =
    timeTicketsTabBounds.takeIf {
      state == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY && target in setOf(
        TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
        TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER,
        TicketVisualActionTarget.REDETECT_LATEST
      )
    }

  /**
   * A repeated redetection can begin on the Time-tickets tab left selected by the prior cycle.
   * Only redetection may use the separately proved opposite-tab target to re-check Single-use
   * before returning to Time-tickets; no other action inherits this extra navigation authority.
   */
  fun singleUseTicketsNavigationBoundsFor(target: TicketVisualActionTarget): TicketVisualProbeBounds? =
    ticketsTabBounds.takeIf {
      state == TicketVisualPhoneState.TICKETS_TIME_EMPTY &&
        target == TicketVisualActionTarget.REDETECT_LATEST
    }

  fun latestRegistrationCard(): TicketVisualCardAnchor? = cards.singleOrNull {
    it.latest && it.registrationBounds != null
  }

  fun unusedDiscoveryBoundsFor(target: TicketVisualActionTarget): TicketVisualProbeBounds? =
    discoveryBounds.takeIf { state == TicketVisualPhoneState.TICKET_LIST && target in setOf(
      TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED, TicketVisualActionTarget.REDETECT_LATEST) }

  fun uniqueActivatedDetailCard(): TicketVisualCardAnchor? = cards.singleOrNull {
    it.activatedDetailBounds != null
  }


}

internal const val TICKET_ACTION_LIST_TO_SINGLE_USE = "ticket_list_to_single_use"
internal const val TICKET_ACTION_LIST_TO_TIME = "ticket_list_to_time"
internal const val TICKET_ACTION_LIST_TO_DISCOVERY_DETAIL = "ticket_list_to_discovery_detail"
@Serializable
internal enum class TicketListClippedEdge(val wireName: String, val navigationDestination: String?) {
  TOP("top", "ticket_list_recenter_top"), BOTTOM("bottom", "ticket_list_recenter_bottom"),
  BOTH("both", null), AMBIGUOUS("ambiguous", null)
}

internal fun TicketVisualActionObservation.ticketListSelection(): String? =
  if (provedListTab() == null) null else if (timeTicketsTabBounds != null) "single_use" else "time"

internal fun TicketVisualActionObservation.redetectRecenterJournalAnchor(tab: String): String {
  val visibleOpeners = cards.filter { it.registrationBounds != null }.map { it.anchor }.distinct().sorted()
  return "$tab|${visibleOpeners.joinToString(",").ifEmpty { if (discoveryBounds != null) "unreadable" else "" }}"
}

internal fun TicketVisualActionObservation.redetectDiscoveryBounds(): TicketVisualProbeBounds? =
  unusedDiscoveryBoundsFor(TicketVisualActionTarget.REDETECT_LATEST).takeIf { cards.none { card -> card.registrationBounds != null } }

internal fun TicketVisualActionObservation.redetectRecenterEdge(
  target: TicketVisualActionTarget,
  used: Boolean
): TicketListClippedEdge? = listOpenerClip?.takeIf {
  it.navigationDestination != null && target == TicketVisualActionTarget.REDETECT_LATEST && !used &&
    ticketListSelection() != null
}

internal fun ticketVisualDiscoveryDetailAnchor(observation: TicketVisualActionObservation): String? =
  observation.detailCardAnchor.takeIf {
    it.isNotBlank() && observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
      ticketViviReauthTerminalReadyObservation(observation) && observation.detailValidityCurrent == true &&
      observation.detailValidityDay == java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()
  }

/** An old card supplies no ticket tap; redetection may inspect only a proved opposite tab. */
internal fun ticketVisualRedetectListTabTarget(
  observation: TicketVisualActionObservation,
  returnedToTime: Boolean
): Pair<TicketVisualProbeBounds, String>? {
  if (observation.state != TicketVisualPhoneState.TICKET_LIST || observation.listOpenerClip != null ||
    observation.cards.any { it.registrationBounds != null }
  ) return null
  return when {
    observation.ticketsTabBounds != null && observation.timeTicketsTabBounds == null &&
      !returnedToTime -> observation.ticketsTabBounds to TICKET_ACTION_LIST_TO_SINGLE_USE
    observation.timeTicketsTabBounds != null && observation.ticketsTabBounds == null ->
      observation.timeTicketsTabBounds to TICKET_ACTION_LIST_TO_TIME
    else -> null
  }
}

internal fun ticketVisualObservationsAgree(
  first: TicketVisualActionObservation,
  second: TicketVisualActionObservation,
  geometryTolerance: Int = 3
): Boolean {
  if (first.state != second.state) return false
  val detailOverlay = first.state == TicketVisualPhoneState.UNACTIVATED_DETAIL ||
    first.state == TicketVisualPhoneState.ACTIVATED_DETAIL
  if (!detailOverlay && first.bottomTab != second.bottomTab) return false
  val anchorsAgree = first.currentAnchor == second.currentAnchor
  if (!anchorsAgree) return false
  if (first.detailCardAnchor != second.detailCardAnchor) return false
  if (first.detailValidityCurrent != second.detailValidityCurrent) return false
  if (first.detailValidityDay != second.detailValidityDay || first.detailPastEnd != second.detailPastEnd) return false
  if (!ticketVisualGeometryAgrees(first, second, geometryTolerance, detailOverlay)) return false
  return ticketVisualCardsAgree(first, second, geometryTolerance)
}

/** Private diagnostic bits: state=1, identity=2, geometry=4, validity=8, cards/tab=16. */
internal fun ticketVisualObservationDisagreementMask(
  first: TicketVisualActionObservation,
  second: TicketVisualActionObservation,
  geometryTolerance: Int = 3
): Long {
  val detailOverlay = first.state == TicketVisualPhoneState.UNACTIVATED_DETAIL ||
    first.state == TicketVisualPhoneState.ACTIVATED_DETAIL
  var mask = 0L
  if (first.state != second.state) mask = mask or 1L
  if (first.currentAnchor != second.currentAnchor || first.detailCardAnchor != second.detailCardAnchor) mask = mask or 2L
  if (!ticketVisualGeometryAgrees(first, second, geometryTolerance, detailOverlay)) mask = mask or 4L
  if (first.detailValidityCurrent != second.detailValidityCurrent || first.detailValidityDay != second.detailValidityDay ||
    first.detailPastEnd != second.detailPastEnd) mask = mask or 8L
  if (!detailOverlay && first.bottomTab != second.bottomTab || !ticketVisualCardsAgree(first, second, geometryTolerance)) mask = mask or 16L
  return mask
}

private fun ticketVisualGeometryAgrees(first: TicketVisualActionObservation, second: TicketVisualActionObservation,
  geometryTolerance: Int, detailOverlay: Boolean): Boolean =
  boundsAgree(first.sliderBounds, second.sliderBounds, geometryTolerance) &&
    boundsAgree(first.controlCodeBounds, second.controlCodeBounds, geometryTolerance) &&
    boundsAgree(first.backBounds, second.backBounds, geometryTolerance) &&
    boundsAgree(first.discoveryBounds, second.discoveryBounds, geometryTolerance) &&
    first.listOpenerClip == second.listOpenerClip &&
    (detailOverlay || boundsAgree(first.ticketsTabBounds, second.ticketsTabBounds, geometryTolerance) &&
      boundsAgree(first.timeTicketsTabBounds, second.timeTicketsTabBounds, geometryTolerance))

private fun ticketVisualCardsAgree(first: TicketVisualActionObservation, second: TicketVisualActionObservation,
  geometryTolerance: Int): Boolean {
  val firstCards = first.cards.sortedWith(compareBy<TicketVisualCardAnchor> { it.anchor }
    .thenBy { it.bounds.top })
  val secondCards = second.cards.sortedWith(compareBy<TicketVisualCardAnchor> { it.anchor }
    .thenBy { it.bounds.top })
  if (firstCards.size != secondCards.size) return false
  return firstCards.zip(secondCards).all { (left, right) ->
    left.anchor == right.anchor && left.latest == right.latest &&
      left.validityCurrent == right.validityCurrent && left.validityDay == right.validityDay && left.pastEnd == right.pastEnd &&
      boundsAgree(left.bounds, right.bounds, geometryTolerance) &&
      boundsAgree(left.registrationBounds, right.registrationBounds, geometryTolerance) &&
      boundsAgree(left.activatedDetailBounds, right.activatedDetailBounds, geometryTolerance)
  }
}

/**
 * Retains the last usable visual candidate while a single observation window is extended.
 * UNKNOWN animation frames never erase a candidate unless the caller explicitly accepts UNKNOWN,
 * and distinct probe ids plus the existing tap-grade agreement remain mandatory.
 */
internal class TicketVisualObservationConsensus {
  private var previous: TicketVisualActionObservation? = null
  private var nextUsefulCaptureUs = 0L
  var acceptedPairStartUs: Long? = null
    private set

  fun reset() {
    previous = null
    nextUsefulCaptureUs = 0L
    acceptedPairStartUs = null
  }

  fun nextCaptureDelayMillis(nowMillis: Long): Long =
    ((nextUsefulCaptureUs + 999L) / 1_000L - nowMillis).coerceIn(0L, TicketCaptureCadenceScheduler.TRANSITION_RECHECK_MILLIS)

  /** The agreeing pair that produced the last acceptance: the retained prior capture
   * and the accepted one. Null unless the last offer was accepted. */
  @Synchronized fun acceptedPair(last: TicketVisualActionObservation):
    Pair<TicketVisualActionObservation, TicketVisualActionObservation>? =
    if (acceptedPairStartUs != null) previous?.let { it to last } else null

  fun offer(
    current: TicketVisualActionObservation,
    allowUnknown: Boolean = false,
    acceptStable: (TicketVisualActionObservation) -> Boolean = { true },
    minimumPairSpanMillis: Long = 0L
  ): TicketVisualActionObservation? {
    acceptedPairStartUs = null
    nextUsefulCaptureUs = 0L
    if (current.state == TicketVisualPhoneState.UNKNOWN && !allowUnknown) return null
    val prior = previous
    val agrees = prior != null && prior.probeId > 0L && current.probeId > prior.probeId &&
      prior.captureGeneration > 0L && current.captureGeneration == prior.captureGeneration &&
      prior.captureStartUs > 0L && current.captureStartUs > prior.captureStartUs &&
      ticketVisualObservationsAgree(prior, current)
    if (!agrees) {
      previous = current
      return null
    }
    val earliest = requireNotNull(prior).captureStartUs + minimumPairSpanMillis.coerceAtLeast(0L) * 1_000L
    if (current.captureStartUs < earliest) {
      nextUsefulCaptureUs = earliest
      return null
    }
    if (!acceptStable(current)) {
      nextUsefulCaptureUs = current.captureStartUs + TicketCaptureCadenceScheduler.TRANSITION_RECHECK_MILLIS * 1_000L
      return null
    }
    acceptedPairStartUs = prior.captureStartUs
    return current
  }
}

internal fun ticketVisualObservationIsFreshForDispatch(
  observation: TicketVisualActionObservation,
  nowMillis: Long,
  maxAgeMillis: Long
): Boolean {
  val capturedAtMillis = observation.captureStartUs / 1_000L
  return observation.probeId > 0L && observation.atMillis > 0L &&
    observation.captureStartUs > 0L && capturedAtMillis >= observation.atMillis &&
    nowMillis >= capturedAtMillis &&
    nowMillis - capturedAtMillis <= maxAgeMillis.coerceAtLeast(0L)
}


private fun boundsAgree(
  first: TicketVisualProbeBounds?,
  second: TicketVisualProbeBounds?,
  tolerance: Int
): Boolean {
  if (first == null || second == null) return first == second
  return kotlin.math.abs(first.left - second.left) <= tolerance &&
    kotlin.math.abs(first.top - second.top) <= tolerance &&
    kotlin.math.abs(first.right - second.right) <= tolerance &&
    kotlin.math.abs(first.bottom - second.bottom) <= tolerance
}

internal fun ticketVisualResultView(
  target: TicketVisualActionTarget,
  finalState: TicketVisualPhoneState
): TicketVisualActionView = when {
  finalState == TicketVisualPhoneState.UNACTIVATED_DETAIL -> TicketVisualActionView.LATEST_UNACTIVATED
  finalState == TicketVisualPhoneState.ACTIVATED_DETAIL -> TicketVisualActionView.ACTIVATED_CURRENT
  else -> TicketVisualActionView.UNKNOWN
}

/**
 * The expected negative redetection result is valid only after this command moved from the proved
 * empty Single-use tab to a separately proved empty Time-tickets tab. Its public view remains
 * unknown so no caller can mistake absence for a latest-unactivated ticket.
 */
internal fun ticketVisualRedetectLatestNotDetectedObservation(
  target: TicketVisualActionTarget,
  navigationFromState: TicketVisualPhoneState,
  observation: TicketVisualActionObservation
): Boolean = target == TicketVisualActionTarget.REDETECT_LATEST &&
  navigationFromState == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY &&
  observation.state == TicketVisualPhoneState.TICKETS_TIME_EMPTY &&
  observation.currentAnchor.isBlank() &&
  observation.sliderBounds == null &&
  observation.controlCodeBounds == null &&
  observation.backBounds == null &&
  observation.ticketsTabBounds != null &&
  observation.timeTicketsTabBounds == null &&
  observation.cards.isEmpty()

internal fun ticketVisualLatestNotDetectedTerminalHasBoundProof(
  snapshot: TicketVisualActionSnapshot
): Boolean = !snapshot.ok && snapshot.terminal &&
  snapshot.target == TicketVisualActionTarget.REDETECT_LATEST.wireName &&
  snapshot.status == "failed" && snapshot.phase == "failed" &&
  snapshot.currentView == TicketVisualActionView.UNKNOWN &&
  snapshot.reason == "ticket_action_latest_not_detected" &&
  (snapshot.semanticProof || (snapshot.streamEpoch > 0L && snapshot.frameSequence > 0L))


internal fun ticketRegistrationProofMatchesVisualDetail(
  proof: TicketRegistrationProof,
  visualAnchor: String
): Boolean {
  val encoder = java.nio.charset.StandardCharsets.UTF_8.newEncoder()
  return encoder.canEncode(proof.ticketAnchor) && encoder.canEncode(proof.detailAnchor) && encoder.canEncode(visualAnchor) &&
    proof.ticketAnchor.isNotBlank() &&
    proof.detailAnchor.isNotBlank() &&
    visualAnchor.isNotBlank() &&
    proof.detailAnchor == visualAnchor
}

@Serializable
internal data class TicketRegistrationProofGateResult(
  val proof: TicketRegistrationProof?,
  val failureReason: String?
)

/** Converts only the exact scheduled proof alias into the action revision that consumes it. */
internal fun ticketRegistrationProofRevisionForRegisterCurrent(
  proofRevision: String,
  expectedRevision: String
): String? = expectedRevision.takeIf {
  val encoder = java.nio.charset.StandardCharsets.UTF_8.newEncoder()
  encoder.canEncode(proofRevision) && encoder.canEncode(it) && it.isNotBlank() && (
    proofRevision == it ||
      !it.startsWith("schedule:") && proofRevision == "schedule:$it"
  )
}


/** Keeps the durable list-card identity separate from the fresh phone-local detail signature. */
internal fun ticketRegistrationProofForCurrentVisualAction(
  proof: TicketRegistrationProof?,
  request: TicketVisualActionRequest,
  observation: TicketVisualActionObservation
): TicketRegistrationProofGateResult {
  val genericFailure = TicketRegistrationProofGateResult(
    proof = null,
    failureReason = "ticket_action_interaction_revision_unproved"
  )
  if (request.target != TicketVisualActionTarget.REGISTER_CURRENT || proof == null) {
    return genericFailure
  }
  val normalizedRevision = ticketRegistrationProofRevisionForRegisterCurrent(
    proof.interactionRevision,
    request.expectedInteractionRevision
  ) ?: return genericFailure
  val candidate = proof.takeIf {
    observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
      observation.sliderBounds != null &&
      it.status == "unactivated_ready" &&
      it.ticketAnchor.isNotBlank() &&
      (it.interactionRevision.startsWith("pc-") || (it.streamEpoch > 0L && it.frameSequence > 0L))
  } ?: return genericFailure
  if (!ticketRegistrationProofMatchesVisualDetail(candidate, observation.currentAnchor)) {
    return TicketRegistrationProofGateResult(
      proof = null,
      failureReason = "ticket_action_detail_identity_conflict"
    )
  }
  return TicketRegistrationProofGateResult(
    proof = candidate.copy(interactionRevision = normalizedRevision),
    failureReason = null
  )
}

/**
 * A stable ticket-list observation proves the exact card and its tap bounds. Once that single
 * tap produces the expected typed detail view, keep the card's opaque identity as the cross-view
 * identity while retaining the independently recognized detail identity in the registration proof.
 */
internal fun ticketVisualObservationAfterCardSelection(
  observation: TicketVisualActionObservation,
  selectedAnchor: String
): TicketVisualActionObservation = if (
  selectedAnchor.isNotBlank() && observation.state in setOf(
    TicketVisualPhoneState.UNACTIVATED_DETAIL,
    TicketVisualPhoneState.ACTIVATED_DETAIL
  )
) {
  observation.copy(currentAnchor = selectedAnchor)
} else {
  observation
}

/**
 * The completed gesture proves this activation. Retain its recognized list-card identity for
 * later switching across capture restarts; the pre-gesture detail signature is helper-local.
 * Missing date recognition keeps the existing exact-identity fallback and fails closed if a
 * later switch cannot prove it. Other post-gesture states never inherit registration identity.
 */
internal fun ticketVisualActivationObservationAfterCompletedGesture(
  observation: TicketVisualActionObservation?,
  provenAnchor: String,
  dispatchEpoch: Long,
  currentEpoch: Long,
  dispatchCaptureGeneration: Long,
  currentCaptureGeneration: Long
): TicketVisualActionObservation? {
  if (observation == null || dispatchEpoch <= 0L || currentEpoch != dispatchEpoch ||
    dispatchCaptureGeneration <= 0L || currentCaptureGeneration != dispatchCaptureGeneration ||
    observation.captureGeneration != dispatchCaptureGeneration) return null
  if (observation.state == TicketVisualPhoneState.ACTIVATED_DETAIL && provenAnchor.isNotBlank()) {
    return observation.copy(currentAnchor = observation.detailCardAnchor.ifBlank { provenAnchor })
  }
  return observation
}


/**
 * A registration started from prove_current has only the detail signature (d_...) as its recent
 * activated identity. In that case the unique registered-status target proves which list control
 * may be tapped, while the freshly reopened detail must retain and match that exact signature.
 * Date-derived card identities keep the normal cross-view rebinding behavior.
 */
internal fun ticketVisualTerminalIntendedAnchor(
  prior: TicketVisualActionJournalState,
  observation: TicketVisualActionObservation?
): String = prior.intendedAnchor.ifBlank { observation?.currentAnchor.orEmpty() }
