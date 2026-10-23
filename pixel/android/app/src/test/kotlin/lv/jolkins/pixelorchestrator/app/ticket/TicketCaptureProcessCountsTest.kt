package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.cancel
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor
import lv.jolkins.pixelorchestrator.rootexec.RootResult
import java.nio.file.Files
import java.util.concurrent.TimeUnit
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.time.Duration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketCaptureProcessCountsTest {
  @Test fun cleanupWaitsOnlyForPassesThatSuccessfullySignalCaptureProcesses() {
    val scope = CoroutineScope(EmptyCoroutineContext)
    val root = object : RootExecutor {
      override suspend fun isRootAvailable(): Boolean = error("No root operation expected")
      override suspend fun run(command: String, timeout: Duration): RootResult = error("No root operation expected")
      override suspend fun runScript(script: String, timeout: Duration): RootResult = error("No root operation expected")
    }
    val directory = Files.createTempDirectory("ticket-capture-cleanup-").toFile()
    try {
      val engine = TicketRootHardwareH264CaptureEngine(scope, root, onFrame = { error("No capture expected") })
      // Execute the production shell without invoking host root cleanup or exposing a test API.
      val program = engine.javaClass.getDeclaredMethod("cleanupMatchingProcessesCommand")
        .apply { isAccessible = true }.invoke(engine) as String
      val matching = "101 app_process TicketRootHardwareH264CaptureMain"
      val ignored = """
        PID ARGS
        102 unrelated_process
        invalid app_process TicketRootHardwareH264CaptureMain
        103 ps -A -o PID,ARGS TicketRootHardwareH264CaptureMain
        104 while IFS= read -r line TicketRootHardwareH264CaptureMain
        105 awk ' TicketRootHardwareH264CaptureMain
        106 com.android.commands.content.Content TicketRootHardwareH264CaptureMain
        107 content://fixture --method log TicketRootHardwareH264CaptureMain
      """.trimIndent()
      for ((term, afterTerm, killStatus, expected) in listOf(
        listOf("", "", "0", ""),
        listOf(matching, matching, "0", "kill:-TERM:101\nsleep:0.15\nkill:-KILL:101\nsleep:0.15\n"),
        listOf(matching, "", "0", "kill:-TERM:101\nsleep:0.15\n"),
        listOf(matching, matching, "1", "kill:-TERM:101\nkill:-KILL:101\n"),
        listOf(ignored, ignored, "0", "")
      )) {
        val log = directory.resolve("signals")
        log.writeText("")
        val process = ProcessBuilder("/bin/sh", "-c", """
          ps() { if [ "${'$'}signal" = TERM ]; then printf '%s\n' "${'$'}FIXTURE_TERM"; else printf '%s\n' "${'$'}FIXTURE_KILL"; fi; }
          kill() { printf 'kill:%s:%s\n' "${'$'}1" "${'$'}2" >> "${'$'}FIXTURE_LOG"; return "${'$'}FIXTURE_KILL_STATUS"; }
          sleep() { printf 'sleep:%s\n' "${'$'}1" >> "${'$'}FIXTURE_LOG"; }
          $program
        """.trimIndent()).redirectErrorStream(true).apply {
          environment().putAll(mapOf("FIXTURE_TERM" to term, "FIXTURE_KILL" to afterTerm,
            "FIXTURE_KILL_STATUS" to killStatus, "FIXTURE_LOG" to log.absolutePath))
        }.start()
        try {
          assertTrue(process.waitFor(5, TimeUnit.SECONDS))
          assertEquals(process.inputStream.bufferedReader().readText(), 0, process.exitValue())
          assertEquals("TERM=$term KILL=$afterTerm status=$killStatus", expected, log.readText())
        } finally {
          process.destroyForcibly()
        }
      }
    } finally {
      scope.cancel()
      directory.deleteRecursively()
    }
  }

  @Test fun shutdownDoesNotWaitForAFrameFromAParkedEncoder() {
    val writerStopped = java.util.concurrent.CountDownLatch(1)
    val executor = java.util.concurrent.Executors.newSingleThreadExecutor()
    var killed = false
    var inputClosed = false
    val process = object : Process() {
      override fun getOutputStream() = java.io.ByteArrayOutputStream()
      override fun getInputStream() = object : java.io.ByteArrayInputStream(byteArrayOf()) {
        override fun close() {
          // Model the pipe reader holding its lock until the child writer exits.
          writerStopped.await(5, java.util.concurrent.TimeUnit.SECONDS)
          inputClosed = true
        }
      }
      override fun getErrorStream() = java.io.ByteArrayInputStream(byteArrayOf())
      override fun waitFor() = 0
      override fun waitFor(timeout: Long, unit: java.util.concurrent.TimeUnit) = true
      override fun exitValue() = 0
      override fun destroy() { killed = true }
      override fun destroyForcibly(): Process { killed = true; return this }
    }
    try {
      executor.submit { destroyTicketCaptureProcessAndWait(process) {
        org.junit.Assert.assertTrue(killed)
        writerStopped.countDown()
      } }.get(1, java.util.concurrent.TimeUnit.SECONDS)
      org.junit.Assert.assertTrue(inputClosed)
    } finally {
      writerStopped.countDown()
      executor.shutdownNow()
    }
  }

  @Test fun missingOrFailedProcessReadbackIsNeverZeroProof() {
    assertEquals(HardwareProcessCounts(-1, -1), parseTicketHardwareProcessCounts(""))
    assertEquals(HardwareProcessCounts(-1, -1), parseTicketHardwareProcessCounts("permission denied"))
    assertEquals(HardwareProcessCounts(0, -1), parseTicketHardwareProcessCounts("encoder=0"))
    assertEquals(HardwareProcessCounts(0, 0), parseTicketHardwareProcessCounts("encoder=0 wrappers=0\n"))
    assertEquals(HardwareProcessCounts(1, 2), parseTicketHardwareProcessCounts("encoder=1 wrappers=2\n"))
  }
}
