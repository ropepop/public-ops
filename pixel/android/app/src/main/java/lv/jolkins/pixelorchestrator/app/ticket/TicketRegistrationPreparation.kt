package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationTicketInputFence

/** Read-only cache identity, never a registration admission or physical replay token. */
internal data class TicketRegistrationCandidateBinding(
  val revision: String,
  val anchor: String,
  val slider: TicketVisualProbeBounds,
  val fence: TicketRegistrationEvidenceFence,
  val touch: TicketActivationPhysicalTouchFence,
  val captureRestartCount: Long
)

internal data class TicketRegistrationCandidate(
  val binding: TicketRegistrationCandidateBinding,
  val validityProof: TicketVisualActionObservation,
  val liveEvidence: TicketRegistrationVisualEvidence,
  val inputFence: PhoneAutomationTicketInputFence
)

internal enum class TicketHealthyUnusedPreparation { READY, DEFER, RECOVER }

/** One read-only producer shared by active demand and its admitted command. */
internal class TicketRegistrationPreparationOwner(private val scope: CoroutineScope,
  private val nowMillis: () -> Long = { 0L }) {
  private var generation = 0L
  private var binding: TicketRegistrationCandidateBinding? = null
  private var producer: Deferred<TicketRegistrationCandidate?>? = null
  private var foreground = false
  private var cached: TicketRegistrationCandidate? = null
  private val execution = Mutex()
  private var runs = 0L
  private var hits = 0L
  private var joins = 0L
  private var fullRequests = 0L
  private var activeBuilders = 0L
  private var lastAttemptAtMillis = Long.MIN_VALUE
  @Synchronized fun backgroundRetryAtMillis(binding: TicketRegistrationCandidateBinding): Long? =
    (lastAttemptAtMillis + 2_000L).takeIf { this.binding == binding && lastAttemptAtMillis != Long.MIN_VALUE && it > nowMillis() }

  @Synchronized fun metrics(): Map<String, String> = mapOf("prep_runs" to runs.toString(),
    "prep_hits" to hits.toString(), "prep_join" to joins.toString(), "prep_full" to fullRequests.toString(),
    "prep_jobs" to activeBuilders.toString())
  @Synchronized fun fullProofRequested(captures: Int) { fullRequests = (fullRequests + captures.coerceIn(1, 2)).coerceAtMost(60_000L) }
  @Synchronized fun hasBinding(binding: TicketRegistrationCandidateBinding): Boolean = this.binding == binding
  @Synchronized fun cachedReady(binding: TicketRegistrationCandidateBinding): Boolean = cached?.let {
    it.binding == binding && nowMillis() - it.validityProof.captureStartUs / 1_000L in 0 until 2_000L && usable(it)
  } == true
  private fun usable(candidate: TicketRegistrationCandidate): Boolean =
    candidate.liveEvidence.contextRevision == candidate.binding.revision && candidate.liveEvidence.fence == candidate.binding.fence &&
      candidate.liveEvidence.second.currentAnchor == candidate.binding.anchor && candidate.liveEvidence.second.sliderBounds == candidate.binding.slider &&
      ticketRegistrationDateProofIsCurrent(candidate.validityProof, candidate.binding.anchor, candidate.binding.fence, nowMillis()) &&
      candidate.liveEvidence.isFresh(nowMillis())

  @Synchronized fun start(binding: TicketRegistrationCandidateBinding, foreground: Boolean = false,
    build: suspend () -> TicketRegistrationCandidate?): Deferred<TicketRegistrationCandidate?> {
    if (this.foreground && binding != this.binding) return CompletableDeferred<TicketRegistrationCandidate?>().also { it.complete(null) }
    if (binding == this.binding) {
      this.foreground = this.foreground || foreground
      producer?.takeIf { it.isActive }?.let { joins = (joins + 1L).coerceAtMost(60_000L); return it }
      cached?.takeIf { nowMillis() - it.validityProof.captureStartUs / 1_000L in 0 until 2_000L &&
        usable(it) }?.let { hits = (hits + 1L).coerceAtMost(60_000L); return CompletableDeferred(it) }
      if (!foreground && backgroundRetryAtMillis(binding) != null)
        return CompletableDeferred<TicketRegistrationCandidate?>().also { it.complete(null) }
    }
    producer?.cancel()
    val ticket = ++generation
    this.binding = binding
    this.foreground = foreground
    cached = null
    lastAttemptAtMillis = nowMillis()
    return scope.async(start = CoroutineStart.LAZY) {
      val result = execution.withLock {
        synchronized(this@TicketRegistrationPreparationOwner) { runs = (runs + 1L).coerceAtMost(60_000L); activeBuilders = 1L }
        try { build() } finally { synchronized(this@TicketRegistrationPreparationOwner) { activeBuilders = 0L } }
      }
      val active = currentCoroutineContext().isActive
      synchronized(this@TicketRegistrationPreparationOwner) {
        if (ticket != generation || !active || result?.binding != binding || !usable(result)) null
        else result.also { cached = it }
      }
    }.also { producer = it; it.start() }
  }

  @Synchronized fun cancelBackground() { if (!foreground) close() }
  @Synchronized fun releaseCommand() { foreground = false }
  @Synchronized fun close() {
    generation++
    producer?.cancel()
    producer = null
    binding = null
    cached = null
    lastAttemptAtMillis = Long.MIN_VALUE
    foreground = false
  }
  suspend fun closeAndJoin() { close(); execution.withLock {} }

  suspend fun joinHealthyUnused(saved: TicketSelfRecoveryState, binding: TicketRegistrationCandidateBinding,
    timeoutMillis: Long, eligible: () -> Boolean, provenUnhealthy: () -> Boolean,
    build: suspend () -> TicketRegistrationCandidate?): TicketHealthyUnusedPreparation? {
    if (saved.pending != null || saved.interruptedNavigation != null || saved.attention ||
      (!saved.completed && saved != TicketSelfRecoveryState())) return null
    if (!eligible()) return TicketHealthyUnusedPreparation.DEFER
    val candidate = try {
      withTimeoutOrNull(timeoutMillis) { start(binding, build = build).await() }
    } catch (cancelled: kotlinx.coroutines.CancellationException) {
      if (!currentCoroutineContext().isActive) throw cancelled
      return TicketHealthyUnusedPreparation.DEFER
    }
    if (!eligible()) return TicketHealthyUnusedPreparation.DEFER
    if (candidate != null && candidate.binding == binding) return TicketHealthyUnusedPreparation.READY
    return if (provenUnhealthy()) TicketHealthyUnusedPreparation.RECOVER else TicketHealthyUnusedPreparation.DEFER
  }
}
