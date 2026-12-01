package lv.jolkins.pixelorchestrator.app.ticket

/** Bounded content-free action and proof samples. Missing phases are never zeroes. */
internal class TicketActionTiming(
  private val nowMillis: () -> Long,
  val startedAtMillis: Long = nowMillis()
) {
  enum class Phase(val field: String) {
    ADMITTED("admitted_ms"),
    PREPARATION_STARTED("prep_start_ms"), PREPARATION_READY("prep_ready_ms"), LANE_REQUESTED("lane_requested_ms"),
    LANE_READY("lane_ready_ms"),
    VISUAL_READY("visual_ready_ms"),
    FINAL_CHECKS("final_checks_ms"),
    INPUT_REQUESTED("input_requested_ms"),
    INPUT_RETURNED("input_returned_ms"),
    RESULT_PROVEN("result_proven_ms"),
    CLEANUP_STARTED("cleanup_started_ms"),
    CLEANUP_COMPLETE("cleanup_complete_ms"),
    TERMINAL("terminal_ms")
  }

  enum class ProofStage(val field: String) {
    INITIAL("initial_proof"), LIST("list_proof"), DETAIL("detail_proof");

    val fields: List<String> get() = listOf("wait_ms", "span_ms", "age_ms", "capture_ms", "probes",
      "first_capture_offset_ms", "first_unknown", "first_matches_accepted", "pending_sibling", "unused_sibling_captured",
      "first_disagreement_mask")
      .map { "${this.field}_$it" }
  }

  enum class RegistrationFailureStage(val wireName: String) {
    LIVE_PAIR("live_pair"), GENERATION("generation"), PRE_CHECKPOINT("pre_checkpoint"), PRE_INPUT("pre_input")
  }
  enum class CandidateDiscard(val wireName: String) {
    RECEIPT("receipt"), ADMISSION("admission"), GENERATION("generation"), INPUT_FENCE("input_fence"),
    DATE_PAIR_SNAPSHOT("date_pair_snapshot"), GEOMETRY("geometry")
  }
  private var candidateDiscard: CandidateDiscard? = null
  @Synchronized fun candidateDiscard(reason: CandidateDiscard) { if (candidateDiscard == null) candidateDiscard = reason }
  private var retainedPairUsed = false
  @Synchronized fun retainedPairUsed(used: Boolean) { retainedPairUsed = used }
  private var candidateSnapshotFailure: Triple<TicketRegistrationEvidenceFailure, Long, Long>? = null
  @Synchronized fun candidateSnapshotRejected(reason: TicketRegistrationEvidenceFailure, dateAge: Long, pairAge: Long) {
    if (candidateSnapshotFailure == null) candidateSnapshotFailure = Triple(reason, dateAge.coerceIn(-60_000L, 60_000L), pairAge.coerceIn(-60_000L, 60_000L))
  }
  private var preAdmissionWarmth: Map<String, String>? = null
  @Synchronized fun preAdmissionWarmth(demand: Boolean, eligible: Boolean, cached: Boolean, clear: Boolean) {
    if (preAdmissionWarmth == null) preAdmissionWarmth = mapOf("accepted_demand" to demand.toString(),
      "prep_eligible" to eligible.toString(), "prep_cached" to cached.toString(),
      "owners_clear" to clear.toString())
  }

  private var registrationReproofUsed = false
  @Synchronized fun registrationReproofUsed(used: Boolean) { registrationReproofUsed = used }
  private var registrationDateRefreshUsed = false
  @Synchronized fun registrationDateRefreshUsed(used: Boolean) { registrationDateRefreshUsed = used }

  private var registrationFailure: Pair<RegistrationFailureStage, TicketRegistrationEvidenceFailure>? = null
  @Synchronized fun registrationFailure(stage: RegistrationFailureStage, failure: TicketRegistrationEvidenceFailure) {
    registrationFailure = stage to failure
  }
  @Synchronized fun clearRegistrationFailure() { registrationFailure = null }

  private val phases = linkedMapOf<Phase, Long>()
  private val preparationPhases = setOf(Phase.PREPARATION_STARTED, Phase.PREPARATION_READY,
    Phase.LANE_REQUESTED)
  private val proofs = linkedMapOf<String, Long>()
  private val pendingSiblings = mutableMapOf<ProofStage, Pair<Long, Long>>()
  private val observedProbes = ArrayDeque<Pair<Long, Long>>()
  @Volatile var pictureHandoff: String? = null
  private var candidateFields = emptyMap<String, String>()
  @Synchronized fun laneHolder(owner: ControlCodePhoneMutationLane.Owner?) {
    candidateFields = candidateFields + ("lane_holder" to (owner?.wireName ?: "none"))
  }
  @Synchronized fun candidateUsed(reused: Boolean, discarded: Boolean) {
    candidateFields = candidateFields + mapOf("prep_reused" to reused.toString(), "prep_discarded" to discarded.toString())
  }
  @Synchronized fun proofAges(dateAge: Long, pairAge: Long) {
    candidateFields = candidateFields + mapOf("date_age_ms" to dateAge.coerceIn(0, 60_000).toString(),
      "pair_age_ms" to pairAge.coerceIn(0, 60_000).toString())
  }
  @Synchronized fun preparationMetrics(fields: Map<String, String>) { candidateFields = candidateFields + fields }


  @Synchronized fun mark(phase: Phase) {
    phases.putIfAbsent(phase, (nowMillis() - startedAtMillis).coerceAtLeast(0L))
  }

  @Synchronized fun proof(stage: ProofStage, startedAt: Long, firstCaptureUs: Long, lastCaptureUs: Long,
    captureCompleteUs: Long = 0L, requestedProbes: Int = 0,
    firstObserved: TicketVisualActionObservation? = null, accepted: TicketVisualActionObservation? = null,
    pendingSiblingId: Long? = null) {
    if (stage.fields.first() in proofs) return
    val now = nowMillis()
    if (startedAt <= 0L || firstCaptureUs / 1_000L < startedAt || lastCaptureUs <= firstCaptureUs) return
    val values = listOf(now - startedAt, (lastCaptureUs - firstCaptureUs) / 1_000L, now - lastCaptureUs / 1_000L)
    if (values.any { it !in 0L..60_000L }) return
    stage.fields.zip(values).forEach { (field, value) -> proofs.putIfAbsent(field, value) }
    val captureMillis = (captureCompleteUs - lastCaptureUs) / 1_000L
    if (captureCompleteUs > lastCaptureUs && captureCompleteUs / 1_000L <= now && captureMillis in 1L..60_000L) {
      proofs.putIfAbsent("${stage.field}_capture_ms", captureMillis)
    }
    if (requestedProbes in 2..128) proofs.putIfAbsent("${stage.field}_probes", requestedProbes.toLong())
    if (firstObserved != null && accepted != null && firstObserved.captureStartUs / 1_000L >= startedAt &&
      firstObserved.captureStartUs <= lastCaptureUs && accepted.captureStartUs == lastCaptureUs) {
      proofs["${stage.field}_first_capture_offset_ms"] = firstObserved.captureStartUs / 1_000L - startedAt
      proofs["${stage.field}_first_unknown"] = if (firstObserved.state == TicketVisualPhoneState.UNKNOWN) 1L else 0L
      proofs["${stage.field}_first_matches_accepted"] = if (firstObserved.captureGeneration == accepted.captureGeneration &&
        ticketVisualObservationsAgree(firstObserved, accepted)) 1L else 0L
      proofs["${stage.field}_first_disagreement_mask"] = ticketVisualObservationDisagreementMask(firstObserved, accepted)
    }
    if (accepted != null && accepted.captureGeneration > 0L && accepted.captureStartUs == lastCaptureUs) {
      val sibling = pendingSiblingId?.takeIf { it > 0L }?.let { it to accepted.captureGeneration }
      proofs["${stage.field}_pending_sibling"] = if (sibling != null) 1L else 0L
      proofs["${stage.field}_unused_sibling_captured"] = if (sibling in observedProbes) 1L else 0L
      if (sibling != null) pendingSiblings[stage] = sibling
    }
  }

  @Synchronized fun observeProbe(observation: TicketVisualActionObservation) {
    if (Phase.TERMINAL in phases || observation.probeId <= 0L || observation.captureGeneration <= 0L ||
      observation.captureStartUs <= 0L) return
    val probe = observation.probeId to observation.captureGeneration
    observedProbes.addLast(probe)
    while (observedProbes.size > ProofStage.entries.size) observedProbes.removeFirst()
    pendingSiblings.forEach { (stage, sibling) ->
      if (sibling == probe) proofs["${stage.field}_unused_sibling_captured"] = 1L
    }
  }

  @Synchronized fun discardProof(stage: ProofStage) {
    stage.fields.forEach(proofs::remove)
    pendingSiblings.remove(stage)
  }

  @Synchronized fun detail(): String = (phases.filterKeys { it !in preparationPhases }.map { (phase, elapsed) -> "${phase.field}=$elapsed" } +
    listOfNotNull(pictureHandoff?.let { "picture_handoff=$it" }) +
    ProofStage.entries.flatMap { it.fields.take(5) }.mapNotNull { field ->
      proofs[field]?.let { "$field=$it" }
    }).joinToString(" ")

  @Synchronized fun proofDetail(): String = (ProofStage.entries.flatMap { it.fields.drop(5) }.mapNotNull { field ->
    proofs[field]?.let { "$field=$it" }
  } + listOfNotNull("registration_reproof_used=true".takeIf { registrationReproofUsed },
    "registration_date_refresh_used=true".takeIf { registrationDateRefreshUsed }, registrationFailure?.let { (stage, failure) ->
    "registration_failure_stage=${stage.wireName} registration_failure=${failure.wireName}"
  })).joinToString(" ")

  @Synchronized fun preparationDetail(): String = (phases.filterKeys { it in preparationPhases }
    .map { (phase, elapsed) -> "${phase.field}=$elapsed" } + candidateFields.map { (key, value) -> "$key=$value" } +
    listOfNotNull("prep_retained_pair=true".takeIf { retainedPairUsed }, candidateDiscard?.let { "candidate_discard_reason=${it.wireName}" }, candidateSnapshotFailure?.let {
      "candidate_snapshot_failure=${it.first.wireName} rejected_date_age_ms=${it.second} rejected_pair_age_ms=${it.third}"
    }) + preAdmissionWarmth.orEmpty().map { (key, value) -> "$key=$value" }).joinToString(" ")
}
