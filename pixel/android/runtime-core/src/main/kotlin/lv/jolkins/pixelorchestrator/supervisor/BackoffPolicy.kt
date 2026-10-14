package lv.jolkins.pixelorchestrator.supervisor

import kotlinx.serialization.Serializable

class BackoffPolicy(
  private val initialSeconds: Int,
  private val maxSeconds: Int,
  private val rapidWindowSeconds: Int,
  private val maxRapidRestarts: Int,
  private val nowEpochSeconds: () -> Long = { System.currentTimeMillis() / 1000 }
) {
  private var windowStart = nowEpochSeconds()
  private var rapidCount = 0
  private var currentBackoff = initialSeconds

  fun recordRestart(): BackoffDecision {
    val now = nowEpochSeconds()
    if (now - windowStart > rapidWindowSeconds.toLong()) {
      windowStart = now
      rapidCount = 0
      currentBackoff = initialSeconds
    }
    rapidCount++
    val crashLoop = rapidCount > maxRapidRestarts
    val delay = if (crashLoop) 120 else currentBackoff
    if (!crashLoop) currentBackoff = (currentBackoff * 2).coerceAtMost(maxSeconds)
    return BackoffDecision(crashLoop, delay, rapidCount)
  }

  fun reset() {
    windowStart = nowEpochSeconds()
    rapidCount = 0
    currentBackoff = initialSeconds
  }

}

@Serializable
data class BackoffDecision(
  val crashLoop: Boolean,
  val sleepSeconds: Int,
  val rapidCount: Int
)
