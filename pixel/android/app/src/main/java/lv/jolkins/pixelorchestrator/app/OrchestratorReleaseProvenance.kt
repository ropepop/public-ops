package lv.jolkins.pixelorchestrator.app

import kotlinx.serialization.Serializable
import lv.jolkins.pixelorchestrator.runtimeinstaller.AssetProvider
import java.util.Properties

@Serializable
data class OrchestratorReleaseProvenance(
  val releaseId: String,
  val sourceCommit: String,
  val sourceDirty: Boolean,
  val builtAt: String
) {
  companion object {
    fun current(assets: AssetProvider): OrchestratorReleaseProvenance {
      val properties = Properties()
      assets.open("orchestrator-release.properties").use { properties.load(it) }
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
