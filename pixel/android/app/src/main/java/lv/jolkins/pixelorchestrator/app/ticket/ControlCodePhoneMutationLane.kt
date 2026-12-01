package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Serializes every ViVi/RS phone mutation, including scheduled cleanup work. */
internal class ControlCodePhoneMutationLane(private val onReleased: () -> Unit = {}) {
  enum class Owner(val wireName: String) {
    ACTION("action"), CONTROL_CODE("control_code"), REAUTH("reauth"), ADOPTION("adoption"),
    RECOVERY("recovery"), MONITORING("monitoring"), FOREGROUND("foreground"), WAKE("wake"),
    CAPTURE_START("capture_start")
  }
  private val mutex = Mutex()
  @Volatile var owner: Owner? = null
    private set
  // The foreground inspection holds the lock so its result precedes any queued action.
  val blocksRegistration: Boolean get() = when (owner) {
    null, Owner.FOREGROUND -> false
    else -> true
  }

  suspend fun <T> withOwnership(owner: Owner = Owner.ACTION, block: suspend () -> T): T {
    var acquired = false
    try {
      return mutex.withLock {
        acquired = true
        this.owner = owner
        try { block() } finally { this.owner = null }
      }
    } finally { if (acquired) onReleased() }
  }

  suspend fun <T> tryWithOwnership(owner: Owner = Owner.MONITORING, block: suspend () -> T): T? {
    if (!mutex.tryLock()) return null
    this.owner = owner
    return try { block() } finally { this.owner = null; mutex.unlock(); onReleased() }
  }
}
