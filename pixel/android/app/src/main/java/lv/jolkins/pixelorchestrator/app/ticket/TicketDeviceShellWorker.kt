package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.runInterruptible
import lv.jolkins.pixelorchestrator.deviceexec.DeviceExecutor
import lv.jolkins.pixelorchestrator.deviceexec.DeviceResult
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.util.UUID
import kotlin.time.Duration

class TicketDeviceShellWorker : DeviceExecutor, AutoCloseable {
  private val mutex = Mutex()
  @Volatile private var process: Process? = null
  @Volatile private var shellStarting = false
  private var writer: BufferedWriter? = null
  private var reader: BufferedReader? = null

  internal fun diagnosticState(): String = when {
    shellStarting -> "starting"
    process?.isAlive == true -> if (mutex.isLocked) "active" else "idle"
    else -> "absent"
  }

  override suspend fun isDeviceAccessAvailable(): Boolean {
    return try {
      val result = run("id -u")
      result.ok && result.stdout.trim().lineSequence().lastOrNull() == "0"
    } catch (_: Throwable) {
      false
    }
  }

  override suspend fun run(command: String, timeout: Duration): DeviceResult {
    return runScript(command, timeout)
  }

  override suspend fun runScript(script: String, timeout: Duration): DeviceResult {
    return withContext(Dispatchers.IO) {
      val start = System.currentTimeMillis()
      try {
        withTimeout(timeout) {
          mutex.withLock {
            runInterruptible {
              executeLocked(script, start, timeout)
            }
          }
        }
      } catch (timeoutError: TimeoutCancellationException) {
        restartLocked()
        rootCommandTimedOut(script, start, timeout)
      } catch (cancelled: CancellationException) {
        restartLocked()
        throw cancelled
      } catch (error: Throwable) {
        restartLocked()
        DeviceResult(
          exitCode = 1,
          stdout = "",
          stderr = error.message ?: error::class.java.simpleName,
          command = script,
          durationMs = System.currentTimeMillis() - start
        )
      }
    }
  }

  private fun executeLocked(script: String, start: Long, timeout: Duration): DeviceResult {
    val shell = ensureShellLocked()
    val out = writer ?: error("root writer unavailable")
    val input = reader ?: error("root reader unavailable")
    val id = UUID.randomUUID().toString().replace("-", "")
    val startMarker = "__ticket_root_start_$id"
    val endMarker = "__ticket_root_end_$id"
    val deadlineMillis = start + timeout.inWholeMilliseconds.coerceAtLeast(1L)
    out.write("printf '\\n$startMarker\\n'\n")
    out.write("(\n")
    out.write(script)
    out.write("\n) 2>&1\n")
    out.write("ticket_rc=$?\n")
    out.write("printf '\\n$endMarker:%s\\n' \"\$ticket_rc\"\n")
    out.flush()

    val output = StringBuilder()
    val line = StringBuilder()
    var started = false
    var exitCode = 1
    while (true) {
      if (input.ready()) {
        val next = input.read()
        if (next < 0) {
          break
        }
        val char = next.toChar()
        if (char == '\n') {
          val currentLine = line.toString().trimEnd('\r')
          line.setLength(0)
          when {
            !started && currentLine == startMarker -> started = true
            started && currentLine.startsWith("$endMarker:") -> {
              exitCode = currentLine.substringAfter(':').trim().toIntOrNull() ?: 1
              break
            }
            started -> {
              output.append(currentLine).append('\n')
            }
          }
        } else {
          line.append(char)
        }
        continue
      }
      if (!shell.isAlive) {
        break
      }
      if (System.currentTimeMillis() >= deadlineMillis) {
        restartLocked()
        return rootCommandTimedOut(script, start, timeout)
      }
      Thread.sleep(ROOT_READ_POLL_MILLIS)
    }
    if (!shell.isAlive) {
      restartLocked()
    }
    return DeviceResult(
      exitCode = exitCode,
      stdout = output.toString(),
      stderr = "",
      command = script,
      durationMs = System.currentTimeMillis() - start
    )
  }

  private fun rootCommandTimedOut(script: String, start: Long, timeout: Duration): DeviceResult {
    return DeviceResult(
      exitCode = 124,
      stdout = "",
      stderr = "root command timed out after $timeout",
      command = script,
      durationMs = System.currentTimeMillis() - start
    )
  }

  private fun ensureShellLocked(): Process {
    val existing = process
    if (existing != null && existing.isAlive && writer != null && reader != null) {
      return existing
    }
    restartLocked()
    shellStarting = true
    try {
      val fresh = ProcessBuilder("su")
        .redirectErrorStream(true)
        .start()
      process = fresh
      writer = BufferedWriter(OutputStreamWriter(fresh.outputStream, Charsets.UTF_8))
      reader = BufferedReader(InputStreamReader(fresh.inputStream, Charsets.UTF_8))
      return fresh
    } finally {
      shellStarting = false
    }
  }

  private fun restartLocked() {
    runCatching { writer?.close() }
    runCatching { reader?.close() }
    runCatching { process?.destroy() }
    runCatching { process?.destroyForcibly() }
    writer = null
    reader = null
    process = null
  }

  private companion object {
    private const val ROOT_READ_POLL_MILLIS = 5L
  }

  override fun close() {
    restartLocked()
  }
}
