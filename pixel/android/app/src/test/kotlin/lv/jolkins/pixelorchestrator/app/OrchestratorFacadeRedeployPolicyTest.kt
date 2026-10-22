package lv.jolkins.pixelorchestrator.app

import java.io.ByteArrayInputStream
import java.io.File
import java.nio.file.Files
import java.nio.file.Path
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import lv.jolkins.pixelorchestrator.coreconfig.HealthSnapshot
import lv.jolkins.pixelorchestrator.coreconfig.ModuleConfig
import lv.jolkins.pixelorchestrator.coreconfig.ModuleHealthState
import lv.jolkins.pixelorchestrator.coreconfig.RedeployConfig
import lv.jolkins.pixelorchestrator.coreconfig.StackConfigV1
import lv.jolkins.pixelorchestrator.coreconfig.StackStateV1
import lv.jolkins.pixelorchestrator.coreconfig.StackStore
import lv.jolkins.pixelorchestrator.health.CommandRunner
import lv.jolkins.pixelorchestrator.health.CommandResult
import lv.jolkins.pixelorchestrator.health.HealthScope
import lv.jolkins.pixelorchestrator.health.RuntimeHealthChecker
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor
import lv.jolkins.pixelorchestrator.rootexec.RootResult
import lv.jolkins.pixelorchestrator.runtimeinstaller.ArtifactManifest
import lv.jolkins.pixelorchestrator.runtimeinstaller.AssetProvider
import lv.jolkins.pixelorchestrator.runtimeinstaller.BootstrapResult
import lv.jolkins.pixelorchestrator.runtimeinstaller.ComponentReleaseManifest
import lv.jolkins.pixelorchestrator.runtimeinstaller.ReleaseRollbackMetadata
import lv.jolkins.pixelorchestrator.runtimeinstaller.RuntimeInstallerControl
import lv.jolkins.pixelorchestrator.runtimeinstaller.SyncResult
import lv.jolkins.pixelorchestrator.supervisor.SupervisorControl
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.time.Duration

@OptIn(ExperimentalCoroutinesApi::class)
class OrchestratorFacadeRedeployPolicyTest {

  private val json = Json { encodeDefaults = true; ignoreUnknownKeys = true }

