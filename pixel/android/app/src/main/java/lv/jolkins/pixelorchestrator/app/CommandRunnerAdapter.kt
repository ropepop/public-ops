package lv.jolkins.pixelorchestrator.app

import lv.jolkins.pixelorchestrator.health.CommandResult
import lv.jolkins.pixelorchestrator.health.CommandRunner
import lv.jolkins.pixelorchestrator.deviceexec.DeviceExecutor

class CommandRunnerAdapter(
  private val deviceExecutor: DeviceExecutor
) : CommandRunner {
  override suspend fun run(command: String): CommandResult {
    val result = deviceExecutor.run(command)
    return CommandResult(
      ok = result.ok,
      stdout = result.stdout,
      stderr = result.stderr
    )
  }
}
