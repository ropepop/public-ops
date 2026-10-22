package lv.jolkins.pixelorchestrator.app

import android.util.Log
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.delay
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import lv.jolkins.pixelorchestrator.app.cpufrequency.CpuFrequencyComponentController
import lv.jolkins.pixelorchestrator.coreconfig.BootPath
import lv.jolkins.pixelorchestrator.coreconfig.HealthSnapshot
import lv.jolkins.pixelorchestrator.coreconfig.LegacyConfigCompat
import lv.jolkins.pixelorchestrator.coreconfig.StackConfigV1
import lv.jolkins.pixelorchestrator.coreconfig.StackPaths
import lv.jolkins.pixelorchestrator.health.HealthScope
import lv.jolkins.pixelorchestrator.health.RuntimeHealthChecker
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor
import lv.jolkins.pixelorchestrator.runtimeinstaller.ArtifactManifest
import lv.jolkins.pixelorchestrator.runtimeinstaller.AssetProvider
import lv.jolkins.pixelorchestrator.runtimeinstaller.ComponentReleaseManifest
import lv.jolkins.pixelorchestrator.runtimeinstaller.ReleaseRollbackMetadata
import lv.jolkins.pixelorchestrator.runtimeinstaller.RuntimeInstallerControl
import lv.jolkins.pixelorchestrator.supervisor.SupervisorControl
import lv.jolkins.pixelorchestrator.coreconfig.StackStore
import java.time.Instant
import java.util.Base64
import kotlin.time.Duration

