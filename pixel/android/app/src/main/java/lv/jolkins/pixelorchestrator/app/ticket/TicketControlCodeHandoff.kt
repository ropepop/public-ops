package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

internal data class TicketControlCodeCandidate(
  val requestId: String,
  val epoch: Long,
  val sequence: Long,
  val deadlineMillis: Long,
  val captureStartMillis: Long
) {
  fun notice(): String = buildJsonObject {
    put("type", "control_code_candidate")
    put("version", 1)
    put("requestId", requestId)
    put("streamEpoch", epoch.toString())
    put("frameSequence", sequence.toString())
    put("ackDeadlinePhoneUptimeMillis", deadlineMillis.toString())
  }.toString()
}

/** Request-owned identities only; encoded pictures remain with the existing media writer. */
internal class TicketControlCodeHandoff(val requestId: String) {
  class Selection internal constructor() {
    internal var expectedProbeId = 0L
    internal var captureGeneration = 0L
    internal var proof = TicketGeneratedWithCloseProof()
    internal var observation: TicketControlCodeVisualProbe? = null
    internal var candidate: TicketControlCodeCandidate? = null
  }

  private var selection: Selection? = null
  private val offered = linkedSetOf<Pair<Long, Long>>()
  @Volatile var deadlineMillis = 0L
    private set

  @Synchronized fun beginSelection(nowMillis: Long): Selection? {
    if (offered.size >= 6 || deadlineMillis > 0 && nowMillis >= deadlineMillis) return null
    return Selection().also { selection = it }
  }

  @Synchronized fun requestProbe(owner: Selection, probeId: Long) {
    if (selection !== owner) return
    owner.expectedProbeId = probeId
    owner.observation = null
  }

  @Synchronized fun observed(owner: Selection) = owner.observation
  @Synchronized fun candidate(owner: Selection) = owner.candidate
  @Synchronized fun endSelection(owner: Selection) { if (selection === owner) selection = null }

  @Synchronized fun offer(frame: TicketRootCaptureFrame, epoch: Long, sequence: Long,
    nowMillis: Long): TicketControlCodeCandidate? {
    val owner = selection ?: return null
    val proof = frame.controlProof ?: return null
    if (proof.probeId != owner.expectedProbeId || !frame.keyFrame || frame.captureGeneration <= 0 || epoch <= 0 || sequence <= 0 ||
      frame.captureStartUs <= 0 || nowMillis - frame.captureStartUs / 1000 !in 0..3000 ||
      deadlineMillis > 0 && nowMillis >= deadlineMillis || offered.size >= 6) return null
    if (owner.captureGeneration != frame.captureGeneration) {
      owner.captureGeneration = frame.captureGeneration
      owner.proof = TicketGeneratedWithCloseProof()
    }
    val observation = proof.observation(frame.captureStartUs, nowMillis)
    owner.observation = observation
    if (!owner.proof.observe(observation)) return null
    if (deadlineMillis == 0L) deadlineMillis = nowMillis + 20_000L
    val candidate = TicketControlCodeCandidate(requestId, epoch, sequence, deadlineMillis, frame.captureStartUs / 1000)
    offered.add(epoch to sequence)
    owner.candidate = candidate
    selection = null
    return candidate
  }

  @Synchronized fun accepts(epoch: Long, sequence: Long, nowMillis: Long): Boolean =
    deadlineMillis > 0 && nowMillis < deadlineMillis && (epoch to sequence) in offered
}
