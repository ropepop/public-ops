package lv.jolkins.pixelorchestrator.app.ticket

/** One content-free, monotonic sample per admitted action. Missing phases are never zeroes. */
internal class TicketActionTiming(
  private val nowMillis: () -> Long,
  val startedAtMillis: Long = nowMillis()
) {
  enum class Phase(val field: String) {
    ADMITTED("admitted_ms"),
    LANE_READY("lane_ready_ms"),
    PROTECTION_READY("protection_ready_ms"),
    VISUAL_READY("visual_ready_ms"),
    FINAL_CHECKS("final_checks_ms"),
    INPUT_REQUESTED("input_requested_ms"),
    INPUT_RETURNED("input_returned_ms"),
    TERMINAL("terminal_ms")
  }

  enum class ProofStage(val field: String) {
    INITIAL("initial_proof"), LIST("list_proof"), DETAIL("detail_proof");

    val fields: List<String> get() = listOf("${this.field}_wait_ms", "${this.field}_span_ms", "${this.field}_age_ms", "${this.field}_capture_ms", "${this.field}_probes")
  }

  private val phases = linkedMapOf<Phase, Long>()
  private val proofs = linkedMapOf<String, Long>()

  @Synchronized fun mark(phase: Phase) {
    phases.putIfAbsent(phase, (nowMillis() - startedAtMillis).coerceAtLeast(0L))
  }

  @Synchronized fun proof(stage: ProofStage, startedAt: Long, firstCaptureUs: Long, lastCaptureUs: Long,
    captureCompleteUs: Long = 0L, requestedProbes: Int = 0) {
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
  }

  @Synchronized fun discardProof(stage: ProofStage) { stage.fields.forEach(proofs::remove) }

  @Synchronized fun detail(): String = (phases.map { (phase, elapsed) -> "${phase.field}=$elapsed" } +
    proofs.map { (field, value) -> "$field=$value" }).joinToString(" ")
}
