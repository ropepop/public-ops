package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import lv.jolkins.pixelorchestrator.rootexec.RootResult

/** Runs inside the existing phone mutation lane; borrowed action leases stay with their owner. */
internal class TicketPanelDarkCommandRunner(
  private val currentLease: () -> TicketActionPanelDarkLease?,
  private val createLease: (String) -> TicketActionPanelDarkLease,
  private val onOwnedLeaseChanged: (TicketActionPanelDarkLease?) -> Unit
) {
  suspend fun run(reason: String, beforeDispatch: () -> Boolean = { true }, command: suspend () -> RootResult): RootResult {
    currentCoroutineContext().ensureActive()
    val borrowed = currentLease()
    val lease = borrowed ?: createLease(reason)
    val owned = borrowed == null
    var acquired = !owned
    var finalizationSafe = !owned
    var result: RootResult
    try {
      if (owned) {
        onOwnedLeaseChanged(lease)
        acquired = lease.acquire()
      }
      result = if (!acquired || !lease.beforeMutationAllowed()) {
        blocked()
      } else {
        coroutineScope {
          currentCoroutineContext().ensureActive()
          val work = async {
            currentCoroutineContext().ensureActive()
            if (!beforeDispatch()) blocked() else {
              lease.markMutationMayHaveDispatched()
              try { command() } finally {
                // Command return or cancellation cleanup bounds its last possible input effect.
                lease.markMutationMayHaveDispatched()
              }
            }
          }
          while (!work.isCompleted) {
            if (!lease.ongoingCommandAllowed()) {
              work.cancelAndJoin()
              return@coroutineScope blocked()
            }
            delay(TOUCH_POLL_MILLIS)
          }
          val completed = work.await()
          if (lease.beforeMutationAllowed()) completed else blocked()
        }
      }
    } finally {
      if (owned) {
        withContext(NonCancellable) {
          try {
            finalizationSafe = if (acquired) {
              lease.releaseAfterFinalConvergence("standalone_command_terminal").safe
            } else {
              lease.release("standalone_command_acquire_failed").safe
            }
          } finally {
            if (currentLease() === lease) onOwnedLeaseChanged(null)
          }
        }
      }
    }
    return if (finalizationSafe) result else blocked()
  }

  private fun blocked() = RootResult(
    exitCode = 46,
    stdout = "",
    stderr = "panel-dark command authority unavailable",
    command = "panel_dark_gate",
    durationMs = 0L
  )

  private companion object {
    const val TOUCH_POLL_MILLIS = 5L
  }
}
