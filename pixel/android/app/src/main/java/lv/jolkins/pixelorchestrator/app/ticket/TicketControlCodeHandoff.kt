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
  class Selection internal constructor(internal val startedAtMillis: Long) {
    internal var captureGeneration = 0L
    internal var proof = TicketGeneratedWithCloseProof()
    internal var observation: TicketControlCodeVisualProbe? = null
    internal var candidate: TicketControlCodeCandidate? = null
    internal val privateProbes = linkedMapOf<Long, Long>()
    internal var privateEpoch = 0L
    internal var privateLastCaptureUs = 0L
    internal var privateEncodedThroughUs = 0L
    internal var privateSeal: TicketControlCodeVisualProbe? = null
    internal var privateFirstCaptureUs = 0L
    internal var earlyEncodedFrames = 0
  }

  private var selection: Selection? = null
  private val offered = linkedSetOf<Pair<Long, Long>>()
  @Volatile var deadlineMillis = 0L
    private set

  @Synchronized fun beginSelection(nowMillis: Long): Selection? {
    if (offered.size >= 6 || deadlineMillis > 0 && nowMillis >= deadlineMillis) return null
    return Selection(nowMillis).also { selection = it }
  }

  @Synchronized fun requestPrivateProbe(owner: Selection, probeId: Long, requestedAtMillis: Long,
    siblingId: Long = 0L): Boolean {
    if (selection !== owner || probeId <= 0L || requestedAtMillis < owner.startedAtMillis ||
      siblingId != 0L && (siblingId <= 0L || siblingId != probeId + 1L) ||
      owner.privateProbes.size + (if (siblingId > 0L) 2 else 1) > 128 ||
      probeId in owner.privateProbes || siblingId in owner.privateProbes) return false
    owner.privateProbes[probeId] = requestedAtMillis
    if (siblingId > 0L) owner.privateProbes[siblingId] = requestedAtMillis
    return true
  }

  @Synchronized fun observePrivate(owner: Selection, probe: TicketControlCodeVisualProbe?, epoch: Long,
    nowMillis: Long): Boolean {
    if (selection !== owner || owner.privateProbes.isEmpty()) return false
    val requestedAt = probe?.let { owner.privateProbes[it.probeId] }
    if (probe != null && (requestedAt == null || probe.captureGeneration < owner.captureGeneration ||
      epoch < owner.privateEpoch)) return false
    val priorSeal = owner.privateSeal
    val priorFirstCaptureUs = owner.privateFirstCaptureUs
    val priorEpoch = owner.privateEpoch
    if (probe == null || epoch <= 0L || probe.captureGeneration <= 0L ||
      probe.captureStartUs / 1_000L < maxOf(owner.startedAtMillis, requestedAt ?: Long.MAX_VALUE)) {
      owner.proof = TicketGeneratedWithCloseProof()
      owner.privateSeal = null
      owner.privateFirstCaptureUs = 0L
      owner.observation = null
      return false
    }
    if (probe.captureGeneration != owner.captureGeneration || epoch != owner.privateEpoch) {
      owner.captureGeneration = probe.captureGeneration
      owner.privateEpoch = epoch
      owner.privateLastCaptureUs = 0L
      owner.proof = TicketGeneratedWithCloseProof()
      owner.privateSeal = null
      owner.privateFirstCaptureUs = 0L
    }
    if (probe.captureStartUs <= maxOf(owner.privateLastCaptureUs, owner.privateEncodedThroughUs)) {
      owner.proof = TicketGeneratedWithCloseProof()
      owner.privateSeal = null
      owner.privateFirstCaptureUs = 0L
      owner.observation = null
      return false
    }
    owner.privateLastCaptureUs = probe.captureStartUs
    owner.observation = probe
    if (!owner.proof.observe(probe, nowMillis)) {
      owner.privateSeal = null
      owner.privateFirstCaptureUs = 0L
      return false
    }
    // New private pictures must not move fresh agreement ahead of slower encoded output.
    if (priorSeal != null && priorEpoch == epoch && priorSeal.captureGeneration == probe.captureGeneration &&
      priorSeal.result == probe.result && priorSeal.visualSignature == probe.visualSignature &&
      priorSeal.visualSignatureEpoch == probe.visualSignatureEpoch && priorSeal.closeBounds == probe.closeBounds &&
      priorFirstCaptureUs > 0L && nowMillis - priorFirstCaptureUs / 1_000L in 0 until 3_000L &&
      nowMillis - priorSeal.captureStartUs / 1_000L in 0 until 3_000L) return true
    owner.privateFirstCaptureUs = owner.proof.acceptedPairStartUs ?: return false
    owner.privateSeal = probe
    return true
  }

  @Synchronized fun earlyEncodedFrames(owner: Selection): Int = owner.earlyEncodedFrames

  @Synchronized fun observed(owner: Selection) = owner.observation
  @Synchronized fun candidate(owner: Selection) = owner.candidate
  @Synchronized fun endSelection(owner: Selection) { if (selection === owner) selection = null }

  @Synchronized fun offer(frame: TicketDisplayCaptureFrame, epoch: Long, sequence: Long,
    nowMillis: Long): TicketControlCodeCandidate? {
    val owner = selection ?: return null
    val proof = frame.controlProof ?: return null
    if (!frame.keyFrame || frame.captureGeneration <= 0 || epoch <= 0 || sequence <= 0 ||
      frame.captureStartUs <= 0 || nowMillis - frame.captureStartUs / 1000 !in 0 until 3000L ||
      deadlineMillis > 0 && nowMillis >= deadlineMillis || offered.size >= 6 || (epoch to sequence) in offered) return null
    if (owner.privateProbes.isEmpty()) return null
    val requestedAt = owner.privateProbes[proof.probeId] ?: return null
    if (frame.captureStartUs / 1_000L < maxOf(owner.startedAtMillis, requestedAt) ||
      frame.captureGeneration < owner.captureGeneration || epoch < owner.privateEpoch ||
      frame.captureStartUs <= owner.privateEncodedThroughUs) return null
    if (frame.captureGeneration != owner.captureGeneration || epoch != owner.privateEpoch) {
      owner.captureGeneration = frame.captureGeneration
      owner.privateEpoch = epoch
      owner.privateLastCaptureUs = 0L
      owner.proof = TicketGeneratedWithCloseProof()
      owner.privateSeal = null
      owner.privateFirstCaptureUs = 0L
      owner.observation = null
    }
    owner.privateEncodedThroughUs = frame.captureStartUs
    val observed = owner.privateSeal ?: owner.observation
    val contradictionStartUs = if (owner.privateSeal != null) owner.privateFirstCaptureUs else observed?.captureStartUs ?: 0L
    if (observed != null && frame.captureStartUs >= contradictionStartUs &&
      (proof.result != observed.result || proof.visualSignature != observed.visualSignature ||
        proof.visualSignatureEpoch != observed.visualSignatureEpoch ||
        proof.closeBounds != observed.closeBounds?.let { listOf(it.left, it.top, it.right, it.bottom) })) {
      owner.privateSeal = null
      owner.privateFirstCaptureUs = 0L
      owner.privateLastCaptureUs = maxOf(owner.privateLastCaptureUs, frame.captureStartUs)
      owner.proof = TicketGeneratedWithCloseProof()
      owner.observation = null
      return null
    }
    val seal = owner.privateSeal ?: run {
      owner.earlyEncodedFrames = (owner.earlyEncodedFrames + 1).coerceAtMost(128)
      return null
    }
    if (frame.captureGeneration != owner.captureGeneration || epoch != owner.privateEpoch ||
      frame.captureStartUs < seal.captureStartUs || nowMillis - seal.captureStartUs / 1_000L !in 0 until 3000L ||
      nowMillis - owner.privateFirstCaptureUs / 1_000L !in 0 until 3000L ||
      proof.result != seal.result || proof.visualSignature != seal.visualSignature ||
      proof.visualSignatureEpoch != seal.visualSignatureEpoch ||
      proof.closeBounds != seal.closeBounds?.let { listOf(it.left, it.top, it.right, it.bottom) }) return null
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