class OrchestratorFacade(
  private val stackStore: StackStore,
  private val rootExecutor: RootExecutor,
  private val runtimeInstaller: RuntimeInstallerControl,
  private val supervisor: SupervisorControl,
  private val healthChecker: RuntimeHealthChecker,
  private val cpuFrequencyController: CpuFrequencyComponentController? = null,
  private val assetProvider: AssetProvider,
  private val supportBundleExporter: SupportBundleExporting,
  private val json: Json = Json { prettyPrint = true; ignoreUnknownKeys = true; encodeDefaults = true }
) {
  private val bootstrapMutex = Mutex()
  private val mutationStateMutex = Mutex()
  private var activeMutationOwner: String? = null
  private val cleanupSupport = NightlyCleanupSupport(
    stackStore = stackStore,
    rootExecutor = rootExecutor,
    runtimeInstaller = runtimeInstaller,
    assetProvider = assetProvider,
    json = json
  )

  suspend fun bootstrapStack(): FacadeOperationResult {
    requireRootAccess(operation = "bootstrap")?.let { return it }
    reconcileAbandonedAccess(loadExternalConfig())?.let { return it }
    if (!bootstrapMutex.tryLock()) {
      return FacadeOperationResult(
        success = false,
        message = "Bootstrap is already running. Wait for completion and retry if needed."
      )
    }

    try {
      val mutationLockAcquired = tryAcquireMutationLock(owner = "bootstrap")
      if (!mutationLockAcquired) {
        return FacadeOperationResult(
          success = false,
          message = "Bootstrap is blocked because another runtime mutation is active. Wait for redeploy or cleanup to finish and retry."
        )
      }
      var bootstrapConfig: StackConfigV1? = null
      var cancelled: CancellationException? = null
      var outcome = FacadeOperationResult(false, "Bootstrap interrupted")
      try {
        for (component in listOf("ssh", "vpn")) supervisor.pauseRecovery(component, true)
        outcome = runCatching {
          withContext(Dispatchers.IO) {
            logStep("bootstrap: begin")
            val config = loadExternalConfig()
            bootstrapConfig = config
            logStep("bootstrap: config loaded")
            val manifest = loadArtifactManifest()
            logStep("bootstrap: artifact manifest loaded")
            stackStore.saveConfig(config)
            logStep("bootstrap: config saved")
            writeRuntimeEnvFiles(config)
            logStep("bootstrap: runtime env written")

            val installResult = runtimeInstaller.bootstrap(
              config = config,
              assets = assetProvider,
              manifest = manifest,
              rootfsArtifactId = null
            )
            logStep("bootstrap: runtime installer completed success=${installResult.success}")

            if (!installResult.success) {
              return@withContext FacadeOperationResult(false, "Bootstrap failed: ${installResult.message}")
            }

            for (component in listOf("ssh", "vpn")) {
              if (componentEnabledInConfig(config, component) && runtimeInstaller.hasPendingComponentRelease(config, component)) supervisor.restart(component)
            }
            supervisor.startAll()
            logStep("bootstrap: supervisor start_all requested")
            val health = waitForBootstrapHealth(config)
            logStep("bootstrap: health gate evaluation completed")
            val healthGateOk = isBootstrapHealthGateOk(config, health)

            if (!healthGateOk) {
              return@withContext FacadeOperationResult(false, "Health gate failed after bootstrap", health)
            }

            for (component in listOf("ssh", "vpn").filter { componentEnabledInConfig(config, it) }) {
              val confirmation = runtimeInstaller.confirmComponentRelease(config, component)
              check(confirmation.success) { confirmation.message }
            }

            val state = stackStore.loadStateOrDefault().copy(
              bootPath = BootPath.ANDROID_BOOT,
              lastHealthSnapshot = health
            )
            stackStore.saveState(state)

            FacadeOperationResult(
              success = true,
              message = "Bootstrap complete",
              healthSnapshot = health
            )
          }
        }.getOrElse { error ->
          if (error is CancellationException) cancelled = error
          FacadeOperationResult(
            success = false,
            message = "Bootstrap exception (${error::class.java.name}): ${error.message ?: "(no message)"}"
          )
        }
        val config = bootstrapConfig
        if (!outcome.success && config != null) withContext(kotlinx.coroutines.NonCancellable) {
          for (component in listOf("ssh", "vpn")) {
            val rollback = rollbackFailedRedeploy(resolveRedeploySpec(component), config, null, resolveRedeployPolicy(config), emptySet())
            if (!rollback.success) outcome = outcome.copy(message = "${outcome.message}; $component recovery failed: ${rollback.message}")
          }
        }
      } finally {
        withContext(kotlinx.coroutines.NonCancellable) {
          if (releaseMutationLock()) for (component in listOf("ssh", "vpn")) supervisor.pauseRecovery(component, false)
          else outcome = outcome.copy(success = false, message = "${outcome.message}; mutation lock release failed; recovery remains paused")
        }
      }
      cancelled?.let { throw it }
      currentCoroutineContext().ensureActive()
      return outcome
    } finally {
      bootstrapMutex.unlock()
    }
  }

  private suspend fun waitForBootstrapHealth(config: StackConfigV1): HealthSnapshot {
    val deadline = System.currentTimeMillis() + BOOTSTRAP_HEALTH_WAIT_MILLIS
    var health = supervisor.runHealthCheck(HealthScope.FULL)
    while (!isBootstrapHealthGateOk(config, health) && System.currentTimeMillis() < deadline) {
      val remainingSeconds = ((deadline - System.currentTimeMillis()) / 1000L).coerceAtLeast(0L)
      logStep(
        "bootstrap: health gate pending root=${health.rootGranted} dns=${health.dnsHealthy} ssh=${health.sshHealthy} " +
          "vpn=${health.vpnHealthy} management=${health.managementHealthy} managementAuth=${health.managementAuthHealthy} train=${health.trainBotHealthy} satiksme=${health.satiksmeBotHealthy} notifier=${health.siteNotifierHealthy} subscription=${health.subscriptionBotHealthy} " +
          "remote=${health.remoteHealthy} ddns=${health.ddnsHealthy} loop=${health.supervisorLoopHealthy} deploy=${health.deployHealthy} remaining=${remainingSeconds}s"
      )
      delay(BOOTSTRAP_HEALTH_RETRY_MILLIS)
      health = supervisor.runHealthCheck(HealthScope.FULL)
    }
    return health
  }

  private fun isBootstrapHealthGateOk(_config: StackConfigV1, health: HealthSnapshot): Boolean {
    return health.deployHealthy
  }

  private fun logStep(message: String) {
    runCatching { Log.i("OrchestratorFacade", message) }
  }

  private fun validateTailnetManagementConfig(config: StackConfigV1) {
    if (!config.supervision.managementRequireWirelessDebug) {
      return
    }
    if (!config.vpn.enabled) {
      error("supervision.managementRequireWirelessDebug=true requires vpn.enabled=true.")
    }
    if (!config.vpn.nativeWirelessDebugEnabled) {
      error("supervision.managementRequireWirelessDebug=true requires vpn.nativeWirelessDebugEnabled=true.")
    }
    if (!(config.modules["vpn"]?.enabled ?: true)) {
      error("supervision.managementRequireWirelessDebug=true requires modules.vpn.enabled=true.")
    }
    if (!(config.modules["ssh"]?.enabled ?: true)) {
      error("supervision.managementRequireWirelessDebug=true requires modules.ssh.enabled=true.")
    }
    if (config.ssh.port != 2222) {
      error("supervision.managementRequireWirelessDebug=true requires ssh.port=2222.")
    }
    if (config.ssh.port == config.remote.httpsPort) {
      error("ssh.port must not match remote.httpsPort for tailnet-managed recovery profiles.")
    }
  }

  suspend fun startAll(): FacadeOperationResult {
    requireRootAccess(operation = "start_all")?.let { return it }
    return runCatching {
      val config = loadExternalConfig()
      reconcileAbandonedAccess(config)?.let { return@runCatching it }
      stackStore.saveConfig(config)
      writeRuntimeEnvFiles(config)
      supervisor.startAll()
      FacadeOperationResult(true, "Supervisor start requested")
    }.getOrElse { error ->
      FacadeOperationResult(
        success = false,
        message = "Start all failed (${error::class.java.name}): ${error.message ?: "(no message)"}"
      )
    }
  }

  suspend fun resumeSupervision(): FacadeOperationResult {
    requireRootAccess(operation = "resume_supervision")?.let { return it }
    return runCatching {
      val config = loadExternalConfig()
      reconcileAbandonedAccess(config)?.let { return@runCatching it }
      stackStore.saveConfig(config)
      writeRuntimeEnvFiles(config)
      supervisor.resumeSupervision()
      FacadeOperationResult(true, "Supervisor resume requested")
    }.getOrElse { error ->
      FacadeOperationResult(
        success = false,
        message = "Resume supervision failed (${error::class.java.name}): ${error.message ?: "(no message)"}"
      )
    }
  }

  suspend fun stopAll(): FacadeOperationResult {
    requireRootAccess(operation = "stop_all")?.let { return it }
    supervisor.stopAll()
    return FacadeOperationResult(true, "Supervisor stop requested")
  }

  suspend fun restart(component: String): FacadeOperationResult {
    return restartComponent(component)
  }

  suspend fun startComponent(component: String): FacadeOperationResult {
    val normalized = normalizeComponent(component)
      ?: return FacadeOperationResult(false, "Unknown component: $component")
    if (normalized == RUNTIME_CLEANUP_COMPONENT) {
      return runCleanup(trigger = CleanupTrigger.MANUAL, dryRun = false)
    }
    requireRootAccess(operation = "start_component:$normalized")?.let { return it }
    if (!tryAcquireMutationLock(owner = "start:$normalized")) {
      return FacadeOperationResult(false, "Start is blocked because another runtime mutation is active")
    }
    var result = FacadeOperationResult(false, "Start interrupted")
    try {
      if (normalized == CPU_FREQUENCY_COMPONENT) {
        cpuFrequencyController?.setEnabled(true)
      }
      val config = loadExternalConfig()
      stackStore.saveConfig(config)
      if (componentSupportsRuntimeInputs(normalized)) {
        writeTargetRuntimeInputs(config, normalized)
      }
      supervisor.startComponent(normalized)
      result = waitForMutatedComponentHealth(action = "start_component", component = normalized)
    } finally {
      withContext(kotlinx.coroutines.NonCancellable) {
        if (!releaseMutationLock()) {
          result = result.copy(success = false, message = "${result.message}; mutation lock release failed")
        }
      }
    }
    return result
  }

  suspend fun stopComponent(component: String): FacadeOperationResult {
    val normalized = normalizeComponent(component)
      ?: return FacadeOperationResult(false, "Unknown component: $component")
    if (normalized == RUNTIME_CLEANUP_COMPONENT) {
      return FacadeOperationResult(true, "Runtime cleanup has no running service to stop")
    }
    requireRootAccess(operation = "stop_component:$normalized")?.let { return it }
    if (normalized == CPU_FREQUENCY_COMPONENT) {
      cpuFrequencyController?.setEnabled(false)
    }
    try { supervisor.stopComponent(normalized) } catch (error: IllegalStateException) {
      if (error is CancellationException) throw error
      return FacadeOperationResult(false, "Stop failed: ${error.message}")
    }
    return FacadeOperationResult(
      true,
      if (normalized == CPU_FREQUENCY_COMPONENT) {
        "CPU and GPU cap control disabled"
      } else {
        "Stop requested for $normalized"
      }
    )
  }

  suspend fun restartComponent(component: String): FacadeOperationResult {
    val normalized = normalizeComponent(component)
      ?: return FacadeOperationResult(false, "Unknown component: $component")
    if (normalized == RUNTIME_CLEANUP_COMPONENT) {
      return runCleanup(trigger = CleanupTrigger.MANUAL, dryRun = false)
    }
    requireRootAccess(operation = "restart_component:$normalized")?.let { return it }
    if (normalized == CPU_FREQUENCY_COMPONENT) {
      cpuFrequencyController?.setEnabled(true)
    }
    val config = loadExternalConfig()
    stackStore.saveConfig(config)
    if (componentSupportsRuntimeInputs(normalized)) {
      writeTargetRuntimeInputs(config, normalized)
    }
    try {
      supervisor.restart(normalized)
    } catch (error: IllegalStateException) {
      if (error is CancellationException) throw error
      return FacadeOperationResult(false, "[restart_failed] ${error.message ?: "Component $normalized restart failed"}")
    }
    return waitForMutatedComponentHealth(action = "restart_component", component = normalized)
  }

  suspend fun redeployComponent(
    component: String,
    fastTicketScreenRedeploy: Boolean = false
  ): FacadeOperationResult {
    val normalized = normalizeComponent(component)
      ?: return FacadeOperationResult(false, "Unknown component: $component")
    val fastTicketRedeploy = fastTicketScreenRedeploy && normalized == "ticket_screen"
    requireRootAccess(operation = "redeploy_component:$normalized")?.let { return it }
    reconcileAbandonedAccess(loadExternalConfig())?.let { return it }
    if (normalized == CPU_FREQUENCY_COMPONENT) {
      return FacadeOperationResult(false, "Redeploy is not supported for $normalized")
    }
    if (normalized == RUNTIME_CLEANUP_COMPONENT) {
      return FacadeOperationResult(false, "Redeploy is not supported for $normalized; use cleanup or start_component instead")
    }
    if (!tryAcquireMutationLock(owner = "redeploy:$normalized")) {
      return FacadeOperationResult(
        success = false,
        message = "Redeploy is blocked because another runtime mutation is active. Wait for bootstrap or cleanup to finish and retry."
      )
    }

    var recoverAccessFailure: (suspend () -> RollbackOutcome)? = null
    var result = FacadeOperationResult(false, "Redeploy interrupted")
    var cancelled: CancellationException? = null
    try {
      supervisor.pauseRecovery(normalized, true)
      result = runCatching {
        val spec = resolveRedeploySpec(normalized)
        val config = loadExternalConfig()
        val releaseManifest = if (spec.requiresReleaseManifest) {
          val manifestComponent = spec.releaseManifestComponent ?: error("Missing release manifest component for $normalized")
          loadComponentReleaseManifest(manifestComponent)
        } else null
        val disabledHealthGates = spec.healthGateComponents
          .filterTo(mutableSetOf()) { component -> !componentEnabledInConfig(config, component) }
        val fileOnlyDisabledRedeploy =
          spec.runtimeAction == "restart_component" && spec.runtimeActionComponent in disabledHealthGates
        val preMutation = if (fileOnlyDisabledRedeploy || fastTicketRedeploy) {
          HealthSnapshot()
        } else {
          supervisor.runHealthCheck(HealthScope.FULL)
        }
        val redeployPolicy = resolveRedeployPolicy(config)
        stackStore.saveConfig(config)
        writeTargetRuntimeInputs(config, spec.runtimeConfigComponent)

        val runtimeSync = runtimeInstaller.syncBundledRuntimeAssets(assetProvider, component = spec.runtimeAssetComponent)
        if (!runtimeSync.success) {
          return@runCatching FacadeOperationResult(
            success = false,
            message = "[runtime_asset_sync_failed] Runtime asset sync failed for redeploy_component:$normalized: ${runtimeSync.message}",
            healthSnapshot = preMutation
          )
        }

        if (spec.requiresQuiescentInstall) {
          val stopOutcome = stopAndQuiesceComponent(spec)
          if (!stopOutcome.success) {
            return@runCatching FacadeOperationResult(
              success = false,
              message = buildQuiescenceFailureMessage(spec, stopOutcome),
              healthSnapshot = preMutation
            )
          }
        }

        var installRollbackMetadata: ReleaseRollbackMetadata? = null
        if (spec.requiresReleaseManifest) {
          val releaseInstallComponent = spec.releaseInstallComponent ?: error("Missing release install component for $normalized")
          if (!fileOnlyDisabledRedeploy && (normalized == "ssh" || normalized == "vpn")) {
            recoverAccessFailure = { rollbackFailedRedeploy(spec, config, installRollbackMetadata, redeployPolicy, disabledHealthGates) }
          }
          val installResult = runtimeInstaller.installComponentRelease(
            config = config,
            component = releaseInstallComponent,
            manifest = checkNotNull(releaseManifest),
            activate = !fileOnlyDisabledRedeploy
          )
          if (!installResult.success) {
            return@runCatching FacadeOperationResult(
              success = false,
              message = "[install_failed] Component release install failed for $normalized: ${installResult.message}",
              healthSnapshot = preMutation
            )
          }
          installRollbackMetadata = installResult.rollbackMetadata
          if (spec.rollbackStrategy == RollbackStrategy.PREVIOUS_CURRENT_RELEASE && installRollbackMetadata == null) {
            return@runCatching FacadeOperationResult(
              success = false,
              message = "[install_failed] Component release install for $normalized completed without rollback metadata",
              healthSnapshot = preMutation
            )
          }
        }

        if (fileOnlyDisabledRedeploy && (normalized == "ssh" || normalized == "vpn")) {
          pruneRedeployReleases(config, spec)
          return@runCatching FacadeOperationResult(true, "Access release staged; $normalized remains disabled. Enable and redeploy to activate it.")
        }
        if (fileOnlyDisabledRedeploy) {
          if (spec.runtimeActionComponent == "dns") {
            val stageResult = rootExecutor.runScript(
              "sh /data/local/pixel-stack/bin/pixel-dns-start.sh --stage-only",
              timeout = Duration.parse("30s")
            )
            if (!stageResult.ok) {
              return@runCatching FacadeOperationResult(
                success = false,
                message = "[runtime_stage_failed] DNS runtime staging failed while the component remained disabled: ${abbreviateForError(stageResult.stderr)}",
                healthSnapshot = preMutation
              )
            }
          }
          supervisor.stopComponent(spec.runtimeActionComponent)
        } else {
          when (spec.runtimeAction) {
            "restart_component" -> supervisor.restart(spec.runtimeActionComponent)
            "sync_ddns" -> supervisor.syncDdnsNow()
            else -> error("Unsupported redeploy runtime action: ${spec.runtimeAction}")
          }
        }

        if (fastTicketRedeploy) {
          val readiness = waitForFastTicketScreenRedeployReadiness()
          if (readiness.success) {
            pruneRedeployReleases(config, spec)
          }
          return@runCatching readiness
        }

        if (fileOnlyDisabledRedeploy) {
          val confirmation = runtimeInstaller.confirmComponentRelease(config, normalized)
          check(confirmation.success) { confirmation.message }
          recoverAccessFailure = null
          pruneRedeployReleases(config, spec)
          return@runCatching FacadeOperationResult(
            success = true,
            message = buildRedeployMessage(spec, gateHealthy = true, regressedNeighbors = emptyList())
          )
        }

        val postDeployEvaluation = waitForRedeployHealth(
          spec = spec,
          preMutation = preMutation,
          policy = redeployPolicy,
          disabledHealthGates = disabledHealthGates
        )
        val gateHealthy = postDeployEvaluation.gateHealthy
        val regressedNeighbors = postDeployEvaluation.regressedNeighbors
        if (postDeployEvaluation.success) {
          val confirmation = runtimeInstaller.confirmComponentRelease(config, normalized)
          check(confirmation.success) { confirmation.message }
          recoverAccessFailure = null
          pruneRedeployReleases(config, spec)
          return@runCatching FacadeOperationResult(
            success = true,
            message = buildRedeployMessage(spec, gateHealthy = true, regressedNeighbors = emptyList()),
            healthSnapshot = postDeployEvaluation.healthSnapshot
          )
        }

        if (spec.rollbackStrategy == RollbackStrategy.PREVIOUS_CURRENT_RELEASE && installRollbackMetadata != null) {
          val rollbackOutcome = rollbackFailedRedeploy(
            spec = spec,
            config = config,
            rollbackMetadata = installRollbackMetadata,
            policy = redeployPolicy,
            disabledHealthGates = disabledHealthGates
          )
          recoverAccessFailure = null
          val rollbackCode = rollbackFailureCode(gateHealthy, regressedNeighbors, postDeployEvaluation.stabilityWindowSatisfied)
          val rollbackMessage =
            if (rollbackOutcome.success) {
              "[$rollbackCode] Redeploy failed for ${spec.requestedComponent}; previous release restored (${rollbackOutcome.releaseId}). ${buildPostDeployIssues(gateHealthy, regressedNeighbors, postDeployEvaluation.stabilityWindowSatisfied)}"
            } else {
              "[$rollbackCode] Redeploy failed for ${spec.requestedComponent}; rollback failed. ${buildPostDeployIssues(gateHealthy, regressedNeighbors, postDeployEvaluation.stabilityWindowSatisfied)}; rollback_detail=${rollbackOutcome.message}"
            }
          return@runCatching FacadeOperationResult(
            success = false,
            message = rollbackMessage,
            healthSnapshot = rollbackOutcome.healthSnapshot ?: postDeployEvaluation.healthSnapshot
          )
        }

        FacadeOperationResult(
          success = false,
          message = "[post_deploy_failed] Redeploy failed for ${spec.requestedComponent}: ${buildPostDeployIssues(gateHealthy, regressedNeighbors, postDeployEvaluation.stabilityWindowSatisfied)}",
          healthSnapshot = postDeployEvaluation.healthSnapshot
        )
      }.getOrElse { error ->
        if (error is CancellationException) cancelled = error
        FacadeOperationResult(
          success = false,
          message = "Redeploy exception (${error::class.java.name}): ${error.message ?: "(no message)"}"
        )
      }
      val recovery = recoverAccessFailure
      if (!result.success && recovery != null) {
        val rollback = withContext(kotlinx.coroutines.NonCancellable) { recovery() }
        result = result.copy(message = "${result.message}; access recovery: ${rollback.message}", healthSnapshot = rollback.healthSnapshot ?: result.healthSnapshot)
      }
    } finally {
      withContext(kotlinx.coroutines.NonCancellable) {
        if (releaseMutationLock()) supervisor.pauseRecovery(normalized, false)
        else result = result.copy(success = false, message = "${result.message}; mutation lock release failed; recovery remains paused")
      }
    }
    cancelled?.let { throw it }
    currentCoroutineContext().ensureActive()
    return result
  }

  suspend fun runCleanup(
    trigger: CleanupTrigger = CleanupTrigger.MANUAL,
    dryRun: Boolean = false
  ): FacadeOperationResult {
    requireRootAccess(operation = "cleanup")?.let { return it }
    if (!tryAcquireMutationLock(owner = "cleanup", recoverStale = !dryRun)) {
      return cleanupSupport.buildSkippedResult(
        trigger = trigger,
        dryRun = dryRun,
        reason = "another runtime mutation is already active"
      )
    }
    return try {
      cleanupSupport.run(trigger = trigger, dryRun = dryRun)
    } finally {
      withContext(kotlinx.coroutines.NonCancellable) { releaseMutationLock() }
    }
  }

  suspend fun runFrequentMaintenance(): FacadeOperationResult {
    requireRootAccess(operation = "frequent_maintenance")?.let { return it }
    if (!tryAcquireMutationLock(owner = "frequent_maintenance")) {
      return cleanupSupport.buildFrequentMaintenanceDeferredResult(
        reason = "another runtime mutation is active"
      )
    }
    return try {
      cleanupSupport.runFrequentMaintenance()
    } finally {
      releaseMutationLock()
    }
  }

  suspend fun healthComponent(component: String): FacadeOperationResult {
    val normalized = normalizeComponent(component)
      ?: return FacadeOperationResult(false, "Unknown component: $component")
    if ((normalized == "ssh" || normalized == "vpn") && runtimeInstaller.hasPendingComponentRelease(stackStore.loadConfigOrDefault(), normalized)) {
      return FacadeOperationResult(false, "Access release is pending lifecycle reconciliation", supervisor.runHealthCheck(HealthScope.FULL))
    }
    val snapshot =
      waitForStabilizedHealth(
        scope = HealthScope.FULL,
        deadlineMillis = HEALTHCHECK_WAIT_MILLIS,
        retryMillis = HEALTHCHECK_RETRY_MILLIS
      ) { candidate -> componentHealthy(candidate, normalized) }
    val healthy = componentHealthy(snapshot, normalized)
    persistHealthSnapshot(snapshot)
    return FacadeOperationResult(
      success = healthy,
      message = "Health check complete for $normalized",
      healthSnapshot = snapshot
    )
  }

  suspend fun writeActionResult(pixelRunId: String, action: String, component: String, result: FacadeOperationResult) {
    val normalizedRunId = pixelRunId.trim()
    val normalizedAction = action.trim().lowercase()
    val normalizedComponent = component.trim().lowercase()
    if (!safeActionResultToken(normalizedRunId) ||
      !safeActionResultToken(normalizedAction) ||
      (normalizedComponent.isNotBlank() && !safeActionResultToken(normalizedComponent))
    ) {
      return
    }

    val payload = OrchestratorActionResult(
      pixelRunId = normalizedRunId,
      action = normalizedAction,
      component = normalizedComponent,
      success = result.success,
      message = result.message,
      outputPath = result.outputPath,
      healthSnapshot = result.healthSnapshot,
      recordedAt = Instant.now().toString(),
      releaseProvenance = OrchestratorReleaseProvenance.current(assetProvider)
    )
    val encoded = Base64.getEncoder().encodeToString(
      json.encodeToString(OrchestratorActionResult.serializer(), payload).toByteArray(Charsets.UTF_8)
    )
    val targetPath = actionResultPath(normalizedRunId, normalizedAction, normalizedComponent)
    val script = buildString {
      appendLine("set -eu")
      appendLine("target=${singleQuote(targetPath)}")
      appendLine("target_dir=${singleQuote(StackPaths.ACTION_RESULTS)}")
      appendLine("tmp=\"${'$'}{target}.tmp\"")
      appendLine("mkdir -p \"${'$'}{target_dir}\"")
      appendLine("printf '%s' ${singleQuote(encoded)} | base64 -d > \"${'$'}{tmp}\"")
      appendLine("chmod 600 \"${'$'}{tmp}\"")
      appendLine("mv \"${'$'}{tmp}\" \"${'$'}{target}\"")
    }
    val writeResult = rootExecutor.runScript(script)
    if (!writeResult.ok) {
      Log.w(
        "OrchestratorFacade",
        "action_result_write_failed path=$targetPath stderr=${abbreviateForError(writeResult.stderr)} stdout=${abbreviateForError(writeResult.stdout)}"
      )
    }
  }

  suspend fun consumeActionResult(
    pixelRunId: String,
    action: String,
    component: String = ""
  ): FacadeOperationResult? {
    val normalizedRunId = pixelRunId.trim()
    val normalizedAction = action.trim().lowercase()
    val normalizedComponent = component.trim().lowercase()
    if (!safeActionResultToken(normalizedRunId) ||
      !safeActionResultToken(normalizedAction) ||
      (normalizedComponent.isNotBlank() && !safeActionResultToken(normalizedComponent))
    ) {
      return null
    }
    val path = actionResultPath(normalizedRunId, normalizedAction, normalizedComponent)
    val readResult = rootExecutor.run("cat ${singleQuote(path)} 2>/dev/null || true")
    if (!readResult.ok || readResult.stdout.isBlank()) return null
    val payload = runCatching {
      json.decodeFromString<OrchestratorActionResult>(readResult.stdout)
    }.getOrNull() ?: return null
    if (payload.pixelRunId != normalizedRunId ||
      payload.action != normalizedAction ||
      payload.component != normalizedComponent
    ) {
      return null
    }
    val deleteResult = rootExecutor.run("rm -f ${singleQuote(path)}")
    if (!deleteResult.ok) {
      Log.w("OrchestratorFacade", "action_result_consume_delete_failed")
    }
    return FacadeOperationResult(
      success = payload.success,
      message = payload.message,
      healthSnapshot = payload.healthSnapshot,
      outputPath = payload.outputPath
    )
  }

  suspend fun runHealthCheck(scope: HealthScope): FacadeOperationResult {
    val config = stackStore.loadConfigOrDefault()
    if (listOf("ssh", "vpn").any { runtimeInstaller.hasPendingComponentRelease(config, it) }) {
      return FacadeOperationResult(false, "Access release is pending lifecycle reconciliation", supervisor.runHealthCheck(scope))
    }
    supervisor.resumeSupervision()
    val snapshot =
      waitForStabilizedHealth(
        scope = scope,
        deadlineMillis = HEALTHCHECK_WAIT_MILLIS,
        retryMillis = HEALTHCHECK_RETRY_MILLIS
      ) { candidate -> candidate.deployHealthy }
    val healthy = snapshot.deployHealthy
    persistHealthSnapshot(snapshot)
    return FacadeOperationResult(
      success = healthy,
      message = if (healthy) {
        "Health check complete: required deployment scope is healthy"
      } else {
        "Health check complete: required deployment scope is unhealthy"
      },
      healthSnapshot = snapshot
    )
  }

  suspend fun loadLastHealthSnapshot(): HealthSnapshot? = withContext(Dispatchers.IO) {
    stackStore.loadStateOrDefault().lastHealthSnapshot
      .takeIf { it.generatedEpochSeconds > 0L }
  }

  private suspend fun persistHealthSnapshot(snapshot: HealthSnapshot) = withContext(Dispatchers.IO) {
    val state = stackStore.loadStateOrDefault()
    if (snapshot.generatedEpochSeconds >= state.lastHealthSnapshot.generatedEpochSeconds) {
      stackStore.saveState(state.copy(lastHealthSnapshot = snapshot))
    }
  }

  private fun componentSupportsRuntimeInputs(component: String): Boolean {
    return component in setOf(
      "ssh",
      "vpn",
      "ticket_screen"
    )
  }

  private fun componentEnabledInConfig(config: StackConfigV1, component: String): Boolean {
    val moduleEnabled = config.modules[component]?.enabled ?: true
    return when (component) {
      "vpn" -> moduleEnabled && config.vpn.enabled
      else -> moduleEnabled
    }
  }

  private fun componentHealthy(snapshot: HealthSnapshot, component: String): Boolean {
    return snapshot.moduleHealth[component]?.healthy ?: when (component) {
      "ssh" -> snapshot.sshHealthy
      "vpn" -> snapshot.vpnHealthy
      "cpu_frequency" -> snapshot.moduleHealth["cpu_frequency"]?.healthy ?: false
      "management" -> snapshot.managementHealthy
      "ticket_screen" -> snapshot.moduleHealth["ticket_screen"]?.healthy ?: false
      else -> false
    }
  }

  private fun componentReadyForRedeploy(
    snapshot: HealthSnapshot,
    component: String,
    disabledHealthGates: Set<String>
  ): Boolean {
    return componentHealthy(snapshot, component) ||
      (component in disabledHealthGates && snapshot.moduleHealth[component]?.status == "disabled")
  }

  private suspend fun waitForStabilizedHealth(
    scope: HealthScope,
    deadlineMillis: Long,
    retryMillis: Long,
    gate: (HealthSnapshot) -> Boolean
  ): HealthSnapshot {
    val deadline = System.currentTimeMillis() + deadlineMillis
    var health = supervisor.runHealthCheck(scope)
    while (!gate(health) && System.currentTimeMillis() < deadline) {
      val remainingSeconds = ((deadline - System.currentTimeMillis()) / 1000L).coerceAtLeast(0L)
      logStep(
        "health: pending root=${health.rootGranted} dns=${health.dnsHealthy} ssh=${health.sshHealthy} " +
          "vpn=${health.vpnHealthy} management=${health.managementHealthy} train=${health.trainBotHealthy} satiksme=${health.satiksmeBotHealthy} notifier=${health.siteNotifierHealthy} subscription=${health.subscriptionBotHealthy} " +
          "remote=${health.remoteHealthy} remaining=${remainingSeconds}s"
      )
      delay(retryMillis)
      health = supervisor.runHealthCheck(scope)
    }
    return health
  }

  private suspend fun waitForRedeployHealth(
    spec: RedeploySpec,
    preMutation: HealthSnapshot,
    policy: RedeployPolicy,
    disabledHealthGates: Set<String>
  ): PostDeployEvaluation {
    val deadline = System.currentTimeMillis() + policy.healthWaitMillis
    val watchedNeighbors = healthyNeighborsOutsideTarget(preMutation, spec.targetComponents)
    var health = supervisor.runHealthCheck(HealthScope.FULL)
    var targetHealthySince: Long? = null
    val regressedNeighborSince = mutableMapOf<String, Long>()

    while (true) {
      val now = System.currentTimeMillis()
      val gateHealthy = spec.healthGateComponents.all { gateComponent ->
        componentReadyForRedeploy(health, gateComponent, disabledHealthGates)
      }
      val currentRegressedNeighbors = watchedNeighbors.filter { neighbor -> !componentHealthy(health, neighbor) }

      if (!gateHealthy) {
        targetHealthySince = null
        regressedNeighborSince.clear()
      } else {
        if (targetHealthySince == null) {
          targetHealthySince = now
        }
        regressedNeighborSince.keys.toList()
          .filter { neighbor -> neighbor !in currentRegressedNeighbors }
          .forEach(regressedNeighborSince::remove)
        currentRegressedNeighbors.forEach { neighbor ->
          regressedNeighborSince.putIfAbsent(neighbor, now)
        }
        val persistentRegressedNeighbors =
          currentRegressedNeighbors.filter { neighbor ->
            now - (regressedNeighborSince[neighbor] ?: now) >= policy.neighborGraceMillis
          }
        val healthySince = targetHealthySince ?: now
        val stabilityWindowSatisfied =
          currentRegressedNeighbors.isEmpty() &&
            now - healthySince >= policy.neighborGraceMillis
        if (persistentRegressedNeighbors.isNotEmpty()) {
          return PostDeployEvaluation(
            success = false,
            gateHealthy = true,
            regressedNeighbors = persistentRegressedNeighbors,
            stabilityWindowSatisfied = true,
            healthSnapshot = health
          )
        }
        if (stabilityWindowSatisfied) {
          return PostDeployEvaluation(
            success = true,
            gateHealthy = true,
            regressedNeighbors = emptyList(),
            stabilityWindowSatisfied = true,
            healthSnapshot = health
          )
        }
      }

      if (now >= deadline) {
        return PostDeployEvaluation(
          success = false,
          gateHealthy = gateHealthy,
          regressedNeighbors = currentRegressedNeighbors,
          stabilityWindowSatisfied = false,
          healthSnapshot = health
        )
      }

      val remainingSeconds = ((deadline - now) / 1000L).coerceAtLeast(0L)
      logStep(
        "redeploy: pending component=${spec.requestedComponent} gateHealthy=$gateHealthy " +
          "regressedNeighbors=${currentRegressedNeighbors.joinToString(",").ifBlank { "none" }} remaining=${remainingSeconds}s"
      )
      delay(policy.healthRetryMillis)
      health = supervisor.runHealthCheck(HealthScope.FULL)
    }
  }

  private fun healthyNeighborsOutsideTarget(
    preMutation: HealthSnapshot,
    targetComponents: Set<String>
  ): List<String> {
    return SUPPORTED_COMPONENTS
      .filter { it !in targetComponents }
      .filter { neighbor -> componentHealthy(preMutation, neighbor) }
  }

  private fun resolveRedeployPolicy(config: StackConfigV1): RedeployPolicy {
    return RedeployPolicy(
      healthWaitMillis = config.redeploy.healthWaitSeconds.coerceAtLeast(1).toLong() * 1000L,
      healthRetryMillis = config.redeploy.healthRetrySeconds.coerceAtLeast(1).toLong() * 1000L,
      neighborGraceMillis = config.redeploy.neighborGraceSeconds.coerceAtLeast(0).toLong() * 1000L
    )
  }

  /**
   * The inner Ticket iteration lane proves only the mutated local service. It deliberately keeps
   * the mutation lock, config write, runtime-asset sync and restart above, but avoids serial
   * public/network health probes for unrelated components. Standard and full redeploys continue
   * through the shared cross-component stability policy below.
   */
  private suspend fun waitForFastTicketScreenRedeployReadiness(): FacadeOperationResult {
    val deadline = System.currentTimeMillis() + FAST_TICKET_REDEPLOY_HEALTH_WAIT_MILLIS
    val command = "sh ${singleQuote("${StackPaths.BIN}/pixel-ticket-health.sh")}"
    var lastExitCode = -1
    while (System.currentTimeMillis() < deadline) {
      val probe = rootExecutor.run(command, timeout = Duration.parse("3s"))
      lastExitCode = probe.exitCode
      if (probe.ok) {
        return FacadeOperationResult(
          success = true,
          message = "Fast Ticket redeploy complete: local ticket health is ready"
        )
      }
      delay(FAST_TICKET_REDEPLOY_HEALTH_RETRY_MILLIS)
    }
    return FacadeOperationResult(
      success = false,
      message = "[ticket_fast_health_timeout] Ticket local health did not become ready within " +
        "${FAST_TICKET_REDEPLOY_HEALTH_WAIT_MILLIS / 1_000L}s (last_exit=$lastExitCode); " +
        "rerun the standard or full deploy lane after resolving local health"
    )
  }

  private suspend fun waitForMutatedComponentHealth(action: String, component: String): FacadeOperationResult {
    val snapshot =
      waitForStabilizedHealth(
        scope = HealthScope.FULL,
        deadlineMillis = HEALTHCHECK_WAIT_MILLIS,
        retryMillis = HEALTHCHECK_RETRY_MILLIS
      ) { candidate -> componentHealthy(candidate, component) }
    val healthy = componentHealthy(snapshot, component)
    return FacadeOperationResult(
      success = healthy,
      message =
        if (healthy) {
          "Component $component healthy after $action"
        } else {
          "Component $component failed health gate after $action"
        },
      healthSnapshot = snapshot
    )
  }

  private suspend fun stopAndQuiesceComponent(spec: RedeploySpec): StopAndQuiesceOutcome {
    supervisor.stopComponent(spec.stopComponent)
    val initial = waitForComponentQuiescence(spec)
    if (initial.quiescent) {
      return StopAndQuiesceOutcome(success = true)
    }
    if (spec.retryBudget <= 0 || spec.staleCleanupCommand.isBlank()) {
      return StopAndQuiesceOutcome(
        success = false,
        failureCode = "stop_timeout",
        detail = initial.detail
      )
    }

    val cleanupResult = rootExecutor.run(spec.staleCleanupCommand, timeout = Duration.parse("45s"))
    val retryProbe = waitForComponentQuiescence(spec)
    if (retryProbe.quiescent) {
      return StopAndQuiesceOutcome(success = true, cleanupAttempted = true)
    }
    if (!cleanupResult.ok) {
      return StopAndQuiesceOutcome(
        success = false,
        failureCode = "cleanup_retry_failed",
        detail = "cleanup_hook_failed stderr=${abbreviateForError(cleanupResult.stderr)} stdout=${abbreviateForError(cleanupResult.stdout)}",
        cleanupAttempted = true
      )
    }
    return StopAndQuiesceOutcome(
      success = false,
      failureCode = "cleanup_retry_failed",
      detail = retryProbe.detail,
      cleanupAttempted = true
    )
  }

  private suspend fun waitForComponentQuiescence(spec: RedeploySpec): QuiescenceProbe {
    if (!spec.requiresQuiescentInstall || spec.quiescenceProbeScript.isBlank()) {
      return QuiescenceProbe(quiescent = true, detail = "quiescence_not_required")
    }
    val deadline = System.currentTimeMillis() + QUIESCENCE_WAIT_MILLIS
    var probe = probeComponentQuiescence(spec)
    while (!probe.quiescent && System.currentTimeMillis() < deadline) {
      delay(QUIESCENCE_RETRY_MILLIS)
      probe = probeComponentQuiescence(spec)
    }
    return probe
  }

  private suspend fun probeComponentQuiescence(spec: RedeploySpec): QuiescenceProbe {
    if (spec.quiescenceProbeScript.isBlank()) {
      return QuiescenceProbe(quiescent = true, detail = "quiescence_not_required")
    }
    val result = rootExecutor.runScript(spec.quiescenceProbeScript, timeout = Duration.parse("15s"))
    if (!result.ok) {
      return QuiescenceProbe(
        quiescent = false,
        detail = "probe_failed stderr=${abbreviateForError(result.stderr)} stdout=${abbreviateForError(result.stdout)}"
      )
    }
    val detail = result.stdout.trim().ifBlank { "QUIESCENT" }
    return QuiescenceProbe(quiescent = detail == "QUIESCENT", detail = detail)
  }

  private fun buildQuiescenceFailureMessage(spec: RedeploySpec, outcome: StopAndQuiesceOutcome): String {
    val detail = outcome.detail.ifBlank { "component still running after stop" }
    return "[${outcome.failureCode}] Redeploy failed for ${spec.requestedComponent}: $detail"
  }

  private suspend fun reconcileAbandonedAccess(config: StackConfigV1): FacadeOperationResult? {
    val pending = listOf("ssh", "vpn").filter { runtimeInstaller.hasPendingComponentRelease(config, it) }
    if (pending.isEmpty()) return null
    if (!tryAcquireMutationLock("access_recovery")) return FacadeOperationResult(false, "Access update is still owned by another operation")
    var failure: FacadeOperationResult? = null
    try {
      for (component in pending) {
        supervisor.pauseRecovery(component, true)
        supervisor.stopComponent(component)
        val recovered = runtimeInstaller.recoverAbandonedComponentRelease(config, component)
        check(recovered.success) { recovered.message }
        if (componentEnabledInConfig(config, component)) supervisor.startComponent(component)
      }
      val health = waitForStabilizedHealth(HealthScope.FULL, HEALTHCHECK_WAIT_MILLIS, HEALTHCHECK_RETRY_MILLIS) { snapshot ->
        pending.all { !componentEnabledInConfig(config, it) || componentHealthy(snapshot, it) }
      }
      check(pending.all { !componentEnabledInConfig(config, it) || componentHealthy(health, it) }) { "Restored access did not become ready" }
    } catch (error: Exception) {
      if (error is CancellationException) throw error
      failure = FacadeOperationResult(false, "Abandoned access recovery failed: ${error.message}")
    } finally {
      withContext(kotlinx.coroutines.NonCancellable) {
        if (releaseMutationLock()) pending.forEach { supervisor.pauseRecovery(it, false) }
        else failure = FacadeOperationResult(false, "Access recovery lock release failed; recovery remains paused")
      }
    }
    currentCoroutineContext().ensureActive()
    return failure
  }

  private suspend fun rollbackFailedRedeploy(
    spec: RedeploySpec,
    config: StackConfigV1,
    rollbackMetadata: ReleaseRollbackMetadata?,
    policy: RedeployPolicy,
    disabledHealthGates: Set<String>
  ): RollbackOutcome {
    if (spec.requiresQuiescentInstall) {
      val quiescence = stopAndQuiesceComponent(spec)
      if (!quiescence.success) {
        return RollbackOutcome(
          success = false,
          releaseId = rollbackMetadata?.releaseId ?: "previous access generation",
          message = "rollback stop failed: ${quiescence.detail}"
        )
      }
    }

    val access = spec.requestedComponent == "ssh" || spec.requestedComponent == "vpn"
    val pendingAccess = access && runtimeInstaller.hasPendingComponentRelease(config, spec.requestedComponent)
    if (pendingAccess) {
      try { supervisor.stopComponent(spec.runtimeActionComponent) } catch (error: Exception) {
        return RollbackOutcome(false, "previous access generation", "rollback stop failed: ${error.message}")
      }
    }
    val rollbackResult = runtimeInstaller.rollbackComponentRelease(
      config = config,
      component = spec.rollbackComponent,
      rollbackMetadata = rollbackMetadata
    )
    if (!rollbackResult.success) {
      return RollbackOutcome(
        success = false,
        releaseId = rollbackMetadata?.releaseId ?: "previous access generation",
        message = rollbackResult.message
      )
    }

    if (access && !pendingAccess) return RollbackOutcome(true, "unchanged", "No unconfirmed access activation required rollback")
    supervisor.startComponent(spec.runtimeActionComponent)
    val rollbackHealth =
      waitForStabilizedHealth(
        scope = HealthScope.FULL,
        deadlineMillis = policy.healthWaitMillis,
        retryMillis = policy.healthRetryMillis
      ) { snapshot ->
        spec.healthGateComponents.all { gateComponent ->
          componentReadyForRedeploy(snapshot, gateComponent, disabledHealthGates)
        }
      }
    val rollbackHealthy = spec.healthGateComponents.all { gateComponent ->
      componentReadyForRedeploy(rollbackHealth, gateComponent, disabledHealthGates)
    }
    return RollbackOutcome(
      success = rollbackHealthy,
      releaseId = rollbackMetadata?.previousTargetPath?.substringAfterLast('/')?.ifBlank { rollbackMetadata.releaseId } ?: "previous access generation",
      message =
        if (rollbackHealthy) {
          "previous release restored"
        } else {
          "rollback restored previous target but health gate still failed"
        },
      healthSnapshot = rollbackHealth
    )
  }

  private suspend fun pruneRedeployReleases(config: StackConfigV1, spec: RedeploySpec) {
    val releaseComponent = spec.releaseInstallComponent ?: return
    val pruneResult = runtimeInstaller.pruneComponentReleases(config, releaseComponent, keepReleases = 3)
    if (!pruneResult.success) {
      logStep("redeploy: prune warning component=$releaseComponent detail=${pruneResult.message}")
    }
  }

  private fun rollbackFailureCode(
    gateHealthy: Boolean,
    regressedNeighbors: List<String>,
    stabilityWindowSatisfied: Boolean
  ): String {
    return when {
      !gateHealthy && regressedNeighbors.isNotEmpty() -> "post_deploy_failed_rolled_back"
      !gateHealthy -> "health_gate_failed_rolled_back"
      !stabilityWindowSatisfied && regressedNeighbors.isEmpty() -> "stabilization_window_failed_rolled_back"
      else -> "neighbor_regression_rolled_back"
    }
  }

  private fun buildPostDeployIssues(
    gateHealthy: Boolean,
    regressedNeighbors: List<String>,
    stabilityWindowSatisfied: Boolean
  ): String {
    val issues = buildList {
      if (!gateHealthy) {
        add("health gate failed")
      }
      if (gateHealthy && !stabilityWindowSatisfied) {
        add("stabilization window incomplete")
      }
      if (regressedNeighbors.isNotEmpty()) {
        add("healthy neighbors regressed: ${regressedNeighbors.joinToString(", ")}")
      }
    }
    return issues.joinToString("; ").ifBlank { "unknown post-deploy failure" }
  }

  suspend fun syncDdnsNow(): FacadeOperationResult {
    requireRootAccess(operation = "sync_ddns")?.let { return it }
    supervisor.syncDdnsNow()
    return FacadeOperationResult(true, "DDNS sync requested")
  }

  suspend fun exportSupportBundle(includeSecrets: Boolean): FacadeOperationResult {
    val config = stackStore.loadConfigOrDefault()
    val state = stackStore.loadStateOrDefault().copy(
      lastHealthSnapshot = healthChecker.check(config)
    )
    stackStore.saveState(state)

    val exported = supportBundleExporter.export(
      config = config,
      state = state,
      includeSecrets = includeSecrets
    )

    return FacadeOperationResult(
      success = true,
      message = "Support bundle exported",
      healthSnapshot = state.lastHealthSnapshot,
      outputPath = exported.absolutePath
    )
  }

  private suspend fun loadExternalConfig(): StackConfigV1 {
    val command = "if [ -f '${StackConfigPath.FILE}' ]; then cat '${StackConfigPath.FILE}'; fi"
    val result = rootExecutor.run(command)
    if (!result.ok) {
      error("Failed to read orchestrator config at ${StackConfigPath.FILE}: ${result.stderr}")
    }

    val raw = result.stdout.trim()
    if (raw.isBlank()) {
      error("Missing orchestrator config file: ${StackConfigPath.FILE}")
    }

    return runCatching {
      val migratedRaw = LegacyConfigCompat.migrateConfigJson(raw, json)
      json.decodeFromString<StackConfigV1>(migratedRaw)
    }.getOrElse { parseError ->
      error("Invalid orchestrator config JSON at ${StackConfigPath.FILE}: ${parseError.message}")
    }
  }

  private suspend fun loadArtifactManifest(): ArtifactManifest {
    val command = "if [ -f '${RuntimeManifestPath.FILE}' ]; then cat '${RuntimeManifestPath.FILE}'; fi"
    val result = rootExecutor.run(command)
    if (!result.ok) {
      error("Failed to read runtime manifest at ${RuntimeManifestPath.FILE}: ${result.stderr}")
    }

    val raw = result.stdout.trim()
    if (raw.isBlank()) {
      error(
        "Missing runtime manifest at ${RuntimeManifestPath.FILE}. " +
          "Stage artifacts first with deploy_orchestrator_apk.sh --runtime-bundle-dir."
      )
    }

    val manifest = runCatching {
      json.decodeFromString<ArtifactManifest>(raw)
    }.getOrElse { parseError ->
      error("Invalid runtime manifest JSON at ${RuntimeManifestPath.FILE}: ${parseError.message}")
    }

    validateManifest(manifest)
    return manifest
  }

  private suspend fun loadComponentReleaseManifest(component: String): ComponentReleaseManifest {
    val manifestPath = ComponentReleasePath.fileFor(component)
    val command = "if [ -f '${manifestPath}' ]; then cat '${manifestPath}'; fi"
    val result = rootExecutor.run(command)
    if (!result.ok) {
      error("Failed to read component release manifest at $manifestPath: ${result.stderr}")
    }

    val raw = result.stdout.trim()
    if (raw.isBlank()) {
      error(
        "Missing component release manifest at $manifestPath. " +
          "Stage a release first with deploy_orchestrator_apk.sh --component-release-dir."
      )
    }

    val manifest = runCatching {
      json.decodeFromString<ComponentReleaseManifest>(raw)
    }.getOrElse { parseError ->
      error("Invalid component release manifest JSON at $manifestPath: ${parseError.message}")
    }

    validateComponentReleaseManifest(component, manifest)
    return manifest
  }

  private fun validateManifest(manifest: ArtifactManifest) {
    lv.jolkins.pixelorchestrator.runtimeinstaller.ArtifactAdmission.validateBootstrap(
      manifest, REQUIRED_BOOTSTRAP_ARTIFACT_IDS, OPTIONAL_BOOTSTRAP_ARTIFACT_IDS, REQUIRED_SIGNATURE_SCHEMA
    )
  }

  private fun validateComponentReleaseManifest(component: String, manifest: ComponentReleaseManifest) {
    lv.jolkins.pixelorchestrator.runtimeinstaller.ArtifactAdmission.validateComponent(component, manifest, true)
  }

  private suspend fun writeRuntimeEnvFiles(config: StackConfigV1) {
    writeSshRuntimeInputs(config)
    writeVpnRuntimeInputs(config)
    writeTicketScreenRuntimeInputs()
  }

  private suspend fun writeTargetRuntimeInputs(config: StackConfigV1, component: String) {
    when (component) {
      "ssh" -> writeSshRuntimeInputs(config)
      "vpn" -> writeVpnRuntimeInputs(config)
      "ticket_screen" -> writeTicketScreenRuntimeInputs()
      else -> error("Unsupported target runtime input component: $component")
    }
  }

  private suspend fun writeSshRuntimeInputs(config: StackConfigV1) {
    validateTailnetManagementConfig(config)
    val sshAuthMode = when (config.ssh.authMode.trim().lowercase()) {
      "key_only", "password_only", "key_password" -> config.ssh.authMode.trim().lowercase()
      else -> "key_password"
    }
    val sshAllowPassword = when (sshAuthMode) {
      "key_only" -> false
      "password_only" -> true
      else -> config.ssh.passwordAuthEnabled
    }
    val sshAllowKey = sshAuthMode != "password_only"
    val script = buildString {
      appendLine("set -eu")
      appendLine("src_auth=${singleQuote(config.ssh.authorizedKeysSourceFile)}")
      appendLine("src_hash=${singleQuote(config.ssh.passwordHashSourceFile)}")
      appendLine("dst_auth=${singleQuote("${StackPaths.SSH}/home/example/.ssh/authorized_keys")}")
      appendLine("dst_passwd=${singleQuote("${StackPaths.SSH}/etc/passwd")}")
      appendLine("legacy_dst_auth='/data/adb/pixel-stack/ssh/home/example/.ssh/authorized_keys'")
      appendLine("legacy_dst_passwd='/data/adb/pixel-stack/ssh/etc/passwd'")
      appendLine("ssh_auth_mode=${singleQuote(sshAuthMode)}")
      appendLine("ssh_key_required=${if (sshAllowKey) "1" else "0"}")
      appendLine("mkdir -p /data/local/pixel-stack/ssh/conf /data/adb/pixel-stack/ssh/conf ${singleQuote("${StackPaths.SSH}/home/example/.ssh")} ${singleQuote("${StackPaths.SSH}/etc")} /data/adb/pixel-stack/ssh/home/example/.ssh /data/adb/pixel-stack/ssh/etc")
      appendLine("cat > /data/local/pixel-stack/ssh/conf/dropbear.env <<'EOF_SSH'")
      appendLine("SSH_PORT=${config.ssh.port}")
      appendLine("SSH_BIND_ADDRESS=${config.ssh.bindAddress}")
      appendLine("SSH_AUTH_MODE=${sshAuthMode}")
      appendLine("SSH_PASSWORD_AUTH=${if (sshAllowPassword) 1 else 0}")
      appendLine("SSH_ALLOW_KEY_AUTH=${if (sshAllowKey) 1 else 0}")
      appendLine("SSH_KEEPALIVE_SEC=${config.ssh.keepAliveSeconds}")
      appendLine("SSH_IDLE_TIMEOUT_SEC=${config.ssh.idleTimeoutSeconds}")
      appendLine("SSH_RECV_WINDOW_BYTES=${config.ssh.receiveWindowBytes}")
      appendLine("SSH_WIFI_FORCE_LOW_LATENCY=${if (config.ssh.wifiForceLowLatencyMode) 1 else 0}")
      appendLine("SSH_WIFI_FORCE_HIPERF=${if (config.ssh.wifiForceHiPerfMode) 1 else 0}")
      appendLine("SERVICE_MAX_RAPID_RESTARTS=${config.ssh.maxRapidRestarts}")
      appendLine("SERVICE_RAPID_WINDOW_SEC=${config.ssh.rapidWindowSeconds}")
      appendLine("SERVICE_BACKOFF_INITIAL_SEC=${config.ssh.backoffInitialSeconds}")
      appendLine("SERVICE_BACKOFF_MAX_SEC=${config.ssh.backoffMaxSeconds}")
      appendLine("EOF_SSH")
      appendLine("chmod 600 /data/local/pixel-stack/ssh/conf/dropbear.env")
      appendLine("cp /data/local/pixel-stack/ssh/conf/dropbear.env /data/adb/pixel-stack/ssh/conf/dropbear.env")
      appendLine("chmod 600 /data/adb/pixel-stack/ssh/conf/dropbear.env")
      appendLine("if [ \"\$ssh_key_required\" = \"1\" ] && [ ! -f \"\$src_auth\" ]; then")
      appendLine("  echo \"missing SSH authorized_keys source: \$src_auth\" >&2")
      appendLine("  exit 13")
      appendLine("fi")
      appendLine("if [ ! -f \"\$src_hash\" ]; then")
      appendLine("  echo \"missing SSH password hash source: \$src_hash\" >&2")
      appendLine("  exit 14")
      appendLine("fi")
      appendLine("if [ \"\$ssh_key_required\" = \"1\" ]; then")
      appendLine("  cp \"\$src_auth\" \"\$dst_auth\"")
      appendLine("  cp \"\$src_auth\" \"\$legacy_dst_auth\"")
      appendLine("  chmod 0600 \"\$dst_auth\"")
      appendLine("  chmod 0600 \"\$legacy_dst_auth\"")
      appendLine("else")
      appendLine("  : > \"\$dst_auth\"")
      appendLine("  : > \"\$legacy_dst_auth\"")
      appendLine("  chmod 0600 \"\$dst_auth\"")
      appendLine("  chmod 0600 \"\$legacy_dst_auth\"")
      appendLine("fi")
      appendLine("hash_line=\"\$(sed -n '/[^[:space:]]/ { s/^[[:space:]]*//; s/[[:space:]]*\$//; p; q; }' \"\$src_hash\")\"")
      appendLine("if [ -z \"\$hash_line\" ]; then")
      appendLine("  echo \"empty SSH password hash source: \$src_hash\" >&2")
      appendLine("  exit 15")
      appendLine("fi")
      appendLine("if printf '%s' \"\$hash_line\" | grep -Eq '^root:[^:]*:[^:]*:[^:]*:[^:]*:[^:]*:[^:]*\$'; then")
      appendLine("  passwd_line=\"\$hash_line\"")
      appendLine("elif printf '%s' \"\$hash_line\" | grep -Eq '^\\$6\\$'; then")
      appendLine("  passwd_line=\"root:\$hash_line:0:0:root:${StackPaths.SSH}/home/root:/system/bin/sh\"")
      appendLine("else")
      appendLine("  echo 'invalid SSH password hash format (expected \$6\$ hash or full passwd line)' >&2")
      appendLine("  exit 16")
      appendLine("fi")
      appendLine("printf '%s\\n' \"\$passwd_line\" > \"\$dst_passwd\"")
      appendLine("printf '%s\\n' \"\$passwd_line\" > \"\$legacy_dst_passwd\"")
      appendLine("chmod 0600 \"\$dst_passwd\"")
      appendLine("chmod 0600 \"\$legacy_dst_passwd\"")
      appendLine("if [ -f \"\$dst_passwd\" ]; then")
      appendLine("  expected_hash=\"\$(printf '%s\\n' \"\$passwd_line\" | awk -F: '\$1==\\\"root\\\"{print \$2; exit}' 2>/dev/null || true)\"")
      appendLine("  umount /system/etc/passwd >/dev/null 2>&1 || true")
      appendLine("  mount -o bind \"\$dst_passwd\" /system/etc/passwd >/dev/null 2>&1 || true")
      appendLine("  system_hash=\"\$(awk -F: '\$1==\\\"root\\\"{print \$2; exit}' /system/etc/passwd 2>/dev/null || true)\"")
      appendLine("  if [ \"\$system_hash\" != \"\$expected_hash\" ]; then")
      appendLine("    cat \"\$dst_passwd\" > /system/etc/passwd")
      appendLine("    chmod 0644 /system/etc/passwd >/dev/null 2>&1 || true")
      appendLine("  fi")
      appendLine("fi")
    }
    runRetriedRootScript("write ssh runtime inputs", script)
  }

  private suspend fun writeVpnRuntimeInputs(config: StackConfigV1) {
    validateTailnetManagementConfig(config)
    val script = buildString {
      appendLine("set -eu")
      appendLine("mkdir -p /data/local/pixel-stack/conf/vpn ${singleQuote(config.vpn.runtimeRoot)} ${singleQuote("${config.vpn.runtimeRoot}/conf")} ${singleQuote("${config.vpn.runtimeRoot}/logs")} ${singleQuote("${config.vpn.runtimeRoot}/run")} ${singleQuote("${config.vpn.runtimeRoot}/state")} ${singleQuote("${config.vpn.runtimeRoot}/bin")}")
      appendLine("cat > /data/local/pixel-stack/conf/vpn/tailscale.env <<'EOF_VPN'")
      appendLine("VPN_ENABLED=${if (config.vpn.enabled) 1 else 0}")
      appendLine("VPN_RUNTIME_ROOT=${config.vpn.runtimeRoot}")
      appendLine("VPN_AUTH_KEY_FILE=${config.vpn.authKeyFile}")
      appendLine("VPN_INTERFACE_NAME=${config.vpn.interfaceName}")
      appendLine("VPN_HOSTNAME=${config.vpn.hostname}")
      appendLine("VPN_ADVERTISE_TAGS=${config.vpn.advertiseTags}")
      appendLine("VPN_ACCEPT_ROUTES=${if (config.vpn.acceptRoutes) 1 else 0}")
      appendLine("VPN_ACCEPT_DNS=${if (config.vpn.acceptDns) 1 else 0}")
      appendLine("VPN_NATIVE_WIRELESS_DEBUG_ENABLED=${if (config.vpn.nativeWirelessDebugEnabled) 1 else 0}")
      appendLine("MANAGEMENT_REQUIRE_WIRELESS_DEBUG=${if (config.supervision.managementRequireWirelessDebug) 1 else 0}")
      appendLine("SERVICE_MAX_RAPID_RESTARTS=${config.vpn.maxRapidRestarts}")
      appendLine("SERVICE_RAPID_WINDOW_SEC=${config.vpn.rapidWindowSeconds}")
      appendLine("SERVICE_BACKOFF_INITIAL_SEC=${config.vpn.backoffInitialSeconds}")
      appendLine("SERVICE_BACKOFF_MAX_SEC=${config.vpn.backoffMaxSeconds}")
      appendLine("EOF_VPN")
      appendLine("chmod 600 /data/local/pixel-stack/conf/vpn/tailscale.env")
      appendLine("cp /data/local/pixel-stack/conf/vpn/tailscale.env ${singleQuote("${config.vpn.runtimeRoot}/conf/tailscale.env")}")
      appendLine("chmod 600 ${singleQuote("${config.vpn.runtimeRoot}/conf/tailscale.env")}")
    }
    runRetriedRootScript("write vpn runtime inputs", script)
  }

  private suspend fun writeTicketScreenRuntimeInputs() {
    val root = "/data/local/pixel-stack/apps/ticket-screen"
    val envFile = "/data/local/pixel-stack/conf/apps/ticket-screen.env"
    val runtimeEnvFile = "$root/env/ticket-screen.env"
    val script = buildString {
      appendLine("set -eu")
      appendLine("mkdir -p /data/local/pixel-stack/conf/apps ${singleQuote("$root/env")} ${singleQuote("$root/logs")} ${singleQuote("$root/run")} ${singleQuote("$root/state")}")
      appendLine("chcon u:object_r:shell_data_file:s0 ${singleQuote(root)} ${singleQuote("$root/env")} ${singleQuote("$root/logs")} ${singleQuote("$root/run")} ${singleQuote("$root/state")} /data/local/pixel-stack/conf/apps 2>/dev/null || true")
      appendLine("tmp=${singleQuote("$envFile.tmp.$$")}")
      appendLine("trap 'rm -f \"${'$'}tmp\"' EXIT HUP INT TERM")
      appendLine("cat > \"${'$'}tmp\" <<'EOF_TICKET_SCREEN_ENV'")
      appendLine("TICKET_SCREEN_PUBLIC_BASE_URL=https://example.invalid")
      appendLine("TICKET_SCREEN_PORT=9388")
      appendLine("TICKET_SCREEN_SPACETIME_DIRECT_ENABLED=1")
      appendLine("TICKET_SCREEN_SPACETIME_HOST=https://maincloud.spacetimedb.com")
      appendLine("TICKET_SCREEN_SPACETIME_DATABASE=ticket-remote-prod-v3")
      appendLine("OPERATIONAL_LOGGING_DATABASE=operational-logging-prod")
      appendLine("TICKET_SCREEN_TICKET_ID=vivi-default")
      appendLine("TICKET_SCREEN_SPACETIME_BACKEND_ID=pixel")
      appendLine("TICKET_SCREEN_SPACETIME_WORKER_ID=pixel-ticket-direct")
      appendLine("TICKET_SCREEN_SPACETIME_SERVICE_TOKEN_FILE=/data/local/pixel-stack/conf/apps/ticket-screen-spacetime-token")
      appendLine("TICKET_SCREEN_SPACETIME_POLL_MILLIS=250")
      appendLine("EOF_TICKET_SCREEN_ENV")
      appendLine("mv \"${'$'}tmp\" ${singleQuote(envFile)}")
      appendLine("chmod 600 ${singleQuote(envFile)}")
      appendLine("cp ${singleQuote(envFile)} ${singleQuote(runtimeEnvFile)}")
      appendLine("chmod 600 ${singleQuote(runtimeEnvFile)}")
      appendLine("chown 2000:2000 ${singleQuote(envFile)} ${singleQuote(runtimeEnvFile)}")
      appendLine("chcon u:object_r:shell_data_file:s0 ${singleQuote(envFile)} ${singleQuote(runtimeEnvFile)} 2>/dev/null || true")
    }
    runRetriedRootScript("write ticket_screen runtime inputs", script)
  }

  private suspend fun runRetriedRootScript(operationName: String, script: String) {
    var failureDetail = ""
    repeat(RUNTIME_ENV_WRITE_MAX_ATTEMPTS) { attempt ->
      val result = rootExecutor.runScript(script)
      if (result.ok) {
        return
      }

      val attemptNumber = attempt + 1
      val stderr = abbreviateForError(result.stderr)
      val stdout = abbreviateForError(result.stdout)
      failureDetail =
        "attempt=$attemptNumber/$RUNTIME_ENV_WRITE_MAX_ATTEMPTS exit=${result.exitCode} stderr=$stderr stdout=$stdout"
      Log.w("OrchestratorFacade", "$operationName failed: $failureDetail")

      if (attemptNumber < RUNTIME_ENV_WRITE_MAX_ATTEMPTS) {
        delay(RUNTIME_ENV_WRITE_RETRY_MILLIS)
      }
    }

    error("Failed to $operationName: $failureDetail")
  }

  private fun resolveRedeploySpec(component: String): RedeploySpec {
    return when (component) {
      "dns" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "dns",
        runtimeAssetComponent = "dns",
        releaseManifestComponent = "dns",
        releaseInstallComponent = "dns",
        runtimeAction = "restart_component",
        runtimeActionComponent = "dns",
        healthGateComponents = listOf("dns"),
        targetComponents = setOf("dns")
      )
      "ssh" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "ssh",
        runtimeAssetComponent = "ssh",
        releaseManifestComponent = "ssh",
        releaseInstallComponent = "ssh",
        runtimeAction = "restart_component",
        runtimeActionComponent = "ssh",
        healthGateComponents = listOf("ssh"),
        rollbackStrategy = RollbackStrategy.PREVIOUS_CURRENT_RELEASE,
        targetComponents = setOf("ssh")
      )
      "vpn" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "vpn",
        runtimeAssetComponent = "vpn",
        releaseManifestComponent = "vpn",
        releaseInstallComponent = "vpn",
        runtimeAction = "restart_component",
        runtimeActionComponent = "vpn",
        healthGateComponents = listOf("vpn"),
        rollbackStrategy = RollbackStrategy.PREVIOUS_CURRENT_RELEASE,
        targetComponents = setOf("vpn")
      )
      "ddns" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "ddns",
        runtimeAssetComponent = "ddns",
        releaseManifestComponent = null,
        releaseInstallComponent = null,
        runtimeAction = "sync_ddns",
        runtimeActionComponent = "ddns",
        healthGateComponents = listOf("ddns"),
        targetComponents = setOf("ddns")
      )
      "train_bot" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "train_bot",
        runtimeAssetComponent = "train_bot",
        releaseManifestComponent = "train_bot",
        releaseInstallComponent = "train_bot",
        runtimeAction = "restart_component",
        runtimeActionComponent = "train_bot",
        stopComponent = "train_bot",
        requiresQuiescentInstall = true,
        quiescenceProbeScript = trainBotQuiescenceProbeScript(),
        staleCleanupCommand = "sh /data/local/pixel-stack/bin/pixel-train-stop.sh",
        rollbackStrategy = RollbackStrategy.PREVIOUS_CURRENT_RELEASE,
        rollbackComponent = "train_bot",
        retryBudget = 1,
        healthGateComponents = listOf("train_bot"),
        targetComponents = setOf("train_bot")
      )
      "satiksme_bot" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "satiksme_bot",
        runtimeAssetComponent = "satiksme_bot",
        releaseManifestComponent = "satiksme_bot",
        releaseInstallComponent = "satiksme_bot",
        runtimeAction = "restart_component",
        runtimeActionComponent = "satiksme_bot",
        stopComponent = "satiksme_bot",
        requiresQuiescentInstall = true,
        quiescenceProbeScript = satiksmeBotQuiescenceProbeScript(),
        staleCleanupCommand = "sh /data/local/pixel-stack/bin/pixel-satiksme-stop.sh",
        rollbackStrategy = RollbackStrategy.PREVIOUS_CURRENT_RELEASE,
        rollbackComponent = "satiksme_bot",
        retryBudget = 1,
        healthGateComponents = listOf("satiksme_bot"),
        targetComponents = setOf("satiksme_bot")
      )
      "site_notifier" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "site_notifier",
        runtimeAssetComponent = "site_notifier",
        releaseManifestComponent = "site_notifier",
        releaseInstallComponent = "site_notifier",
        runtimeAction = "restart_component",
        runtimeActionComponent = "site_notifier",
        stopComponent = "site_notifier",
        requiresQuiescentInstall = true,
        quiescenceProbeScript = siteNotifierQuiescenceProbeScript(),
        staleCleanupCommand = "sh /data/local/pixel-stack/bin/pixel-notifier-stop.sh",
        rollbackStrategy = RollbackStrategy.PREVIOUS_CURRENT_RELEASE,
        rollbackComponent = "site_notifier",
        retryBudget = 1,
        healthGateComponents = listOf("site_notifier"),
        targetComponents = setOf("site_notifier")
      )
      "subscription_bot" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "subscription_bot",
        runtimeAssetComponent = "subscription_bot",
        releaseManifestComponent = "subscription_bot",
        releaseInstallComponent = "subscription_bot",
        runtimeAction = "restart_component",
        runtimeActionComponent = "subscription_bot",
        stopComponent = "subscription_bot",
        requiresQuiescentInstall = true,
        quiescenceProbeScript = subscriptionBotQuiescenceProbeScript(),
        staleCleanupCommand = "sh /data/local/pixel-stack/bin/pixel-subscription-stop.sh",
        rollbackStrategy = RollbackStrategy.PREVIOUS_CURRENT_RELEASE,
        rollbackComponent = "subscription_bot",
        retryBudget = 1,
        healthGateComponents = listOf("subscription_bot"),
        targetComponents = setOf("subscription_bot")
      )
      "ticket_screen" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "ticket_screen",
        runtimeAssetComponent = "ticket_screen",
        releaseManifestComponent = null,
        releaseInstallComponent = null,
        runtimeAction = "restart_component",
        runtimeActionComponent = "ticket_screen",
        healthGateComponents = listOf("ticket_screen"),
        targetComponents = setOf("ticket_screen")
      )
      "remote" -> RedeploySpec(
        requestedComponent = component,
        runtimeConfigComponent = "dns",
        runtimeAssetComponent = "dns",
        releaseManifestComponent = "dns",
        releaseInstallComponent = "dns",
        runtimeAction = "restart_component",
        runtimeActionComponent = "dns",
        healthGateComponents = listOf("dns", "remote"),
        targetComponents = setOf("dns", "remote")
      )
      else -> error("Unsupported redeploy component: $component")
    }
  }

  private fun detectNeighborRegressions(
    preMutation: HealthSnapshot,
    postMutation: HealthSnapshot,
    targetComponents: Set<String>
  ): List<String> {
    return SUPPORTED_COMPONENTS
      .filter { it !in targetComponents }
      .filter { componentHealthy(preMutation, it) && !componentHealthy(postMutation, it) }
  }

  private fun buildRedeployMessage(
    spec: RedeploySpec,
    gateHealthy: Boolean,
    regressedNeighbors: List<String>
  ): String {
    val issues = buildList {
      if (!gateHealthy) {
        add("health gate failed for ${spec.healthGateComponents.joinToString(", ")}")
      }
      if (regressedNeighbors.isNotEmpty()) {
        add("healthy neighbors regressed: ${regressedNeighbors.joinToString(", ")}")
      }
    }
    if (issues.isNotEmpty()) {
      return "Redeploy failed for ${spec.requestedComponent}: ${issues.joinToString("; ")}"
    }
    if (spec.requestedComponent == "remote") {
      return "Redeploy complete for remote via dns-owned release path"
    }
    return "Redeploy complete for ${spec.requestedComponent}"
  }
  private suspend fun requireRootAccess(operation: String): FacadeOperationResult? {
    if (rootExecutor.isRootAvailable()) {
      return null
    }
    return FacadeOperationResult(
      success = false,
      message = "Root access unavailable for $operation. Open Magisk/KernelSU/APatch and grant persistent superuser access to this app, then retry."
    )
  }

  private suspend fun tryAcquireMutationLock(owner: String, recoverStale: Boolean = true): Boolean {
    // Redeploy may wait up to ten seconds for maintenance or the same component's existing start.
    var ownerWaitsRemaining = 100
    while (true) {
      var waitForOwner = false
      val acquired = mutationStateMutex.withLock {
        val activeOwner = activeMutationOwner
        if (!activeOwner.isNullOrBlank()) {
          waitForOwner = owner.startsWith("redeploy:") &&
            (activeOwner.startsWith("frequent_maintenance:") ||
              activeOwner.startsWith("start:${owner.substringAfter(':')}:"))
          return@withLock false
        }

        val token = "$owner:${java.util.UUID.randomUUID()}"
        if (acquireMutationLock(token)) {
          activeMutationOwner = token
          return@withLock true
        }

        if (!recoverStale) return@withLock false
        val staleOwner = readMutationLockOwner().ifBlank { "unknown" }
        runCatching {
          Log.w(
            "OrchestratorFacade",
            "mutation_lock_recover owner=$owner stale_owner=$staleOwner path=$MUTATION_LOCK_PATH"
          )
        }
        if (!clearMutationLock()) {
          return@withLock false
        }

        val reacquired = acquireMutationLock(token)
        if (reacquired) {
          activeMutationOwner = token
        }
        reacquired
      }
      if (acquired || !waitForOwner || ownerWaitsRemaining == 0) return acquired
      ownerWaitsRemaining--
      delay(100)
    }
  }

  private suspend fun releaseMutationLock(): Boolean = mutationStateMutex.withLock {
    val released = clearMutationLock()
    if (released) activeMutationOwner = null
    else runCatching { Log.w("OrchestratorFacade", "mutation_lock_release_failed path=$MUTATION_LOCK_PATH") }
    released
  }

  private suspend fun acquireMutationLock(owner: String): Boolean {
    val command =
      "mkdir -p ${singleQuote(StackPaths.RUN)} && " +
        "mkdir ${singleQuote(MUTATION_LOCK_PATH)} && " +
        "printf '%s\\n' ${singleQuote(owner)} > ${singleQuote("$MUTATION_LOCK_PATH/owner")}"
    return rootExecutor.run(command).ok
  }

  private suspend fun readMutationLockOwner(): String {
    val result = rootExecutor.run("cat ${singleQuote("$MUTATION_LOCK_PATH/owner")} 2>/dev/null || true")
    return result.stdout.trim()
  }

  private suspend fun clearMutationLock(): Boolean {
    val result = rootExecutor.run("rm -rf ${singleQuote(MUTATION_LOCK_PATH)}")
    if (!result.ok) {
      runCatching {
        Log.w("OrchestratorFacade", "mutation_lock_clear_failed detail=${abbreviateForError(result.stderr)}")
      }
    }
    return result.ok
  }

  private object StackConfigPath {
    const val FILE = "/data/local/pixel-stack/conf/orchestrator-config-v1.json"
  }

  private object RuntimeManifestPath {
    const val FILE = "/data/local/pixel-stack/conf/runtime/runtime-manifest.json"
  }

  private object ComponentReleasePath {
    private const val BASE = "/data/local/pixel-stack/conf/runtime/components"
    fun fileFor(component: String): String = "$BASE/$component/release-manifest.json"
  }

  private fun normalizeComponent(component: String): String? {
    val normalized = component.trim().lowercase()
    if (normalized in SUPPORTED_COMPONENTS) {
      return normalized
    }
    return null
  }

  private fun actionResultPath(pixelRunId: String, action: String, component: String): String {
    val suffix = component.ifBlank { "all" }
    return "${StackPaths.ACTION_RESULTS}/${pixelRunId}--${action}--${suffix}.json"
  }

  private fun safeActionResultToken(value: String): Boolean {
    return value.matches(Regex("^[A-Za-z0-9][A-Za-z0-9._-]{0,119}$"))
  }

  private fun singleQuote(value: String): String {
    return "'" + value.replace("'", "'\"'\"'") + "'"
  }

  private fun abbreviateForError(value: String): String {
    val normalized = value.trim().replace("\n", "\\n")
    if (normalized.isEmpty()) {
      return "<empty>"
    }
    if (normalized.length <= MAX_ERROR_FIELD_LENGTH) {
      return normalized
    }
    return normalized.take(MAX_ERROR_FIELD_LENGTH) + "..."
  }

  private fun siteNotifierQuiescenceProbeScript(): String {
    return """
      set -eu
      self_pid="${'$'}$"
      self_ppid="${'$'}PPID"
      details=""
      process_matches() {
        pattern="${'$'}1"
        target_base="$(basename "${'$'}pattern")"
        printf '%s\n' "${'$'}ps_output" | awk -v pat="${'$'}pattern" -v target_base="${'$'}target_base" -v self_pid="${'$'}self_pid" -v self_ppid="${'$'}self_ppid" '
          function starts_with(value, prefix) { return index(value, prefix) == 1 }
          function next_is_boundary(value, prefix_len) {
            c = substr(value, prefix_len + 1, 1)
            return c == "" || c == " "
          }
          {
            pid = $1
            name = $2
            if (pid == self_pid || pid == self_ppid) {
              next
            }
            args = ""
            if (NF >= 3) {
              args = substr($0, index($0, $3))
            }
            if (name == target_base) {
              found = 1
              exit
            }
            if (
              args == pat ||
              (starts_with(args, pat) && next_is_boundary(args, length(pat))) ||
              (starts_with(args, "sh " pat) && next_is_boundary(args, length("sh " pat))) ||
              (starts_with(args, target_base) && next_is_boundary(args, length(target_base)))
            ) {
              found = 1
              exit
            }
          }
          END { exit(found ? 0 : 1) }
        ' >/dev/null 2>&1
      }
      for pid_file in \
        /data/local/pixel-stack/apps/site-notifications/run/site-notifier-service-loop.pid \
        /data/local/pixel-stack/apps/site-notifications/run/site-notifier.pid; do
        if [ -s "${'$'}pid_file" ]; then
          pid="$(cat "${'$'}pid_file" 2>/dev/null || true)"
          if [ -n "${'$'}pid" ] && kill -0 "${'$'}pid" >/dev/null 2>&1; then
            details="${'$'}details pid_file=${'$'}pid_file:${'$'}pid;"
          fi
        fi
      done
      ps_output="$(ps -A -o PID=,NAME=,ARGS= 2>/dev/null || true)"
      for pattern in \
        /data/local/pixel-stack/apps/site-notifications/bin/site-notifier-service-loop \
        /data/local/pixel-stack/apps/site-notifications/bin/site-notifier-launch \
        /data/local/pixel-stack/apps/site-notifications/bin/site-notifier-python.current \
        /data/local/pixel-stack/apps/site-notifications/bin/site-notifier-python3.current; do
        if process_matches "${'$'}pattern"; then
          details="${'$'}details process=${'$'}pattern;"
        fi
      done
      if printf '%s\n' "${'$'}ps_output" | awk -v self_pid="${'$'}self_pid" -v self_ppid="${'$'}self_ppid" '
        {
          pid = $1
          name = $2
          args = ""
          if (NF >= 3) {
            args = substr($0, index($0, $3))
          }
          if (
            pid != self_pid &&
            pid != self_ppid &&
            name == "site-notifier-python3.current" &&
            index(args, "/data/local/pixel-stack/apps/site-notifications/current/app.py daemon") > 0
          ) {
            found = 1
          }
        }
        END { exit(found ? 0 : 1) }
      ' >/dev/null 2>&1; then
        details="${'$'}details process=current_app_daemon;"
      fi
      if printf '%s\n' "${'$'}ps_output" | awk -v self_pid="${'$'}self_pid" -v self_ppid="${'$'}self_ppid" '
        {
          pid = $1
          name = $2
          args = ""
          if (NF >= 3) {
            args = substr($0, index($0, $3))
          }
          if (
            pid != self_pid &&
            pid != self_ppid &&
            name == "site-notifier-python3.current" &&
            index(args, "/data/local/pixel-stack/apps/site-notifications/releases/") > 0 &&
            index(args, "app.py daemon") > 0
          ) {
            found = 1
          }
        }
        END { exit(found ? 0 : 1) }
      ' >/dev/null 2>&1; then
        details="${'$'}details process=release_app_daemon;"
      fi
      if [ -n "${'$'}details" ]; then
        printf '%s\n' "${'$'}details"
      else
        printf 'QUIESCENT\n'
      fi
    """.trimIndent()
  }

  private fun trainBotQuiescenceProbeScript(): String {
    return """
      set -eu
      self_pid="${'$'}$"
      self_ppid="${'$'}PPID"
      details=""
      process_matches() {
        pattern="${'$'}1"
        target_base="$(basename "${'$'}pattern")"
        printf '%s\n' "${'$'}ps_output" | awk -v pat="${'$'}pattern" -v target_base="${'$'}target_base" -v self_pid="${'$'}self_pid" -v self_ppid="${'$'}self_ppid" '
          function starts_with(value, prefix) { return index(value, prefix) == 1 }
          function next_is_boundary(value, prefix_len) {
            c = substr(value, prefix_len + 1, 1)
            return c == "" || c == " "
          }
          {
            pid = $1
            name = $2
            if (pid == self_pid || pid == self_ppid) {
              next
            }
            args = ""
            if (NF >= 3) {
              args = substr($0, index($0, $3))
            }
            if (name == target_base) {
              found = 1
              exit
            }
            if (
              args == pat ||
              (starts_with(args, pat) && next_is_boundary(args, length(pat))) ||
              (starts_with(args, "sh " pat) && next_is_boundary(args, length("sh " pat))) ||
              (starts_with(args, target_base) && next_is_boundary(args, length(target_base)))
            ) {
              found = 1
              exit
            }
          }
          END { exit(found ? 0 : 1) }
        ' >/dev/null 2>&1
      }
      for pid_file in \
        /data/local/pixel-stack/apps/train-bot/run/train-bot-service-loop.pid \
        /data/local/pixel-stack/apps/train-bot/run/train-bot.pid \
        /data/local/pixel-stack/apps/train-bot/run/train-web-tunnel-service-loop.pid \
        /data/local/pixel-stack/apps/train-bot/run/train-bot-cloudflared.pid; do
        if [ -s "${'$'}pid_file" ]; then
          pid="$(cat "${'$'}pid_file" 2>/dev/null || true)"
          if [ -n "${'$'}pid" ] && kill -0 "${'$'}pid" >/dev/null 2>&1; then
            details="${'$'}details pid_file=${'$'}pid_file:${'$'}pid;"
          fi
        fi
      done
      ps_output="$(ps -A -o PID=,NAME=,ARGS= 2>/dev/null || true)"
      for pattern in \
        /data/local/pixel-stack/apps/train-bot/bin/train-bot-service-loop \
        /data/local/pixel-stack/apps/train-bot/bin/train-web-tunnel-service-loop \
        /data/local/pixel-stack/apps/train-bot/bin/train-bot-launch \
        /data/local/pixel-stack/apps/train-bot/bin/cloudflared \
        /data/local/pixel-stack/apps/train-bot/bin/train-bot.current \
        /data/local/pixel-stack/apps/train-bot/bin/train-bot; do
        if process_matches "${'$'}pattern"; then
          details="${'$'}details process=${'$'}pattern;"
        fi
      done
      if [ -n "${'$'}details" ]; then
        printf '%s\n' "${'$'}details"
      else
        printf 'QUIESCENT\n'
      fi
    """.trimIndent()
  }

  private fun satiksmeBotQuiescenceProbeScript(): String {
    return """
      set -eu
      self_pid="${'$'}$"
      self_ppid="${'$'}PPID"
      details=""
      process_matches() {
        pattern="${'$'}1"
        target_base="$(basename "${'$'}pattern")"
        printf '%s\n' "${'$'}ps_output" | awk -v pat="${'$'}pattern" -v target_base="${'$'}target_base" -v self_pid="${'$'}self_pid" -v self_ppid="${'$'}self_ppid" '
          function starts_with(value, prefix) { return index(value, prefix) == 1 }
          function next_is_boundary(value, prefix_len) {
            c = substr(value, prefix_len + 1, 1)
            return c == "" || c == " "
          }
          {
            pid = $1
            name = $2
            if (pid == self_pid || pid == self_ppid) {
              next
            }
            args = ""
            if (NF >= 3) {
              args = substr($0, index($0, $3))
            }
            if (name == target_base) {
              found = 1
              exit
            }
            if (
              args == pat ||
              (starts_with(args, pat) && next_is_boundary(args, length(pat))) ||
              (starts_with(args, "sh " pat) && next_is_boundary(args, length("sh " pat))) ||
              (starts_with(args, target_base) && next_is_boundary(args, length(target_base)))
            ) {
              found = 1
              exit
            }
          }
          END { exit(found ? 0 : 1) }
        ' >/dev/null 2>&1
      }
      for pid_file in \
        /data/local/pixel-stack/apps/satiksme-bot/run/satiksme-bot-service-loop.pid \
        /data/local/pixel-stack/apps/satiksme-bot/run/satiksme-bot.pid \
        /data/local/pixel-stack/apps/satiksme-bot/run/satiksme-web-tunnel-service-loop.pid \
        /data/local/pixel-stack/apps/satiksme-bot/run/satiksme-bot-cloudflared.pid; do
        if [ -s "${'$'}pid_file" ]; then
          pid="$(cat "${'$'}pid_file" 2>/dev/null || true)"
          if [ -n "${'$'}pid" ] && kill -0 "${'$'}pid" >/dev/null 2>&1; then
            details="${'$'}details pid_file=${'$'}pid_file:${'$'}pid;"
          fi
        fi
      done
      ps_output="$(ps -A -o PID=,NAME=,ARGS= 2>/dev/null || true)"
      for pattern in \
        /data/local/pixel-stack/apps/satiksme-bot/bin/satiksme-bot-service-loop \
        /data/local/pixel-stack/apps/satiksme-bot/bin/satiksme-web-tunnel-service-loop \
        /data/local/pixel-stack/apps/satiksme-bot/bin/satiksme-bot-launch \
        /data/local/pixel-stack/apps/satiksme-bot/bin/cloudflared \
        /data/local/pixel-stack/apps/satiksme-bot/bin/satiksme-bot.current \
        /data/local/pixel-stack/apps/satiksme-bot/bin/satiksme-bot; do
        if process_matches "${'$'}pattern"; then
          details="${'$'}details process=${'$'}pattern;"
        fi
      done
      if [ -n "${'$'}details" ]; then
        printf '%s\n' "${'$'}details"
      else
        printf 'QUIESCENT\n'
      fi
    """.trimIndent()
  }

  private fun subscriptionBotQuiescenceProbeScript(): String {
    return """
      set -eu
      self_pid="${'$'}$"
      self_ppid="${'$'}PPID"
      details=""
      process_matches() {
        pattern="${'$'}1"
        target_base="$(basename "${'$'}pattern")"
        printf '%s\n' "${'$'}ps_output" | awk -v pat="${'$'}pattern" -v target_base="${'$'}target_base" -v self_pid="${'$'}self_pid" -v self_ppid="${'$'}self_ppid" '
          function starts_with(value, prefix) { return index(value, prefix) == 1 }
          function next_is_boundary(value, prefix_len) {
            c = substr(value, prefix_len + 1, 1)
            return c == "" || c == " "
          }
          {
            pid = $1
            name = $2
            if (pid == self_pid || pid == self_ppid) {
              next
            }
            args = ""
            if (NF >= 3) {
              args = substr($0, index($0, $3))
            }
            if (name == target_base) {
              found = 1
              exit
            }
            if (
              args == pat ||
              (starts_with(args, pat) && next_is_boundary(args, length(pat))) ||
              (starts_with(args, "sh " pat) && next_is_boundary(args, length("sh " pat))) ||
              (starts_with(args, target_base) && next_is_boundary(args, length(target_base)))
            ) {
              found = 1
              exit
            }
          }
          END { exit(found ? 0 : 1) }
        ' >/dev/null 2>&1
      }
      for pid_file in \
        /data/local/pixel-stack/apps/subscription-bot/run/subscription-bot-service-loop.pid \
        /data/local/pixel-stack/apps/subscription-bot/run/subscription-bot.pid \
        /data/local/pixel-stack/apps/subscription-bot/run/subscription-web-tunnel-service-loop.pid \
        /data/local/pixel-stack/apps/subscription-bot/run/subscription-bot-cloudflared.pid; do
        if [ -s "${'$'}pid_file" ]; then
          pid="$(cat "${'$'}pid_file" 2>/dev/null || true)"
          if [ -n "${'$'}pid" ] && kill -0 "${'$'}pid" >/dev/null 2>&1; then
            details="${'$'}details pid_file=${'$'}pid_file:${'$'}pid;"
          fi
        fi
      done
      ps_output="$(ps -A -o PID=,NAME=,ARGS= 2>/dev/null || true)"
      for pattern in \
        /data/local/pixel-stack/apps/subscription-bot/bin/subscription-bot-service-loop \
        /data/local/pixel-stack/apps/subscription-bot/bin/subscription-bot-launch \
        /data/local/pixel-stack/apps/subscription-bot/bin/subscription-web-tunnel-service-loop \
        /data/local/pixel-stack/apps/subscription-bot/bin/cloudflared \
        /data/local/pixel-stack/apps/subscription-bot/bin/subscription-bot.current \
        /data/local/pixel-stack/apps/subscription-bot/bin/subscription-bot; do
        if process_matches "${'$'}pattern"; then
          details="${'$'}details process=${'$'}pattern;"
        fi
      done
      if [ -n "${'$'}details" ]; then
        printf '%s\n' "${'$'}details"
      else
        printf 'QUIESCENT\n'
      fi
    """.trimIndent()
  }

  private companion object {
    const val REQUIRED_SIGNATURE_SCHEMA = "none"
    val REQUIRED_BOOTSTRAP_ARTIFACT_IDS = listOf("dropbear-bundle", "tailscale-bundle")
    val OPTIONAL_BOOTSTRAP_ARTIFACT_IDS = emptyList<String>()
    val SUPPORTED_COMPONENTS = setOf(
      "ssh",
      "vpn",
      "cpu_frequency",
      "management",
      "ticket_screen",
      RUNTIME_CLEANUP_COMPONENT
    )
    private const val CPU_FREQUENCY_COMPONENT = "cpu_frequency"
    private const val RUNTIME_CLEANUP_COMPONENT = RuntimeCleanupComponentController.COMPONENT_NAME
    const val ROOTFS_ARTIFACT_ID = "adguardhome-rootfs"
    const val DNS_RUNTIME_ASSET_ID = "dns-runtime-assets"
    const val BOOTSTRAP_HEALTH_WAIT_MILLIS = 90_000L
    const val BOOTSTRAP_HEALTH_RETRY_MILLIS = 3_000L
    const val HEALTHCHECK_WAIT_MILLIS = 90_000L
    const val HEALTHCHECK_RETRY_MILLIS = 3_000L
    const val FAST_TICKET_REDEPLOY_HEALTH_WAIT_MILLIS = 25_000L
    const val FAST_TICKET_REDEPLOY_HEALTH_RETRY_MILLIS = 250L
    const val QUIESCENCE_WAIT_MILLIS = 15_000L
    const val QUIESCENCE_RETRY_MILLIS = 1_000L
    const val RUNTIME_ENV_WRITE_MAX_ATTEMPTS = 3
    const val RUNTIME_ENV_WRITE_RETRY_MILLIS = 500L
    const val MAX_ERROR_FIELD_LENGTH = 600
    const val MUTATION_LOCK_PATH = "${StackPaths.RUN}/orchestrator-mutation.lock"
  }

  private data class RedeploySpec(
    val requestedComponent: String,
    val runtimeConfigComponent: String,
    val runtimeAssetComponent: String,
    val releaseManifestComponent: String?,
    val releaseInstallComponent: String?,
    val runtimeAction: String,
    val runtimeActionComponent: String,
    val stopComponent: String = runtimeActionComponent,
    val requiresQuiescentInstall: Boolean = false,
    val quiescenceProbeScript: String = "",
    val staleCleanupCommand: String = "",
    val rollbackStrategy: RollbackStrategy = RollbackStrategy.NONE,
    val rollbackComponent: String = requestedComponent,
    val retryBudget: Int = 0,
    val healthGateComponents: List<String>,
    val targetComponents: Set<String>
  ) {
    val requiresReleaseManifest: Boolean
      get() = releaseManifestComponent != null && releaseInstallComponent != null
  }

  private enum class RollbackStrategy {
    NONE,
    PREVIOUS_CURRENT_RELEASE
  }

  private data class RedeployPolicy(
    val healthWaitMillis: Long,
    val healthRetryMillis: Long,
    val neighborGraceMillis: Long
  )

  private data class PostDeployEvaluation(
    val success: Boolean,
    val gateHealthy: Boolean,
    val regressedNeighbors: List<String>,
    val stabilityWindowSatisfied: Boolean,
    val healthSnapshot: HealthSnapshot
  )

  private data class QuiescenceProbe(
    val quiescent: Boolean,
    val detail: String
  )

  private data class StopAndQuiesceOutcome(
    val success: Boolean,
    val failureCode: String = "",
    val detail: String = "",
    val cleanupAttempted: Boolean = false
  )

  private data class RollbackOutcome(
    val success: Boolean,
    val releaseId: String,
    val message: String,
    val healthSnapshot: HealthSnapshot? = null
  )
}
