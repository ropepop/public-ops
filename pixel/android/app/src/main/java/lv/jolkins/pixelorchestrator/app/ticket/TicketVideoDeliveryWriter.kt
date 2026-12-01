package lv.jolkins.pixelorchestrator.app.ticket

import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

internal data class TicketVideoDeliveryFrame(
  val bytes: ByteArray,
  val keyFrame: Boolean,
  val epoch: Long,
  val sequence: Long,
  val candidate: TicketControlCodeCandidate? = null,
  val sliderMark: TicketSliderFrameMark? = null
)

/** One serial writer owns configuration and the newest waiting independent picture. */
internal class TicketVideoDeliveryWriter(
  private val scope: CoroutineScope,
  private val maxFrameBytes: Int,
  private val timeoutMillis: Long,
  private val nowMillis: () -> Long,
  private val sendConfig: suspend (() -> String, () -> Boolean) -> Boolean,
  private val sendFrame: suspend (TicketVideoDeliveryFrame, () -> Boolean) -> Boolean,
  private val onConfigured: () -> Unit,
  private val onFailure: (String) -> Unit,
  private val requestRefresh: () -> Unit,
  private val sendControl: suspend (String, () -> Boolean) -> Boolean
) {
  private data class Write(val generation: Long, val config: (() -> String)? = null,
    val ready: String? = null, val frame: TicketVideoDeliveryFrame? = null)
  private val lock = Any()
  private val changed = Channel<Unit>(Channel.CONFLATED)
  private var closed = false
  private var epoch = 0L
  private var generation = 0L
  private var config: (() -> String)? = null
  private var configured = false
  private var latestSequence = 0L
  private var pending: TicketVideoDeliveryFrame? = null
  private var ready: String? = null
  private var negotiated = false
  private val job = scope.launch(start = CoroutineStart.LAZY) {
    try {
      for (signal in changed) {
        while (true) {
          val write = synchronized(lock) {
            if (closed) null
            else if (config != null) Write(generation, config = config).also { config = null }
            else if (configured && ready != null) Write(generation, ready = ready).also { ready = null }
            else if (configured && pending != null) Write(generation, frame = pending).also { pending = null }
            else null
          } ?: break
          if (!current(write)) continue
          val completed = AtomicBoolean(false)
          val started = nowMillis()
          val budget = write.frame?.candidate?.let {
            minOf(timeoutMillis, it.deadlineMillis - started, it.captureStartMillis + 3000L - started)
          } ?: timeoutMillis
          if (budget <= 0L) continue
          // Socket writes block: a separate job must close the socket to interrupt them.
          val deadline = scope.launch {
            delay(budget)
            if (completed.compareAndSet(false, true)) fail("write_timeout")
          }
          val sent = try {
            if (write.config != null) sendConfig(write.config) { current(write) }
            else if (write.ready != null) sendControl(write.ready) { current(write) }
            else sendFrame(requireNotNull(write.frame)) { current(write) }
          } finally {
            deadline.cancel()
          }
          if (!completed.compareAndSet(false, true)) return@launch
          if (nowMillis() - started >= budget) {
            fail("write_timeout")
            return@launch
          }
          if (!current(write)) continue
          if (!sent) {
            fail("write_failed")
            return@launch
          }
          if (write.config != null) {
            val accepted = synchronized(lock) {
              if (!current(write)) false else { configured = true; true }
            }
            if (accepted) onConfigured()
          }
          if (write.ready != null) synchronized(lock) { if (current(write)) negotiated = true }
        }
      }
    } catch (cancelled: CancellationException) {
      throw cancelled
    } catch (_: Throwable) {
      fail("write_failed")
    }
  }

  init { job.start() }

  fun configure(expectedEpoch: Long, message: (() -> String)? = null) {
    synchronized(lock) {
      if (closed || expectedEpoch < epoch) return
      epoch = expectedEpoch
      generation += 1L
      configured = false
      negotiated = false
      ready = null
      config = message
      pending = null
      latestSequence = 0L
    }
    changed.trySend(Unit)
  }

  fun negotiate(expectedEpoch: Long): Boolean = synchronized(lock) {
    if (closed || expectedEpoch <= 0L || expectedEpoch != epoch) return false
    ready = "{\"type\":\"control_code_handoff_ready\",\"version\":1,\"streamEpoch\":\"$epoch\"}"
    changed.trySend(Unit)
    true
  }

  fun offer(frame: TicketVideoDeliveryFrame) {
    val refresh = synchronized(lock) {
      if (closed || epoch <= 0L || frame.epoch != epoch || frame.sequence <= latestSequence) return
      if (!frame.keyFrame || frame.bytes.isEmpty() || frame.bytes.size > maxFrameBytes) true
      else {
        latestSequence = frame.sequence
        val admitted = if (negotiated) frame else frame.copy(candidate = null)
        val held = pending?.candidate
        if (held == null || admitted.candidate != null || nowMillis() >= minOf(held.deadlineMillis, held.captureStartMillis + 3000L)) {
          pending = admitted
        }
        changed.trySend(Unit)
        false
      }
    }
    if (refresh) requestRefresh()
  }

  private fun current(write: Write): Boolean = synchronized(lock) {
    !closed && write.generation == generation && (write.frame?.candidate?.let {
      nowMillis() < it.deadlineMillis && nowMillis() - it.captureStartMillis in 0..3000
    } ?: true)
  }

  private fun fail(reason: String) {
    if (close()) onFailure(reason)
  }

  fun close(): Boolean {
    synchronized(lock) {
      if (closed) return false
      closed = true
      pending = null
      config = null
      ready = null
      negotiated = false
    }
    changed.close()
    job.cancel()
    return true
  }
}
