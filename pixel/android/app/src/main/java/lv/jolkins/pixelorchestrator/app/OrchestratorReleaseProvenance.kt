package lv.jolkins.pixelorchestrator.app

import kotlinx.serialization.Serializable
import java.util.Properties

@Serializable
data class OrchestratorReleaseProvenance(
  val releaseId: String,
  val sourceCommit: String,
  val sourceDirty: Boolean,
  val builtAt: String
) {
  companion object {
    fun current(): OrchestratorReleaseProvenance {
      val properties = Properties()
      checkNotNull(OrchestratorReleaseProvenance::class.java.getResourceAsStream("/orchestrator-release.properties")) {
        "Packaged release provenance is missing"
      }.use { properties.load(it) }
      fun required(name: String): String = checkNotNull(properties.getProperty(name)?.takeIf { it.isNotBlank() }) {
        "Packaged release provenance is missing $name"
      }
      return OrchestratorReleaseProvenance(
        releaseId = required("releaseId"),
        sourceCommit = required("sourceCommit"),
        sourceDirty = required("sourceDirty").toBooleanStrict(),
        builtAt = required("builtAt")
      )
    }
  }
}
