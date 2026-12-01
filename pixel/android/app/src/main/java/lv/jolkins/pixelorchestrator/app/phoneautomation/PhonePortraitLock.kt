package lv.jolkins.pixelorchestrator.app.phoneautomation

import android.content.Context
import android.provider.Settings
import kotlin.time.Duration.Companion.seconds
import kotlin.time.TimeSource
import lv.jolkins.pixelorchestrator.deviceexec.DeviceExecutor

object PhonePortraitLock {
  data class EnsureResult(
    val verified: Boolean,
    val outcome: String,
    val durationMillis: Long
  )

  suspend fun ensureVerifiedResult(context: Context, deviceExecutor: DeviceExecutor): EnsureResult =
    ensureVerifiedResult(deviceExecutor) {
      val resolver = context.contentResolver
      try {
        Settings.System.getInt(resolver, Settings.System.ACCELEROMETER_ROTATION, -1) == 0 &&
          Settings.System.getInt(resolver, Settings.System.USER_ROTATION, -1) == 0
      } catch (_: SecurityException) {
        null
      }
    }

  internal suspend fun ensureVerifiedResult(deviceExecutor: DeviceExecutor, savedPortrait: () -> Boolean?): EnsureResult {
    val started = TimeSource.Monotonic.markNow()
    fun finish(outcome: String) =
      EnsureResult(outcome != OUTCOME_FAILED, outcome, started.elapsedNow().inWholeMilliseconds)

    val locked = savedPortrait() ?: return finish(OUTCOME_FAILED)
    val result = deviceExecutor.run("saved_portrait=$locked\n$ENSURE_VERIFIED_SCRIPT", 5.seconds)
    if (!result.ok) return finish(OUTCOME_FAILED)
    val marker = result.stdout.lineSequence()
      .firstOrNull { it.startsWith(OUTCOME_PREFIX) }?.removePrefix(OUTCOME_PREFIX)
    val outcome = when {
      marker == OUTCOME_ALREADY_VERIFIED && locked -> OUTCOME_ALREADY_VERIFIED
      marker == OUTCOME_REPAIRED && savedPortrait() == true -> OUTCOME_REPAIRED
      else -> OUTCOME_FAILED
    }
    return finish(outcome)
  }

  private const val OUTCOME_PREFIX = "portrait_lock_outcome="
  private const val OUTCOME_ALREADY_VERIFIED = "already_verified"
  private const val OUTCOME_REPAIRED = "repaired"
  private const val OUTCOME_FAILED = "failed"

  private val ENSURE_VERIFIED_SCRIPT = """
    # phone_portrait_lock_ensure_verified
    portrait_window_verified() {
      dumpsys window displays 2>/dev/null | awk '
        ${'$'}1 == "Display:" { phone = (${'$'}2 == "mDisplayId=0"); next }
        phone {
          for (i = 1; i <= NF; i++) {
            if (${'$'}i == "ignoreOrientationRequest=true") ignore = 1
            if (${'$'}i == "mCurrentRotation=ROTATION_0") rotation = 1
            if (${'$'}i == "mUserRotationMode=USER_ROTATION_LOCKED") mode = 1
            if (${'$'}i == "mUserRotation=ROTATION_0") user = 1
            if (${'$'}i == "mFixedToUserRotation=true") fixed = 1
          }
          if (ignore && rotation && mode && user && fixed) { ready = 1; exit }
        }
        END { exit !ready }
      '
    }

    if [ "${'$'}saved_portrait" = true ] && portrait_window_verified; then
      echo "${OUTCOME_PREFIX}${OUTCOME_ALREADY_VERIFIED}"
      exit 0
    fi

    cmd window set-ignore-orientation-request true >/dev/null 2>&1 || true
    cmd window fixed-to-user-rotation enabled >/dev/null 2>&1 || true
    cmd window user-rotation lock 0 >/dev/null 2>&1 || true
    settings put system accelerometer_rotation 0 >/dev/null 2>&1 || true
    settings put system user_rotation 0 >/dev/null 2>&1 || true

    if portrait_window_verified; then
      echo "${OUTCOME_PREFIX}${OUTCOME_REPAIRED}"
      exit 0
    fi
    echo "${OUTCOME_PREFIX}${OUTCOME_FAILED}"
    exit 41
  """.trimIndent()
}
