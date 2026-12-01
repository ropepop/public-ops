package lv.jolkins.pixelorchestrator.supervisor

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import lv.jolkins.pixelorchestrator.coreconfig.HealthSnapshot
import lv.jolkins.pixelorchestrator.coreconfig.ServiceRuntimeState
import lv.jolkins.pixelorchestrator.coreconfig.ServiceStatus
import lv.jolkins.pixelorchestrator.coreconfig.StackConfigV1
import lv.jolkins.pixelorchestrator.coreconfig.StackStateV1
import lv.jolkins.pixelorchestrator.coreconfig.StackStore
import lv.jolkins.pixelorchestrator.health.RuntimeHealthChecker

class SupervisorEngine(
  private val configProvider: () -> StackConfigV1,
  private val stateStore: StackStore,
  private val healthChecker: RuntimeHealthChecker,
  private val components: Map<String, ComponentController>
) : SupervisorControl {
  private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
  private var loopJob: Job? = null
  private val pausedRecovery = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()
  private val lifecycleMutex = Mutex()
  override suspend fun pauseRecovery(component: String, paused: Boolean) {
    lifecycleMutex.withLock {
      if (paused) pausedRecovery.add(component) else pausedRecovery.remove(component)
    }
  }
  private val backoffs = mutableMapOf<String, BackoffPolicy>()
  private val unhealthyCounts = mutableMapOf<String, Int>()
  private var managementPendingSshRestart = false
  private var managementRecoveryCooldownUntilEpochSeconds = 0L
  private var managementAuthRepairCooldownUntilEpochSeconds = 0L

  override suspend fun startAll() {
    val config = configProvider()
    var state = stateStore.loadStateOrDefault().withSupervisorStatus(ServiceStatus.STARTING)

    components.values.forEach { controller ->
      if (!isComponentEnabled(controller.name, config)) {
        state = state
          .appendEvent(controller.name, "start_skipped", true, "disabled")
          .markComponent(controller.name, ServiceStatus.STOPPED, "disabled", countAsRestart = false)
        return@forEach
      }
      if (controller is AutoStartAwareComponentController && !controller.shouldAutoStart()) {
        state = state
          .appendEvent(controller.name, "start_skipped", true, "disabled")
          .markComponent(controller.name, ServiceStatus.STOPPED, "disabled", countAsRestart = false)
        return@forEach
      }

      val ok = controller.start()
      state = state
        .appendEvent(controller.name, "start", ok, "startAll")
        .markComponent(controller.name, if (ok) ServiceStatus.RUNNING else ServiceStatus.DEGRADED, if (ok) "" else "start failed")

      ensureBackoffPolicy(controller.name, config)
    }

    stateStore.saveState(state)

    launchLoop(forceRestart = true)
  }

  override suspend fun resumeSupervision() {
    val config = configProvider()
    val state = stateStore.loadStateOrDefault()
    val supervisorStatus = state.services["supervisor"]?.status
    if (supervisorStatus == null || supervisorStatus == ServiceStatus.STOPPED) {
      return
    }

    components.keys.forEach { component ->
      val controller = components[component]
      val shouldAutoStart = when (controller) {
        is AutoStartAwareComponentController -> controller.shouldAutoStart()
        else -> true
      }
      if (controller != null && isComponentEnabled(component, config) && shouldAutoStart) {
        ensureBackoffPolicy(component, config)
      }
    }

    if (loopJob?.isActive == true) {
      return
    }

    stateStore.saveState(
      state
        .withSupervisorStatus(ServiceStatus.STARTING)
        .appendEvent("supervisor", "resume", true, "resume loop")
    )
    launchLoop(forceRestart = false)
  }

  override suspend fun stopAll() {
    loopJob?.cancel()
    loopJob = null
    managementPendingSshRestart = false
    managementRecoveryCooldownUntilEpochSeconds = 0L
    managementAuthRepairCooldownUntilEpochSeconds = 0L
    var state = stateStore.loadStateOrDefault()
    components.values.forEach { controller ->
      val ok = controller.stop()
      state = state
        .appendEvent(controller.name, "stop", ok, "stopAll")
        .markComponent(controller.name, ServiceStatus.STOPPED, if (ok) "" else "stop failed", countAsRestart = false)
    }

    stateStore.saveState(state.withSupervisorStatus(ServiceStatus.STOPPED))
  }

  override suspend fun startComponent(component: String) {
    val controller = components[component] ?: return
    ensureBackoffPolicy(component)
    val ok = controller.start()
    val state = stateStore.loadStateOrDefault()
      .appendEvent(component, "start", ok, "manual start component")
      .markComponent(component, if (ok) ServiceStatus.RUNNING else ServiceStatus.DEGRADED, if (ok) "" else "start failed")
    stateStore.saveState(state)
  }

  override suspend fun stopComponent(component: String) {
    val controller = components[component] ?: return
    val ok = controller.stop()
    val state = stateStore.loadStateOrDefault()
      .appendEvent(component, "stop", ok, "manual stop component")
      .markComponent(component, if (ok) ServiceStatus.STOPPED else ServiceStatus.DEGRADED, if (ok) "" else "stop failed", countAsRestart = false)
    stateStore.saveState(state)
    check(ok) { "Component $component stop failed" }
  }

  override suspend fun restart(component: String) {
    val controller = components[component] ?: return
    ensureBackoffPolicy(component)
    val stopOk = controller.stop()
    val ok = stopOk && controller.start()

    val state = stateStore.loadStateOrDefault()
      .appendEvent(component, "restart", ok, "manual restart")
      .markComponent(component, if (ok) ServiceStatus.RUNNING else ServiceStatus.DEGRADED, if (ok) "" else "restart failed")

    stateStore.saveState(state)
    check(stopOk) { "Component $component stop failed before restart" }
  }

  override suspend fun runHealthCheck(): HealthSnapshot {
    val config = configProvider()
    var snapshot = augmentComponentHealth(healthChecker.check(config), config)
    val state = stateStore.loadStateOrDefault()
      .withModuleHealth(snapshot)
      .copy(lastHealthSnapshot = snapshot)
      .appendEvent("health", "check", true, "scope=FULL")

    stateStore.saveState(state)
    return snapshot
  }

  private suspend fun runLoop() {
    while (scope.isActive) {
      val config = configProvider()
      var snapshot = augmentComponentHealth(healthChecker.check(config), config)
      val previousState = stateStore.loadStateOrDefault()
      val initialState = previousState
        .withModuleHealth(snapshot)
        .copy(lastHealthSnapshot = snapshot)
      val networkObservation = observeNetworkState(previousState, initialState, snapshot, config)
      var state = networkObservation.state
        .withSupervisorStatus(ServiceStatus.RUNNING)

      val vpnRequired = config.vpn.enabled || (config.modules["vpn"]?.enabled ?: false)
      val managementOutcome = recoverManagementPath(snapshot, state, config, vpnRequired, networkObservation.convergenceActive)
      state = managementOutcome.state

      val managementAuthOutcome = recoverManagementAuth(snapshot, state, config)
      state = managementAuthOutcome.state

      val sshOutcome =
        if (!isComponentEnabled("ssh", config) || managementEnabled(snapshot)) RestartOutcome(state)
        else restartIfUnhealthy("ssh", snapshot.sshHealthy, state)
      state = sshOutcome.state

      val vpnOutcome =
        if (!isComponentEnabled("vpn", config) || managementEnabled(snapshot)) RestartOutcome(state)
        else restartIfUnhealthy("vpn", if (vpnRequired) snapshot.vpnHealthy else true, state)
      state = vpnOutcome.state

      state = observeAppManagedComponentHealth(
        state = state,
        snapshot = snapshot,
        config = config,
        name = "cpu_frequency"
      )

      val genericOutcome = restartGenericScriptComponents(state, config)
      state = genericOutcome.state

      state = observeManagementHealth(state, snapshot)
      stateStore.saveState(state.withSupervisorLoopHeartbeat())

      val restartDelayMillis = listOf(
        managementOutcome.delayMillis,
        managementAuthOutcome.delayMillis,
        sshOutcome.delayMillis,
        vpnOutcome.delayMillis,
        genericOutcome.delayMillis
      ).maxOrNull() ?: 0L
      if (restartDelayMillis > 0L) {
        delay(restartDelayMillis)
      }
      val pollSeconds = if ((System.currentTimeMillis() / 1000) < state.networkConvergenceUntilEpochSeconds) {
        config.supervision.networkConvergencePollSeconds.coerceAtLeast(1)
      } else {
        config.supervision.healthPollSeconds.coerceAtLeast(1)
      }
      delay(pollSeconds * 1000L)
    }
  }

  private suspend fun restartGenericScriptComponents(
    initialState: StackStateV1,
    config: StackConfigV1
  ): RestartOutcome {
    var state = initialState
    var maxDelayMillis = 0L
    components.keys
      .filter { name -> name !in EXPLICITLY_MANAGED_COMPONENT_NAMES }
      .filter { name -> isComponentEnabled(name, config) }
      .forEach { name ->
        val controller = components[name] ?: return@forEach
        if (controller is AutoStartAwareComponentController && !controller.shouldAutoStart()) {
          backoffs[name]?.reset()
          unhealthyCounts[name] = 0
          state = state.markComponent(name, ServiceStatus.STOPPED, "auto-start disabled", countAsRestart = false)
          return@forEach
        }
        val healthy = controller.health()
        val outcome = restartIfUnhealthy(name, healthy, state)
        state = outcome.state
        maxDelayMillis = maxOf(maxDelayMillis, outcome.delayMillis)
      }
    return RestartOutcome(state = state, delayMillis = maxDelayMillis)
  }

  private suspend fun recoverManagementPath(
    snapshot: HealthSnapshot,
    state: StackStateV1,
    config: StackConfigV1,
    vpnRequired: Boolean,
    convergenceActive: Boolean
  ): RestartOutcome {
    if (!managementEnabled(snapshot)) {
      unhealthyCounts["management"] = 0
      managementPendingSshRestart = false
      managementRecoveryCooldownUntilEpochSeconds = 0L
      managementAuthRepairCooldownUntilEpochSeconds = 0L
      return RestartOutcome(state)
    }

    val reason = managementReason(snapshot)
    val nowEpoch = System.currentTimeMillis() / 1000

    if (managementPendingSshRestart && snapshot.vpnHealthy) {
      managementPendingSshRestart = false
      unhealthyCounts["management"] = 0
      managementRecoveryCooldownUntilEpochSeconds = nowEpoch + config.supervision.managementRecoveryCooldownSeconds.coerceAtLeast(0)
      return restartComponentForManagement(
        target = "ssh",
        state = state,
        reason = reason,
        detail = "coordinated recovery step=ssh"
      )
    }

    if (snapshot.managementHealthy) {
      unhealthyCounts["management"] = 0
      managementPendingSshRestart = false
      managementRecoveryCooldownUntilEpochSeconds = 0L
      return RestartOutcome(state)
    }

    val immediateVpnRecovery =
      !vpnRequired ||
        !snapshot.vpnHealthy ||
        (convergenceActive && reason in setOf("vpn_unhealthy", "tailnet_ip_missing"))

    if (immediateVpnRecovery) {
      managementPendingSshRestart = false
      unhealthyCounts["management"] = 0
      return restartComponentForManagement(
        target = "vpn",
        state = state,
        reason = reason,
        detail = "vpn-first recovery"
      )
    }

    if (!snapshot.sshHealthy) {
      managementPendingSshRestart = false
      unhealthyCounts["management"] = 0
      return restartComponentForManagement(
        target = "ssh",
        state = state,
        reason = reason,
        detail = "ssh recovery"
      )
    }

    if (nowEpoch < managementRecoveryCooldownUntilEpochSeconds) {
      return RestartOutcome(
        state = state.appendEvent(
          "management",
          "health_unhealthy",
          false,
          "reason=$reason cooldown_remaining=${managementRecoveryCooldownUntilEpochSeconds - nowEpoch}s"
        )
      )
    }

    val nextFailureCount = (unhealthyCounts["management"] ?: 0) + 1
    unhealthyCounts["management"] = nextFailureCount
    val threshold = config.supervision.managementUnhealthyFails.coerceAtLeast(1)
    if (nextFailureCount < threshold) {
      return RestartOutcome(
        state = state
          .appendEvent("management", "health_unhealthy", false, "reason=$reason count=$nextFailureCount threshold=$threshold")
          .markComponent(
            "management",
            ServiceStatus.DEGRADED,
            "$reason ($nextFailureCount/$threshold)",
            countAsRestart = false
          )
      )
    }

    unhealthyCounts["management"] = 0
    managementPendingSshRestart = true
    return restartComponentForManagement(
      target = "vpn",
      state = state,
      reason = reason,
      detail = "coordinated recovery step=vpn"
    )
  }

  private suspend fun recoverManagementAuth(
    snapshot: HealthSnapshot,
    state: StackStateV1,
    config: StackConfigV1
  ): RestartOutcome {
    if (!managementEnabled(snapshot)) {
      managementAuthRepairCooldownUntilEpochSeconds = 0L
      return RestartOutcome(state)
    }

    if (snapshot.managementAuthHealthy || !snapshot.managementHealthy) {
      managementAuthRepairCooldownUntilEpochSeconds = 0L
      return RestartOutcome(state)
    }

    if (!snapshot.sshHealthy) {
      return RestartOutcome(state)
    }

    val nowEpoch = System.currentTimeMillis() / 1000
    if (nowEpoch < managementAuthRepairCooldownUntilEpochSeconds) {
      return RestartOutcome(
        state = state.appendEvent(
          "management",
          "auth_repair_wait",
          false,
          "reason=${managementAuthReason(snapshot)} cooldown_remaining=${managementAuthRepairCooldownUntilEpochSeconds - nowEpoch}s"
        )
      )
    }

    managementAuthRepairCooldownUntilEpochSeconds =
      nowEpoch + config.supervision.managementRecoveryCooldownSeconds.coerceAtLeast(0)
    return restartComponentForManagement(
      target = "ssh",
      state = state,
      reason = managementAuthReason(snapshot),
      detail = "auth drift repair",
      authenticationRepair = true
    )
  }

  private fun observeNetworkState(
    previousState: StackStateV1,
    state: StackStateV1,
    snapshot: HealthSnapshot,
    config: StackConfigV1
  ): NetworkObservation = SupervisorState.network(previousState, state, snapshot, config, System.currentTimeMillis() / 1000)

  private suspend fun restartIfUnhealthy(name: String, healthy: Boolean, state: StackStateV1): RestartOutcome =
    lifecycleMutex.withLock { restartIfUnhealthyOwned(name, healthy, state) }

  private suspend fun restartIfUnhealthyOwned(name: String, healthy: Boolean, state: StackStateV1): RestartOutcome {
    if (name in pausedRecovery) return RestartOutcome(state)
    val controller = components[name] ?: return RestartOutcome(state)
    if (healthy) {
      backoffs[name]?.reset()
      return RestartOutcome(state)
    }

    if (controller.health()) {
      backoffs[name]?.reset()
      return RestartOutcome(
        state = state
          .appendEvent(name, "auto_restart_skipped", true, "recovered_before_restart")
          .markComponent(name, ServiceStatus.RUNNING, "", countAsRestart = false)
      )
    }

    val policy = backoffs[name] ?: return RestartOutcome(state)
    val decision = policy.recordRestart()

    if (decision.crashLoop) {
      return RestartOutcome(
        state = state
          .markComponent(name, ServiceStatus.CRASH_LOOP, "too many rapid restarts", countAsRestart = false)
          .appendEvent(name, "crash_loop", false, "rapid=${decision.rapidCount}"),
        delayMillis = decision.sleepSeconds * 1000L
      )
    }

    val stopOk = controller.stop()
    val ok = stopOk && controller.start()
    return RestartOutcome(
      state = state
        .appendEvent(name, "auto_restart", ok, "delay=${decision.sleepSeconds}s rapid=${decision.rapidCount} stop=${if (stopOk) "ok" else "failed"}")
        .markComponent(name, if (ok) ServiceStatus.RUNNING else ServiceStatus.DEGRADED, if (ok) "" else "restart failed"),
      delayMillis = decision.sleepSeconds * 1000L
    )
  }

  private suspend fun restartComponentForManagement(
    target: String, state: StackStateV1, reason: String, detail: String, authenticationRepair: Boolean = false
  ): RestartOutcome = lifecycleMutex.withLock {
    restartManagementTarget(target, state, reason, detail, authenticationRepair)
  }

  private suspend fun restartManagementTarget(
    target: String,
    state: StackStateV1,
    reason: String,
    detail: String,
    authenticationRepair: Boolean
  ): RestartOutcome {
    val controller = components[target] ?: return RestartOutcome(state)
    if (target in pausedRecovery) return RestartOutcome(state)
    val recovered = if (authenticationRepair) healthChecker.check(configProvider()).managementAuthHealthy else controller.health()
    if (recovered) {
      return RestartOutcome(
        state = state
          .appendEvent("management", "auto_recovery_skipped", true, "target=$target reason=$reason detail=$detail recovered_before_restart")
          .markComponent(target, ServiceStatus.RUNNING, "", countAsRestart = false),
        delayMillis = 0L
      )
    }
    val stopped = controller.stop()
    val started = stopped && controller.start()
    val ok = started && (!authenticationRepair || healthChecker.check(configProvider()).managementAuthHealthy)
    return RestartOutcome(
      state = state
          .appendEvent("management", "auto_recovery", ok, "target=$target reason=$reason detail=$detail stop=$stopped")
        .markComponent(target, if (ok) ServiceStatus.RUNNING else ServiceStatus.DEGRADED, if (ok) "" else "restart failed"),
      delayMillis = 0L
    )
  }

  private fun observeManagementHealth(state: StackStateV1, snapshot: HealthSnapshot): StackStateV1 =
    SupervisorState.observe(state, "management", snapshot, System.currentTimeMillis() / 1000)

  private fun managementEnabled(snapshot: HealthSnapshot): Boolean {
    return snapshot.evidence["management_enabled"] == "true"
  }

  private fun managementReason(snapshot: HealthSnapshot): String {
    return snapshot.evidence["management_reason"].orEmpty().ifBlank { "unknown" }
  }

  private fun managementAuthReason(snapshot: HealthSnapshot): String {
    return snapshot.evidence["management_auth_warning_reason"].orEmpty().ifBlank { "unknown" }
  }

  private fun isComponentEnabled(name: String, config: StackConfigV1): Boolean {
    if (name !in ACTIVE_COMPONENT_NAMES) return false
    val moduleEnabled = config.modules[name]?.enabled ?: true
    return when (name) {
      "vpn" -> moduleEnabled && config.vpn.enabled
      else -> moduleEnabled
    }
  }

  private suspend fun augmentComponentHealth(snapshot: HealthSnapshot, config: StackConfigV1): HealthSnapshot {
    val overlay = mutableMapOf<String, lv.jolkins.pixelorchestrator.coreconfig.ModuleHealthState>()
    components.values.forEach { controller ->
      if (!isComponentEnabled(controller.name, config)) {
        return@forEach
      }
      if (controller is ModuleHealthAwareComponentController) {
        overlay[controller.name] = controller.moduleHealthState()
      }
    }
    return if (overlay.isEmpty()) {
      snapshot
    } else {
      snapshot.copy(moduleHealth = snapshot.moduleHealth + overlay)
    }
  }

  private suspend fun observeAppManagedComponentHealth(
    state: StackStateV1,
    snapshot: HealthSnapshot,
    config: StackConfigV1,
    name: String
  ): StackStateV1 {
    if (!isComponentEnabled(name, config)) {
      return state
    }
    val moduleHealth = snapshot.moduleHealth[name] ?: return state
    return when (moduleHealth.status) {
      "disabled", "stopped" -> {
        state.markComponent(name, ServiceStatus.STOPPED, moduleHealth.status, countAsRestart = false)
      }

      else -> {
        if (moduleHealth.healthy) {
          val current = state.services[name] ?: ServiceRuntimeState()
          if (current.status != ServiceStatus.RUNNING) {
            state
              .markComponent(name, ServiceStatus.RUNNING, "", countAsRestart = false)
              .appendEvent(name, "health_recovered", true, moduleHealth.status)
          } else {
            state
          }
        } else {
          restartIfUnhealthy(name, false, state).state
        }
      }
    }
  }

  private fun StackStateV1.markComponent(
    name: String,
    status: ServiceStatus,
    failure: String,
    countAsRestart: Boolean = true
  ): StackStateV1 = SupervisorState.mark(this, name, status, failure, countAsRestart, System.currentTimeMillis() / 1000)

  private fun StackStateV1.appendEvent(component: String, action: String, success: Boolean, details: String): StackStateV1 =
    SupervisorState.event(this, component, action, success, details, System.currentTimeMillis() / 1000)

  private fun StackStateV1.withSupervisorStatus(status: ServiceStatus): StackStateV1 =
    SupervisorState.status(this, status, System.currentTimeMillis() / 1000)

  private fun StackStateV1.withSupervisorLoopHeartbeat(): StackStateV1 =
    SupervisorState.heartbeat(this, System.currentTimeMillis() / 1000)

  private fun StackStateV1.withModuleHealth(snapshot: HealthSnapshot): StackStateV1 =
    SupervisorState.observe(this, "modules", snapshot, System.currentTimeMillis() / 1000)

  private data class RestartOutcome(
    val state: StackStateV1,
    val delayMillis: Long = 0L
  )

  private fun launchLoop(forceRestart: Boolean) {
    if (forceRestart) {
      loopJob?.cancel()
    } else if (loopJob?.isActive == true) {
      return
    }

    loopJob = scope.launch {
      runLoop()
    }
  }

  private fun ensureBackoffPolicy(name: String, config: StackConfigV1 = configProvider()) {
    if (!backoffs.containsKey(name)) {
      val (initialSeconds, maxSeconds, rapidWindowSeconds, maxRapidRestarts) = when (name) {
        "ssh" -> listOf(
          config.ssh.backoffInitialSeconds,
          config.ssh.backoffMaxSeconds,
          config.ssh.rapidWindowSeconds,
          config.ssh.maxRapidRestarts
        )
        "vpn" -> listOf(
          config.vpn.backoffInitialSeconds,
          config.vpn.backoffMaxSeconds,
          config.vpn.rapidWindowSeconds,
          config.vpn.maxRapidRestarts
        )
        else -> listOf(
          config.supervision.backoffInitialSeconds,
          config.supervision.backoffMaxSeconds,
          config.supervision.rapidWindowSeconds,
          config.supervision.maxRapidRestarts
        )
      }
      backoffs[name] = BackoffPolicy(
        initialSeconds = initialSeconds,
        maxSeconds = maxSeconds,
        rapidWindowSeconds = rapidWindowSeconds,
        maxRapidRestarts = maxRapidRestarts
      )
    }
  }

  companion object {
    private val ACTIVE_COMPONENT_NAMES = setOf("ssh", "vpn", "management", "ticket_screen", "runtime_cleanup", "cpu_frequency")
    private val EXPLICITLY_MANAGED_COMPONENT_NAMES = setOf(
      "ssh",
      "vpn",
      "management",
      "cpu_frequency"
    )
  }
}
