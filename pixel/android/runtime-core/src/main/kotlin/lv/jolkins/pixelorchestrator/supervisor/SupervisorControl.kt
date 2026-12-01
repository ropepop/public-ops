package lv.jolkins.pixelorchestrator.supervisor

import lv.jolkins.pixelorchestrator.coreconfig.HealthSnapshot

interface SupervisorControl {
  suspend fun pauseRecovery(component: String, paused: Boolean) {}
  suspend fun startAll()
  suspend fun resumeSupervision()
  suspend fun stopAll()
  suspend fun startComponent(component: String)
  suspend fun stopComponent(component: String)
  suspend fun restart(component: String)
  suspend fun runHealthCheck(): HealthSnapshot
}
