package lv.jolkins.pixelorchestrator.app.phoneautomation

interface PhoneAutomationRuntimeController {
  fun start()
  fun stop(reason: String)
}

data class PhoneAutomationActionResult(val success: Boolean, val detail: String)
data class PhoneAutomationPreparationResult(val ready: Boolean, val detail: String)
