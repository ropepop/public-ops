package lv.jolkins.pixelorchestrator.supervisor

import kotlinx.serialization.Serializable
import lv.jolkins.pixelorchestrator.coreconfig.*

/** State reductions stay typed; the engine owns all clocks, persistence and effects. */
internal object SupervisorState {
  fun mark(state: StackStateV1, name: String, status: ServiceStatus, failure: String, countAsRestart: Boolean, now: Long): StackStateV1 {
    val current = state.services[name] ?: ServiceRuntimeState()
    val running = status == ServiceStatus.RUNNING
    val restart = countAsRestart && running && current.status != ServiceStatus.RUNNING
    val next = current.copy(
      status = status,
      restartCount = if (restart) current.restartCount + 1 else current.restartCount,
      lastFailureReason = failure,
      lastStartedEpochSeconds = if (running) now else current.lastStartedEpochSeconds,
      lastHealthyEpochSeconds = if (running) now else current.lastHealthyEpochSeconds
    )
    return state.copy(services = state.services + (name to next))
  }

  fun event(state: StackStateV1, component: String, action: String, success: Boolean, details: String, now: Long): StackStateV1 =
    state.copy(operationLog = (state.operationLog + OperationEvent(now, component, action, success, details)).takeLast(100))

  fun status(state: StackStateV1, status: ServiceStatus, now: Long): StackStateV1 {
    val current = state.services["supervisor"] ?: ServiceRuntimeState()
    val running = status == ServiceStatus.RUNNING
    return state.copy(
      services = state.services + ("supervisor" to current.copy(
        status = status,
        lastStartedEpochSeconds = if (running) now else current.lastStartedEpochSeconds,
        lastHealthyEpochSeconds = if (running) now else current.lastHealthyEpochSeconds
      )),
      lastSuccessfulBootEpochSeconds = if (running) now else state.lastSuccessfulBootEpochSeconds
    )
  }

  fun heartbeat(state: StackStateV1, now: Long): StackStateV1 = state.copy(supervisorLoopHeartbeatEpochSeconds = now)

  fun observe(state: StackStateV1, kind: String, snapshot: HealthSnapshot, now: Long): StackStateV1 = when (kind) {
    "modules" -> state.copy(moduleState = state.moduleState + snapshot.moduleHealth.mapValues { (_, module) ->
      ModuleRuntimeState(module.status, module.healthy, now, module.details)
    })
    "management" -> {
      if (snapshot.evidence["management_enabled"] != "true") state else {
        val healthy = snapshot.managementHealthy
        val reason = snapshot.evidence["management_reason"].orEmpty().let { if (it.isBlank()) "unknown" else it }
        val current = state.services["management"] ?: ServiceRuntimeState()
        if (healthy && current.status != ServiceStatus.RUNNING) {
          event(mark(state, "management", ServiceStatus.RUNNING, "", false, now), "management", "health_recovered", true, "reason=$reason", now)
        } else if (!healthy && current.status != ServiceStatus.DEGRADED) {
          event(mark(state, "management", ServiceStatus.DEGRADED, reason, false, now), "management", "health_unhealthy", false, "reason=$reason", now)
        } else state
      }
    }
    else -> throw IllegalStateException("unknown supervisor state transition")
  }

  fun network(previous: StackStateV1, state: StackStateV1, snapshot: HealthSnapshot, config: StackConfigV1, now: Long): NetworkObservation {
    fun normalized(value: String): String = value.trim().let { if (it.equals("none", ignoreCase = true)) "" else it }
    fun evidence(key: String): String = snapshot.evidence[key].orEmpty()
    val fingerprint = normalized(evidence("network_fingerprint"))
    val ip = normalized(evidence("network_public_ipv4_candidate"))
    val priorFingerprint = normalized(state.lastNetworkFingerprint)
    val priorIp = normalized(state.lastObservedPublicIpv4)
    val fingerprintChanged = fingerprint.isNotEmpty() && priorFingerprint.isNotEmpty() && fingerprint != priorFingerprint
    val ipChanged = ip.isNotEmpty() && priorIp.isNotEmpty() && ip != priorIp
    val priorTransition = previous.lastHealthSnapshot.evidence["direct_public_transitioning"] == "true"
    var next = state
    if (fingerprintChanged) {
      next = next.copy(networkConvergenceUntilEpochSeconds = now + config.supervision.networkConvergenceWindowSeconds.coerceAtLeast(0))
      val transport = evidence("network_active_transport").let { if (it.isBlank()) "unknown" else it }
      next = event(next, "supervisor", "network_change", true, "transport=$transport public_ipv4=${ip.ifEmpty { "unknown" }}", now)
    }
    val failed = evidence("direct_public_path_healthy") == "false"
    val transitioning = evidence("direct_public_transitioning") == "true"
    val priorFailure = next.lastDirectPublicFailureEpochSeconds
    val details = "published_ip=${evidence("ddns_published_ipv4")} current_ip=${evidence("network_public_ipv4_candidate")}"
    if (failed) {
      next = next.copy(lastDirectPublicFailureEpochSeconds = now)
      if (priorFailure == 0L) next = event(next, "remote", "direct_public_degraded", false, details, now)
    } else if (priorFailure != 0L) {
      next = event(next.copy(lastDirectPublicFailureEpochSeconds = 0), "remote", "direct_public_recovered", true, details, now)
    }
    if (!failed) {
      if (transitioning && !priorTransition) {
        next = event(next, "remote", "direct_public_transition", true, "reason=${evidence("direct_public_transition_reason")} $details", now)
      } else if (!transitioning && priorTransition) {
        next = event(next, "remote", "direct_public_transition_recovered", true, details, now)
      }
    }
    if (fingerprint.isNotEmpty()) next = next.copy(lastNetworkFingerprint = fingerprint)
    if (ip.isNotEmpty()) next = next.copy(lastObservedPublicIpv4 = ip)
    return NetworkObservation(next, fingerprintChanged, ipChanged, now < next.networkConvergenceUntilEpochSeconds)
  }
}

@Serializable
internal data class NetworkObservation(val state: StackStateV1, val fingerprintChanged: Boolean, val publicIpv4Changed: Boolean, val convergenceActive: Boolean)
