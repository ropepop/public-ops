package lv.jolkins.pixelorchestrator.app.ticket

import java.nio.file.Files
import java.nio.file.Path
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class TicketControlCodeRootInputTest {
  @Test
  fun buildsOneBoundedRootVirtualKeyboardTypeTransaction() {
    val script = TicketControlCodeRootInput.buildTypeScript(
      digits = "5555",
      inputX = 540,
      inputY = 1321
    )

    assertTrue(script.contains("${TicketControlCodeRootInput.HELPER_PATH} --input-x 540 --input-y 1321"))
    assertTrue(script.contains("printf '%s\\n' '5555' |"))
    assertTrue(script.contains("exit 52"))
    assertFalse(script.contains("input text"))
    assertFalse(script.contains("input tap"))
    assertFalse(script.contains("| uinput -"))
    assertFalse(script.contains("UI_SET_KEYBIT"))
    assertTrue(script.contains("ime disable"))
    assertTrue(script.contains("ime enable"))
    assertTrue(script.contains("ime set"))
    assertTrue(script.contains(TicketControlCodeRootInput.LEASE_PREFIX))
    assertTrue(script.contains("ticket-ime-watchdog"))
    assertTrue(script.contains("setsid sh -c"))
    assertTrue(script.contains("umask 077"))
    assertTrue(script.contains("trap 'ticket_finish' EXIT"))
    assertTrue(script.contains("settings put secure show_ime_with_hard_keyboard 0"))
    assertTrue(script.contains("settings put secure show_ime_with_hard_keyboard \"${'$'}ticket_restore_pref\""))
    assertFalse(script.contains("input tap 797 1389"))
  }

  @Test
  fun canRegisterKeyboardBeforeOpeningPopup() {
    val script = TicketControlCodeRootInput.buildTypeScript(
      digits = "5555",
      inputX = 540,
      inputY = 1241,
      openX = 210,
      openY = 304
    )

    assertTrue(script.contains("--open-x 210 --open-y 304 --input-x 540 --input-y 1241"))
  }

  @Test
  fun durableLeaseAndIndependentWatchdogExistBeforeImeDisable() {
    val script = TicketControlCodeRootInput.buildTypeScript("5555", 540, 1241)
    val leaseWrite = script.indexOf("> \"${'$'}ticket_lease\"")
    val watchdog = script.indexOf("setsid sh -c")
    val disable = script.indexOf("ime disable")
    val helper = script.indexOf(TicketControlCodeRootInput.HELPER_PATH, disable)
    val handoff = script.indexOf("ticket_lease=\"\"", helper)

    assertTrue(leaseWrite >= 0 && leaseWrite < watchdog)
    assertTrue(watchdog < disable)
    assertTrue(disable < helper)
    assertTrue(helper < handoff)
    assertTrue(script.substring(watchdog, disable).contains("sleep 5"))
  }

  @Test
  fun immediateRestoreNeverDisarmsTheBoundedRetryWatchdog() {
    val script = TicketControlCodeRootInput.buildTypeScript("5555", 540, 1241)
    val finish = script.substringAfter("ticket_finish() {").substringBefore("[ -x ")
    val watchdog = script.substringAfter("setsid sh -c '").substringBefore("' ticket-ime-watchdog")

    assertTrue(finish.contains("ticket_restore \"${'$'}ticket_lease\""))
    assertFalse(finish.contains("kill"))
    assertFalse(finish.contains("wait"))
    assertTrue(watchdog.contains("while [ \"${'$'}attempts\" -lt 3 ] && [ -f \"${'$'}f\" ]"))
    assertTrue(watchdog.contains("sleep 0.25"))
    assertTrue(watchdog.contains("rm -f \"${'$'}f\" && exit 0"))
  }

  @Test
  fun nativeHelperIsOneShotBoundedAndKeepsDigitsOnStdin() {
    val path = listOf(
      Path.of("app/src/main/cpp/ticket_root_keyboard.c"),
      Path.of("src/main/cpp/ticket_root_keyboard.c")
    ).first { Files.exists(it) }
    val source = String(Files.readAllBytes(path), Charsets.UTF_8)

    assertTrue(source.contains("open(\"/dev/uinput\""))
    assertTrue(source.contains("UI_DEV_CREATE"))
    assertTrue(source.contains("UI_DEV_DESTROY"))
    assertTrue(source.contains("/proc/bus/input/devices"))
    assertTrue(source.contains("REGISTRATION_TIMEOUT_MS 1500"))
    assertTrue(source.contains("OPEN_RETRY_SETTLE_MS 80"))
    assertTrue(source.contains("POPUP_SETTLE_MS 250"))
    assertTrue(source.contains("FOCUS_SETTLE_MS 300"))
    assertTrue(source.contains("VALUE_SETTLE_MS 100"))
    assertTrue(source.contains("KEYBOARD_LEASE_MS 6000"))
    assertTrue(source.contains("HELPER_DEADLINE_MS 2700"))
    assertTrue(source.contains("handoff_keyboard_lease()"))
    assertTrue(source.contains("ticket-kbd-lease"))
    assertTrue(source.contains("close(STDOUT_FILENO)"))
    assertTrue(source.contains("secure_zero(digits, sizeof(digits))"))
    assertTrue(source.contains("secure_zero(events, sizeof(events))"))
    assertTrue(source.contains("waitpid(child, &status, WNOHANG)"))
    assertTrue(source.contains("kill(child, SIGKILL)"))
    assertFalse(source.contains("memset(digits, 0"))
    assertTrue(source.contains("read(STDIN_FILENO"))
    assertTrue(source.contains("MAX_DIGITS 8"))
    assertFalse(source.contains("printf(\"%s\", digits"))
    assertFalse(source.contains("system("))
    assertEquals(2, Regex("""run_input_tap\(open_x, open_y""").findAll(source).count())
    assertFalse("typing must never implicitly advance or submit the form", source.contains("KEY_TAB"))
    assertFalse("typing must never implicitly submit the form", source.contains("KEY_ENTER"))
    assertFalse("typing must never implicitly submit the form", source.contains("KEY_KPENTER"))
  }

  @Test
  fun rejectsAnythingOtherThanTwoToEightDigits() {
    listOf("", "1", "123456789", "12 34", "12a4", "-123").forEach { value ->
      try {
        TicketControlCodeRootInput.buildTypeScript(value, 1, 2)
        fail("expected invalid control code to be rejected")
      } catch (_: IllegalArgumentException) {
        // Expected.
      }
    }
  }

  @Test
  fun generatedScriptsPassPosixShellSyntaxCheck() {
    listOf(
      TicketControlCodeRootInput.buildTypeScript("5555", 540, 1239),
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
    assertTrue(script.contains("show_ime_with_hard_keyboard"))
    assertTrue(script.contains("rm -f \"${'$'}ticket_lease\""))
    assertFalse(script.contains("input tap"))
    assertFalse(script.contains("input text"))
  }
}
