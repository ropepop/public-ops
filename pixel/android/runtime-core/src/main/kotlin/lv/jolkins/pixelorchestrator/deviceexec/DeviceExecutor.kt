package lv.jolkins.pixelorchestrator.deviceexec

import kotlin.time.Duration

interface DeviceExecutor {
  suspend fun isDeviceAccessAvailable(): Boolean
  suspend fun run(command: String, timeout: Duration = Duration.parse("30s")): DeviceResult
  suspend fun runScript(script: String, timeout: Duration = Duration.parse("120s")): DeviceResult
}
