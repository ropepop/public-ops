package lv.jolkins.pixelorchestrator.app.phoneautomation

import android.os.SystemClock
import android.util.Log
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

internal data class PowerKeyDevice(
  val path: String,
  val name: String,
  val score: Int
) {
  fun displayLabel(): String = name.ifBlank { path }
}

internal sealed interface PowerKeyEvent {
  data class SourceSelected(
    val device: PowerKeyDevice
  ) : PowerKeyEvent

  data class PowerButtonPressed(
    val observedAtUptimeMillis: Long,
    val device: PowerKeyDevice
  ) : PowerKeyEvent

  data class FatalError(
    val detail: String
  ) : PowerKeyEvent
}

internal interface PowerKeyMonitor {
  val events: Flow<PowerKeyEvent>

  fun selectedDevice(): PowerKeyDevice?
}

internal class AndroidPowerKeyMonitor(
  private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
  private val processFactory: TouchProcessFactory = DefaultTouchProcessFactory,
  private val uptimeClock: () -> Long = SystemClock::uptimeMillis
) : PowerKeyMonitor {
  private val selectedDeviceState = MutableStateFlow<PowerKeyDevice?>(null)

  override val events: Flow<PowerKeyEvent> = callbackFlow {
    val candidates = discoverPowerKeyDevices()
    if (candidates.isEmpty()) {
      trySend(PowerKeyEvent.FatalError("No physical power-button input device could be identified"))
      close()
      return@callbackFlow
    }

    var shuttingDown = false
    var currentProcess: TouchProcess? = null

    val monitorJob = launch(ioDispatcher) {
      var lastFailureDetail = ""
      try {
        candidates.forEachIndexed { index, device ->
          if (shuttingDown) {
            return@forEachIndexed
          }

          selectedDeviceState.value = device
          runCatching {
            Log.d(TAG, "power_key_source_selected source=${device.displayLabel()}")
          }
          trySend(PowerKeyEvent.SourceSelected(device))

          val process = try {
            processFactory.start(buildMonitorCommand(device))
          } catch (error: Throwable) {
            lastFailureDetail = "Could not start power-button monitor for ${device.displayLabel()}: ${error.message ?: error::class.java.simpleName}"
            return@forEachIndexed
          }
          currentProcess = process

          try {
            lastFailureDetail = monitorDevice(process) { observedAtUptimeMillis ->
              trySend(
                PowerKeyEvent.PowerButtonPressed(
                  observedAtUptimeMillis = observedAtUptimeMillis,
                  device = device
                )
              )
            }
          } finally {
            currentProcess = null
            process.destroy()
          }

          if (shuttingDown) {
            return@forEachIndexed
          }
          if (index < candidates.lastIndex) {
            selectedDeviceState.value = null
          }
        }
      } finally {
        selectedDeviceState.value = null
      }

      if (!shuttingDown) {
        val detail = lastFailureDetail.ifBlank {
          "All physical power-button input sources failed"
        }
        trySend(PowerKeyEvent.FatalError(detail))
        close()
      }
    }

    awaitClose {
      shuttingDown = true
      currentProcess?.destroy()
      monitorJob.cancel()
      selectedDeviceState.value = null
    }
  }

  override fun selectedDevice(): PowerKeyDevice? = selectedDeviceState.value

  private suspend fun monitorDevice(
    process: TouchProcess,
    emitPowerButtonPressed: (Long) -> Unit
  ): String = coroutineScope {
    var stderrText = ""
    val stderrJob = launch(ioDispatcher) {
      stderrText = process.stderr.readText().trim()
    }
    try {
      process.stdout.useLines { lines ->
        lines.forEach { line ->
          val parsed = TouchLineParser.parse(line) ?: return@forEach
          if (parsed.type == "EV_KEY" && parsed.code == "KEY_POWER" && parsed.value.equals("DOWN", ignoreCase = true)) {
            emitPowerButtonPressed(uptimeClock())
          }
        }
      }
      val exitCode = process.waitFor()
      return@coroutineScope stderrText.ifBlank {
        "The device power-button monitor exited with code $exitCode"
      }
    } finally {
      stderrJob.cancelAndJoin()
    }
  }

  private suspend fun discoverPowerKeyDevices(): List<PowerKeyDevice> {
    val result = runRootCommand(InputDeviceCapabilities.PER_NODE_DISCOVERY_COMMAND)
    if (result.exitCode != 0) {
      return emptyList()
    }
    return PowerKeyDeviceDiscovery.parsePowerKeyDevices(result.stdout)
  }

  private suspend fun runRootCommand(command: String): TouchProcessResult {
    return withContext(ioDispatcher) {
      withTimeout(ROOT_COMMAND_TIMEOUT_MILLIS) {
        val process = processFactory.start(command)
        try {
          val stdout = process.stdout.readText()
          val stderr = process.stderr.readText()
          TouchProcessResult(
            exitCode = process.waitFor(),
            stdout = stdout,
            stderr = stderr
          )
        } finally {
          process.destroy()
        }
      }
    }
  }

  private fun buildMonitorCommand(device: PowerKeyDevice): String {
    return "exec getevent -lt ${singleQuote(device.path)}"
  }

  private fun singleQuote(value: String): String {
    return "'${value.replace("'", "'\"'\"'")}'"
  }

  companion object {
    private const val ROOT_COMMAND_TIMEOUT_MILLIS = 5_000L
    private const val TAG = "PowerKeyMonitor"
  }
}

internal object PowerKeyDeviceDiscovery {
  fun parsePowerKeyDevices(output: String): List<PowerKeyDevice> {
    val candidates = mutableListOf<MutablePowerKeyDeviceCandidate>()
    var current: MutablePowerKeyDeviceCandidate? = null
    output.lineSequence().forEach { rawLine ->
      val line = rawLine.trim()
      when {
        rawLine.startsWith("add device") -> {
          current?.takeIf { it.hasPowerKey }?.let(candidates::add)
          current = MutablePowerKeyDeviceCandidate(
            path = rawLine.substringAfter(":").trim()
          )
        }

        current == null -> Unit
        line.startsWith("name:") -> {
          current?.name = line.substringAfter("name:").trim().trim('"')
        }

        line.contains("KEY_POWER") -> {
          current?.hasPowerKey = true
        }
      }
    }
    current?.takeIf { it.hasPowerKey }?.let(candidates::add)

    return candidates
      .sortedByDescending { it.score() }
      .map { candidate ->
        PowerKeyDevice(
          path = candidate.path,
          name = candidate.name,
          score = candidate.score()
        )
      }
  }

  private data class MutablePowerKeyDeviceCandidate(
    val path: String,
    var name: String = "",
    var hasPowerKey: Boolean = false
  ) {
    fun score(): Int {
      var score = 1
      val loweredName = name.lowercase()
      if (loweredName == PIXEL_GPIO_KEYS_NAME || loweredName == "gpio-keys") {
        score += PIXEL_GPIO_KEYS_BONUS
      }
      if (loweredName.contains("gpio")) {
        score += 10
      }
      if (loweredName.contains("key")) {
        score += 5
      }
      if (loweredName.contains("fingerprint")) {
        score -= 5
      }
      return score
    }
  }

  private const val PIXEL_GPIO_KEYS_NAME = "gpio_keys"
  private const val PIXEL_GPIO_KEYS_BONUS = 100
}
