package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.Serializable
import java.time.Instant
import java.util.UUID
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull

internal const val TICKET_CONTROL_OBSERVATION_TTL_MILLIS = 3_000L
internal const val TICKET_PENDING_RECOVERY_REASON = "ticket_action_recovery_pending"
private const val CLOCK_ANCHOR_MAX_AGE_MILLIS = 30_000L
// Cover every eligible private capture until a matching viewer picture expires.
private const val SLIDER_CLASSIFIED_CAPTURE_LIMIT = (TICKET_CONTROL_OBSERVATION_TTL_MILLIS /
  TicketCaptureCadenceScheduler.ACTIVE_INTERVAL_MILLIS).toInt() + 1
// A paint-only frame can never match the random UUID of a phone-control session.
private const val SLIDER_PREVIEW_CONTEXT = "pc-00000000-0000-4000-8000-000000000000:1"

// The classifier downsamples its input probe before reporting slider geometry.
internal fun ticketPhoneControlBounds(bounds: TicketVisualProbeBounds?) = bounds?.let {
  TicketCaptureGeometry.normalizeProbeBounds(it,
    TicketVisualActionClassifier.SAMPLE_WIDTH, TicketVisualActionClassifier.SAMPLE_HEIGHT)
}

internal data class TicketSliderFrameMark(
  val contextRevision: String,
  val bounds: TicketNormalizedBounds,
  val pictureContext: String
)

private data class TicketSliderPictureKey(
  val streamEpoch: Long,
  val captureGeneration: Long,
  val anchor: String,
  val bounds: TicketNormalizedBounds,
  val inputAvailable: Boolean,
  val recoveryPending: Boolean
)

private data class TicketSliderPicture(val key: TicketSliderPictureKey, val context: String, val busy: Boolean)

private data class TicketOpenLatestPictureHandoff(
  val actionId: String,
  val proofCaptureStartUs: Long,
  val sliderBounds: TicketVisualProbeBounds?,
  val neutralized: Boolean = false,
  val settled: Boolean = false
)

internal fun ticketSliderPictureRecoveryPending(
  recovery: TicketSelfRecoveryState,
  journal: TicketVisualActionJournalState,
  freshOpenLatestOwner: String?
): Boolean = ticketSelfRecoveryInputUncertain(recovery) || journal.navigationDispatchUncertain &&
  (journal.actionId != freshOpenLatestOwner || journal.target != TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED.wireName)

internal fun ticketActionRawDetailProof(terminal: TicketVisualActionObservation): TicketVisualActionObservation? =
  terminal.takeIf { it.probeId > 0L && it.classifiedDetailAnchor.isNotBlank() }
    ?.copy(currentAnchor = terminal.classifiedDetailAnchor)

private fun TicketVisualActionObservation.sliderPictureKey(
  streamEpoch: Long,
  inputAvailable: Boolean,
  recoveryPending: Boolean
): TicketSliderPictureKey? {
  if (streamEpoch <= 0L || captureGeneration <= 0L || state != TicketVisualPhoneState.UNACTIVATED_DETAIL ||
    currentAnchor.isBlank()) return null
  return ticketPhoneControlBounds(sliderBounds)?.let {
    TicketSliderPictureKey(streamEpoch, captureGeneration, currentAnchor, it, inputAvailable, recoveryPending)
  }
}

/** Private capture identity stays on the phone; only the opaque revision leaves it. */
@Serializable
internal data class TicketPhoneControlObservation(
  val contextRevision: String,
  val sequence: Long,
  val observation: TicketVisualActionObservation?,
  val busy: Boolean,
  val reason: String,
  val inputAvailable: Boolean = true,
  val pictureContext: String = "",
  val pictureBusy: Boolean = false,
  @kotlinx.serialization.Transient val inputFence: TicketRegistrationEvidenceFence? = null,
  @kotlinx.serialization.Transient val registrationValidityDay: Long? = null
)

private fun TicketPhoneControlObservation.readyDetail(nowMillis: Long): TicketVisualActionObservation? =
  observation?.takeIf { source ->
    inputAvailable && !busy && reason.isEmpty() && source.currentAnchor.isNotBlank() &&
      source.captureStartUs > 0L && nowMillis - source.captureStartUs / 1_000L in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS &&
      (source.state == TicketVisualPhoneState.ACTIVATED_DETAIL ||
        inputFence != null && registrationValidityDay == currentTicketValidityDay() &&
          ticketRegistrationObservationIsFresh(source, inputFence, nowMillis))
  }

private fun currentTicketValidityDay(): Long =
  java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()

/** Captured state only: admission and protected input remain owned by the action executor. */
@Serializable
internal data class TicketRegistrationEvidenceFence(
  val streamEpoch: Long,
  val captureGeneration: Long,
  val inputGeneration: Long,
  val windowId: Int,
  val touchGeneration: Long,
  val validAfterMillis: Long
)

@Serializable
internal data class TicketRegistrationVisualEvidence(
  val contextRevision: String,
  val first: TicketVisualActionObservation,
  val second: TicketVisualActionObservation,
  val fence: TicketRegistrationEvidenceFence,
  @kotlinx.serialization.Transient val admissionBinding: TicketRegistrationAdmission? = null
) {
  fun isFresh(nowMillis: Long): Boolean =
    first.captureStartUs < second.captureStartUs &&
      ticketRegistrationObservationIsFresh(first, fence, nowMillis) &&
      ticketRegistrationObservationIsFresh(second, fence, nowMillis) &&
      ticketVisualObservationsAgree(first, second)
}

internal fun ticketActionMayPrepareLiveEvidence(action: TicketVisualActionSnapshot,
  mutationMayHaveDispatched: Boolean): Boolean = !mutationMayHaveDispatched && when (action.target) {
    TicketVisualActionTarget.REGISTER_CURRENT.wireName -> action.phase in setOf(
      "awaiting_visual_proof", "starting_visual_stream", "preparing_registration_input", "dispatching_registration_gesture")
    TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED.wireName,
    TicketVisualActionTarget.REDETECT_LATEST.wireName -> action.phase in setOf(
      "awaiting_visual_proof", "starting_visual_stream", "applying_visual_navigation")
    else -> false
  }

private fun ticketRegistrationObservationIsFresh(
  observation: TicketVisualActionObservation,
  fence: TicketRegistrationEvidenceFence,
  nowMillis: Long
): Boolean {
  val capturedAtMillis = observation.captureStartUs / 1_000L
  return fence.streamEpoch > 0 && fence.captureGeneration > 0 && fence.inputGeneration > 0 && fence.windowId >= 0 &&
    observation.captureStartUs > 0L && observation.captureGeneration == fence.captureGeneration &&
    capturedAtMillis >= fence.validAfterMillis && capturedAtMillis <= observation.atMillis &&
    nowMillis - capturedAtMillis in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS &&
    observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
    observation.currentAnchor.isNotBlank() && ticketPhoneControlBounds(observation.sliderBounds) != null
}

/** Immutable receipt binding; its one requested reproof is owned by the state lock. */
internal class TicketRegistrationAdmission(
  val revision: String,
  val observation: TicketVisualActionObservation,
  val fence: TicketRegistrationEvidenceFence,
  val touch: TicketActivationPhysicalTouchFence,
  val captureRestartCount: Long
) {
  var reproofRequested = false
    internal set
}

