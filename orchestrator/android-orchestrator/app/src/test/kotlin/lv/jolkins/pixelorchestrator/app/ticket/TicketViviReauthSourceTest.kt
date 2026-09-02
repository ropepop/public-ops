package lv.jolkins.pixelorchestrator.app.ticket

import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketViviReauthSourceTest {
  private val service = source("ticket/TicketStreamService.kt")
  private val worker = source("ticket/TicketSpacetimeWorker.kt")
  private val accessibility = source("phoneautomation/PhoneAutomationAccessibilityService.kt")

  @Test
  fun ownerCommandUsesOneClearOneSubmitAndSharedMutationLane() {
    val handler = body(service, "internal suspend fun handleTicketSpacetimeViviReauthCommand", "private suspend fun runViviReauth")
    val attempt = body(service, "private suspend fun executeViviReauthAttempt", "private suspend fun verifyViviReauthResult")
    assertTrue(handler.contains("controlCodePhoneMutationLane.withOwnership"))
    assertEquals(1, Regex("pm clear --user 0").findAll(attempt).count())
    assertEquals(1, Regex("submitViviLogin\\(").findAll(attempt).count())
    assertTrue(attempt.contains("persistViviReauthPhase(request, \"clear_dispatching\")"))
    assertTrue(attempt.contains("persistViviReauthPhase(request, \"submit_dispatching\")"))
    assertFalse(attempt.contains("input text"))
    assertFalse(attempt.contains("clipboard"))
    assertFalse(attempt.contains("credentials.password}"))
  }

  @Test
  fun reauthenticationKeepsTheSharedH264StreamLive() {
    val attempt = body(service, "private suspend fun executeViviReauthAttempt", "private suspend fun verifyViviReauthResult")
    assertTrue(attempt.contains("ensureRootHardwareH264CaptureIfPossible()"))
    assertTrue(attempt.contains("startTicketSession(prepareCaptureWithCurrentPhoneMutationOwnership = true)"))
    assertTrue(attempt.contains("!hardwareCaptureVerified"))
    assertTrue(attempt.contains("!hardwareFrameBroadcastAllowed"))
    assertTrue(attempt.contains("requestImmediateRefresh(\"vivi_reauth_open\")"))
    assertFalse(attempt.contains("stopRootHardwareH264Capture"))
    assertFalse(attempt.contains("hardwareFrameBroadcastAllowed = false"))
    assertFalse(attempt.contains("privacy"))
  }

  @Test
  fun credentialsUseNarrowAccessibilitySetTextAndNeverShellOrClipboard() {
    val setter = body(accessibility, "override suspend fun setViviLoginFieldText", "override suspend fun submitViviLogin")
    assertTrue(setter.contains("AccessibilityNodeInfo.ACTION_SET_TEXT"))
    assertEquals(1, Regex("performAction\\(AccessibilityNodeInfo.ACTION_SET_TEXT").findAll(setter).count())
    assertTrue(setter.contains("PhoneAutomationViviLoginContract.fields"))
    assertFalse(setter.contains("clipboard"))
    assertFalse(setter.contains("input text"))
  }

  @Test
  fun serviceCredentialViewAndTerminalReducerPrecedeAck() {
    assertTrue(worker.contains("ticketremote_service_vivi_credentials"))
    assertTrue(worker.contains("ticketremote_update_vivi_reauth_attempt"))
    val cycle = body(worker, "private suspend fun runCycle", "private fun shouldMeasureBrowserCriticalCommand")
    assertTrue(cycle.indexOf("client.updateViviReauthAttempt") < cycle.indexOf("client.ack("))
  }

  @Test
  fun commandPayloadAndLogsDoNotTransportCredentialValues() {
    val dispatch = body(worker, "val result = when {", "if (shouldMeasureBrowserCriticalCommand")
    assertTrue(dispatch.contains("client.viviCredentials"))
    assertTrue(dispatch.contains("client.updateViviReauthAttempt(config, running)"))
    assertTrue(dispatch.contains("service.reconcileTicketSpacetimeViviReauthCommand(command)"))
    assertTrue(
      dispatch.indexOf("service.reconcileTicketSpacetimeViviReauthCommand(command)") <
        dispatch.indexOf("client.updateViviReauthAttempt(config, running)")
    )
    assertTrue(
      dispatch.indexOf("client.updateViviReauthAttempt(config, running)") <
        dispatch.indexOf("client.viviCredentials")
    )
    assertFalse(dispatch.contains("email"))
    assertFalse(dispatch.contains("password"))
    assertFalse(worker.contains("\"email\" to credential"))
    assertFalse(worker.contains("\"password\" to credential"))
  }

  @Test
  fun implicitEnvFileAndShellLoginPathIsRemoved() {
    assertFalse(service.contains("ticket-screen-vivi-login.env"))
    assertFalse(service.contains("loginViviIfNeeded"))
    assertFalse(service.contains("cmd clipboard set text"))
    assertFalse(service.contains("vivi_login_secret"))
  }

  @Test
  fun signedInProofWaitsForAPositiveEncodedFrameWatermark() {
    val verify = body(service, "private suspend fun verifyViviReauthResult", "private suspend fun reauthAttentionOrFailure")
    assertTrue(verify.contains("awaitTicketVisualActionFrameWatermark(\"vivi_reauth_signed_in_proof\")"))
    assertTrue(verify.contains("streamEpoch = watermark.first"))
    assertTrue(verify.contains("frameSequence = watermark.second"))
  }

  @Test
  fun terminalJournalReconciliationPrecedesClaimAndLocalAckPrecedesMessageDrain() {
    val reconcile = body(
      service,
      "internal fun reconcileTicketSpacetimeViviReauthCommand",
      "private suspend fun runViviReauth"
    )
    assertTrue(reconcile.contains("retainedTicketViviReauthSnapshot"))
    assertTrue(reconcile.contains("journal.mutationMayHaveDispatched"))
    val cycle = body(worker, "private suspend fun runCycle", "private fun shouldMeasureBrowserCriticalCommand")
    val terminalPublish = cycle.indexOf("if (!client.updateViviReauthAttempt(config, snapshot))")
    val localAck = cycle.indexOf("subscribedCommandResults.acknowledge(command.id)", terminalPublish)
    val drain = cycle.indexOf("drainPhoneMessages(config, client", localAck)
    assertTrue(terminalPublish >= 0)
    assertTrue(localAck > terminalPublish)
    assertTrue(drain > localAck)
    assertTrue(cycle.contains("var viviTerminalPublished = false"))
    assertTrue(cycle.contains("viviTerminalPublished = true"))
    assertEquals(
      2,
      Regex("if \\(!viviTerminalPublished\\)").findAll(cycle).count()
    )
  }

  private fun body(text: String, startNeedle: String, endNeedle: String): String {
    val start = text.indexOf(startNeedle)
    assertTrue("missing $startNeedle", start >= 0)
    val end = text.indexOf(endNeedle, start + startNeedle.length)
    assertTrue("missing $endNeedle", end >= 0)
    return text.substring(start, end)
  }

  private fun source(relative: String): String {
    val roots = listOf(
      Path.of("app/src/main/java/lv/jolkins/pixelorchestrator/app/$relative"),
      Path.of("src/main/java/lv/jolkins/pixelorchestrator/app/$relative")
    )
    val path = roots.firstOrNull(Files::exists) ?: error("Missing source: $relative")
    return String(Files.readAllBytes(path), StandardCharsets.UTF_8)
  }
}
