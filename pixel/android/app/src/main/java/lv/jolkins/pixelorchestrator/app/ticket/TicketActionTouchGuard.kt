package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationPhysicalTouchState
import lv.jolkins.pixelorchestrator.deviceexec.DeviceResult

/** One physical-touch boundary for an admitted action, including commands it starts. */
internal class TicketActionTouchGuard(private val touches: StateFlow<PhoneAutomationPhysicalTouchState>) {
  private val initial = ticketActivationPhysicalTouchFence(touches.value)?.takeIf { it.observedAtUptimeMillis > 0L }
  private var interrupted = initial == null
  private var finished: Boolean? = null

  @Volatile var mutationMayHaveDispatched = false
    private set

  @Synchronized private fun allows(touch: PhoneAutomationPhysicalTouchState): Boolean {
    if (initial == null || !ticketActivationPhysicalTouchFenceIsCurrent(initial, touch)) interrupted = true
    return !interrupted && finished == null
  }

  fun allowsInput(): Boolean = allows(touches.value)

  fun markMutationMayHaveDispatched() { mutationMayHaveDispatched = true }

  @Synchronized fun finish(): Boolean = finished ?: allowsInput().also { finished = it }

  suspend fun runCommand(beforeDispatch: () -> Boolean, command: suspend () -> DeviceResult): DeviceResult = coroutineScope {
    val work = async(start = CoroutineStart.LAZY) {
      currentCoroutineContext().ensureActive()
      if (!allowsInput() || !beforeDispatch() || !allowsInput()) return@async stopped()
      markMutationMayHaveDispatched()
      command()
    }
    // Subscribe before starting the command. A down/up between deliveries changes the counter.
    val interruption = launch(start = CoroutineStart.UNDISPATCHED) {
      touches.first { !allows(it) }
      work.cancel()
    }
    try {
      val result = work.await()
      if (allowsInput()) result else stopped()
    } catch (cancelled: CancellationException) {
      currentCoroutineContext().ensureActive()
      if (allowsInput()) throw cancelled
      stopped()
    } finally {
      interruption.cancel()
    }
  }

  private fun stopped() = DeviceResult(46, "", "physical input authority changed", "ticket_input", 0L)
}

/** Null proves this command never reached its device executor, even if an earlier command ran. */
internal suspend fun <T : Any> ticketResultAfterDispatch(run: suspend (started: () -> Unit) -> T): T? {
  var started = false
  return run { started = true }.takeIf { started }
}