internal data class TicketRegistrationDateEvidence(
  val validityProof: TicketVisualActionObservation,
  val liveEvidence: TicketRegistrationVisualEvidence,
  val retainedCandidate: TicketRegistrationCandidate? = null
)

internal enum class TicketRegistrationEvidenceFailure(val wireName: String) {
  CURRENT_FENCE_UNAVAILABLE("current_fence_unavailable"), STORED_FENCE_MISSING("stored_fence_missing"),
  FENCE_CHANGED("fence_changed"), CONTEXT_CHANGED("context_changed"),
  OBSERVATION_STALE("observation_stale"), OBSERVATION_UNQUALIFIED("observation_unqualified"),
  PAIR_TIMEOUT("pair_timeout"), PAIR_INCOMPLETE("pair_incomplete"),
  GENERATION_CHANGED("generation_changed"), PREPARATION_CHANGED("preparation_changed"),
  PHYSICAL_TOUCH_CHANGED("physical_touch_changed"),
  STORED_FENCE_CHANGED("stored_fence_changed"), CURRENT_FENCE_CHANGED("current_fence_changed"),
  ADMISSION_CHANGED("admission_changed"),
  DATE_STATE_CHANGED("date_state_changed"), DATE_IDENTITY_CHANGED("date_identity_changed"),
  DATE_CAPTURE_CHANGED("date_capture_changed"), DATE_CAPTURE_PRE_FENCE("date_capture_pre_fence"),
  DATE_VALIDITY_UNPROVED("date_validity_unproved"), DATE_OBSERVATION_UNQUALIFIED("date_observation_unqualified"),
  DATE_OBSERVATION_STALE("date_observation_stale"),
  ACTION_GENERATION_CHANGED("action_generation_changed"), MUTATION_GENERATION_CHANGED("mutation_generation_changed"),
  STREAM_EPOCH_CHANGED("stream_epoch_changed"), CAPTURE_SOURCE_CHANGED("capture_source_changed"),
  PANEL_LEASE_CHANGED("panel_lease_changed"), FOCUSED_INPUT_CHANGED("focused_input_changed"),
  DATE_CACHE_MISSING("date_cache_missing"), DATE_CACHE_CONTEXT_CHANGED("date_cache_context_changed"),
  DATE_CACHE_FENCE_CHANGED("date_cache_fence_changed"), PAIR_IDENTITY_CHANGED("pair_identity_changed"),
  PAIR_GEOMETRY_CHANGED("pair_geometry_changed")
}

