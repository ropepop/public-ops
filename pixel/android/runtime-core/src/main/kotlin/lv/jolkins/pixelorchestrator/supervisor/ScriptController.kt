package lv.jolkins.pixelorchestrator.supervisor

import lv.jolkins.pixelorchestrator.deviceexec.DeviceExecutor

class ScriptController(
  override val name: String,
  private val deviceExecutor: DeviceExecutor,
  private val startCommand: String,
  private val stopCommand: String,
  private val healthCommand: String
) : ComponentController {

  override suspend fun start(): Boolean {
    return deviceExecutor.run(startCommand).ok
  }

  override suspend fun stop(): Boolean {
    return deviceExecutor.run(stopCommand).ok
  }

  override suspend fun health(): Boolean {
    return deviceExecutor.run(healthCommand).ok
  }
}
