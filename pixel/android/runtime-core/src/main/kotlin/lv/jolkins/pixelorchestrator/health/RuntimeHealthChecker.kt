package lv.jolkins.pixelorchestrator.health

import java.nio.charset.StandardCharsets
import lv.jolkins.pixelorchestrator.coreconfig.HealthSnapshot
import lv.jolkins.pixelorchestrator.coreconfig.ModuleHealthState
import lv.jolkins.pixelorchestrator.coreconfig.StackConfigV1

class RuntimeHealthChecker(
  private val commandRunner: CommandRunner
) {

  suspend fun check(config: StackConfigV1): HealthSnapshot {
    val probe = commandRunner.run(buildProbeCommand(config))
    return interpretProbe(config, probe, System.currentTimeMillis() / 1000)
  }

  private fun interpretProbe(config: StackConfigV1, probe: CommandResult, nowEpoch: Long): HealthSnapshot {
    val parsed = if (probe.ok) parseProbeOutput(probe.stdout, config) else null
    val idValue = parsed?.idU?.trim().orEmpty()
    val listenersOutput = parsed?.listeners.orEmpty()
    val sshEnabled = isModuleEnabled(config, "ssh")
    val vpnEnabled = isModuleEnabled(config, "vpn") && config.vpn.enabled
    val ticketScreenEnabled = isModuleEnabled(config, "ticket_screen")
    val vpnHealthy = if (vpnEnabled) parsed?.vpnHealth?.trim() == "1" else false
    val vpnEnabledEffective = parsed?.vpnEnabledEffective?.trim().orEmpty().ifBlank { if (vpnEnabled) "1" else "0" }
    val vpnTailscaledLive = parsed?.vpnTailscaledLive?.trim().orEmpty().ifBlank { "0" }
    val vpnTailscaledSock = parsed?.vpnTailscaledSock?.trim().orEmpty().ifBlank { "0" }
    val vpnTailnetIpv4 = parsed?.vpnTailnetIpv4?.trim().orEmpty()
    val vpnGuardChainIpv4 = parsed?.vpnGuardChainIpv4?.trim().orEmpty().ifBlank { "0" }
    val vpnGuardChainIpv6 = parsed?.vpnGuardChainIpv6?.trim().orEmpty().ifBlank { "0" }
    val managementEnabled = parsed?.managementEnabled?.trim() == "1"
    val managementHealthy = if (managementEnabled) parsed?.managementHealthy?.trim() == "1" else true
    val managementReason = parsed?.managementReason?.trim().orEmpty().ifBlank { if (managementEnabled) "unknown" else "disabled" }
    val managementAuthConsistent = when {
      !managementEnabled -> true
      parsed?.managementAuthConsistent?.trim() == "1" -> true
      parsed?.managementAuthConsistent?.trim() == "0" -> false
      managementReason == "password_auth_runtime_mismatch" || managementReason == "key_auth_runtime_mismatch" -> false
      else -> true
    }
    val managementAuthWarningReason =
      parsed?.managementAuthWarningReason?.trim().orEmpty().ifBlank {
        when {
          !managementEnabled -> "disabled"
          managementAuthConsistent -> "ok"
          managementReason == "password_auth_runtime_mismatch" || managementReason == "key_auth_runtime_mismatch" -> managementReason
          else -> "unknown"
        }
      }
    val managementSshListenerRaw = parsed?.managementSshListener?.trim().orEmpty()
    val managementSshListener = managementSshListenerRaw.ifBlank { "0" }
    val managementSshAuthMode = parsed?.managementSshAuthMode?.trim().orEmpty().ifBlank { "disabled" }
    val managementSshPasswordAuthRequested = parsed?.managementSshPasswordAuthRequested?.trim().orEmpty().ifBlank { "0" }
    val managementSshPasswordAuthReady = parsed?.managementSshPasswordAuthReady?.trim().orEmpty().ifBlank { "0" }
    val managementSshKeyAuthRequested = parsed?.managementSshKeyAuthRequested?.trim().orEmpty().ifBlank { "0" }
    val managementSshKeyAuthReady = parsed?.managementSshKeyAuthReady?.trim().orEmpty().ifBlank { "0" }
    val managementPmPath = parsed?.managementPmPath?.trim().orEmpty()
    val managementAmPath = parsed?.managementAmPath?.trim().orEmpty()
    val managementLogcatPath = parsed?.managementLogcatPath?.trim().orEmpty()
    val managementRequireWirelessDebug = config.supervision.managementRequireWirelessDebug
    val managementRequireAuthConsistency = config.supervision.managementRequireAuthConsistency
    val managementWirelessDebugEnabled = parsed?.managementWirelessDebugEnabled?.trim().orEmpty().ifBlank { "0" }
    val managementWirelessDebugTlsPort = parsed?.managementWirelessDebugTlsPort?.trim().orEmpty()
    val managementWirelessDebugLive = parsed?.managementWirelessDebugLive?.trim().orEmpty().ifBlank { "0" }
    val managementWirelessDebugLivePorts = parsed?.managementWirelessDebugLivePorts?.trim().orEmpty()
    val managementWirelessDebugHealthy = parsed?.managementWirelessDebugHealthy?.trim().orEmpty().ifBlank { "0" }
    val managementWirelessDebugReason = parsed?.managementWirelessDebugReason?.trim().orEmpty()
      .ifBlank { "unknown" }
    val managementWifiEnabled = parsed?.managementWifiEnabled?.trim().orEmpty().ifBlank { "0" }
    val managementWifiConnected = parsed?.managementWifiConnected?.trim().orEmpty().ifBlank { "0" }
    val managementWifiIpv4 = parsed?.managementWifiIpv4?.trim().orEmpty()
    val managementMobileIface = parsed?.managementMobileIface?.trim().orEmpty()
    val managementMobileIpv4 = parsed?.managementMobileIpv4?.trim().orEmpty()
    val managementActiveTransport = parsed?.managementActiveTransport?.trim().orEmpty().ifBlank { "unknown" }
    val managementPublicIpv4Candidate = parsed?.managementPublicIpv4Candidate?.trim().orEmpty()
    val managementNetworkFingerprint = parsed?.managementNetworkFingerprint?.trim().orEmpty()
    val managementPathHealthy = if (managementEnabled) managementHealthy else true
    val supervisorLoopHeartbeat = parsed?.supervisorLoopHeartbeatEpoch.orEmpty()

    val deviceAccessGranted = idValue == "0"
    val ticketScreenHealthy = listenersOutput.hasPort(TICKET_SCREEN_PORT)
    val sshHealthy = when {
      !sshEnabled -> false
      managementSshListenerRaw.isNotBlank() -> managementSshListener == "1"
      else -> listenersOutput.hasPort(config.ssh.port)
    }
    val supervisorLoopHeartbeatAge = heartbeatAgeSeconds(supervisorLoopHeartbeat, nowEpoch)
    val supervisorLoopFreshSeconds = supervisorLoopFreshSeconds(config)
    val supervisorLoopHealthy =
      supervisorLoopHeartbeatAge != null && supervisorLoopHeartbeatAge <= supervisorLoopFreshSeconds
    val managementAuthHealthy = !managementEnabled || managementAuthConsistent
    val managementAuthGateHealthy =
      !managementEnabled || !managementRequireAuthConsistency || managementAuthHealthy
    val supervisorHealthy = deviceAccessGranted &&
      (!sshEnabled || sshHealthy) &&
      (!vpnEnabled || vpnHealthy) &&
      (!managementEnabled || managementHealthy)
    val deployHealthy = supervisorLoopHealthy &&
      deviceAccessGranted &&
      ticketScreenHealthy &&
      (!sshEnabled || sshHealthy) &&
      (!vpnEnabled || vpnHealthy) &&
      (!managementEnabled || managementHealthy) &&
      managementAuthGateHealthy
    val moduleHealth = mapOf(
      "ssh" to ModuleHealthState(
        healthy = sshHealthy,
        status = when {
          !sshEnabled -> "disabled"
          sshHealthy -> "running"
          else -> "degraded"
        },
        details = mapOf(
          "ssh_port" to config.ssh.port.toString(),
          "ssh_enabled" to sshEnabled.toString(),
          "ssh_listener" to managementSshListener
        )
      ),
      "vpn" to ModuleHealthState(
        healthy = vpnHealthy,
        status = when {
          !vpnEnabled -> "disabled"
          vpnHealthy -> "running"
          else -> "degraded"
        },
        details = mapOf(
          "vpn_required" to vpnEnabled.toString(),
          "vpn_enabled" to vpnEnabled.toString(),
          "interface_name" to config.vpn.interfaceName,
          "vpn_enabled_effective" to vpnEnabledEffective,
          "tailscaled_live" to vpnTailscaledLive,
          "tailscaled_sock" to vpnTailscaledSock,
          "tailnet_ipv4" to vpnTailnetIpv4.ifBlank { "none" },
          "guard_chain_ipv4" to vpnGuardChainIpv4,
          "guard_chain_ipv6" to vpnGuardChainIpv6
        )
      ),
      "management" to ModuleHealthState(
        healthy = managementHealthy,
        status = when {
          !managementEnabled -> "disabled"
          managementHealthy -> "running"
          else -> "degraded"
        },
        details = mapOf(
          "management_enabled" to managementEnabled.toString(),
          "failure_reason" to managementReason,
          "management_auth_healthy" to managementAuthHealthy.toString(),
          "management_auth_required" to managementRequireAuthConsistency.toString(),
          "management_auth_gate_healthy" to managementAuthGateHealthy.toString(),
          "management_auth_consistent" to managementAuthConsistent.toString(),
          "management_auth_warning_reason" to managementAuthWarningReason,
          "ssh_listener" to managementSshListener,
          "ssh_auth_mode" to managementSshAuthMode,
          "ssh_password_auth_requested" to managementSshPasswordAuthRequested,
          "ssh_password_auth_ready" to managementSshPasswordAuthReady,
          "ssh_key_auth_requested" to managementSshKeyAuthRequested,
          "ssh_key_auth_ready" to managementSshKeyAuthReady,
          "pm_path" to managementPmPath.ifBlank { "none" },
          "am_path" to managementAmPath.ifBlank { "none" },
          "logcat_path" to managementLogcatPath.ifBlank { "none" },
          "management_path_healthy" to managementPathHealthy.toString(),
          "require_wireless_debug" to managementRequireWirelessDebug.toString(),
          "wireless_debug_enabled" to managementWirelessDebugEnabled,
          "wireless_debug_tls_port" to managementWirelessDebugTlsPort.ifBlank { "none" },
          "wireless_debug_live" to managementWirelessDebugLive,
          "wireless_debug_live_ports" to managementWirelessDebugLivePorts.ifBlank { "none" },
          "wireless_debug_healthy" to managementWirelessDebugHealthy,
          "wireless_debug_reason" to managementWirelessDebugReason,
          "wifi_enabled" to managementWifiEnabled,
          "wifi_connected" to managementWifiConnected,
          "wifi_ipv4" to managementWifiIpv4.ifBlank { "none" },
          "mobile_iface" to managementMobileIface.ifBlank { "none" },
          "mobile_ipv4" to managementMobileIpv4.ifBlank { "none" },
          "active_transport" to managementActiveTransport,
          "public_ipv4_candidate" to managementPublicIpv4Candidate.ifBlank { "none" },
          "network_fingerprint" to managementNetworkFingerprint.ifBlank { "none" },
          "vpn_required" to managementEnabled.toString(),
          "vpn_healthy" to vpnHealthy.toString(),
          "tailnet_ipv4" to vpnTailnetIpv4.ifBlank { "none" }
        )
      ),
      "ticket_screen" to ModuleHealthState(
        healthy = ticketScreenHealthy,
        status = when {
          ticketScreenHealthy -> "running"
          else -> "degraded"
        },
        details = mapOf(
          "ticket_screen_enabled" to ticketScreenEnabled.toString(),
          "deploy_required" to "true",
          "ticket_screen_port" to TICKET_SCREEN_PORT.toString(),
          "listener" to if (ticketScreenHealthy) "1" else "0"
        )
      ),
      "supervisor" to ModuleHealthState(
        healthy = supervisorLoopHealthy,
        status = if (supervisorLoopHealthy) "running" else "degraded",
        details = mapOf(
          "device_access_granted" to deviceAccessGranted.toString(),
          "loop_heartbeat_age_sec" to (supervisorLoopHeartbeatAge?.toString() ?: "unknown"),
          "loop_heartbeat_fresh_sec" to supervisorLoopFreshSeconds.toString(),
          "deploy_healthy" to deployHealthy.toString()
        )
      )
    )

    val snapshot = HealthSnapshot(
      generatedEpochSeconds = nowEpoch,
      deviceAccessGranted = deviceAccessGranted,
      managementHealthy = managementHealthy,
      sshHealthy = sshHealthy,
      vpnHealthy = vpnHealthy,
      supervisorLoopHealthy = supervisorLoopHealthy,
      managementAuthHealthy = managementAuthHealthy,
      deployHealthy = deployHealthy,
      supervisorHealthy = supervisorHealthy,
      moduleHealth = moduleHealth,
      evidence = mapOf(
        "id_u" to idValue,
        "ssh_port" to config.ssh.port.toString(),
        "ssh_enabled" to sshEnabled.toString(),
        "vpn_enabled" to vpnEnabled.toString(),
        "vpn_interface_name" to config.vpn.interfaceName,
        "vpn_healthy" to vpnHealthy.toString(),
        "vpn_enabled_effective" to vpnEnabledEffective,
        "vpn_tailscaled_live" to vpnTailscaledLive,
        "vpn_tailscaled_sock" to vpnTailscaledSock,
        "vpn_tailnet_ipv4" to vpnTailnetIpv4.ifBlank { "none" },
        "vpn_guard_chain_ipv4" to vpnGuardChainIpv4,
        "vpn_guard_chain_ipv6" to vpnGuardChainIpv6,
        "management_enabled" to managementEnabled.toString(),
        "management_healthy" to managementHealthy.toString(),
        "management_path_healthy" to managementPathHealthy.toString(),
        "management_reason" to managementReason,
        "management_auth_healthy" to managementAuthHealthy.toString(),
        "management_auth_required" to managementRequireAuthConsistency.toString(),
        "management_auth_gate_healthy" to managementAuthGateHealthy.toString(),
        "management_auth_consistent" to managementAuthConsistent.toString(),
        "management_auth_warning_reason" to managementAuthWarningReason,
        "management_ssh_listener" to managementSshListener,
        "management_ssh_auth_mode" to managementSshAuthMode,
        "management_ssh_password_auth_requested" to managementSshPasswordAuthRequested,
        "management_ssh_password_auth_ready" to managementSshPasswordAuthReady,
        "management_ssh_key_auth_requested" to managementSshKeyAuthRequested,
        "management_ssh_key_auth_ready" to managementSshKeyAuthReady,
        "management_pm_path" to managementPmPath.ifBlank { "none" },
        "management_am_path" to managementAmPath.ifBlank { "none" },
        "management_logcat_path" to managementLogcatPath.ifBlank { "none" },
        "management_require_wireless_debug" to managementRequireWirelessDebug.toString(),
        "management_wireless_debug_enabled" to managementWirelessDebugEnabled,
        "management_wireless_debug_tls_port" to managementWirelessDebugTlsPort.ifBlank { "none" },
        "wireless_debug_live" to managementWirelessDebugLive,
        "wireless_debug_live_ports" to managementWirelessDebugLivePorts.ifBlank { "none" },
        "management_wireless_debug_healthy" to managementWirelessDebugHealthy,
        "management_wireless_debug_reason" to managementWirelessDebugReason,
        "network_wifi_enabled" to managementWifiEnabled,
        "network_wifi_connected" to managementWifiConnected,
        "network_wifi_ipv4" to managementWifiIpv4.ifBlank { "none" },
        "network_mobile_iface" to managementMobileIface.ifBlank { "none" },
        "network_mobile_ipv4" to managementMobileIpv4.ifBlank { "none" },
        "network_active_transport" to managementActiveTransport,
        "network_public_ipv4_candidate" to managementPublicIpv4Candidate.ifBlank { "none" },
        "network_fingerprint" to managementNetworkFingerprint.ifBlank { "none" },
        "supervisor_loop_heartbeat_age_sec" to (supervisorLoopHeartbeatAge?.toString() ?: "unknown"),
        "supervisor_loop_heartbeat_fresh_sec" to supervisorLoopFreshSeconds.toString(),
        "supervisor_loop_healthy" to supervisorLoopHealthy.toString(),
        "ticket_screen_deploy_required" to "true",
        "ticket_screen_healthy" to ticketScreenHealthy.toString(),
        "deploy_healthy" to deployHealthy.toString(),
        "listeners_ok" to (probe.ok && parsed != null).toString(),
      )
    )
    return snapshot.copy(
      moduleHealth = snapshot.moduleHealth.toSortedMap().mapValues { (_, module) ->
        module.copy(details = module.details.toSortedMap())
      },
      evidence = snapshot.evidence.toSortedMap()
    )
  }

  private fun heartbeatAgeSeconds(epochText: String, nowEpoch: Long): Long? {
    val epoch = epochText.trim().toLongOrNull() ?: return null
    return if (epoch <= nowEpoch) nowEpoch - epoch else 0L
  }

  private fun isModuleEnabled(config: StackConfigV1, moduleId: String): Boolean {
    return config.modules[moduleId]?.enabled ?: true
  }

  private fun supervisorLoopFreshSeconds(config: StackConfigV1): Long {
    val maxBackoffSeconds = listOf(
      config.supervision.backoffMaxSeconds,
      config.ssh.backoffMaxSeconds,
      config.vpn.backoffMaxSeconds
    ).maxOrNull()?.toLong() ?: config.supervision.backoffMaxSeconds.toLong()
    val maxPollSeconds = maxOf(
      config.supervision.healthPollSeconds.toLong().coerceAtLeast(1L),
      config.supervision.networkConvergencePollSeconds.toLong().coerceAtLeast(1L)
    )
    return maxOf(30L, maxBackoffSeconds + maxPollSeconds + 5L)
  }

  private fun parseProbeOutput(stdout: String, config: StackConfigV1): ParsedProbe? {
    var section: ProbeSection = ProbeSection.NONE
    var seenId = false
    var seenListeners = false
    var seenSupervisorLoopHeartbeat = false
    var seenVpnHealth = false
    var seenVpnEnabledEffective = false
    var seenVpnTailscaledLive = false
    var seenVpnTailscaledSock = false
    var seenVpnTailnetIpv4 = false
    var seenVpnGuardChainIpv4 = false
    var seenVpnGuardChainIpv6 = false
    var seenManagementEnabled = false
    var seenManagementHealthy = false
    var seenManagementReason = false
    var seenManagementAuthConsistent = false
    var seenManagementAuthWarningReason = false
    var seenManagementSshListener = false
    var seenManagementSshAuthMode = false
    var seenManagementSshPasswordAuthRequested = false
    var seenManagementSshPasswordAuthReady = false
    var seenManagementSshKeyAuthRequested = false
    var seenManagementSshKeyAuthReady = false
    var seenManagementPmPath = false
    var seenManagementAmPath = false
    var seenManagementLogcatPath = false
    var seenManagementWirelessDebugEnabled = false
    var seenManagementWirelessDebugTlsPort = false
    var seenManagementWirelessDebugLive = false
    var seenManagementWirelessDebugLivePorts = false
    var seenManagementWirelessDebugHealthy = false
    var seenManagementWirelessDebugReason = false
    var seenManagementWifiEnabled = false
    var seenManagementWifiConnected = false
    var seenManagementWifiIpv4 = false
    var seenManagementMobileIface = false
    var seenManagementMobileIpv4 = false
    var seenManagementActiveTransport = false
    var seenManagementPublicIpv4Candidate = false
    var seenManagementNetworkFingerprint = false
    var seenEnd = false
    val idBuilder = StringBuilder()
    val listenersBuilder = StringBuilder()
    val supervisorLoopHeartbeatBuilder = StringBuilder()
    val vpnHealthBuilder = StringBuilder()
    val vpnEnabledEffectiveBuilder = StringBuilder()
    val vpnTailscaledLiveBuilder = StringBuilder()
    val vpnTailscaledSockBuilder = StringBuilder()
    val vpnTailnetIpv4Builder = StringBuilder()
    val vpnGuardChainIpv4Builder = StringBuilder()
    val vpnGuardChainIpv6Builder = StringBuilder()
    val managementEnabledBuilder = StringBuilder()
    val managementHealthyBuilder = StringBuilder()
    val managementReasonBuilder = StringBuilder()
    val managementAuthConsistentBuilder = StringBuilder()
    val managementAuthWarningReasonBuilder = StringBuilder()
    val managementSshListenerBuilder = StringBuilder()
    val managementSshAuthModeBuilder = StringBuilder()
    val managementSshPasswordAuthRequestedBuilder = StringBuilder()
    val managementSshPasswordAuthReadyBuilder = StringBuilder()
    val managementSshKeyAuthRequestedBuilder = StringBuilder()
    val managementSshKeyAuthReadyBuilder = StringBuilder()
    val managementPmPathBuilder = StringBuilder()
    val managementAmPathBuilder = StringBuilder()
    val managementLogcatPathBuilder = StringBuilder()
    val managementWirelessDebugEnabledBuilder = StringBuilder()
    val managementWirelessDebugTlsPortBuilder = StringBuilder()
    val managementWirelessDebugLiveBuilder = StringBuilder()
    val managementWirelessDebugLivePortsBuilder = StringBuilder()
    val managementWirelessDebugHealthyBuilder = StringBuilder()
    val managementWirelessDebugReasonBuilder = StringBuilder()
    val managementWifiEnabledBuilder = StringBuilder()
    val managementWifiConnectedBuilder = StringBuilder()
    val managementWifiIpv4Builder = StringBuilder()
    val managementMobileIfaceBuilder = StringBuilder()
    val managementMobileIpv4Builder = StringBuilder()
    val managementActiveTransportBuilder = StringBuilder()
    val managementPublicIpv4CandidateBuilder = StringBuilder()
    val managementNetworkFingerprintBuilder = StringBuilder()

    stdout.lineSequence().forEach { line ->
      when (line.trimEnd()) {
        MARKER_ID_U -> {
          section = ProbeSection.ID_U
          seenId = true
          return@forEach
        }
        MARKER_LISTENERS -> {
          section = ProbeSection.LISTENERS
          seenListeners = true
          return@forEach
        }
        MARKER_SUPERVISOR_LOOP_HEARTBEAT -> {
          section = ProbeSection.SUPERVISOR_LOOP_HEARTBEAT
          seenSupervisorLoopHeartbeat = true
          return@forEach
        }
        MARKER_VPN_HEALTH -> {
          section = ProbeSection.VPN_HEALTH
          seenVpnHealth = true
          return@forEach
        }
        MARKER_VPN_ENABLED_EFFECTIVE -> {
          section = ProbeSection.VPN_ENABLED_EFFECTIVE
          seenVpnEnabledEffective = true
          return@forEach
        }
        MARKER_VPN_TAILSCALED_LIVE -> {
          section = ProbeSection.VPN_TAILSCALED_LIVE
          seenVpnTailscaledLive = true
          return@forEach
        }
        MARKER_VPN_TAILSCALED_SOCK -> {
          section = ProbeSection.VPN_TAILSCALED_SOCK
          seenVpnTailscaledSock = true
          return@forEach
        }
        MARKER_VPN_TAILNET_IPV4 -> {
          section = ProbeSection.VPN_TAILNET_IPV4
          seenVpnTailnetIpv4 = true
          return@forEach
        }
        MARKER_VPN_GUARD_CHAIN_IPV4 -> {
          section = ProbeSection.VPN_GUARD_CHAIN_IPV4
          seenVpnGuardChainIpv4 = true
          return@forEach
        }
        MARKER_VPN_GUARD_CHAIN_IPV6 -> {
          section = ProbeSection.VPN_GUARD_CHAIN_IPV6
          seenVpnGuardChainIpv6 = true
          return@forEach
        }
        MARKER_MANAGEMENT_ENABLED -> {
          section = ProbeSection.MANAGEMENT_ENABLED
          seenManagementEnabled = true
          return@forEach
        }
        MARKER_MANAGEMENT_HEALTHY -> {
          section = ProbeSection.MANAGEMENT_HEALTHY
          seenManagementHealthy = true
          return@forEach
        }
        MARKER_MANAGEMENT_REASON -> {
          section = ProbeSection.MANAGEMENT_REASON
          seenManagementReason = true
          return@forEach
        }
        MARKER_MANAGEMENT_AUTH_CONSISTENT -> {
          section = ProbeSection.MANAGEMENT_AUTH_CONSISTENT
          seenManagementAuthConsistent = true
          return@forEach
        }
        MARKER_MANAGEMENT_AUTH_WARNING_REASON -> {
          section = ProbeSection.MANAGEMENT_AUTH_WARNING_REASON
          seenManagementAuthWarningReason = true
          return@forEach
        }
        MARKER_MANAGEMENT_SSH_LISTENER -> {
          section = ProbeSection.MANAGEMENT_SSH_LISTENER
          seenManagementSshListener = true
          return@forEach
        }
        MARKER_MANAGEMENT_SSH_AUTH_MODE -> {
          section = ProbeSection.MANAGEMENT_SSH_AUTH_MODE
          seenManagementSshAuthMode = true
          return@forEach
        }
        MARKER_MANAGEMENT_SSH_PASSWORD_AUTH_REQUESTED -> {
          section = ProbeSection.MANAGEMENT_SSH_PASSWORD_AUTH_REQUESTED
          seenManagementSshPasswordAuthRequested = true
          return@forEach
        }
        MARKER_MANAGEMENT_SSH_PASSWORD_AUTH_READY -> {
          section = ProbeSection.MANAGEMENT_SSH_PASSWORD_AUTH_READY
          seenManagementSshPasswordAuthReady = true
          return@forEach
        }
        MARKER_MANAGEMENT_SSH_KEY_AUTH_REQUESTED -> {
          section = ProbeSection.MANAGEMENT_SSH_KEY_AUTH_REQUESTED
          seenManagementSshKeyAuthRequested = true
          return@forEach
        }
        MARKER_MANAGEMENT_SSH_KEY_AUTH_READY -> {
          section = ProbeSection.MANAGEMENT_SSH_KEY_AUTH_READY
          seenManagementSshKeyAuthReady = true
          return@forEach
        }
        MARKER_MANAGEMENT_PM_PATH -> {
          section = ProbeSection.MANAGEMENT_PM_PATH
          seenManagementPmPath = true
          return@forEach
        }
        MARKER_MANAGEMENT_AM_PATH -> {
          section = ProbeSection.MANAGEMENT_AM_PATH
          seenManagementAmPath = true
          return@forEach
        }
        MARKER_MANAGEMENT_LOGCAT_PATH -> {
          section = ProbeSection.MANAGEMENT_LOGCAT_PATH
          seenManagementLogcatPath = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIRELESS_DEBUG_ENABLED -> {
          section = ProbeSection.MANAGEMENT_WIRELESS_DEBUG_ENABLED
          seenManagementWirelessDebugEnabled = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIRELESS_DEBUG_TLS_PORT -> {
          section = ProbeSection.MANAGEMENT_WIRELESS_DEBUG_TLS_PORT
          seenManagementWirelessDebugTlsPort = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIRELESS_DEBUG_LIVE -> {
          section = ProbeSection.MANAGEMENT_WIRELESS_DEBUG_LIVE
          seenManagementWirelessDebugLive = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIRELESS_DEBUG_LIVE_PORTS -> {
          section = ProbeSection.MANAGEMENT_WIRELESS_DEBUG_LIVE_PORTS
          seenManagementWirelessDebugLivePorts = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIRELESS_DEBUG_HEALTHY -> {
          section = ProbeSection.MANAGEMENT_WIRELESS_DEBUG_HEALTHY
          seenManagementWirelessDebugHealthy = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIRELESS_DEBUG_REASON -> {
          section = ProbeSection.MANAGEMENT_WIRELESS_DEBUG_REASON
          seenManagementWirelessDebugReason = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIFI_ENABLED -> {
          section = ProbeSection.MANAGEMENT_WIFI_ENABLED
          seenManagementWifiEnabled = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIFI_CONNECTED -> {
          section = ProbeSection.MANAGEMENT_WIFI_CONNECTED
          seenManagementWifiConnected = true
          return@forEach
        }
        MARKER_MANAGEMENT_WIFI_IPV4 -> {
          section = ProbeSection.MANAGEMENT_WIFI_IPV4
          seenManagementWifiIpv4 = true
          return@forEach
        }
        MARKER_MANAGEMENT_MOBILE_IFACE -> {
          section = ProbeSection.MANAGEMENT_MOBILE_IFACE
          seenManagementMobileIface = true
          return@forEach
        }
        MARKER_MANAGEMENT_MOBILE_IPV4 -> {
          section = ProbeSection.MANAGEMENT_MOBILE_IPV4
          seenManagementMobileIpv4 = true
          return@forEach
        }
        MARKER_MANAGEMENT_ACTIVE_TRANSPORT -> {
          section = ProbeSection.MANAGEMENT_ACTIVE_TRANSPORT
          seenManagementActiveTransport = true
          return@forEach
        }
        MARKER_MANAGEMENT_PUBLIC_IPV4_CANDIDATE -> {
          section = ProbeSection.MANAGEMENT_PUBLIC_IPV4_CANDIDATE
          seenManagementPublicIpv4Candidate = true
          return@forEach
        }
        MARKER_MANAGEMENT_NETWORK_FINGERPRINT -> {
          section = ProbeSection.MANAGEMENT_NETWORK_FINGERPRINT
          seenManagementNetworkFingerprint = true
          return@forEach
        }
        MARKER_END -> {
          section = ProbeSection.NONE
          seenEnd = true
          return@forEach
        }
        else -> if (line.startsWith("__PIXEL_HEALTH_")) {
          section = ProbeSection.NONE
          return@forEach
        }
      }

      when (section) {
        ProbeSection.ID_U -> idBuilder.appendLine(line)
        ProbeSection.LISTENERS -> listenersBuilder.appendLine(line)
        ProbeSection.SUPERVISOR_LOOP_HEARTBEAT -> supervisorLoopHeartbeatBuilder.appendLine(line)
        ProbeSection.VPN_HEALTH -> vpnHealthBuilder.appendLine(line)
        ProbeSection.VPN_ENABLED_EFFECTIVE -> vpnEnabledEffectiveBuilder.appendLine(line)
        ProbeSection.VPN_TAILSCALED_LIVE -> vpnTailscaledLiveBuilder.appendLine(line)
        ProbeSection.VPN_TAILSCALED_SOCK -> vpnTailscaledSockBuilder.appendLine(line)
        ProbeSection.VPN_TAILNET_IPV4 -> vpnTailnetIpv4Builder.appendLine(line)
        ProbeSection.VPN_GUARD_CHAIN_IPV4 -> vpnGuardChainIpv4Builder.appendLine(line)
        ProbeSection.VPN_GUARD_CHAIN_IPV6 -> vpnGuardChainIpv6Builder.appendLine(line)
        ProbeSection.MANAGEMENT_ENABLED -> managementEnabledBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_HEALTHY -> managementHealthyBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_REASON -> managementReasonBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_AUTH_CONSISTENT -> managementAuthConsistentBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_AUTH_WARNING_REASON -> managementAuthWarningReasonBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_SSH_LISTENER -> managementSshListenerBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_SSH_AUTH_MODE -> managementSshAuthModeBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_SSH_PASSWORD_AUTH_REQUESTED -> managementSshPasswordAuthRequestedBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_SSH_PASSWORD_AUTH_READY -> managementSshPasswordAuthReadyBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_SSH_KEY_AUTH_REQUESTED -> managementSshKeyAuthRequestedBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_SSH_KEY_AUTH_READY -> managementSshKeyAuthReadyBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_PM_PATH -> managementPmPathBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_AM_PATH -> managementAmPathBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_LOGCAT_PATH -> managementLogcatPathBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIRELESS_DEBUG_ENABLED -> managementWirelessDebugEnabledBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIRELESS_DEBUG_TLS_PORT -> managementWirelessDebugTlsPortBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIRELESS_DEBUG_LIVE -> managementWirelessDebugLiveBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIRELESS_DEBUG_LIVE_PORTS -> managementWirelessDebugLivePortsBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIRELESS_DEBUG_HEALTHY -> managementWirelessDebugHealthyBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIRELESS_DEBUG_REASON -> managementWirelessDebugReasonBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIFI_ENABLED -> managementWifiEnabledBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIFI_CONNECTED -> managementWifiConnectedBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_WIFI_IPV4 -> managementWifiIpv4Builder.appendLine(line)
        ProbeSection.MANAGEMENT_MOBILE_IFACE -> managementMobileIfaceBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_MOBILE_IPV4 -> managementMobileIpv4Builder.appendLine(line)
        ProbeSection.MANAGEMENT_ACTIVE_TRANSPORT -> managementActiveTransportBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_PUBLIC_IPV4_CANDIDATE -> managementPublicIpv4CandidateBuilder.appendLine(line)
        ProbeSection.MANAGEMENT_NETWORK_FINGERPRINT -> managementNetworkFingerprintBuilder.appendLine(line)
        ProbeSection.NONE -> Unit
      }
    }

    if (
      !seenId || !seenListeners || !seenSupervisorLoopHeartbeat ||
      !seenVpnHealth || !seenVpnEnabledEffective ||
      !seenVpnTailscaledLive || !seenVpnTailscaledSock || !seenVpnTailnetIpv4 ||
      !seenVpnGuardChainIpv4 || !seenVpnGuardChainIpv6 ||
      !seenManagementEnabled || !seenManagementHealthy || !seenManagementReason ||
      !seenManagementAuthConsistent || !seenManagementAuthWarningReason || !seenManagementSshListener ||
      !seenManagementSshAuthMode || !seenManagementSshPasswordAuthRequested || !seenManagementSshPasswordAuthReady ||
      !seenManagementSshKeyAuthRequested || !seenManagementSshKeyAuthReady ||
      !seenManagementPmPath || !seenManagementAmPath || !seenManagementLogcatPath ||
      !seenManagementWirelessDebugEnabled || !seenManagementWirelessDebugTlsPort ||
      !seenManagementWirelessDebugLive || !seenManagementWirelessDebugLivePorts ||
      !seenManagementWirelessDebugHealthy || !seenManagementWirelessDebugReason ||
      !seenManagementWifiEnabled || !seenManagementWifiConnected || !seenManagementWifiIpv4 ||
      !seenManagementMobileIface || !seenManagementMobileIpv4 || !seenManagementActiveTransport ||
      !seenManagementPublicIpv4Candidate || !seenManagementNetworkFingerprint ||
      !seenEnd
    ) {
      return null
    }

    return ParsedProbe(
      idU = idBuilder.toString(),
      listeners = listenersBuilder.toString(),
      supervisorLoopHeartbeatEpoch = supervisorLoopHeartbeatBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      vpnHealth = vpnHealthBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      vpnEnabledEffective = vpnEnabledEffectiveBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      vpnTailscaledLive = vpnTailscaledLiveBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      vpnTailscaledSock = vpnTailscaledSockBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      vpnTailnetIpv4 = vpnTailnetIpv4Builder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      vpnGuardChainIpv4 = vpnGuardChainIpv4Builder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      vpnGuardChainIpv6 = vpnGuardChainIpv6Builder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementEnabled = managementEnabledBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementHealthy = managementHealthyBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementReason = managementReasonBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "unknown",
      managementAuthConsistent = managementAuthConsistentBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "1",
      managementAuthWarningReason = managementAuthWarningReasonBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "ok",
      managementSshListener = managementSshListenerBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementSshAuthMode = managementSshAuthModeBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "disabled",
      managementSshPasswordAuthRequested = managementSshPasswordAuthRequestedBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementSshPasswordAuthReady = managementSshPasswordAuthReadyBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementSshKeyAuthRequested = managementSshKeyAuthRequestedBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementSshKeyAuthReady = managementSshKeyAuthReadyBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementPmPath = managementPmPathBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementAmPath = managementAmPathBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementLogcatPath = managementLogcatPathBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementWirelessDebugEnabled = managementWirelessDebugEnabledBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementWirelessDebugTlsPort = managementWirelessDebugTlsPortBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementWirelessDebugLive = managementWirelessDebugLiveBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementWirelessDebugLivePorts = managementWirelessDebugLivePortsBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementWirelessDebugHealthy = managementWirelessDebugHealthyBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementWirelessDebugReason = managementWirelessDebugReasonBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "unknown",
      managementWifiEnabled = managementWifiEnabledBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementWifiConnected = managementWifiConnectedBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "0",
      managementWifiIpv4 = managementWifiIpv4Builder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementMobileIface = managementMobileIfaceBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementMobileIpv4 = managementMobileIpv4Builder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementActiveTransport = managementActiveTransportBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "unknown",
      managementPublicIpv4Candidate = managementPublicIpv4CandidateBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
      managementNetworkFingerprint = managementNetworkFingerprintBuilder.lineSequence().firstOrNull { it.isNotBlank() } ?: "",
    )
  }

  private fun String.hasPort(port: Int): Boolean {
    return lineSequence().any { line ->
      line.contains(":$port ") || line.endsWith(":$port")
    }
  }

  private data class ParsedProbe(
    val idU: String,
    val listeners: String,
    val supervisorLoopHeartbeatEpoch: String,
    val vpnHealth: String,
    val vpnEnabledEffective: String,
    val vpnTailscaledLive: String,
    val vpnTailscaledSock: String,
    val vpnTailnetIpv4: String,
    val vpnGuardChainIpv4: String,
    val vpnGuardChainIpv6: String,
    val managementEnabled: String,
    val managementHealthy: String,
    val managementReason: String,
    val managementAuthConsistent: String,
    val managementAuthWarningReason: String,
    val managementSshListener: String,
    val managementSshAuthMode: String,
    val managementSshPasswordAuthRequested: String,
    val managementSshPasswordAuthReady: String,
    val managementSshKeyAuthRequested: String,
    val managementSshKeyAuthReady: String,
    val managementPmPath: String,
    val managementAmPath: String,
    val managementLogcatPath: String,
    val managementWirelessDebugEnabled: String,
    val managementWirelessDebugTlsPort: String,
    val managementWirelessDebugLive: String,
    val managementWirelessDebugLivePorts: String,
    val managementWirelessDebugHealthy: String,
    val managementWirelessDebugReason: String,
    val managementWifiEnabled: String,
    val managementWifiConnected: String,
    val managementWifiIpv4: String,
    val managementMobileIface: String,
    val managementMobileIpv4: String,
    val managementActiveTransport: String,
    val managementPublicIpv4Candidate: String,
    val managementNetworkFingerprint: String,
  )

  private enum class ProbeSection {
    NONE,
    ID_U,
    LISTENERS,
    SUPERVISOR_LOOP_HEARTBEAT,
    VPN_HEALTH,
    VPN_ENABLED_EFFECTIVE,
    VPN_TAILSCALED_LIVE,
    VPN_TAILSCALED_SOCK,
    VPN_TAILNET_IPV4,
    VPN_GUARD_CHAIN_IPV4,
    VPN_GUARD_CHAIN_IPV6,
    MANAGEMENT_ENABLED,
    MANAGEMENT_HEALTHY,
    MANAGEMENT_REASON,
    MANAGEMENT_AUTH_CONSISTENT,
    MANAGEMENT_AUTH_WARNING_REASON,
    MANAGEMENT_SSH_LISTENER,
    MANAGEMENT_SSH_AUTH_MODE,
    MANAGEMENT_SSH_PASSWORD_AUTH_REQUESTED,
    MANAGEMENT_SSH_PASSWORD_AUTH_READY,
    MANAGEMENT_SSH_KEY_AUTH_REQUESTED,
    MANAGEMENT_SSH_KEY_AUTH_READY,
    MANAGEMENT_PM_PATH,
    MANAGEMENT_AM_PATH,
    MANAGEMENT_LOGCAT_PATH,
    MANAGEMENT_WIRELESS_DEBUG_ENABLED,
    MANAGEMENT_WIRELESS_DEBUG_TLS_PORT,
    MANAGEMENT_WIRELESS_DEBUG_LIVE,
    MANAGEMENT_WIRELESS_DEBUG_LIVE_PORTS,
    MANAGEMENT_WIRELESS_DEBUG_HEALTHY,
    MANAGEMENT_WIRELESS_DEBUG_REASON,
    MANAGEMENT_WIFI_ENABLED,
    MANAGEMENT_WIFI_CONNECTED,
    MANAGEMENT_WIFI_IPV4,
    MANAGEMENT_MOBILE_IFACE,
    MANAGEMENT_MOBILE_IPV4,
    MANAGEMENT_ACTIVE_TRANSPORT,
    MANAGEMENT_PUBLIC_IPV4_CANDIDATE,
    MANAGEMENT_NETWORK_FINGERPRINT,
  }

  private fun singleQuote(value: String): String {
    check(StandardCharsets.UTF_8.newEncoder().canEncode(value)) { "invalid health configuration JSON" }
    return "'" + value.replace("'", "'\"'\"'") + "'"
  }

  private fun buildProbeCommand(config: StackConfigV1): String {
    val supervisorStateFile = singleQuote("/data/data/lv.jolkins.pixelorchestrator/files/stack-store/orchestrator-state-v1.json")
    val managementMarkers = listOf(
      "vpn_health" to MARKER_VPN_HEALTH,
      "vpn_enabled" to MARKER_VPN_ENABLED_EFFECTIVE,
      "tailscaled_live" to MARKER_VPN_TAILSCALED_LIVE,
      "tailscaled_sock" to MARKER_VPN_TAILSCALED_SOCK,
      "tailnet_ipv4" to MARKER_VPN_TAILNET_IPV4,
      "guard_chain_ipv4" to MARKER_VPN_GUARD_CHAIN_IPV4,
      "guard_chain_ipv6" to MARKER_VPN_GUARD_CHAIN_IPV6,
      "management_enabled" to MARKER_MANAGEMENT_ENABLED,
      "management_healthy" to MARKER_MANAGEMENT_HEALTHY,
      "management_reason" to MARKER_MANAGEMENT_REASON,
      "management_auth_consistent" to MARKER_MANAGEMENT_AUTH_CONSISTENT,
      "management_auth_warning_reason" to MARKER_MANAGEMENT_AUTH_WARNING_REASON,
      "ssh_listener" to MARKER_MANAGEMENT_SSH_LISTENER,
      "ssh_auth_mode" to MARKER_MANAGEMENT_SSH_AUTH_MODE,
      "ssh_password_auth_requested" to MARKER_MANAGEMENT_SSH_PASSWORD_AUTH_REQUESTED,
      "ssh_password_auth_ready" to MARKER_MANAGEMENT_SSH_PASSWORD_AUTH_READY,
      "ssh_key_auth_requested" to MARKER_MANAGEMENT_SSH_KEY_AUTH_REQUESTED,
      "ssh_key_auth_ready" to MARKER_MANAGEMENT_SSH_KEY_AUTH_READY,
      "pm_path" to MARKER_MANAGEMENT_PM_PATH,
      "am_path" to MARKER_MANAGEMENT_AM_PATH,
      "logcat_path" to MARKER_MANAGEMENT_LOGCAT_PATH,
      "wireless_debug_enabled" to MARKER_MANAGEMENT_WIRELESS_DEBUG_ENABLED,
      "wireless_debug_tls_port" to MARKER_MANAGEMENT_WIRELESS_DEBUG_TLS_PORT,
      "wireless_debug_live" to MARKER_MANAGEMENT_WIRELESS_DEBUG_LIVE,
      "wireless_debug_live_ports" to MARKER_MANAGEMENT_WIRELESS_DEBUG_LIVE_PORTS,
      "wireless_debug_healthy" to MARKER_MANAGEMENT_WIRELESS_DEBUG_HEALTHY,
      "wireless_debug_reason" to MARKER_MANAGEMENT_WIRELESS_DEBUG_REASON,
      "wifi_enabled" to MARKER_MANAGEMENT_WIFI_ENABLED,
      "wifi_connected" to MARKER_MANAGEMENT_WIFI_CONNECTED,
      "wifi_ipv4" to MARKER_MANAGEMENT_WIFI_IPV4,
      "mobile_iface" to MARKER_MANAGEMENT_MOBILE_IFACE,
      "mobile_ipv4" to MARKER_MANAGEMENT_MOBILE_IPV4,
      "active_transport" to MARKER_MANAGEMENT_ACTIVE_TRANSPORT,
      "public_ipv4_candidate" to MARKER_MANAGEMENT_PUBLIC_IPV4_CANDIDATE,
      "network_fingerprint" to MARKER_MANAGEMENT_NETWORK_FINGERPRINT
    ).joinToString("\n") { (key, marker) -> "        marker[\"$key\"] = \"$marker\"" }
    return buildString {
      append("""
      set +e
      printf '$MARKER_ID_U\n'
      id -u 2>/dev/null || true
      printf '$MARKER_LISTENERS\n'
      ss -ltn 2>/dev/null || true
      """)
      append("""
      printf '$MARKER_SUPERVISOR_LOOP_HEARTBEAT\n'
      if [ -r $supervisorStateFile ]; then
        sed -n 's/.*"supervisorLoopHeartbeatEpochSeconds"[[:space:]]*:[[:space:]]*\([0-9][0-9]*\).*/\1/p' $supervisorStateFile 2>/dev/null | sed -n '1p'
      fi
      """)
      append("""
      management_report=""
      set +e
      management_report=${'$'}(PIXEL_MANAGEMENT_HEALTH_REPORT=1 sh /data/local/pixel-stack/bin/pixel-management-health.sh --report 2>/dev/null)
      management_health_rc=${'$'}?
      set -e
      printf '%s\n' "${'$'}management_report" | awk -v expected_enabled=${if (config.vpn.enabled || (config.modules["vpn"]?.enabled ?: false)) "1" else "0"} -v health_rc="${'$'}management_health_rc" '
        BEGIN {
$managementMarkers
        }
        {
          separator = index($0, "=")
          if (separator == 0) next
          key = substr($0, 1, separator - 1)
          if (key in marker && !(key in value)) value[key] = substr($0, separator + 1)
        }
        END {
          if (value["vpn_health"] == "") value["vpn_health"] = expected_enabled ? "0" : "1"
          if (value["management_enabled"] == "") value["management_enabled"] = expected_enabled ? "1" : "0"
          if (value["management_healthy"] == "") value["management_healthy"] = (value["management_enabled"] == "1" && health_rc != 0) ? "0" : "1"
          if (value["management_reason"] == "") value["management_reason"] = (value["management_enabled"] == "1") ? "unknown" : "disabled"
          for (key in marker) {
            print marker[key]
            print value[key]
          }
        }
      '
      """)
      append("""
      printf '$MARKER_END\n'
      """)
    }.trimIndent()
  }

  companion object {
    private const val TICKET_SCREEN_PORT = 9388
    private const val MARKER_ID_U = "__PIXEL_HEALTH_ID_U__"
    private const val MARKER_LISTENERS = "__PIXEL_HEALTH_LISTENERS__"
    private const val MARKER_SUPERVISOR_LOOP_HEARTBEAT = "__PIXEL_HEALTH_SUPERVISOR_LOOP_HEARTBEAT__"
    private const val MARKER_VPN_HEALTH = "__PIXEL_HEALTH_VPN_HEALTH__"
    private const val MARKER_VPN_ENABLED_EFFECTIVE = "__PIXEL_HEALTH_VPN_ENABLED_EFFECTIVE__"
    private const val MARKER_VPN_TAILSCALED_LIVE = "__PIXEL_HEALTH_VPN_TAILSCALED_LIVE__"
    private const val MARKER_VPN_TAILSCALED_SOCK = "__PIXEL_HEALTH_VPN_TAILSCALED_SOCK__"
    private const val MARKER_VPN_TAILNET_IPV4 = "__PIXEL_HEALTH_VPN_TAILNET_IPV4__"
    private const val MARKER_VPN_GUARD_CHAIN_IPV4 = "__PIXEL_HEALTH_VPN_GUARD_CHAIN_IPV4__"
    private const val MARKER_VPN_GUARD_CHAIN_IPV6 = "__PIXEL_HEALTH_VPN_GUARD_CHAIN_IPV6__"
    private const val MARKER_MANAGEMENT_ENABLED = "__PIXEL_HEALTH_MANAGEMENT_ENABLED__"
    private const val MARKER_MANAGEMENT_HEALTHY = "__PIXEL_HEALTH_MANAGEMENT_HEALTHY__"
    private const val MARKER_MANAGEMENT_REASON = "__PIXEL_HEALTH_MANAGEMENT_REASON__"
    private const val MARKER_MANAGEMENT_AUTH_CONSISTENT = "__PIXEL_HEALTH_MANAGEMENT_AUTH_CONSISTENT__"
    private const val MARKER_MANAGEMENT_AUTH_WARNING_REASON = "__PIXEL_HEALTH_MANAGEMENT_AUTH_WARNING_REASON__"
    private const val MARKER_MANAGEMENT_SSH_LISTENER = "__PIXEL_HEALTH_MANAGEMENT_SSH_LISTENER__"
    private const val MARKER_MANAGEMENT_SSH_AUTH_MODE = "__PIXEL_HEALTH_MANAGEMENT_SSH_AUTH_MODE__"
    private const val MARKER_MANAGEMENT_SSH_PASSWORD_AUTH_REQUESTED = "__PIXEL_HEALTH_MANAGEMENT_SSH_PASSWORD_AUTH_REQUESTED__"
    private const val MARKER_MANAGEMENT_SSH_PASSWORD_AUTH_READY = "__PIXEL_HEALTH_MANAGEMENT_SSH_PASSWORD_AUTH_READY__"
    private const val MARKER_MANAGEMENT_SSH_KEY_AUTH_REQUESTED = "__PIXEL_HEALTH_MANAGEMENT_SSH_KEY_AUTH_REQUESTED__"
    private const val MARKER_MANAGEMENT_SSH_KEY_AUTH_READY = "__PIXEL_HEALTH_MANAGEMENT_SSH_KEY_AUTH_READY__"
    private const val MARKER_MANAGEMENT_PM_PATH = "__PIXEL_HEALTH_MANAGEMENT_PM_PATH__"
    private const val MARKER_MANAGEMENT_AM_PATH = "__PIXEL_HEALTH_MANAGEMENT_AM_PATH__"
    private const val MARKER_MANAGEMENT_LOGCAT_PATH = "__PIXEL_HEALTH_MANAGEMENT_LOGCAT_PATH__"
    private const val MARKER_MANAGEMENT_WIRELESS_DEBUG_ENABLED = "__PIXEL_HEALTH_MANAGEMENT_WIRELESS_DEBUG_ENABLED__"
    private const val MARKER_MANAGEMENT_WIRELESS_DEBUG_TLS_PORT = "__PIXEL_HEALTH_MANAGEMENT_WIRELESS_DEBUG_TLS_PORT__"
    private const val MARKER_MANAGEMENT_WIRELESS_DEBUG_LIVE = "__PIXEL_HEALTH_MANAGEMENT_WIRELESS_DEBUG_LIVE__"
    private const val MARKER_MANAGEMENT_WIRELESS_DEBUG_LIVE_PORTS = "__PIXEL_HEALTH_MANAGEMENT_WIRELESS_DEBUG_LIVE_PORTS__"
    private const val MARKER_MANAGEMENT_WIRELESS_DEBUG_HEALTHY = "__PIXEL_HEALTH_MANAGEMENT_WIRELESS_DEBUG_HEALTHY__"
    private const val MARKER_MANAGEMENT_WIRELESS_DEBUG_REASON = "__PIXEL_HEALTH_MANAGEMENT_WIRELESS_DEBUG_REASON__"
    private const val MARKER_MANAGEMENT_WIFI_ENABLED = "__PIXEL_HEALTH_MANAGEMENT_WIFI_ENABLED__"
    private const val MARKER_MANAGEMENT_WIFI_CONNECTED = "__PIXEL_HEALTH_MANAGEMENT_WIFI_CONNECTED__"
    private const val MARKER_MANAGEMENT_WIFI_IPV4 = "__PIXEL_HEALTH_MANAGEMENT_WIFI_IPV4__"
    private const val MARKER_MANAGEMENT_MOBILE_IFACE = "__PIXEL_HEALTH_MANAGEMENT_MOBILE_IFACE__"
    private const val MARKER_MANAGEMENT_MOBILE_IPV4 = "__PIXEL_HEALTH_MANAGEMENT_MOBILE_IPV4__"
    private const val MARKER_MANAGEMENT_ACTIVE_TRANSPORT = "__PIXEL_HEALTH_MANAGEMENT_ACTIVE_TRANSPORT__"
    private const val MARKER_MANAGEMENT_PUBLIC_IPV4_CANDIDATE = "__PIXEL_HEALTH_MANAGEMENT_PUBLIC_IPV4_CANDIDATE__"
    private const val MARKER_MANAGEMENT_NETWORK_FINGERPRINT = "__PIXEL_HEALTH_MANAGEMENT_NETWORK_FINGERPRINT__"
    private const val MARKER_END = "__PIXEL_HEALTH_DONE__"
  }
}
