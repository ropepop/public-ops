package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.runTest
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationPhysicalTouchState
import lv.jolkins.pixelorchestrator.deviceexec.DeviceResult
import org.junit.Assert.*
import org.junit.Test

class TicketActionTouchGuardTest {
  private val idle = PhoneAutomationPhysicalTouchState(available = true, observedAtUptimeMillis = 50L)
  private val success = DeviceResult(0, "", "", "fixture", 0)

  @Test fun aSettledCommandNeedsNoDisplayWorkAndCannotBeReusedAfterCompletion() = runTest {
    val guard = TicketActionTouchGuard(MutableStateFlow(idle))
    assertEquals(success, guard.runCommand({ true }) { success })
    assertTrue(guard.mutationMayHaveDispatched)
    assertTrue(guard.finish())
    assertTrue(guard.finish())
    assertEquals(46, guard.runCommand({ true }) { error("finished action sent input") }.exitCode)
  }

  @Test fun missingActiveOrChangedPhysicalInputNeverDispatches() = runTest {
    for (state in listOf(idle.copy(available = false), idle.copy(active = true), idle.copy(observedAtUptimeMillis = 0))) {
      val touch = MutableStateFlow(state)
      val guard = TicketActionTouchGuard(touch)
      touch.value = idle
      assertEquals(46, guard.runCommand({ true }) { error("unsafe input") }.exitCode)
      assertFalse(guard.mutationMayHaveDispatched)
      assertFalse(guard.finish())
    }
    val touch = MutableStateFlow(idle)
    val guard = TicketActionTouchGuard(touch)
    assertEquals(46, guard.runCommand({ touch.value = idle.copy(touchBeginCount = 1); true }) { error("lost input boundary") }.exitCode)
    assertFalse(guard.mutationMayHaveDispatched)
  }

  @Test fun aNewReservationRollsBackIfTouchChangesAfterItsOwnPreflight() = runTest {
    val touches = MutableStateFlow(idle)
    val guard = TicketActionTouchGuard(touches)
    val unknown = success.copy(exitCode = 1)
    assertEquals(unknown, ticketResultAfterDispatch { started ->
      guard.runCommand({ true }) { started(); unknown }
    })
    assertTrue(guard.mutationMayHaveDispatched)
    val notSent = ticketResultAfterDispatch { started ->
      guard.runCommand({ touches.value = idle.copy(touchBeginCount = 1); true }) {
        started()
        error("unsent navigation dispatched")
      }
    }
    assertNull(notSent)
    assertFalse(guard.finish())
  }

  @Test fun aCompleteTapOrReaderRestartDuringACommandCancelsAndJoinsWithoutReplay() = runTest {
    for (newState in listOf(idle.copy(touchBeginCount = 1), idle.copy(sourceGeneration = 1), idle.copy(available = false))) {
      val touches = MutableStateFlow(idle)
      val guard = TicketActionTouchGuard(touches)
      val started = CompletableDeferred<Unit>()
      var cleaned = false
      val result = async { guard.runCommand({ true }) {
        started.complete(Unit)
        try { awaitCancellation() } finally { cleaned = true }
      } }
      started.await()
      touches.value = newState
      assertEquals(46, result.await().exitCode)
      assertTrue(cleaned)
      assertTrue(guard.mutationMayHaveDispatched)
      assertFalse(guard.finish())
      assertEquals(46, guard.runCommand({ true }) { error("replay") }.exitCode)
    }
  }
}
