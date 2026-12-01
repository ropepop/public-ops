package lv.jolkins.pixelorchestrator.coreconfig

import kotlinx.serialization.Serializable

@Serializable
data class StackConfigV1(
  val schema: Int = 1,
  val runtime: RuntimeConfig = RuntimeConfig(),
  val ssh: SshConfig = SshConfig(),
  val vpn: VpnConfig = VpnConfig(),
  val redeploy: RedeployConfig = RedeployConfig(),
  val supervision: SupervisionConfig = SupervisionConfig(),
  val modules: Map<String, ModuleConfig> = emptyMap(),
  val observability: ObservabilityConfig = ObservabilityConfig()
)

@Serializable
data class RuntimeConfig(
  val baseDir: String = "/data/local/pixel-stack",
  val controlMode: String = "local-su",
  val bootMode: String = "android-dual-path"
)

@Serializable
data class SshConfig(
  val bindAddress: String = "0.0.0.0",
  val port: Int = 2222,
  val authMode: String = "key_password",
  val passwordAuthEnabled: Boolean = true,
  val keepAliveSeconds: Int = 30,
  val idleTimeoutSeconds: Int = 0,
  val receiveWindowBytes: Int = 262144,
  val wifiForceLowLatencyMode: Boolean = true,
  val wifiForceHiPerfMode: Boolean = false,
  val maxRapidRestarts: Int = 5,
  val rapidWindowSeconds: Int = 300,
  val backoffInitialSeconds: Int = 5,
  val backoffMaxSeconds: Int = 60,
  val dropbearRootDir: String = "/data/local/pixel-stack/ssh",
  val authorizedKeysSourceFile: String = "/data/local/pixel-stack/conf/ssh/authorized_keys",
  val passwordHashSourceFile: String = "/data/local/pixel-stack/conf/ssh/root_password.hash"
)

@Serializable
data class VpnConfig(
  val enabled: Boolean = false,
  val runtimeExecutor: String = "/data/local/pixel-stack/vpn",
  val authKeyFile: String = "/data/local/pixel-stack/conf/vpn/tailscale-authkey",
  val interfaceName: String = "tailscale0",
  val hostname: String = "",
  val advertiseTags: String = "",
  val acceptRoutes: Boolean = false,
  val acceptDns: Boolean = false,
  val nativeWirelessDebugEnabled: Boolean = false,
  val maxRapidRestarts: Int = 5,
  val rapidWindowSeconds: Int = 300,
  val backoffInitialSeconds: Int = 5,
  val backoffMaxSeconds: Int = 60
)

@Serializable
data class RedeployConfig(
  val healthWaitSeconds: Int = 180,
  val healthRetrySeconds: Int = 3,
  val neighborGraceSeconds: Int = 12
)

@Serializable
data class SupervisionConfig(
  val healthPollSeconds: Int = 15,
  val networkConvergenceWindowSeconds: Int = 180,
  val networkConvergencePollSeconds: Int = 5,
  val unhealthyFails: Int = 3,
  val managementUnhealthyFails: Int = 2,
  val managementRequireWirelessDebug: Boolean = false,
  val managementRequireAuthConsistency: Boolean = false,
  val managementRecoveryCooldownSeconds: Int = 120,
  val maxRapidRestarts: Int = 5,
  val rapidWindowSeconds: Int = 300,
  val backoffInitialSeconds: Int = 5,
  val backoffMaxSeconds: Int = 60
)

@Serializable
data class ModuleConfig(
  val enabled: Boolean = true,
  val startCommandOverride: String = "",
  val stopCommandOverride: String = "",
  val healthCommandOverride: String = ""
)

@Serializable
data class ObservabilityConfig(
  val enabled: Boolean = true,
  val runIdEnvVar: String = "PIXEL_RUN_ID",
  val eventOutputDir: String = "/data/local/pixel-stack/logs/events",
  val evidenceRoot: String = "/data/local/pixel-stack/logs/evidence"
)
