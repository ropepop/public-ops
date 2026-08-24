package lv.jolkins.pixelorchestrator.app.ticket

import kotlin.time.Duration
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationRootPhysicalTouchState
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor
import lv.jolkins.pixelorchestrator.rootexec.RootResult
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class TicketActionPanelDarkLeaseTest {
  @Test
  fun leaseHoldsAcrossAnActionAndAlwaysCancelsItsRootHelperOnRelease() = runTest {
    val helper = HoldingRootExecutor()
    val snapshots = mutableListOf<TicketActionPanelDarkLeaseSnapshot>()
    var now = 1_000L
    val lease = TicketActionPanelDarkLease(
      actionId = "action-1",
      scope = backgroundScope,
      clampRootExecutor = helper,
      verifyRootExecutor = ZeroRootExecutor(),
      physicalTouchState = {
        PhoneAutomationRootPhysicalTouchState(available = true, active = false, observedAtUptimeMillis = now)
      },
      onSnapshotChanged = snapshots::add,
      ownerProcessId = 4321,
      uptimeClock = { now }
    )

    assertTrue(lease.acquire())
    runCurrent()
    assertTrue(helper.started.isCompleted)
    assertTrue(lease.beforeMutationAllowed())
    lease.markMutationMayHaveDispatched()

    lease.release("terminal_complete")
    runCurrent()

    assertTrue(helper.cancelled)
    assertFalse(helper.active)
    assertFalse(lease.snapshot().active)
    assertTrue(lease.snapshot().mutationMayHaveDispatched)
    assertEquals("terminal_complete", lease.snapshot().releaseReason)
    assertTrue(snapshots.any { it.active && it.lastZeroConfirmedAtUptimeMillis == 1_000L })
  }

  @Test
  fun physicalRootTouchPreemptsTheHelperAndBlocksTheNextMutationBoundary() = runTest {
    val helper = HoldingRootExecutor()
    var now = 2_000L
    var touch = PhoneAutomationRootPhysicalTouchState(
      available = true,
      active = false,
      observedAtUptimeMillis = now
    )
    val lease = TicketActionPanelDarkLease(
      actionId = "action-touch",
      scope = backgroundScope,
      clampRootExecutor = helper,
      verifyRootExecutor = ZeroRootExecutor(),
      physicalTouchState = { touch },
      onSnapshotChanged = {},
      ownerProcessId = 4321,
      uptimeClock = { now }
    )

    assertTrue(lease.acquire())
    runCurrent()
    touch = PhoneAutomationRootPhysicalTouchState(
      available = true,
      active = true,
      observedAtUptimeMillis = now + 1
    )

    // The synchronous mutation-boundary read wins even before the 20 ms monitor wakes.
    assertFalse(lease.beforeMutationAllowed())
    runCurrent()
    assertTrue(lease.snapshot().physicalTouchPreempted)
    assertEquals("physical_touch_at_mutation_boundary", lease.snapshot().releaseReason)
    assertTrue(helper.cancelled)
    assertFalse(helper.active)

    lease.release("ignored_after_preemption")
    assertEquals("physical_touch_at_mutation_boundary", lease.snapshot().releaseReason)
  }

  @Test
  fun monitorPreemptsARealTouchDuringVisualWaitingWithoutWaitingForMutation() = runTest {
    val helper = HoldingRootExecutor()
    var now = 3_000L
    var touch = PhoneAutomationRootPhysicalTouchState(
      available = true,
      active = false,
      observedAtUptimeMillis = now
    )
    val lease = TicketActionPanelDarkLease(
      actionId = "action-wait",
      scope = backgroundScope,
      clampRootExecutor = helper,
      verifyRootExecutor = ZeroRootExecutor(),
      physicalTouchState = { touch },
      onSnapshotChanged = {},
      ownerProcessId = 4321,
      uptimeClock = { now }
    )

    assertTrue(lease.acquire())
    runCurrent()
    touch = PhoneAutomationRootPhysicalTouchState(
      available = true,
      active = true,
      observedAtUptimeMillis = now + 1
    )
    now += TicketActionPanelDarkLease.PHYSICAL_TOUCH_POLL_MILLIS
    advanceTimeBy(TicketActionPanelDarkLease.PHYSICAL_TOUCH_POLL_MILLIS)
    runCurrent()

    assertTrue(lease.snapshot().physicalTouchPreempted)
    assertEquals("physical_touch_preempted", lease.snapshot().releaseReason)
    assertTrue(helper.cancelled)
    assertFalse(helper.active)
    lease.release("test_complete")
  }

  @Test
  fun activeOrUnreadyPhysicalTouchSourceFailsClosedBeforeStartingAHelper() = runTest {
    suspend fun acquireFor(state: PhoneAutomationRootPhysicalTouchState): Pair<Boolean, HoldingRootExecutor> {
      val helper = HoldingRootExecutor()
      val lease = TicketActionPanelDarkLease(
        actionId = "action-blocked",
        scope = backgroundScope,
        clampRootExecutor = helper,
        verifyRootExecutor = ZeroRootExecutor(),
        physicalTouchState = { state },
        onSnapshotChanged = {},
        ownerProcessId = 4321,
        uptimeClock = { 4_000L }
      )
      return lease.acquire() to helper
    }

    val active = acquireFor(PhoneAutomationRootPhysicalTouchState(
      available = true,
      active = true,
      observedAtUptimeMillis = 4_000L
    ))
    assertFalse(active.first)
    assertFalse(active.second.started.isCompleted)

    val unready = acquireFor(PhoneAutomationRootPhysicalTouchState())
    assertFalse(unready.first)
    assertFalse(unready.second.started.isCompleted)
  }

  @Test
  fun rootHelperIsOwnerBoundAndStartupCleanupTargetsOnlyItsExactMarker() {
    val helper = TicketActionPanelDarkLease.panelDarkHoldScript(4321)
    val cleanup = TicketActionPanelDarkLease.CLEANUP_STALE_HELPERS_SCRIPT

    assertTrue(helper.contains("owner_pid=4321"))
    assertTrue(helper.contains("/proc/\$owner_pid/stat"))
    assertTrue(helper.contains("owner_start"))
    assertTrue(helper.contains("shift 19"))
    assertTrue(helper.contains(TicketActionPanelDarkLease.HELPER_PROCESS_MARKER))
    assertTrue(helper.contains("trap \"exit 0\" HUP INT TERM"))
    assertFalse(helper.contains("/data/local/tmp"))

    assertTrue(cleanup.contains("/proc/[0-9]*/cmdline"))
    assertTrue(cleanup.contains("grep -Fqx '${TicketActionPanelDarkLease.HELPER_PROCESS_MARKER}'"))
    assertTrue(cleanup.contains("kill -TERM"))
    assertTrue(cleanup.contains("cleaned="))
  }

  private class HoldingRootExecutor : RootExecutor {
    val started = CompletableDeferred<Unit>()
    var active = false
    var cancelled = false

    override suspend fun isRootAvailable(): Boolean = true

    override suspend fun run(command: String, timeout: Duration): RootResult =
      error("run should not be called")

    override suspend fun runScript(script: String, timeout: Duration): RootResult {
      active = true
      started.complete(Unit)
      try {
        awaitCancellation()
      } finally {
        active = false
        cancelled = true
      }
    }
  }

  private class ZeroRootExecutor : RootExecutor {
    override suspend fun isRootAvailable(): Boolean = true

    override suspend fun run(command: String, timeout: Duration): RootResult =
      error("run should not be called")

    override suspend fun runScript(script: String, timeout: Duration): RootResult = RootResult(
      exitCode = 0,
      stdout = "panel_dark=1\n",
      stderr = "",
      command = "script",
      durationMs = 0L
    )
  }
}