/** One lifetime per service, independent of capture/codec generations and connections. */
internal class TicketPhoneControlState(
  val sessionId: String = "pc-${UUID.randomUUID()}",
  private val pictureNowUs: () -> Long = { 0L }
) {
  private var pictureCapturedThroughUs = 0L
  private var picture: TicketSliderPicture? = null
  private var pictureHandoff: TicketOpenLatestPictureHandoff? = null
  private var classifiedSliderCaptures = ArrayDeque<Long>()
  private var handoffPreviewCaptures: ArrayDeque<Long>? = null
  @Volatile var sliderFrameLatestObservationAhead = 0L
    private set
  @Volatile var lastSliderMarkOmission: String? = null
    private set
  private var contextCounter = 0L
  private var sequence = 0L
  private var capturedThroughUs = 0L
  private var contextKey: List<Any?>? = null
  private var registrationFirst: TicketVisualActionObservation? = null
  private var viewingPrevious: TicketVisualActionObservation? = null
  private var registrationFence: TicketRegistrationEvidenceFence? = null
  private var registrationDate: Triple<String, TicketRegistrationEvidenceFence, TicketVisualActionObservation>? = null
  private var fullObservation: TicketVisualActionObservation? = null
  private var fullObservationBinding: Pair<String, TicketRegistrationEvidenceFence>? = null
  private var contextStartedAtCaptureUs = 0L
  @Synchronized fun recordFullObservation(observation: TicketVisualActionObservation, fence: TicketRegistrationEvidenceFence? = null) {
    if (observation.detailValidityDay != null && observation.captureStartUs >= (fullObservation?.captureStartUs ?: 0L)) {
      val retainedBinding = fullObservationBinding.takeIf { observation.captureStartUs == fullObservation?.captureStartUs }
      if (observation.captureStartUs > (fullObservation?.captureStartUs ?: 0L) ||
        ticketVisualObservationIsFreshForDispatch(observation, observation.captureStartUs / 1_000L, TICKET_CONTROL_OBSERVATION_TTL_MILLIS - 1L))
        fullObservation = observation
      val proof = fullObservation ?: return
      val current = updates.value
      fullObservationBinding = retainedBinding ?: fence?.takeIf { it == viewingFence &&
        proof.captureStartUs >= contextStartedAtCaptureUs && current.observation?.state == proof.state &&
        current.observation?.currentAnchor == proof.currentAnchor && current.observation?.sliderBounds == proof.sliderBounds
      }?.let { current.contextRevision to it }
    }
  }
  @Synchronized fun latestDatedObservation(): TicketVisualActionObservation? = fullObservation
  @Synchronized fun unhealthyUnusedRecoverySnapshot(binding: TicketRegistrationCandidateBinding,
    nowMillis: Long): TicketVisualActionObservation? {
    val full = fullObservation ?: return null
    val current = updates.value
    if (current.contextRevision != binding.revision || fullObservationBinding != (binding.revision to binding.fence) ||
      viewingFence != binding.fence || full.state != TicketVisualPhoneState.UNACTIVATED_DETAIL ||
      full.captureGeneration != binding.fence.captureGeneration ||
      full.currentAnchor != binding.anchor || full.sliderBounds != binding.slider ||
      full.captureStartUs / 1_000L < binding.fence.validAfterMillis ||
      !ticketVisualObservationIsFreshForDispatch(full, nowMillis, TICKET_CONTROL_OBSERVATION_TTL_MILLIS - 1L)) return null
    val today = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()
    return full.takeIf { it.detailValidityCurrent == false || it.detailValidityDay?.let { day -> day != today } == true }
  }
  @Synchronized fun healthyRecoverySnapshot(fence: TicketRegistrationEvidenceFence?, nowMillis: Long,
    saved: TicketSelfRecoveryState): TicketVisualActionObservation? {
    val current = updates.value
    val full = fullObservation ?: return null
    if (!saved.permitsPassiveDetail(full) || fence == null || fullObservationBinding != (current.contextRevision to fence) ||
      viewingFence != fence || viewingPreviousFence != fence ||
      current.busy || !current.inputAvailable || current.reason.isNotBlank() ||
      saved.pending != null || saved.interruptedNavigation != null || saved.attention ||
      (!saved.completed && saved != TicketSelfRecoveryState()) ||
      full.captureStartUs / 1_000L < fence.validAfterMillis ||
      !ticketVisualObservationIsFreshForDispatch(full, nowMillis, TICKET_CONTROL_OBSERVATION_TTL_MILLIS - 1L) ||
      !ticketViewingGoalReady(viewingPrevious, current.observation, full, fence.captureGeneration, nowMillis)) return null
    return full
  }
  private var viewingFence: TicketRegistrationEvidenceFence? = null
  private var viewingPreviousFence: TicketRegistrationEvidenceFence? = null
  val updates = MutableStateFlow(TicketPhoneControlObservation("$sessionId:0", 0, null, false, "phone_session_started"))

  @Synchronized
  fun observe(
    observation: TicketVisualActionObservation,
    busy: Boolean,
    evidenceFence: TicketRegistrationEvidenceFence? = null,
    inputAvailable: Boolean = true,
    recoveryPending: Boolean = false,
    inputFence: TicketRegistrationEvidenceFence? = evidenceFence,
    streamEpoch: Long = inputFence?.streamEpoch ?: 0L,
    pictureRecoveryPending: Boolean = recoveryPending,
    validSliderGeometry: Boolean = true
  ) {
    // The stderr reader may repeat or deliver an old probe after a newer capture.
    if (observation.captureStartUs <= capturedThroughUs) return
    capturedThroughUs = observation.captureStartUs
    val key = observation.sliderPictureKey(streamEpoch, inputAvailable, pictureRecoveryPending)
    pictureHandoff?.let {
      if (key == null || key != picture?.key || observation.sliderBounds != it.sliderBounds || recoveryPending) {
        pictureHandoff = null
        handoffPreviewCaptures = null
      }
    }
    val handoff = pictureHandoff
    val currentPicture = if (observation.captureStartUs > pictureCapturedThroughUs) {
      val current = picture
      val pictureBusy = busy || handoff?.settled == false
      picture = when {
        key == null -> null
        current?.key != key -> newPicture(key, busy)
        current.busy == pictureBusy -> current
        !pictureBusy && handoff?.settled == true -> current.copy(busy = false)
        else -> newPicture(key, busy)
      }
      if (picture?.context != current?.context) handoffPreviewCaptures = null
      if (picture?.context != current?.context || (handoff?.settled == true && picture?.busy == false)) {
        pictureHandoff = null
      }
      picture
    } else {
      // An exact in-flight classification can prove the picture without crossing the input cutoff.
      if (handoff?.neutralized == true && observation.captureStartUs > handoff.proofCaptureStartUs) {
        handoffPreviewCaptures?.rememberSliderCapture(observation.captureStartUs)
      }
      null
    }
    val focused = inputFence?.takeIf { it.streamEpoch == streamEpoch && it.captureGeneration == observation.captureGeneration }
    val nextKey = listOf(streamEpoch, observation.captureGeneration, focused, observation.state,
      observation.currentAnchor, observation.sliderBounds, inputAvailable, recoveryPending, validSliderGeometry)
    val previous = updates.value
    val prior = previous.observation
    viewingPrevious = prior
    viewingPreviousFence = viewingFence
    viewingFence = evidenceFence
    registrationFirst = prior?.takeIf {
      nextKey == contextKey && evidenceFence != null && evidenceFence == registrationFence &&
        ticketVisualObservationsAgree(it, observation)
    }
    registrationFence = evidenceFence.takeIf {
      it == focused && inputAvailable && !recoveryPending && observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
        observation.currentAnchor.isNotBlank() && observation.sliderBounds != null
    }
    if (registrationFence == null) registrationFirst = null
    if (nextKey != contextKey) {
      contextStartedAtCaptureUs = observation.captureStartUs
      registrationDate = null
      fullObservationBinding = null
      contextCounter++
      contextKey = nextKey
    }
    val revision = "$sessionId:$contextCounter"
    val requestedAt = observation.pairRequestedAtMillis
    val first = registrationFirst
    val fence = registrationFence
    if (!busy && fence != null && first != null && requestedAt > 0L &&
      first.probeId > 0L && first.probeId == observation.probeId - 1 &&
      first.captureStartUs / 1_000L >= requestedAt && first.captureStartUs < observation.captureStartUs) {
      // Both captures already agreed in this input context. The helper clock proves their request boundary.
      val dated = observation.copy(atMillis = requestedAt)
      if (ticketRegistrationDateProofIsCurrent(dated, observation.currentAnchor, fence, observation.atMillis)) {
        recordFullObservation(dated, fence)
        registrationDate = Triple(revision, fence, dated)
      }
    }
    val date = listOfNotNull(
      fullObservation?.takeIf { fullObservationBinding == (revision to inputFence) ||
        it.captureStartUs == observation.captureStartUs && it.captureGeneration == observation.captureGeneration },
      registrationDate?.takeIf { it.first == revision && it.second == inputFence }?.third
    ).maxByOrNull { it.captureStartUs }
    // Fast samples omit dates. A full proof survives only within this exact context and calendar day.
    val validityDay = when {
      focused == null || observation.detailValidityCurrent == false ||
        observation.detailValidityDay?.let { it != currentTicketValidityDay() } == true -> null
      date == null -> previous.registrationValidityDay.takeIf { previous.contextRevision == revision }
      date.sliderBounds != observation.sliderBounds || date.detailValidityCurrent != true -> null
      ticketRegistrationDateProofIsCurrent(date, observation.currentAnchor, focused, observation.captureStartUs / 1_000L) ->
        date.detailValidityDay
      else -> previous.registrationValidityDay.takeIf { previous.contextRevision == revision && date.detailValidityDay == it }
    }
    val next = TicketPhoneControlObservation(
      revision, ++sequence, observation, busy,
      when {
        recoveryPending -> TICKET_PENDING_RECOVERY_REASON
        !inputAvailable -> "ticket_action_accessibility_unavailable"
        busy -> "phone_busy"
        observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL && !validSliderGeometry -> "ticket_action_slider_geometry_invalid"
        observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL && focused == null -> "ticket_action_input_window_unproved"
        observation.currentAnchor.isBlank() -> "ticket_not_identified"
        else -> ""
      }, inputAvailable, currentPicture?.context.orEmpty(), currentPicture?.busy == true, focused, validityDay
    )
    if (previous.contextRevision != next.contextRevision || previous.pictureContext != next.pictureContext ||
      previous.busy != next.busy || previous.pictureBusy != next.pictureBusy) {
      classifiedSliderCaptures.clear()
      if (handoff == null) handoffPreviewCaptures = null
    }
    if (currentPicture != null) {
      val preview = handoffPreviewCaptures.takeIf { pictureHandoff != null && currentPicture.busy }
      (preview ?: classifiedSliderCaptures).rememberSliderCapture(observation.captureStartUs)
    }
    updates.value = next
  }

  private fun newPicture(key: TicketSliderPictureKey, busy: Boolean) =
    TicketSliderPicture(key, UUID.randomUUID().toString().replace("-", ""), busy)

  private fun ArrayDeque<Long>.rememberSliderCapture(captureStartUs: Long) {
    if (size == SLIDER_CLASSIFIED_CAPTURE_LIMIT) removeFirst()
    addLast(captureStartUs)
  }

  @Synchronized
  fun sliderFrameMarkFor(frame: TicketDisplayCaptureFrame, streamEpoch: Long, nowMillis: Long, frameSequence: Long = 0L): TicketSliderFrameMark? {
    fun omit(reason: String): TicketSliderFrameMark? {
      if (frameSequence > 0L) lastSliderMarkOmission = "$streamEpoch:$frameSequence:$reason"
      return null
    }
    val (key, context, busy) = picture ?: return omit(if (updates.value.observation == null) "no_observation" else "no_picture")
    if (key.streamEpoch != streamEpoch || key.captureGeneration != frame.captureGeneration) return omit("source_mismatch")
    if (nowMillis - frame.captureStartUs / 1_000L !in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS) return omit("frame_age")
    if (handoffPreviewCaptures?.contains(frame.captureStartUs) == true) {
      return TicketSliderFrameMark(SLIDER_PREVIEW_CONTEXT, key.bounds, context)
    }
    val current = updates.value
    val source = current.observation ?: return omit("no_observation")
    if (current.pictureContext != context) return omit(if (source.captureStartUs <= pictureCapturedThroughUs) "observation_cutoff" else "picture_mismatch")
    if (source.captureGeneration != frame.captureGeneration) return omit("source_mismatch")
    if (nowMillis - source.captureStartUs / 1_000L !in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS) return omit("observation_age")
    if (source.captureStartUs != frame.captureStartUs) {
      if (frame.captureStartUs <= pictureCapturedThroughUs) return omit("capture_cutoff")
      if (frame.captureStartUs < contextStartedAtCaptureUs) return omit("context_changed")
      if (frame.captureStartUs > source.captureStartUs) return omit("classifier_behind")
      sliderFrameLatestObservationAhead++
      if (frame.captureStartUs !in classifiedSliderCaptures) return omit("overtaken_unretained")
    }
    val legacyContext = if (busy || current.busy || !current.inputAvailable) SLIDER_PREVIEW_CONTEXT else current.contextRevision
    return TicketSliderFrameMark(legacyContext, key.bounds, context)
  }

  fun invalidateCapture() = invalidate("capture_unavailable", capturedThroughUs = pictureNowUs())

  @Synchronized
  fun beginPictureOperation() {
    pictureCapturedThroughUs = maxOf(pictureCapturedThroughUs, capturedThroughUs, pictureNowUs())
    picture = null
    pictureHandoff = null
    handoffPreviewCaptures = null
    classifiedSliderCaptures.clear()
  }

  @Synchronized
  fun retainOpenLatestPicture(actionId: String, terminal: TicketVisualActionObservation, streamEpoch: Long, nowMillis: Long): String {
    val proof = ticketActionRawDetailProof(terminal) ?: return "no_raw_proof"
    val current = picture ?: return "no_picture"
    if (!current.busy || proof.captureStartUs <= pictureCapturedThroughUs ||
      current.key != proof.sliderPictureKey(streamEpoch, inputAvailable = true, recoveryPending = false)) return "different_picture"
    if (!ticketVisualObservationIsFreshForDispatch(proof, nowMillis, TICKET_CONTROL_OBSERVATION_TTL_MILLIS - 1)) return "proof_not_fresh"
    if (!ticketSelfRecoveryCurrentReady(proof)) return if (proof.detailValidityCurrent == false) "date_not_current" else "detail_unproved"
    pictureHandoff = TicketOpenLatestPictureHandoff(actionId, proof.captureStartUs, proof.sliderBounds)
    handoffPreviewCaptures = classifiedSliderCaptures
    classifiedSliderCaptures = ArrayDeque()
    return "retained"
  }

  @Synchronized
  fun hasOpenLatestPictureHandoff(actionId: String): Boolean =
    pictureHandoff?.let { it.actionId == actionId && it.neutralized } == true

  @Synchronized
  fun invalidateForActionTerminal(actionId: String, busy: Boolean, settled: Boolean = false) {
    val handoff = pictureHandoff
    if (handoff?.actionId != actionId || (settled && !handoff.neutralized)) beginPictureOperation()
    else {
      pictureHandoff = handoff.copy(neutralized = true, settled = settled)
      pictureCapturedThroughUs = maxOf(pictureCapturedThroughUs, capturedThroughUs, pictureNowUs())
    }
    invalidateControl("ticket_recovery_observation_needed", busy, capturedThroughUs = 0L)
  }

  @Synchronized
  fun invalidate(reason: String, busy: Boolean = false, capturedThroughUs: Long = 0L) {
    beginPictureOperation()
    invalidateControl(reason, busy, capturedThroughUs)
  }

  private fun invalidateControl(reason: String, busy: Boolean, capturedThroughUs: Long) {
    // Break the context even if the same ticket later reappears. A gesture spanning
    // interference, unavailable capture or a physical mutation must start again.
    contextCounter++
    classifiedSliderCaptures.clear()
    this.capturedThroughUs = maxOf(this.capturedThroughUs, capturedThroughUs)
    contextKey = null
    contextStartedAtCaptureUs = this.capturedThroughUs
    viewingPrevious = null
    viewingFence = null
    viewingPreviousFence = null
    fullObservation = null
    fullObservationBinding = null
    clearRegistrationEvidence()
    registrationDate = null
    updates.value = TicketPhoneControlObservation("$sessionId:$contextCounter", ++sequence, null, busy, reason)
  }

  @Synchronized
  fun viewingGoalReady(full: TicketVisualActionObservation?, captureGeneration: Long, nowMillis: Long): Boolean =
    ticketViewingGoalReady(viewingPrevious, updates.value.observation, full, captureGeneration, nowMillis)

  fun releaseRecoveryOwner(cleanupSafe: Boolean, otherOwnerBusy: Boolean, recoveryPending: Boolean,
    capturedThroughUs: Long) {
    if (!cleanupSafe) return
    invalidate(if (recoveryPending) TICKET_PENDING_RECOVERY_REASON else "ticket_recovery_observation_needed",
      busy = otherOwnerBusy, capturedThroughUs = capturedThroughUs)
  }

  @Synchronized
  fun exactContext(revision: String, nowMillis: Long): TicketVisualActionObservation? {
    val state = updates.value
    return state.takeIf { it.contextRevision == revision }?.readyDetail(nowMillis)
  }

  @Synchronized
  fun registrationAdmission(revision: String, fence: TicketRegistrationEvidenceFence?,
    touch: TicketActivationPhysicalTouchFence?, captureRestartCount: Long, nowMillis: Long,
    busy: Boolean, recoveryPending: Boolean): TicketRegistrationAdmission? {
    val current = updates.value
    if (busy || recoveryPending || fence == null || fence != current.inputFence || fence != registrationFence ||
      touch == null || captureRestartCount < 0) return null
    val observation = exactContext(revision, nowMillis) ?: return null
    return TicketRegistrationAdmission(revision, observation, fence, touch, captureRestartCount)
  }

  @Synchronized
  fun registrationAdmissionIsCurrent(admission: TicketRegistrationAdmission, fence: TicketRegistrationEvidenceFence?,
    touch: TicketActivationPhysicalTouchFence?, captureRestartCount: Long, nowMillis: Long): Boolean {
    val current = updates.value
    return fence == admission.fence && touch == admission.touch && captureRestartCount == admission.captureRestartCount &&
      current.contextRevision == admission.revision && current.inputAvailable &&
      current.observation?.let { ticketRegistrationObservationIsFresh(it, admission.fence, nowMillis) &&
        it.state == admission.observation.state && it.currentAnchor == admission.observation.currentAnchor &&
        it.sliderBounds == admission.observation.sliderBounds } == true
  }

  @Synchronized
  fun registrationCandidateBinding(fence: TicketRegistrationEvidenceFence?, touch: TicketActivationPhysicalTouchFence?,
    restartCount: Long, nowMillis: Long, forViewerVerification: Boolean = false): TicketRegistrationCandidateBinding? {
    val current = updates.value
    if (fence == null || touch == null || restartCount < 0 || !current.inputAvailable ||
      !registrationCandidateIsCurrent(current.contextRevision, fence, nowMillis)) return null
    if (forViewerVerification && current.readyDetail(nowMillis) != null) return null
    val observation = current.observation ?: return null
    return TicketRegistrationCandidateBinding(current.contextRevision, observation.currentAnchor,
      observation.sliderBounds ?: return null, fence, touch, restartCount)
  }

  @Synchronized
  fun recordRegistrationDateProof(binding: TicketRegistrationCandidateBinding, proof: TicketVisualActionObservation,
    nowMillis: Long): Boolean {
    val current = updates.value
    if (current.contextRevision != binding.revision || registrationFence != binding.fence ||
      current.observation?.currentAnchor != binding.anchor || current.observation?.sliderBounds != binding.slider ||
      proof.sliderBounds != binding.slider || !ticketRegistrationDateProofIsCurrent(proof, binding.anchor, binding.fence, nowMillis)) return false
    val prior = registrationDate
    if (prior == null || proof.captureStartUs > prior.third.captureStartUs)
      registrationDate = Triple(binding.revision, binding.fence, proof)
    return true
  }

  @Synchronized
  fun registrationPreparationSnapshot(binding: TicketRegistrationCandidateBinding, nowMillis: Long,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}): TicketRegistrationDateEvidence? {
    fun reject(reason: TicketRegistrationEvidenceFailure): TicketRegistrationDateEvidence? { onFailure(reason); return null }
    val cached = registrationDate ?: return reject(TicketRegistrationEvidenceFailure.DATE_CACHE_MISSING)
    if (cached.first != binding.revision) return reject(TicketRegistrationEvidenceFailure.DATE_CACHE_CONTEXT_CHANGED)
    if (cached.second != binding.fence) return reject(TicketRegistrationEvidenceFailure.DATE_CACHE_FENCE_CHANGED)
    val dated = cached.third
    val pair = registrationEvidence(binding.revision, binding.fence, nowMillis, onFailure) ?: return null
    if (pair.second.currentAnchor != binding.anchor) return reject(TicketRegistrationEvidenceFailure.PAIR_IDENTITY_CHANGED)
    if (pair.second.sliderBounds != binding.slider) return reject(TicketRegistrationEvidenceFailure.PAIR_GEOMETRY_CHANGED)
    if (!ticketRegistrationDateProofIsCurrent(dated, binding.anchor, binding.fence, nowMillis, onFailure)) return null
    return TicketRegistrationDateEvidence(dated, pair)
  }

  @Synchronized
  fun registrationCandidateSnapshot(candidate: TicketRegistrationCandidate, currentFence: TicketRegistrationEvidenceFence?,
    nowMillis: Long, onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}): TicketRegistrationDateEvidence? {
    var failure: TicketRegistrationEvidenceFailure? = null
    registrationPreparationSnapshot(candidate.binding, nowMillis) { failure = it }?.let { return it }
    if (failure != TicketRegistrationEvidenceFailure.PAIR_INCOMPLETE) { failure?.let(onFailure); return null }
    fun reject(reason: TicketRegistrationEvidenceFailure): TicketRegistrationDateEvidence? { onFailure(reason); return null }
    val binding = candidate.binding
    val pair = candidate.liveEvidence
    if (pair.contextRevision != binding.revision) return reject(TicketRegistrationEvidenceFailure.CONTEXT_CHANGED)
    if (pair.fence != binding.fence) return reject(TicketRegistrationEvidenceFailure.FENCE_CHANGED)
    if (!registrationEvidenceIsCurrent(pair, currentFence, nowMillis, onFailure)) return null
    if (pair.second.currentAnchor != binding.anchor) return reject(TicketRegistrationEvidenceFailure.PAIR_IDENTITY_CHANGED)
    if (pair.second.sliderBounds != binding.slider || candidate.validityProof.sliderBounds != binding.slider)
      return reject(TicketRegistrationEvidenceFailure.PAIR_GEOMETRY_CHANGED)
    if (!ticketRegistrationDateProofIsCurrent(candidate.validityProof, binding.anchor, currentFence, nowMillis, onFailure) ||
      !retainedCandidateMetadataIsCurrent(candidate, currentFence, nowMillis, onFailure)) return null
    return TicketRegistrationDateEvidence(candidate.validityProof, pair, candidate)
  }

  /** Negative evidence can preempt retained proof; missing optional metadata cannot renew it. */
  @Synchronized
  fun retainedCandidateMetadataIsCurrent(candidate: TicketRegistrationCandidate, currentFence: TicketRegistrationEvidenceFence?,
    nowMillis: Long, onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}): Boolean {
    val binding = candidate.binding
    if (currentFence != binding.fence) { onFailure(TicketRegistrationEvidenceFailure.FENCE_CHANGED); return false }
    if (!registrationCandidateIsCurrent(binding.revision, currentFence, nowMillis, onFailure)) return false
    val current = updates.value.observation ?: return false
    val dated = candidate.validityProof
    val card = dated.detailCardAnchor.ifBlank { candidate.liveEvidence.second.detailCardAnchor }
    val failure = when {
      current.currentAnchor != binding.anchor -> TicketRegistrationEvidenceFailure.PAIR_IDENTITY_CHANGED
      current.sliderBounds != binding.slider -> TicketRegistrationEvidenceFailure.PAIR_GEOMETRY_CHANGED
      dated.detailCardAnchor.isNotBlank() && candidate.liveEvidence.second.detailCardAnchor.isNotBlank() &&
        dated.detailCardAnchor != candidate.liveEvidence.second.detailCardAnchor -> TicketRegistrationEvidenceFailure.DATE_IDENTITY_CHANGED
      else -> null
    }
    if (failure != null) { onFailure(failure); return false }
    val newerDated = listOfNotNull(registrationDate?.third, fullObservation.takeIf {
      fullObservationBinding == (binding.revision to binding.fence)
    }).filter { it.captureStartUs > dated.captureStartUs }
    for (full in newerDated) {
      val unqualified = when {
        full.captureGeneration != binding.fence.captureGeneration -> TicketRegistrationEvidenceFailure.DATE_CAPTURE_CHANGED
        full.sliderBounds != binding.slider -> TicketRegistrationEvidenceFailure.PAIR_GEOMETRY_CHANGED
        full.captureStartUs / 1_000L > nowMillis -> TicketRegistrationEvidenceFailure.DATE_OBSERVATION_UNQUALIFIED
        !ticketSelfRecoveryCurrentReady(full) -> TicketRegistrationEvidenceFailure.DATE_VALIDITY_UNPROVED
        else -> null
      }
      if (unqualified != null) { onFailure(unqualified); return false }
    }
    for (observed in listOf(current) + newerDated) {
      val conflict = when {
        observed.detailValidityCurrent == false || observed.detailValidityDay?.let { it != dated.detailValidityDay } == true ->
          TicketRegistrationEvidenceFailure.DATE_VALIDITY_UNPROVED
        card.isNotBlank() && observed.detailCardAnchor.isNotBlank() && observed.detailCardAnchor != card ->
          TicketRegistrationEvidenceFailure.DATE_IDENTITY_CHANGED
        else -> null
      }
      if (conflict != null) { onFailure(conflict); return false }
    }
    return true
  }

  @Synchronized
  fun clearRegistrationEvidence() {
    registrationFirst = null
    registrationFence = null
  }

  @Synchronized
  fun prepareVisualAction(target: TicketVisualActionTarget, mayReuseInitialNavigation: Boolean,
    fence: TicketRegistrationEvidenceFence?, nowMillis: Long): TicketRegistrationVisualEvidence? {
    val current = updates.value
    val evidence = if (mayReuseInitialNavigation && !current.busy && current.inputAvailable &&
      current.reason.isBlank() && target in setOf(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
        TicketVisualActionTarget.REDETECT_LATEST)) {
      registrationEvidence(current.contextRevision, fence, nowMillis)?.takeIf {
        it.first.backBounds?.let { bounds -> bounds.width > 0 && bounds.height > 0 } == true &&
          it.second.backBounds?.let { bounds -> bounds.width > 0 && bounds.height > 0 } == true
      }
    } else null
    if (target != TicketVisualActionTarget.REGISTER_CURRENT && evidence == null) clearRegistrationEvidence()
    return evidence
  }

  @Synchronized
  fun registrationCandidateIsCurrent(
    revision: String,
    fence: TicketRegistrationEvidenceFence?,
    nowMillis: Long,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}
  ): Boolean {
    val current = updates.value
    val observation = current.observation
    val failure = when {
      fence == null -> TicketRegistrationEvidenceFailure.CURRENT_FENCE_UNAVAILABLE
      registrationFence == null -> TicketRegistrationEvidenceFailure.STORED_FENCE_MISSING
      fence != registrationFence -> TicketRegistrationEvidenceFailure.FENCE_CHANGED
      current.contextRevision != revision -> TicketRegistrationEvidenceFailure.CONTEXT_CHANGED
      observation == null -> TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED
      !ticketRegistrationObservationIsFresh(observation, fence, nowMillis) ->
        if (nowMillis - observation.captureStartUs / 1_000L !in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS)
          TicketRegistrationEvidenceFailure.OBSERVATION_STALE else TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED
      else -> null
    }
    failure?.let(onFailure)
    return failure == null
  }

  /** Only the already-admitted action may read while busy; this never publishes readiness. */
  @Synchronized
  fun registrationEvidence(
    revision: String,
    fence: TicketRegistrationEvidenceFence?,
    nowMillis: Long,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}
  ): TicketRegistrationVisualEvidence? {
    fun reject(failure: TicketRegistrationEvidenceFailure): TicketRegistrationVisualEvidence? {
      onFailure(failure)
      return null
    }
    if (fence == null) return reject(TicketRegistrationEvidenceFailure.CURRENT_FENCE_UNAVAILABLE)
    if (registrationFence == null) return reject(TicketRegistrationEvidenceFailure.STORED_FENCE_MISSING)
    if (fence != registrationFence) return reject(TicketRegistrationEvidenceFailure.FENCE_CHANGED)
    val current = updates.value
    if (current.contextRevision != revision) return reject(TicketRegistrationEvidenceFailure.CONTEXT_CHANGED)
    val evidence = TicketRegistrationVisualEvidence(revision,
      registrationFirst ?: return reject(TicketRegistrationEvidenceFailure.PAIR_INCOMPLETE),
      current.observation ?: return reject(TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED), fence)
    return evidence.takeIf { it.isFresh(nowMillis) } ?: reject(
      if (listOf(evidence.first, evidence.second).any {
          nowMillis - it.captureStartUs / 1_000L !in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS
        }) TicketRegistrationEvidenceFailure.OBSERVATION_STALE
      else TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED)
  }

  @Synchronized
  fun registrationEvidenceIsCurrent(
    evidence: TicketRegistrationVisualEvidence,
    fence: TicketRegistrationEvidenceFence?,
    nowMillis: Long,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}
  ): Boolean {
    val failure = when {
      evidence.contextRevision != updates.value.contextRevision -> TicketRegistrationEvidenceFailure.CONTEXT_CHANGED
      registrationFence == null -> TicketRegistrationEvidenceFailure.STORED_FENCE_MISSING
      evidence.fence != registrationFence -> TicketRegistrationEvidenceFailure.STORED_FENCE_CHANGED
      fence == null -> TicketRegistrationEvidenceFailure.CURRENT_FENCE_UNAVAILABLE
      evidence.fence != fence -> TicketRegistrationEvidenceFailure.CURRENT_FENCE_CHANGED
      !evidence.isFresh(nowMillis) -> if (listOf(evidence.first, evidence.second).any {
          nowMillis - it.captureStartUs / 1_000L !in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS
        }) TicketRegistrationEvidenceFailure.OBSERVATION_STALE else TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED
      else -> null
    }
    failure?.let(onFailure)
    return failure == null
  }

  @Synchronized
  fun refreshNavigationEvidence(admitted: TicketRegistrationVisualEvidence,
    fence: TicketRegistrationEvidenceFence?, nowMillis: Long): TicketRegistrationVisualEvidence? =
    registrationEvidence(admitted.contextRevision, fence, nowMillis)?.takeIf {
      it.fence == admitted.fence && ticketVisualObservationsAgree(admitted.second, it.second)
    }

  suspend fun awaitRegistrationEvidence(
    revision: String,
    fence: () -> TicketRegistrationEvidenceFence?,
    nowMillis: () -> Long,
    timeoutMillis: Long,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {},
    admission: TicketRegistrationAdmission? = null,
    admissionIsCurrent: () -> Boolean = { false },
    firstCaptureAfterMillis: Long? = null,
    requestCapture: () -> Unit
  ): TicketRegistrationVisualEvidence? {
    fun afterRequestedBoundary(evidence: TicketRegistrationVisualEvidence): Boolean =
      firstCaptureAfterMillis == null || evidence.first.captureStartUs / 1_000L > firstCaptureAfterMillis
    registrationEvidence(revision, fence(), nowMillis())?.takeIf(2001:db8::1terRequestedBoundary)?.let { return it }
    var candidateFailure: TicketRegistrationEvidenceFailure? = null
    val candidateCurrent = registrationCandidateIsCurrent(revision, fence(), nowMillis()) { candidateFailure = it }
    val reproofFence = if (!candidateCurrent && admission != null) fence() else null
    val bindingCurrent = !candidateCurrent && admission != null && admissionIsCurrent()
    val reprove = if (candidateCurrent) false else synchronized(this) {
      if (candidateFailure == TicketRegistrationEvidenceFailure.STORED_FENCE_MISSING && admission != null &&
        registrationFence == null && admission.revision == revision && !admission.reproofRequested &&
        bindingCurrent && registrationAdmissionIsCurrent(admission, reproofFence, admission.touch,
          admission.captureRestartCount, nowMillis())) {
        admission.reproofRequested = true
        true
      } else false
    }
    if (!candidateCurrent && !reprove) {
      candidateFailure?.let(onFailure)
      return null
    }
    if (reprove && !admissionIsCurrent()) {
      onFailure(TicketRegistrationEvidenceFailure.PREPARATION_CHANGED)
      return null
    }
    val reproofStart = nowMillis()
    requestCapture()
    fun currentEvidence(): TicketRegistrationVisualEvidence? = registrationEvidence(revision, fence(), nowMillis())?.takeIf {
      afterRequestedBoundary(it) && (!reprove || it.first.captureStartUs / 1_000L > reproofStart)
    }
    var reportedFailure = false
    val reportFailure: (TicketRegistrationEvidenceFailure) -> Unit = { reportedFailure = true; onFailure(it) }
    val result = withTimeoutOrNull(timeoutMillis) {
      updates.first {
        it.contextRevision != revision || currentEvidence() != null
      }
      registrationEvidence(revision, fence(), nowMillis(), reportFailure)?.let {
        if (reprove && !admissionIsCurrent()) {
          reportFailure(TicketRegistrationEvidenceFailure.PREPARATION_CHANGED)
          null
        } else if (!afterRequestedBoundary(it) || (reprove && it.first.captureStartUs / 1_000L <= reproofStart)) {
          reportFailure(TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED)
          null
        } else it
      }
    }
    if (result == null && !reportedFailure) onFailure(TicketRegistrationEvidenceFailure.PAIR_TIMEOUT)
    return if (reprove) result?.copy(admissionBinding = admission) else result
  }

  suspend fun refreshStaleRegistrationDateEvidence(
    validityProof: TicketVisualActionObservation,
    liveEvidence: TicketRegistrationVisualEvidence,
    admission: TicketRegistrationAdmission?,
    fence: () -> TicketRegistrationEvidenceFence?,
    nowMillis: () -> Long,
    timeoutMillis: Long,
    bindingIsCurrent: suspend () -> Boolean,
    requestDatedProof: suspend () -> TicketVisualActionObservation?,
    requestCurrentCapture: () -> Unit,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}
  ): TicketRegistrationDateEvidence? {
    var reportedFailure = false
    val reportFailure: (TicketRegistrationEvidenceFailure) -> Unit = { reportedFailure = true; onFailure(it) }
    var failure: TicketRegistrationEvidenceFailure? = null
    if (ticketRegistrationDateProofIsCurrent(validityProof, liveEvidence.second.currentAnchor, fence(), nowMillis()) { failure = it }) {
      return TicketRegistrationDateEvidence(validityProof, liveEvidence)
    }
    if (failure != TicketRegistrationEvidenceFailure.DATE_OBSERVATION_STALE) {
      failure?.let(reportFailure)
      return null
    }
    suspend fun bound(): Boolean {
      if (admission == null || liveEvidence.contextRevision != admission.revision || liveEvidence.fence != admission.fence ||
        !bindingIsCurrent() || fence() != admission.fence) {
        reportFailure(TicketRegistrationEvidenceFailure.PREPARATION_CHANGED)
        return false
      }
      return true
    }
    if (!bound()) return null
    val refreshed = withTimeoutOrNull(timeoutMillis) {
      val requestedAfter = nowMillis()
      val dated = requestDatedProof() ?: run {
        reportFailure(TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED)
        return@withTimeoutOrNull null
      }
      if (!bound()) return@withTimeoutOrNull null
      if (!ticketRegistrationDateProofIsCurrent(dated, validityProof.currentAnchor, fence(), nowMillis(), reportFailure)) {
        return@withTimeoutOrNull null
      }
      if (dated.captureStartUs / 1_000L <= requestedAfter || dated.sliderBounds != validityProof.sliderBounds ||
        dated.sliderBounds != liveEvidence.second.sliderBounds) {
        reportFailure(TicketRegistrationEvidenceFailure.OBSERVATION_UNQUALIFIED)
        return@withTimeoutOrNull null
      }
      // The full dated proof can outlast the prior input pair; request newer current pictures afterward.
      val pair = awaitRegistrationEvidence(liveEvidence.contextRevision, fence, nowMillis, timeoutMillis,
        onFailure = reportFailure, firstCaptureAfterMillis = nowMillis(), requestCapture = requestCurrentCapture)
        ?: return@withTimeoutOrNull null
      if (!bound()) return@withTimeoutOrNull null
      if (!ticketRegistrationDateProofIsCurrent(dated, validityProof.currentAnchor, fence(), nowMillis(), reportFailure) ||
        !registrationEvidenceIsCurrent(pair, fence(), nowMillis(), reportFailure)) return@withTimeoutOrNull null
      TicketRegistrationDateEvidence(dated, pair.copy(admissionBinding = admission))
    }
    if (refreshed == null && !reportedFailure) reportFailure(TicketRegistrationEvidenceFailure.PAIR_TIMEOUT)
    return refreshed
  }
}