  @Test
  fun redeployWaitsForMaintenanceThenExecutesOnce() = runTest {
    for (component in listOf("ticket_screen", "ssh")) {
      val harness = buildHarness(testConfig(4, 1, 0),
        listOf(health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = true)))),
        manifestComponent = component)
      val entered = CompletableDeferred<Unit>()
      val release = CompletableDeferred<Unit>()
      harness.runtimeInstaller.beforeMutation = { entered.complete(Unit); release.await() }
      val maintenance = async { harness.facade.runFrequentMaintenance() }
      entered.await()
      val redeploy = async { harness.facade.redeployComponent(component) }
      try {
        runCurrent()
        assertFalse("Redeploy must wait for the maintenance owner", redeploy.isCompleted)
        assertTrue(harness.rootExecutor.mutationLockHeld)
        assertTrue(harness.supervisor.restartCalls.isEmpty())
        assertEquals(0, harness.runtimeInstaller.installCalls)
        release.complete(Unit)
        assertTrue(maintenance.await().success)
        val result = redeploy.await()
        assertTrue(result.message, result.success)
        assertEquals(listOf(component), harness.supervisor.restartCalls)
        assertEquals(if (component == "ssh") 1 else 0, harness.runtimeInstaller.installCalls)
      } finally {
        release.complete(Unit)
        maintenance.cancelAndJoin()
        redeploy.cancelAndJoin()
      }
    }
  }

  @Test
  fun admissibleOwnerWaitIsBoundedAndCancellationLeavesItsOwnerUntouched() = runTest {
    for (readinessOwner in listOf(false, true)) for (cancel in listOf(false, true)) {
      val healthy = health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = true)))
      val harness = buildHarness(testConfig(4, 1, 0), listOf(healthy))
      val entered = CompletableDeferred<Unit>()
      val release = CompletableDeferred<Unit>()
      if (readinessOwner) harness.supervisor.beforeStart = { entered.complete(Unit); release.await() }
      else harness.runtimeInstaller.beforeMutation = { entered.complete(Unit); release.await() }
      val owner = async {
        if (readinessOwner) harness.facade.startComponent("ticket_screen").success
        else harness.facade.runFrequentMaintenance().success
      }
      entered.await()
      val redeploy = async { harness.facade.redeployComponent("ticket_screen") }
      try {
        runCurrent()
        assertFalse(redeploy.isCompleted)
        if (cancel) {
          redeploy.cancelAndJoin()
          assertTrue(redeploy.isCancelled)
        } else {
          advanceTimeBy(10_000)
          runCurrent()
          assertTrue("Busy admission must finish within its ten-second wait budget", redeploy.isCompleted)
          assertFalse(redeploy.await().success)
        }
        assertTrue(harness.rootExecutor.mutationLockHeld)
        assertTrue(harness.rootExecutor.commands.none { it.startsWith("rm -rf ") && it.contains("orchestrator-mutation.lock") })
        assertTrue(harness.supervisor.restartCalls.isEmpty())
        assertEquals(0, harness.runtimeInstaller.installCalls)
        release.complete(Unit)
        assertTrue(owner.await())
        assertFalse(harness.rootExecutor.mutationLockHeld)
      } finally {
        release.complete(Unit)
        owner.cancelAndJoin()
        redeploy.cancelAndJoin()
      }
    }
  }

  @Test
  fun redeployStillRefusesOtherActiveMutationOwnersImmediately() = runTest {
    for (owner in listOf("bootstrap", "cleanup", "redeploy")) {
      val harness = buildHarness(testConfig(4, 1, 0), listOf(health()))
      val entered = CompletableDeferred<Unit>()
      val release = CompletableDeferred<Unit>()
      harness.runtimeInstaller.beforeMutation = { entered.complete(Unit); release.await() }
      val blocker = async {
        when (owner) {
          "bootstrap" -> harness.facade.bootstrapStack()
          "cleanup" -> harness.facade.runCleanup()
          else -> harness.facade.redeployComponent("vpn")
        }
      }
      select<Unit> {
        entered.onAwait { }
        blocker.onAwait { error("The $owner owner finished before its suspended effect: ${it.message}") }
      }
      val redeploy = async { harness.facade.redeployComponent("ticket_screen") }
      try {
        runCurrent()
        assertTrue("Unrelated owners must not permit waiting: $owner", redeploy.isCompleted)
        assertFalse(redeploy.await().success)
        assertTrue(harness.rootExecutor.mutationLockHeld)
        assertTrue(harness.supervisor.restartCalls.isEmpty())
      } finally {
        release.complete(Unit)
        blocker.await()
        redeploy.cancelAndJoin()
      }
    }
  }

  @Test
  fun readinessStartCannotRewriteOrStartTicketWhileRedeployOwnsItsStop() = runTest {
    val healthy = health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = true)))
    val harness = buildHarness(testConfig(1, 1, 0), listOf(healthy))
    val entered = CompletableDeferred<Unit>()
    val release = CompletableDeferred<Unit>()
    harness.runtimeInstaller.beforeMutation = { entered.complete(Unit); release.await() }
    val redeploy = async { harness.facade.redeployComponent("ticket_screen") }
    entered.await()
    try {
      val configSaves = harness.store.configSaves
      val scripts = harness.rootExecutor.scripts.size
      val readiness = harness.facade.startComponent("ticket_screen")
      assertFalse(readiness.success)
      assertEquals(configSaves, harness.store.configSaves)
      assertEquals(scripts, harness.rootExecutor.scripts.size)
      assertTrue(harness.supervisor.startCalls.isEmpty())
      assertTrue(harness.rootExecutor.mutationLockHeld)
      release.complete(Unit)
      assertTrue(redeploy.await().success)
      assertFalse(harness.rootExecutor.mutationLockHeld)
    } finally {
      release.complete(Unit)
      redeploy.cancelAndJoin()
    }
  }

  @Test
  fun redeployWaitsForSameTicketReadinessBeforeStoppingOrSyncing() = runTest {
    val healthy = health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = true)))
    val harness = buildHarness(testConfig(1, 1, 0), listOf(healthy))
    val entered = CompletableDeferred<Unit>()
    val release = CompletableDeferred<Unit>()
    harness.supervisor.beforeStart = { entered.complete(Unit); release.await() }
    val readiness = async { harness.facade.startComponent("ticket_screen") }
    entered.await()
    val redeploy = async { harness.facade.redeployComponent("ticket_screen") }
    try {
      val configSaves = harness.store.configSaves
      val scripts = harness.rootExecutor.scripts.size
      runCurrent()
      assertFalse(redeploy.isCompleted)
      assertEquals(configSaves, harness.store.configSaves)
      assertEquals(scripts, harness.rootExecutor.scripts.size)
      assertTrue(harness.runtimeInstaller.syncedComponents.isEmpty())
      assertTrue(harness.supervisor.restartCalls.isEmpty())
      assertTrue(harness.rootExecutor.mutationLockHeld)
      release.complete(Unit)
      assertTrue(readiness.await().success)
      assertTrue(redeploy.await().success)
      assertEquals(listOf("ticket_screen"), harness.supervisor.startCalls)
      assertEquals(listOf("ticket_screen"), harness.supervisor.restartCalls)
      assertEquals(listOf("ticket_screen"), harness.runtimeInstaller.syncedComponents)
      assertFalse(harness.rootExecutor.mutationLockHeld)
    } finally {
      release.complete(Unit)
      readiness.cancelAndJoin()
      redeploy.cancelAndJoin()
    }
  }

  @Test
  fun ticketRedeployStillRejectsAnUnrelatedComponentStartImmediately() = runTest {
    val harness = buildHarness(testConfig(1, 1, 0), listOf(health()))
    val entered = CompletableDeferred<Unit>()
    val release = CompletableDeferred<Unit>()
    harness.supervisor.beforeStart = { entered.complete(Unit); release.await() }
    val sshStart = async { harness.facade.startComponent("ssh") }
    entered.await()
    val redeploy = async { harness.facade.redeployComponent("ticket_screen") }
    try {
      runCurrent()
      assertTrue(redeploy.isCompleted)
      assertFalse(redeploy.await().success)
      assertTrue(harness.rootExecutor.mutationLockHeld)
      assertTrue(harness.runtimeInstaller.syncedComponents.isEmpty())
      assertTrue(harness.supervisor.restartCalls.isEmpty())
      release.complete(Unit)
      assertTrue(sshStart.await().success)
      assertFalse(harness.rootExecutor.mutationLockHeld)
    } finally {
      release.complete(Unit)
      sshStart.cancelAndJoin()
      redeploy.cancelAndJoin()
    }
  }

  @Test
  fun cancelledReadinessStartReleasesOnlyItsRuntimeOwnership() = runTest {
    val healthy = health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = true)))
    val harness = buildHarness(testConfig(1, 1, 0), listOf(healthy))
    val entered = CompletableDeferred<Unit>()
    val release = CompletableDeferred<Unit>()
    harness.supervisor.beforeStart = { entered.complete(Unit); release.await() }
    val readiness = async { harness.facade.startComponent("ticket_screen") }
    entered.await()
    assertTrue(harness.rootExecutor.mutationLockHeld)
    readiness.cancelAndJoin()
    assertTrue(readiness.isCancelled)
    assertFalse(harness.rootExecutor.mutationLockHeld)
    assertTrue(harness.supervisor.startCalls.isEmpty())
    assertTrue(harness.facade.redeployComponent("ticket_screen").success)
    assertFalse(harness.rootExecutor.mutationLockHeld)
  }

  @Test
  fun standardTicketRedeployCannotPassWithHealthyNeighborsButFailedTicket() = runBlocking {
    val unhealthy = health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = false, status = "degraded")))
    val harness = buildHarness(testConfig(1, 1, 0), listOf(unhealthy))
    val result = harness.facade.redeployComponent("ticket_screen")
    assertFalse(result.success)
    assertTrue(result.message.contains("[post_deploy_failed]"))
    assertEquals(listOf("ticket_screen"), harness.supervisor.restartCalls)
  }

  @Test
  fun manualRestartReturnsFailureBeforeOldHealthyWorkerCanPass() = runBlocking {
    for (failure in listOf(null, IllegalStateException("stop failed"), CancellationException("cancelled"))) {
      val harness = buildHarness(
        config = StackConfigV1(),
        healthSnapshots = listOf(health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = true, status = "running"))))
      )
      harness.supervisor.restartFailure = failure
      val outcome = runCatching { harness.facade.restartComponent("ticket_screen") }
      if (failure is CancellationException) {
        assertTrue(outcome.exceptionOrNull() is CancellationException)
      } else {
        val result = outcome.getOrThrow()
        assertEquals(failure == null, result.success)
        if (failure != null) assertTrue(result.message.contains("[restart_failed]"))
      }
      assertEquals(listOf("ticket_screen"), harness.supervisor.restartCalls)
      if (failure == null) assertTrue(harness.supervisor.healthCalls > 0)
      else assertEquals(0, harness.supervisor.healthCalls)
      assertEquals(0, harness.runtimeInstaller.installCalls)
    }
  }

  @Test
  fun failedAccessInstallOnlyStopsAnActuallyPendingActivation() = runBlocking {
    for (activated in listOf(false, true)) {
      val harness = buildHarness(config = testConfig(healthWaitSeconds = 1, healthRetrySeconds = 1, neighborGraceSeconds = 0), healthSnapshots = listOf(health()), manifestComponent = "vpn")
      harness.runtimeInstaller.installFailure = IllegalStateException("lost install receipt")
      harness.runtimeInstaller.pendingAfterFailure = activated
      val result = harness.facade.redeployComponent("vpn")
      assertFalse(result.success)
      assertEquals(if (activated) listOf("vpn") else emptyList<String>(), harness.supervisor.stopCalls)
      assertEquals(if (activated) listOf("vpn") else emptyList<String>(), harness.supervisor.startCalls)
      assertEquals(1, harness.runtimeInstaller.rollbackCalls)
      assertTrue(harness.supervisor.restartCalls.isEmpty())
    }
  }

  @Test
  fun cancelledAccessInstallRestoresPendingActivationBeforePropagatingCancellation() = runBlocking {
    val harness = buildHarness(config = testConfig(healthWaitSeconds = 1, healthRetrySeconds = 1, neighborGraceSeconds = 0), healthSnapshots = listOf(health()), manifestComponent = "vpn")
    harness.runtimeInstaller.installFailure = CancellationException("cancelled after activation")
    harness.runtimeInstaller.pendingAfterFailure = true
    val result = runCatching { harness.facade.redeployComponent("vpn") }
    assertTrue(result.exceptionOrNull() is CancellationException)
    assertEquals(listOf("vpn"), harness.supervisor.stopCalls)
    assertEquals(listOf("vpn"), harness.supervisor.startCalls)
    assertEquals(1, harness.runtimeInstaller.rollbackCalls)
  }

  @Test
  fun fullHealthActionUsesScopeAwareDeployPolicyInsteadOfRawOptionalBooleans() = runBlocking {
    val scopeHealthy = HealthSnapshot(
      generatedEpochSeconds = 1_234L,
      rootGranted = true,
      dnsHealthy = false,
      remoteHealthy = false,
      managementHealthy = true,
      sshHealthy = true,
      vpnHealthy = true,
      trainBotHealthy = false,
      satiksmeBotHealthy = false,
      siteNotifierHealthy = false,
      subscriptionBotHealthy = false,
      ddnsHealthy = false,
      supervisorLoopHealthy = true,
      managementAuthHealthy = false,
      deployHealthy = true,
      supervisorHealthy = true,
      moduleHealth = mapOf(
        "ticket_screen" to ModuleHealthState(healthy = true, status = "running")
      )
    )
    val harness = buildHarness(
      config = StackConfigV1(),
      healthSnapshots = listOf(scopeHealthy)
    )

    val result = harness.facade.runHealthCheck(HealthScope.FULL)

    assertTrue(result.message, result.success)
    assertEquals("Health check complete: required deployment scope is healthy", result.message)
    assertEquals(scopeHealthy, result.healthSnapshot)
    assertEquals(scopeHealthy, harness.store.lastSavedState.lastHealthSnapshot)
    assertEquals(scopeHealthy, harness.facade.loadLastHealthSnapshot())
    assertEquals(1, harness.supervisor.healthCalls)
  }

  @Test
  fun ticketScreenRuntimeEnvIsWrittenAtomicallyWithoutLineUpsertRaces() {
    val path = listOf(
      Path.of("app/src/main/java/lv/jolkins/pixelorchestrator/app/OrchestratorFacade.kt"),
      Path.of("src/main/java/lv/jolkins/pixelorchestrator/app/OrchestratorFacade.kt")
    ).first { Files.exists(it) }
    val source = String(Files.readAllBytes(path), Charsets.UTF_8)
    val writer = source.substringAfter("private suspend fun writeTicketScreenRuntimeInputs()")
      .substringBefore("private suspend fun runRetriedRootScript")

    assertTrue(writer.contains("cat >"))
    assertTrue(writer.contains("<<'EOF_TICKET_SCREEN_ENV'"))
    assertFalse(writer.contains("<<'EOF'"))
    assertTrue(writer.contains("mv"))
    assertFalse(writer.contains("TICKET_SCREEN_TUNNEL_ENABLED"))
    assertTrue(writer.contains("TICKET_SCREEN_SPACETIME_DIRECT_ENABLED=1"))
    assertTrue(writer.contains("TICKET_SCREEN_SPACETIME_DATABASE=ticket-remote-prod-v3"))
    assertTrue(writer.contains("OPERATIONAL_LOGGING_DATABASE=operational-logging-prod"))
    assertTrue(writer.contains("TICKET_SCREEN_SPACETIME_SERVICE_TOKEN_FILE=/data/local/pixel-stack/conf/apps/ticket-screen-spacetime-token"))
    assertTrue(writer.contains("TICKET_SCREEN_SPACETIME_POLL_MILLIS=250"))
    assertTrue(writer.contains("chown 2000:2000"))
    assertFalse(writer.contains("upsert_env"))
    assertFalse(writer.contains("grep -v \"^${'$'}{key}=\""))
  }

  @Test
  fun redeployWaitsForLateTargetRecoveryAndIgnoresTransientNeighborWobble() = runBlocking {
    val harness = buildHarness(
      config = testConfig(healthWaitSeconds = 4, healthRetrySeconds = 1, neighborGraceSeconds = 1),
      healthSnapshots = listOf(
        health(),
        health(vpn = false),
        health(vpn = false),
        health(),
        health(ssh = false),
        health()
      )
    )

    val result = harness.facade.redeployComponent("vpn")

    assertTrue(result.message, result.success)
    assertEquals("Redeploy complete for vpn", result.message)
    assertEquals(1, harness.runtimeInstaller.installCalls)
    assertEquals(1, harness.runtimeInstaller.pruneCalls)
    assertEquals(0, harness.runtimeInstaller.rollbackCalls)
    assertEquals(listOf("vpn"), harness.supervisor.restartCalls)
    assertTrue(harness.supervisor.stopCalls.isEmpty())
    assertTrue(harness.runtimeInstaller.syncedComponents.contains("vpn"))
  }

  @Test
  fun redeployRefreshesDisabledVpnWithoutWaitingForAListener() = runBlocking {
    val disabledVpn = health(
      vpn = false,
      moduleHealth = mapOf("vpn" to ModuleHealthState(healthy = false, status = "disabled"))
    )
    val harness = buildHarness(
      config = testConfig(healthWaitSeconds = 2, healthRetrySeconds = 1, neighborGraceSeconds = 0).copy(
        vpn = StackConfigV1().vpn.copy(enabled = false),
        modules = mapOf("vpn" to ModuleConfig(enabled = false))
      ),
      healthSnapshots = listOf(disabledVpn, disabledVpn),
      manifestComponent = "vpn"
    )

    val result = harness.facade.redeployComponent("vpn")

    assertTrue(result.message, result.success)
    assertTrue(result.message.contains("staged"))
    assertFalse(harness.runtimeInstaller.lastActivationRequested)
    assertEquals(1, harness.runtimeInstaller.installCalls)
    assertTrue(harness.supervisor.restartCalls.isEmpty())
    assertTrue(harness.supervisor.stopCalls.isEmpty())
    assertEquals(0, harness.supervisor.healthCalls)
    assertTrue(harness.rootExecutor.scripts.none { it.contains("--stage-only") })
    assertTrue(harness.runtimeInstaller.syncedComponents.contains("vpn"))
  }

  @Test
  fun fastTicketRedeployUsesOnlyTheLocalTicketHealthProbe() = runBlocking {
    val harness = buildHarness(
      config = testConfig(healthWaitSeconds = 4, healthRetrySeconds = 1, neighborGraceSeconds = 1),
      healthSnapshots = listOf(health())
    )

    val result = harness.facade.redeployComponent(
      component = "ticket_screen",
      fastTicketScreenRedeploy = true
    )

    assertTrue(result.message, result.success)
    assertEquals("Fast Ticket redeploy complete: local ticket health is ready", result.message)
    assertEquals(0, harness.supervisor.healthCalls)
    assertEquals(listOf("ticket_screen"), harness.supervisor.restartCalls)
    assertTrue(harness.runtimeInstaller.syncedComponents.contains("ticket_screen"))
    assertTrue(harness.rootExecutor.commands.any { it.contains("pixel-ticket-health.sh") })
  }

  @Test
  fun standardTicketRedeployKeepsTheFullCrossComponentHealthPolicy() = runBlocking {
    val healthy = health(moduleHealth = mapOf("ticket_screen" to ModuleHealthState(healthy = true)))
    val harness = buildHarness(
      config = testConfig(healthWaitSeconds = 4, healthRetrySeconds = 1, neighborGraceSeconds = 0),
      healthSnapshots = listOf(healthy, healthy)
    )

    val result = harness.facade.redeployComponent("ticket_screen")

    assertTrue(result.message, result.success)
    assertEquals("Redeploy complete for ticket_screen", result.message)
    assertEquals(2, harness.supervisor.healthCalls)
    assertEquals(listOf("ticket_screen"), harness.supervisor.restartCalls)
    assertTrue(harness.rootExecutor.commands.none { it.contains("pixel-ticket-health.sh") })
  }

  @Test
  fun resumeSupervisionRejectsTailnetRecoveryProfileWhenVpnIsDisabled() = runBlocking {
    val harness = buildHarness(
      config = StackConfigV1(
        vpn = StackConfigV1().vpn.copy(enabled = false, nativeWirelessDebugEnabled = true),
        supervision = StackConfigV1().supervision.copy(managementRequireWirelessDebug = true)
      ),
      healthSnapshots = listOf(health())
    )

    val result = harness.facade.resumeSupervision()

    assertFalse(result.success)
  }

  @Test
  fun resumeSupervisionRejectsTailnetRecoveryProfileWhenSshPortCollidesWithHttps() = runBlocking {
    val harness = buildHarness(
      config = StackConfigV1(
        vpn = StackConfigV1().vpn.copy(enabled = true, nativeWirelessDebugEnabled = true),
        ssh = StackConfigV1().ssh.copy(port = 443),
        supervision = StackConfigV1().supervision.copy(managementRequireWirelessDebug = true)
      ),
      healthSnapshots = listOf(health())
    )

    val result = harness.facade.resumeSupervision()

    assertFalse(result.success)
  }

  @Test
  fun redeployRejectsRetiredComponentsBeforeRuntimeMutation() = runBlocking {
    val harness = buildHarness(
      config = testConfig(healthWaitSeconds = 2, healthRetrySeconds = 1, neighborGraceSeconds = 1),
      healthSnapshots = listOf(health())
    )

    listOf("train_bot", "dns").forEach { retiredComponent ->
      val result = harness.facade.redeployComponent(retiredComponent)
      assertFalse(result.success)
      assertEquals("Unknown component: $retiredComponent", result.message)
    }
    assertEquals(0, harness.runtimeInstaller.installCalls)
    assertTrue(harness.supervisor.restartCalls.isEmpty())
    assertTrue(harness.supervisor.stopCalls.isEmpty())
    assertEquals(0, harness.supervisor.healthCalls)
  }

  @Test
  fun bootstrapRejectsRetiredManifestBeforeConfigOrRuntimeMutation() = runBlocking {
    for (id in listOf("adguardhome-rootfs", "dns-runtime-assets", "train-bot-bundle", "satiksme-bot-bundle", "site-notifier-bundle", "subscription-bot-bundle")) {
      val harness = buildHarness(StackConfigV1(), listOf(health()), bootstrapExtraArtifactId = id)
      val result = harness.facade.bootstrapStack()
      assertFalse(result.message, result.success)
      assertTrue(result.message, result.message.contains("only Dropbear/Tailscale"))
      assertNoAdmissionEffects(harness)
    }
  }

  @Test
  fun redeployRejectsRetiredOrMismatchedArtifactBeforeStoppingOrWriting() = runBlocking {
    for (id in listOf("adguardhome-rootfs", "dns-runtime-assets", "train-bot-bundle", "satiksme-bot-bundle", "site-notifier-bundle", "subscription-bot-bundle", "dropbear-bundle")) {
      val harness = buildHarness(StackConfigV1(), listOf(health()), manifestArtifactId = id)
      val result = harness.facade.redeployComponent("vpn")
      assertFalse(result.message, result.success)
      assertTrue(result.message, result.message.contains("Phone component release"))
      assertNoAdmissionEffects(harness)
    }
  }

  @Test
  fun accessBootstrapAndSshRedeployRemainAdmitted() = runBlocking {
    val bootstrap = buildHarness(StackConfigV1(), listOf(health()))
    val bootstrapResult = bootstrap.facade.bootstrapStack()
    assertTrue(bootstrapResult.message, bootstrapResult.success)
    assertEquals(1, bootstrap.runtimeInstaller.bootstrapCalls)
    assertEquals(1, bootstrap.supervisor.startAllCalls)
    assertTrue(bootstrap.store.configSaves > 0)
    assertTrue(bootstrap.rootExecutor.scripts.isNotEmpty())

    val ssh = buildHarness(StackConfigV1(), listOf(health()), manifestComponent = "ssh")
    val sshResult = ssh.facade.redeployComponent("ssh")
    assertTrue(sshResult.message, sshResult.success)
    assertEquals(1, ssh.runtimeInstaller.installCalls)
    assertEquals(listOf("ssh"), ssh.supervisor.restartCalls)
  }

  private fun assertNoAdmissionEffects(harness: TestHarness) {
    assertEquals(0, harness.store.configSaves)
    assertTrue(harness.rootExecutor.scripts.isEmpty())
    assertTrue(harness.runtimeInstaller.syncedComponents.isEmpty())
    assertEquals(0, harness.runtimeInstaller.bootstrapCalls)
    assertEquals(0, harness.runtimeInstaller.installCalls)
    assertEquals(0, harness.supervisor.startAllCalls)
    assertEquals(0, harness.supervisor.healthCalls)
    assertTrue(harness.supervisor.stopCalls.isEmpty())
    assertTrue(harness.supervisor.restartCalls.isEmpty())
    assertTrue(harness.supervisor.startCalls.isEmpty())
  }

  private fun buildHarness(
    config: StackConfigV1,
    healthSnapshots: List<HealthSnapshot>,
    manifestComponent: String = "vpn",
    manifestArtifactId: String? = null,
    bootstrapExtraArtifactId: String? = null
  ): TestHarness {
    val configJson = json.encodeToString(StackConfigV1.serializer(), config)
    val manifest = testManifest(manifestComponent)
    val manifestJson = json.encodeToString(ComponentReleaseManifest.serializer(),
      if (manifestArtifactId == null) manifest else manifest.copy(artifacts = manifest.artifacts.map { it.copy(id = manifestArtifactId) }))
    val access = testManifest("ssh").artifacts + testManifest("vpn").artifacts
    val bootstrapManifest = ArtifactManifest(manifestVersion = "access-only", signatureSchema = "none",
      artifacts = if (bootstrapExtraArtifactId == null) access else access + access[0].copy(id = bootstrapExtraArtifactId))
    val runtimeInstaller = FakeRuntimeInstaller()
    val supervisor = FakeSupervisor(healthSnapshots)
    val rootExecutor = FakeRootExecutor(configJson = configJson, releaseManifestJson = manifestJson,
      runtimeManifestJson = json.encodeToString(ArtifactManifest.serializer(), bootstrapManifest))
    val healthChecker = RuntimeHealthChecker(CommandRunner { _ ->
      CommandResult(ok = true, stdout = "", stderr = "")
    })
    val store = InMemoryStackStore()
    val facade = OrchestratorFacade(
      stackStore = store,
      rootExecutor = rootExecutor,
      runtimeInstaller = runtimeInstaller,
      supervisor = supervisor,
      healthChecker = healthChecker,
      assetProvider = FakeAssetProvider(),
      supportBundleExporter = FakeSupportBundleExporter(),
      json = json
    )
    return TestHarness(facade, store, runtimeInstaller, supervisor, rootExecutor)
  }

  private fun testConfig(
    healthWaitSeconds: Int,
    healthRetrySeconds: Int,
    neighborGraceSeconds: Int
  ): StackConfigV1 {
    return StackConfigV1(
      vpn = StackConfigV1().vpn.copy(enabled = true),
      redeploy = RedeployConfig(
        healthWaitSeconds = healthWaitSeconds,
        healthRetrySeconds = healthRetrySeconds,
        neighborGraceSeconds = neighborGraceSeconds
      )
    )
  }

  private fun testManifest(component: String): ComponentReleaseManifest {
    val artifacts = listOf(
      lv.jolkins.pixelorchestrator.runtimeinstaller.ArtifactEntry(
        id = if (component == "ssh") "dropbear-bundle" else "tailscale-bundle",
        url = "/tmp/$component-release-123.tar.gz",
        sha256 = "abc123",
        fileName = "$component-release-123.tar.gz",
        sizeBytes = 1,
        required = true
      )
    )
    return ComponentReleaseManifest(
      schema = 1,
      componentId = component,
      releaseId = "$component-release-123",
      signatureSchema = "none",
      artifacts = artifacts
    )
  }

  private fun health(
    trainBot: Boolean = true,
    vpn: Boolean = true,
    dns: Boolean = true,
    remote: Boolean = true,
    ssh: Boolean = true,
    satiksmeBot: Boolean = true,
    siteNotifier: Boolean = true,
    ddns: Boolean = true,
    moduleHealth: Map<String, ModuleHealthState> = emptyMap()
  ): HealthSnapshot {
    return HealthSnapshot(
      rootGranted = true,
      dnsHealthy = dns,
      remoteHealthy = remote,
      managementHealthy = true,
      sshHealthy = ssh,
      vpnHealthy = vpn,
      trainBotHealthy = trainBot,
      satiksmeBotHealthy = satiksmeBot,
      siteNotifierHealthy = siteNotifier,
      ddnsHealthy = ddns,
      moduleHealth = moduleHealth,
      supervisorLoopHealthy = true,
      managementAuthHealthy = true,
      deployHealthy = true,
      supervisorHealthy = true
    )
  }

  private data class TestHarness(
    val facade: OrchestratorFacade,
    val store: InMemoryStackStore,
    val runtimeInstaller: FakeRuntimeInstaller,
    val supervisor: FakeSupervisor,
    val rootExecutor: FakeRootExecutor
  )

  private class InMemoryStackStore : StackStore() {
    var lastSavedConfig: StackConfigV1 = StackConfigV1()
    var lastSavedState: StackStateV1 = StackStateV1()
    var configSaves = 0

    override fun saveConfig(config: StackConfigV1) {
      configSaves++
      lastSavedConfig = config
    }

    override fun loadConfigOrDefault(): StackConfigV1 {
      return lastSavedConfig
    }

    override fun saveState(state: StackStateV1) {
      lastSavedState = state
    }

    override fun loadStateOrDefault(): StackStateV1 {
      return lastSavedState
    }
  }

  private class FakeRootExecutor(
    private val configJson: String,
    private val releaseManifestJson: String,
    private val runtimeManifestJson: String
  ) : RootExecutor {
    val commands = mutableListOf<String>()
    val scripts = mutableListOf<String>()
    var mutationLockHeld = false
      private set

    override suspend fun isRootAvailable(): Boolean = true

    override suspend fun run(command: String, timeout: Duration): RootResult {
      commands += command
      if (command.contains("orchestrator-mutation.lock") && command.contains("mkdir")) {
        if (mutationLockHeld) return RootResult(1, "", "locked", command, 0)
        mutationLockHeld = true
      } else if (command.startsWith("rm -rf ") && command.contains("orchestrator-mutation.lock")) {
        mutationLockHeld = false
      }
      val stdout = when {
        command.contains("/data/local/pixel-stack/conf/orchestrator-config-v1.json") -> configJson
        command.contains("/data/local/pixel-stack/conf/runtime/components/") -> releaseManifestJson
        command.contains("/data/local/pixel-stack/conf/runtime/runtime-manifest.json") -> runtimeManifestJson
        else -> ""
      }
      return RootResult(
        exitCode = 0,
        stdout = stdout,
        stderr = "",
        command = command,
        durationMs = 0
      )
    }

    override suspend fun runScript(script: String, timeout: Duration): RootResult {
      scripts += script
      return RootResult(
        exitCode = 0,
        stdout = "QUIESCENT\n",
        stderr = "",
        command = script,
        durationMs = 0
      )
    }
  }

  private class FakeRuntimeInstaller : RuntimeInstallerControl {
    var beforeMutation: (suspend () -> Unit)? = null
    var pendingAfterFailure = false
    var pendingAccess = false
    var installFailure: IllegalStateException? = null
    var lastActivationRequested = false
    var bootstrapCalls: Int = 0
    var installCalls: Int = 0
    var rollbackCalls: Int = 0
    var pruneCalls: Int = 0
    val syncedComponents = mutableListOf<String?>()

    override suspend fun bootstrap(
      config: StackConfigV1,
      assets: AssetProvider,
      manifest: ArtifactManifest,
      rootfsArtifactId: String?
    ): BootstrapResult {
      beforeMutation?.invoke()
      bootstrapCalls++
      return BootstrapResult(true, true, 0, "installed", manifest.artifacts.map { it.id })
    }

    override suspend fun syncBundledRuntimeAssets(assets: AssetProvider, component: String?): SyncResult {
      beforeMutation?.invoke()
      syncedComponents += component
      return SyncResult(success = true, message = "synced")
    }

    override suspend fun installComponentRelease(
      config: StackConfigV1,
      component: String,
      manifest: ComponentReleaseManifest,
    activate: Boolean
    ): SyncResult {
      installCalls += 1
      lastActivationRequested = activate
      installFailure?.let { pendingAccess = pendingAfterFailure; throw it }
      return SyncResult(
        success = true,
        message = "installed",
        rollbackMetadata = ReleaseRollbackMetadata(
          component = component,
          releaseId = manifest.releaseId,
          currentSymlinkPath = "/data/local/pixel-stack/apps/$component/current",
          previousTargetPath = "/data/local/pixel-stack/apps/$component/releases/$component-previous",
          installedTargetPath = "/data/local/pixel-stack/apps/$component/releases/${manifest.releaseId}"
        )
      )
    }

    override suspend fun rollbackComponentRelease(
      config: StackConfigV1,
      component: String,
      rollbackMetadata: ReleaseRollbackMetadata?
    ): SyncResult {
      rollbackCalls += 1
      pendingAccess = false
      return SyncResult(success = true, message = "rolled back")
    }

    override suspend fun hasPendingComponentRelease(config: StackConfigV1, component: String): Boolean = component == "vpn" && pendingAccess

    override suspend fun pruneComponentReleases(config: StackConfigV1, component: String, keepReleases: Int): SyncResult {
      pruneCalls += 1
      return SyncResult(success = true, message = "pruned")
    }
  }

  private class FakeSupervisor(
    private val healthSnapshots: List<HealthSnapshot>
  ) : SupervisorControl {
    private var healthIndex: Int = 0
    var healthCalls: Int = 0
    val restartCalls = mutableListOf<String>()
    val stopCalls = mutableListOf<String>()
    val startCalls = mutableListOf<String>()
    var startAllCalls = 0
    var restartFailure: IllegalStateException? = null
    var beforeStart: (suspend () -> Unit)? = null

    override suspend fun startAll() { startAllCalls++ }
    override suspend fun resumeSupervision() = Unit

    override suspend fun stopAll() = Unit

    override suspend fun startComponent(component: String) {
      beforeStart?.invoke()
      startCalls += component
    }

    override suspend fun stopComponent(component: String) {
      stopCalls += component
    }

    override suspend fun restart(component: String) {
      restartCalls += component
      restartFailure?.let { throw it }
    }

    override suspend fun runHealthCheck(scope: HealthScope): HealthSnapshot {
      healthCalls += 1
      val snapshot = healthSnapshots.getOrElse(healthIndex) { healthSnapshots.last() }
      if (healthIndex < healthSnapshots.lastIndex) {
        healthIndex += 1
      }
      return snapshot
    }

    override suspend fun syncDdnsNow() = Unit
  }

  private class FakeAssetProvider : AssetProvider {
    override fun open(path: String) = ByteArrayInputStream(ByteArray(0))

    override fun list(path: String): List<String> = emptyList()
  }

  private class FakeSupportBundleExporter : SupportBundleExporting {
    override suspend fun export(
      config: StackConfigV1,
      state: StackStateV1,
      includeSecrets: Boolean
    ): File {
      return File.createTempFile("support-bundle", ".zip")
    }
  }
}
