package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class TicketControlCodeRootInputTest {
  @Test
  fun buildsOneBoundedRootTypeAndSubmitTransaction() {
    val script = TicketControlCodeRootInput.buildTypeSubmitScript(
      digits = "5555",
      inputX = 540,
      inputY = 1321,
      submitX = 797,
      submitY = 1389
    )

    assertEquals(1, Regex("input tap 540 1321").findAll(script).count())
    assertEquals(1, Regex("input tap 797 1389").findAll(script).count())
    assertEquals(8, Regex("KEYCODE_DEL").findAll(script).count())
    assertTrue(script.contains("sleep 0.300"))
    assertTrue(script.contains("input text '5555'"))
    assertTrue(script.contains("trap 'ticket_restore_ime_lease"))
    assertTrue(script.contains("setsid sh -c"))
    assertTrue(script.contains("sleep 2"))
    assertTrue(script.contains("input keyevent --delay 4"))
    assertFalse(script.contains("wait \"${'$'}ticket_ime_watchdog_pid\""))
    assertFalse(script.contains("chmod 0644"))
    assertTrue(script.contains("ticket_restore_stale_ime_leases"))
    assertTrue(script.contains("ime list -s"))
    assertFalse(script.contains("head -n 1 \\\""))
    assertTrue(script.indexOf("input keyevent KEYCODE_TAB") < script.lastIndexOf("ticket_restore_ime_lease"))
    assertTrue(script.lastIndexOf("ticket_restore_ime_lease") < script.indexOf("input tap 797 1389"))

    val leaseWrite = script.lineSequence().first { it.contains("printf '%s\\n'") }
    assertTrue(leaseWrite.contains("ticket_ime_id"))
    assertFalse(leaseWrite.contains("5555"))
  }

  @Test
  fun rejectsAnythingOtherThanTwoToEightDigits() {
    listOf("", "1", "123456789", "12 34", "12a4", "-123").forEach { value ->
      try {
        TicketControlCodeRootInput.buildTypeSubmitScript(value, 1, 2, 3, 4)
        fail("expected invalid control code to be rejected")
      } catch (_: IllegalArgumentException) {
        // Expected.
      }
    }
  }

  @Test
  fun generatedScriptsPassPosixShellSyntaxCheck() {
    listOf(
      TicketControlCodeRootInput.buildTypeSubmitScript("5555", 540, 1239, 797, 1389),
      TicketControlCodeRootInput.buildRestoreStaleImeLeasesScript()
    ).forEach { script ->
      val process = ProcessBuilder("sh", "-n").start()
      process.outputStream.bufferedWriter().use { writer -> writer.write(script) }
      assertEquals(process.errorStream.bufferedReader().readText(), 0, process.waitFor())
    }
  }

  @Test
  fun staleRestoreContainsNoInputOrSubmitAction() {
    val script = TicketControlCodeRootInput.buildRestoreStaleImeLeasesScript()

    assertTrue(script.contains(TicketControlCodeRootInput.LEASE_PREFIX))
    assertTrue(script.contains("ime enable"))
    assertTrue(script.contains("ime set"))
    assertFalse(script.contains("input tap"))
    assertFalse(script.contains("input text"))
  }
}
