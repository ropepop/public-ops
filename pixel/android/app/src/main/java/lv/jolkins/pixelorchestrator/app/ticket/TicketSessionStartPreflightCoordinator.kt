package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext

/** Runs the fresh portrait safety check and joins any helper-arming work on cancellation. */
internal suspend fun <P> runTicketSessionStartPreflight(
  portrait: suspend () -> P,
  onCancelled: suspend () -> Unit = {}
): Result<P> = try {
  capturePreflightResult(portrait)
} catch (cancelled: CancellationException) {
  withContext(NonCancellable) { onCancelled() }
  throw cancelled
}

internal suspend fun ticketViviFocusedForFastPublicOpen(
  interactive: Boolean,
  nativeFocused: suspend () -> Boolean,
  rootFocused: suspend () -> Boolean
): Boolean {
  if (!interactive) return false
  val focused = try {
    nativeFocused()
  } catch (cancelled: CancellationException) {
    throw cancelled
  } catch (_: Exception) {
    false
  }
  return focused || rootFocused()
}

private suspend fun <T> capturePreflightResult(block: suspend () -> T): Result<T> = try {
  Result.success(block())
} catch (cancelled: CancellationException) {
  throw cancelled
} catch (error: Throwable) {
  Result.failure(error)
}