/** Immutable receipt identity. Fresh pre-input observations still own gesture geometry. */
internal fun ticketPhoneControlRegistrationIdentity(
  revision: String,
  observation: TicketVisualActionObservation?
): TicketRegistrationProof? = observation?.takeIf {
  revision.startsWith("pc-") && it.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
    it.currentAnchor.isNotBlank() && it.sliderBounds != null
}?.let {
  TicketRegistrationProof(
    status = "unactivated_ready", reason = "phone_control_context",
    interactionRevision = revision, streamEpoch = 0, frameSequence = 0,
    phoneDisplayWidth = 0, phoneDisplayHeight = 0,
    provedAtUptimeMillis = it.captureStartUs / 1_000L,
    ticketAnchor = it.currentAnchor, detailAnchor = it.currentAnchor
  )
}

internal fun ticketRegistrationDateProofIsCurrent(
  observation: TicketVisualActionObservation,
  expectedAnchor: String,
  fence: TicketRegistrationEvidenceFence?,
  nowMillis: Long,
  onFailure: (TicketRegistrationEvidenceFailure) -> Unit = {}
): Boolean {
  val failure = when {
    fence == null -> TicketRegistrationEvidenceFailure.CURRENT_FENCE_UNAVAILABLE
    observation.state != TicketVisualPhoneState.UNACTIVATED_DETAIL -> TicketRegistrationEvidenceFailure.DATE_STATE_CHANGED
    observation.currentAnchor != expectedAnchor -> TicketRegistrationEvidenceFailure.DATE_IDENTITY_CHANGED
    observation.captureGeneration != fence.captureGeneration -> TicketRegistrationEvidenceFailure.DATE_CAPTURE_CHANGED
    observation.captureStartUs / 1_000L < fence.validAfterMillis -> TicketRegistrationEvidenceFailure.DATE_CAPTURE_PRE_FENCE
    !ticketSelfRecoveryCurrentReady(observation) -> TicketRegistrationEvidenceFailure.DATE_VALIDITY_UNPROVED
    !ticketVisualObservationIsFreshForDispatch(observation, nowMillis, TICKET_CONTROL_OBSERVATION_TTL_MILLIS - 1L) -> {
      val capturedAt = observation.captureStartUs / 1_000L
      // Age is the final freshness term; malformed/unsampled proof must not be called merely old.
      if (observation.probeId > 0L && observation.atMillis > 0L && observation.captureStartUs > 0L &&
        capturedAt >= observation.atMillis && nowMillis >= capturedAt)
        TicketRegistrationEvidenceFailure.DATE_OBSERVATION_STALE
      else TicketRegistrationEvidenceFailure.DATE_OBSERVATION_UNQUALIFIED
    }
    else -> null
  }
  failure?.let(onFailure)
  return failure == null
}

