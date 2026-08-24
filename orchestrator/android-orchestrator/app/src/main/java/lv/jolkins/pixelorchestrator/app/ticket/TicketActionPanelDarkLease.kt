package lv.jolkins.pixelorchestrator.app.ticket

import android.os.SystemClock
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationRootPhysicalTouchState
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor

internal data class TicketActionPanelDarkLeaseSnapshot(
  val active: Boolean = false,
  val ownerActionId: String = "",
  val acquiredAtUptimeMillis: Long = 0L,
  val lastZeroConfirmedAtUptimeMillis: Long = 0L,
  val failure: String = "",
  val physicalTouchPreempted: Boolean = false,
  val releaseReason: String = "idle",
  val mutationMayHaveDispatched: Boolean = false
)

/**
 * Holds the physical backlight at zero for one Ticket action. TouchBrightnessRuntime remains the
 * physical-input authority: its root-confirmed touch projection cancels this helper immediately,
 * after which the action must reconcile any already-dispatched phone mutation and never replay it.
 */
internal class TicketActionPanelDarkLease(
  private val actionId: String,
  private val scope: CoroutineScope,
  private val clampRootExecutor: RootExecutor,
  private val verifyRootExecutor: RootExecutor,
  private val physicalTouchState: () -> PhoneAutomationRootPhysicalTouchState,
  private val onSnapshotChanged: (TicketActionPanelDarkLeaseSnapshot) -> Unit,
  private val ownerProcessId: Int,
  private val uptimeClock: () -> Long = SystemClock::uptimeMillis,
  private val helperToken: String = "ticket-panel-${UUID.randomUUID()}"
) {
  private val released = AtomicBoolean(false)
  private val stateLock = Any()
  @Volatile private var helperJob: Job? = null
  @Volatile private var touchMonitorJob: Job? = null
  @Volatile private var verifyJob: Job? = null
  @Volatile private var state = TicketActionPanelDarkLeaseSnapshot(ownerActionId = actionId)

  fun snapshot(): TicketActionPanelDarkLeaseSnapshot = state

  suspend fun acquire(): Boolean {
    val touch = physicalTouchState()
    if (touch.available && touch.active) {
      updateState {
        it.copy(
          failure = "physical_touch_active",
          physicalTouchPreempted = true,
          releaseReason = "physical_touch_preempted_before_acquire"
        )
      }
      return false
    }
    if (!touch.available || touch.observedAtUptimeMillis <= 0L) {
      updateState {
        it.copy(
          failure = "physical_touch_source_unready",
          releaseReason = "physical_touch_source_unready"
        )
      }
      return false
    }

    helperJob = scope.launch {
      val result = clampRootExecutor.runScript(
        panelDarkHoldScript(ownerProcessId, helperToken),
        PANEL_DARK_MAX_HOLD_MILLIS.milliseconds
      )
      currentCoroutineContext().ensureActive()
      if (!released.get() && !snapshot().physicalTouchPreempted) {
        updateState {
          it.copy(
            active = false,
            failure = if (result.ok) "panel_dark_helper_exited" else "panel_dark_helper_failed",
            releaseReason = "panel_dark_helper_ended"
          )
        }
      }
    }

    val readyDeadline = uptimeClock() + PANEL_DARK_ACQUIRE_TIMEOUT_MILLIS
    var consecutiveReadyZeroConfirmations = 0
    var acquireAttempts = 0
    while (
      uptimeClock() < readyDeadline &&
      acquireAttempts < PANEL_DARK_ACQUIRE_MAX_ATTEMPTS
    ) {
      acquireAttempts += 1
      val currentTouch = physicalTouchState()
      if (!currentTouch.available) {
        failForLostPhysicalTouchSource("physical_touch_source_lost_during_acquire")
        return false
      }
      if (currentTouch.active) {
        preemptForPhysicalTouch("physical_touch_during_acquire")
        return false
      }
      val helperReadyAndZero = helperJob?.isActive == true && verifyHelperReadyAndZero()
      if (helperReadyAndZero) {
        consecutiveReadyZeroConfirmations += 1
      } else {
        consecutiveReadyZeroConfirmations = 0
      }
      if (consecutiveReadyZeroConfirmations >= PANEL_DARK_REQUIRED_ACQUIRE_CONFIRMATIONS) {
        val now = uptimeClock()
        updateState {
          it.copy(
            active = true,
            acquiredAtUptimeMillis = now,
            lastZeroConfirmedAtUptimeMillis = now,
            failure = "",
            releaseReason = "active"
          )
        }
        startMonitors()
        return true
      }
      delay(PANEL_DARK_ACQUIRE_POLL_MILLIS)
    }
    updateState {
      it.copy(
        active = false,
        failure = "panel_dark_helper_unready_or_zero_unproved",
        releaseReason = "acquire_failed"
      )
    }
    helperJob?.cancelAndJoin()
    return false
  }

  fun beforeMutationAllowed(): Boolean {
    // Read the physical source synchronously at the mutation boundary as well as via the 20 ms
    // monitor. This closes the scheduler window between a real finger-down event and the monitor
    // coroutine's next turn.
    val currentTouch = physicalTouchState()
    if (!currentTouch.available) {
      updateState {
        it.copy(
          active = false,
          failure = "physical_touch_source_lost",
          releaseReason = "physical_touch_source_lost_at_mutation_boundary"
        )
      }
      verifyJob?.cancel()
      helperJob?.cancel()
      return false
    }
    if (currentTouch.active) {
      updateState {
        it.copy(
          active = false,
          physicalTouchPreempted = true,
          releaseReason = "physical_touch_at_mutation_boundary"
        )
      }
      verifyJob?.cancel()
      helperJob?.cancel()
      return false
    }
    return snapshot().active && !snapshot().physicalTouchPreempted && snapshot().failure.isBlank()
  }

  fun markMutationMayHaveDispatched() {
    updateState { it.copy(mutationMayHaveDispatched = true) }
  }

  suspend fun release(reason: String) {
    if (!released.compareAndSet(false, true)) return
    withContext(NonCancellable) {
      touchMonitorJob?.cancelAndJoin()
      verifyJob?.cancelAndJoin()
      helperJob?.cancelAndJoin()
      updateState {
        it.copy(
          active = false,
          releaseReason = if (it.physicalTouchPreempted || it.failure.isNotBlank()) {
            it.releaseReason
          } else {
            reason
          }
        )
      }
    }
  }

  private fun startMonitors() {
    touchMonitorJob = scope.launch {
      while (true) {
        val currentTouch = physicalTouchState()
        if (!currentTouch.available) {
          failForLostPhysicalTouchSource("physical_touch_source_lost")
          return@launch
        }
        if (currentTouch.active) {
          preemptForPhysicalTouch("physical_touch_preempted")
          return@launch
        }
        delay(PHYSICAL_TOUCH_POLL_MILLIS)
      }
    }
    verifyJob = scope.launch {
      while (true) {
        delay(PANEL_DARK_VERIFY_INTERVAL_MILLIS)
        if (helperJob?.isActive != true || !verifyHelperReadyAndZero()) {
          updateState {
            it.copy(
              active = false,
              failure = "panel_dark_zero_lost",
              releaseReason = "panel_dark_zero_lost"
            )
          }
          helperJob?.cancel()
          return@launch
        }
        updateState { it.copy(lastZeroConfirmedAtUptimeMillis = uptimeClock()) }
      }
    }
  }

  private suspend fun preemptForPhysicalTouch(reason: String) {
    updateState {
      it.copy(
        active = false,
        physicalTouchPreempted = true,
        releaseReason = reason
      )
    }
    verifyJob?.cancel()
    helperJob?.cancelAndJoin()
  }

  private suspend fun failForLostPhysicalTouchSource(reason: String) {
    updateState {
      it.copy(
        active = false,
        failure = "physical_touch_source_lost",
        releaseReason = reason
      )
    }
    verifyJob?.cancel()
    helperJob?.cancelAndJoin()
  }

  private suspend fun verifyHelperReadyAndZero(): Boolean {
    val result = verifyRootExecutor.runScript(
      panelDarkVerifyScript(helperToken),
      PANEL_DARK_VERIFY_TIMEOUT_MILLIS.milliseconds
    )
    if (!result.ok) return false
    val outputLines = result.stdout.lineSequence().map(String::trim).toSet()
    return "helper_ready=1" in outputLines && "panel_dark=1" in outputLines
  }

  private fun updateState(transform: (TicketActionPanelDarkLeaseSnapshot) -> TicketActionPanelDarkLeaseSnapshot) {
    val updated = synchronized(stateLock) {
      transform(state).also { state = it }
    }
    onSnapshotChanged(updated)
  }

  companion object {
    internal const val PANEL_DARK_WRITE_INTERVAL_MILLIS = 25L
    internal const val PHYSICAL_TOUCH_POLL_MILLIS = 20L
    internal const val PANEL_DARK_VERIFY_INTERVAL_MILLIS = 250L
    internal const val PANEL_DARK_ACQUIRE_TIMEOUT_MILLIS = 1_500L
    internal const val PANEL_DARK_ACQUIRE_POLL_MILLIS = 25L
    internal const val PANEL_DARK_REQUIRED_ACQUIRE_CONFIRMATIONS = 2
    internal const val PANEL_DARK_ACQUIRE_MAX_ATTEMPTS =
      (PANEL_DARK_ACQUIRE_TIMEOUT_MILLIS / PANEL_DARK_ACQUIRE_POLL_MILLIS).toInt() + 1
    internal const val PANEL_DARK_VERIFY_TIMEOUT_MILLIS = 750L
    internal const val PANEL_DARK_MAX_HOLD_MILLIS = 90_000L

    internal const val HELPER_PROCESS_MARKER = "pixel_ticket_action_panel_dark"

    internal fun panelDarkHoldScript(ownerProcessId: Int, helperToken: String): String {
      require(helperToken.matches(Regex("[A-Za-z0-9._-]+"))) { "unsafe helper token" }
      return """
      owner_pid=${ownerProcessId.coerceAtLeast(1)}
      helper_token='$helperToken'
      owner_start="${'$'}(
        line="${'$'}(cat "/proc/${'$'}owner_pid/stat" 2>/dev/null)" || exit 77
        rest="${'$'}{line#*) }"
        set -- ${'$'}rest
        shift 19
        printf '%s' "${'$'}{1:-}"
      )"
      [ -n "${'$'}owner_start" ] || exit 77
      exec sh -c '
        owner_pid="${'$'}1"
        owner_start="${'$'}2"
        panel=""
        for candidate in /sys/class/backlight/panel0-backlight /sys/class/backlight/*; do
          if [ -f "${'$'}candidate/brightness" ]; then panel="${'$'}candidate"; break; fi
        done
        [ -n "${'$'}panel" ] || exit 75
        trap "exit 0" HUP INT TERM
        while true; do
          line="${'$'}(cat "/proc/${'$'}owner_pid/stat" 2>/dev/null)" || exit 0
          rest="${'$'}{line#*) }"
          set -- ${'$'}rest
          shift 19
          [ "${'$'}{1:-}" = "${'$'}owner_start" ] || exit 0
          echo 0 > "${'$'}panel/brightness" 2>/dev/null || exit 76
          usleep ${PANEL_DARK_WRITE_INTERVAL_MILLIS * 1_000L} 2>/dev/null || sleep 0.025
        done
      ' $HELPER_PROCESS_MARKER "${'$'}owner_pid" "${'$'}owner_start" "${'$'}helper_token"
      """.trimIndent()
    }

    internal val CLEANUP_STALE_HELPERS_SCRIPT = """
      cleaned=0
      for cmdline in /proc/[0-9]*/cmdline; do
        [ -r "${'$'}cmdline" ] || continue
        if tr '\000' '\n' < "${'$'}cmdline" 2>/dev/null | grep -Fqx '$HELPER_PROCESS_MARKER'; then
          helper_pid="${'$'}{cmdline#/proc/}"
          helper_pid="${'$'}{helper_pid%/cmdline}"
          [ "${'$'}helper_pid" = "${'$'}${'$'}" ] && continue
          [ "${'$'}helper_pid" = "${'$'}PPID" ] && continue
          kill -TERM "${'$'}helper_pid" >/dev/null 2>&1 || true
          cleaned=${'$'}((cleaned + 1))
        fi
      done
      echo cleaned=${'$'}cleaned
    """.trimIndent()

    internal fun panelDarkVerifyScript(helperToken: String): String {
      require(helperToken.matches(Regex("[A-Za-z0-9._-]+"))) { "unsafe helper token" }
      return """
      helper_ready=0
      for cmdline in /proc/[0-9]*/cmdline; do
        [ -r "${'$'}cmdline" ] || continue
        arguments="${'$'}(tr '\000' '\n' < "${'$'}cmdline" 2>/dev/null)"
        if printf '%s\n' "${'$'}arguments" | grep -Fqx '$HELPER_PROCESS_MARKER' &&
           printf '%s\n' "${'$'}arguments" | grep -Fqx '$helperToken'; then
          helper_ready=1
          break
        fi
      done
      echo helper_ready=${'$'}helper_ready
      if [ "${'$'}helper_ready" != "1" ]; then
        echo panel_dark=0
        exit 74
      fi
      panel=""
      for candidate in /sys/class/backlight/panel0-backlight /sys/class/backlight/*; do
        if [ -f "${'$'}candidate/brightness" ]; then panel="${'$'}candidate"; break; fi
      done
      if [ -z "${'$'}panel" ]; then
        echo panel_dark=0
        exit 75
      fi
      current="${'$'}(cat "${'$'}panel/brightness" 2>/dev/null)"
      actual="${'$'}(cat "${'$'}panel/actual_brightness" 2>/dev/null)"
      if [ "${'$'}current" = "0" ] && { [ -z "${'$'}actual" ] || [ "${'$'}actual" = "0" ]; }; then
        echo panel_dark=1
        exit 0
      fi
      echo panel_dark=0
      exit 1
      """.trimIndent()
    }
  }
}