/**
 * Registration-settle gate for a combined action's inline validity proof: only the exact
 * unactivated detail carrying slider geometry and a current date proof may authorize the
 * stroke. A screen still settling after navigation is deliberately not accepted; the caller
 * keeps requesting fresh probes until this gate passes or its bounded budget expires.
 */
internal fun ticketRegistrationSettleAccepts(
  observation: TicketVisualActionObservation,
  expectedDetailAnchor: String,
  fence: TicketRegistrationEvidenceFence?,
  nowMillis: Long
): Boolean = observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
  observation.currentAnchor == expectedDetailAnchor &&
  observation.sliderBounds != null &&
  ticketRegistrationDateProofIsCurrent(observation, expectedDetailAnchor, fence, nowMillis)

internal data class TicketPhoneControlClock(val serverMillis: Long, val receivedMonotonicMillis: Long) {
  fun observedAtMillis(captureStartUs: Long, nowMillis: Long): Long? {
    val anchorAge = nowMillis - receivedMonotonicMillis
    val captureMillis = captureStartUs / 1_000L
    if (anchorAge !in 0 until CLOCK_ANCHOR_MAX_AGE_MILLIS || captureMillis > nowMillis || captureStartUs <= 0) return null
    // Server time was sampled before the response arrived. Subtracting from the
    // response boundary deliberately includes network time in the observation age.
    // One extra millisecond covers conversion rounding; no wall clock is trusted.
    return serverMillis + captureMillis - receivedMonotonicMillis - 1
  }

  fun observedAt(captureStartUs: Long, nowMillis: Long): String? =
    observedAtMillis(captureStartUs, nowMillis)?.let { Instant.ofEpochMilli(it).toString() }
}

internal data class TicketPhoneControlSession(val sessionId: String, val clockAt: String)

internal interface TicketPhoneControlTransport {
  suspend fun readControlSession(): TicketPhoneControlSession?
  suspend fun beginControlSession(sessionId: String, expectedPrevious: String)
  suspend fun publishControlObservation(sessionId: String, state: TicketPhoneControlObservation, observedAt: String, ready: Boolean)
}

/** Single coalescing publication owner, with no media/dispatch/reporting locks. */
internal class TicketPhoneControlPublisher(
  private val state: TicketPhoneControlState,
  private val nowMillis: () -> Long,
  private val onFailure: () -> Unit = {}
) {
  private var expectedPrevious: String? = null
  private var established = false
  @Volatile private var fenced = false
  @Volatile private var running = false
  private val clock = AtomicReference<TicketPhoneControlClock?>(null)
  private val publishedSequence = MutableStateFlow(0L)

  suspend fun awaitPublished(sequence: Long): Boolean =
    withTimeoutOrNull(5_000L) {
      publishedSequence.first { it >= sequence }
      !fenced && running
    } ?: false

  fun observedAtMillis(capturedAtMillis: Long): Long? =
    if (fenced || !running) null else clock.get()?.observedAtMillis(capturedAtMillis * 1_000L, nowMillis())

  suspend fun run(transport: TicketPhoneControlTransport): Unit = coroutineScope {
    clock.set(null)
    publishedSequence.value = 0L
    running = true
    fun publicContext(value: TicketPhoneControlObservation): List<Any?> = listOf(value.contextRevision,
      value.observation?.captureGeneration, value.busy, value.reason, value.inputAvailable,
      value.pictureContext, value.pictureBusy)
    fun sourceFresh(value: TicketPhoneControlObservation): Boolean = value.observation?.let {
      nowMillis() - it.captureStartUs / 1_000L in 0L until TICKET_CONTROL_OBSERVATION_TTL_MILLIS
    } == true
    // Clock renewal has its own lane: three network round trips must not stop
    // fresh observations from replacing the last published state.
    val renewal = launch(start = CoroutineStart.UNDISPATCHED) {
      while (!fenced) {
        try {
          val current = transport.readControlSession()
          if (established && current?.sessionId != state.sessionId) {
            fenced = true
            state.invalidate("phone_session_replaced")
            break
          }
          if (expectedPrevious == null) expectedPrevious = current?.sessionId.orEmpty()
          transport.beginControlSession(state.sessionId, expectedPrevious.orEmpty())
          val anchored = transport.readControlSession()
          val received = nowMillis()
          if (anchored?.sessionId != state.sessionId) {
            fenced = true
            state.invalidate("phone_session_replaced")
            break
          }
          established = true
          clock.set(TicketPhoneControlClock(Instant.parse(anchored.clockAt).toEpochMilli(), received))
          delay(CLOCK_ANCHOR_MAX_AGE_MILLIS / 2)
        } catch (cancelled: CancellationException) {
          throw cancelled
        } catch (_: Exception) {
          onFailure()
          delay(500L)
        }
      }
    }
    try {
      var lastPublishedKey: List<Any?>? = null
      var lastPublishedAt: Long? = null
      state.updates.collect { pending ->
        var observation = pending
        while (!fenced) {
          try {
            val anchor = clock.get()
            if (anchor == null) {
              delay(50L)
              observation = state.updates.value
              continue
            }
            if (observation.sequence == 0L) return@collect
            val source = observation.observation
            val observedAt = source?.let { anchor.observedAt(it.captureStartUs, nowMillis()) }.orEmpty()
            val currentNow = nowMillis()
            val ready = observedAt.isNotEmpty() && observation.readyDetail(currentNow) != null
            val publicationKey = publicContext(observation) + ready
            val refreshClock = source?.captureStartUs?.takeIf { it > 0L }?.div(1_000L)
              ?.takeIf { it <= currentNow } ?: currentNow
            // Keep fast proof local; context, safety and readiness changes bypass refresh pacing.
            if (publicationKey == lastPublishedKey && lastPublishedAt?.let { refreshClock - it in 0L until 1_000L } == true) {
              return@collect
            }
            transport.publishControlObservation(state.sessionId, observation, observedAt, ready)
            publishedSequence.value = maxOf(publishedSequence.value, observation.sequence)
            lastPublishedKey = publicationKey
            lastPublishedAt = refreshClock
            return@collect
          } catch (cancelled: CancellationException) {
            throw cancelled
          } catch (_: Exception) {
            // A publication failure does not invalidate a still-current clock.
            // Retry only recorded state delivery, always selecting the newest input.
            lastPublishedKey = null
            lastPublishedAt = null
            onFailure()
            val failedContext = publicContext(observation)
            val failedSourceFresh = sourceFresh(observation)
            withTimeoutOrNull(500L) {
              state.updates.first { publicContext(it) != failedContext || sourceFresh(it) != failedSourceFresh }
            }
            observation = state.updates.value
          }
        }
      }
    } finally {
      running = false
      clock.set(null)
      renewal.cancel()
    }
  }
}
