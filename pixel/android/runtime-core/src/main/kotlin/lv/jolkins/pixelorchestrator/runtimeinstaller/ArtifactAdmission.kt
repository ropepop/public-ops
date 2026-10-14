package lv.jolkins.pixelorchestrator.runtimeinstaller

/** Callers retain platform effects and the facade/installer exception types. */
object ArtifactAdmission {
  fun validateBootstrap(manifest: ArtifactManifest, required: List<String>, optional: List<String>, signature: String) {
    validateAccessArtifacts(manifest.artifacts)
    check(manifest.signatureSchema.lowercase() == signature) {
      "Unsupported manifest signature schema: ${manifest.signatureSchema}"
    }
    check(manifest.manifestVersion.trim().isNotEmpty()) { "Manifest version is required" }
    for ((kind, ids) in listOf("required" to required, "optional" to optional)) {
      for (id in ids) {
        val entry = manifest.artifacts.firstOrNull { it.id == id }
        if (entry == null) {
          check(kind != "required") { "Missing required artifact: $id" }
          continue
        }
        check(entry.required) {
          if (kind == "required") "Required artifact must set required=true: $id"
          else "Bootstrap artifact must set required=true when present: $id"
        }
        check(localArtifactPath(entry.url) != null) {
          "Artifact ${entry.id} has unsupported url '${entry.url}'. Use /absolute/path or file:///absolute/path and stage with deploy_orchestrator_apk.sh --runtime-bundle-dir."
        }
      }
    }
  }

  fun validateRequired(manifest: ArtifactManifest, rootfs: String?) {
    check(rootfs == null) { "Phone rootfs installation is retired; use the VPS" }
    validateAccessArtifacts(manifest.artifacts)
    for (id in listOf("dropbear-bundle", "tailscale-bundle")) {
      val entry = manifest.artifacts.firstOrNull { it.id == id }
      check(entry != null) { "Missing required artifact in manifest: $id" }
      check(entry.required) { "Required artifact must set required=true: $id" }
    }
  }

  fun validateComponent(component: String, manifest: ComponentReleaseManifest, facade: Boolean) {
    val expectedArtifact = when (component) {
      "ssh" -> "dropbear-bundle"
      "vpn" -> "tailscale-bundle"
      else -> error("Phone component installation supports only SSH/Tailscale access; other workloads belong on the VPS")
    }
    val accessOnly = manifest.artifacts.all { it.id == expectedArtifact }
    val accessError = "Phone component release does not match its SSH/Tailscale access owner"
    if (facade) check(accessOnly) { accessError } else require(accessOnly) { accessError }
    val validSignature = manifest.signatureSchema.lowercase() == "none"
    val signatureError = "Unsupported component release signature schema: ${manifest.signatureSchema}"
    val failure = when {
      facade && !validSignature -> signatureError
      manifest.schema != 1 -> "Unsupported component release schema: ${manifest.schema}"
      manifest.componentId != component -> "Component release manifest targets ${manifest.componentId}, expected $component"
      !validSignature -> signatureError
      manifest.releaseId.trim().isEmpty() -> "Component release id is required for $component"
      manifest.artifacts.isEmpty() -> "Component release artifacts are required for $component"
      facade -> manifest.artifacts.firstOrNull { localArtifactPath(it.url) == null }?.let {
        "Component release artifact ${it.id} has unsupported url '${it.url}'. Use /absolute/path or file:///absolute/path and stage with deploy_orchestrator_apk.sh --component-release-dir."
      }
      else -> null
    }
    if (facade) check(failure == null) { failure.orEmpty() } else require(failure == null) { failure.orEmpty() }
  }

  fun orderComponent(component: String, artifacts: List<ArtifactEntry>): List<ArtifactEntry> {
    if (component != "dns") return artifacts.toList()
    return listOf("adguardhome-rootfs", "dns-runtime-assets").map { id ->
      checkNotNull(artifacts.lastOrNull { it.id == id }) { "Missing required dns release artifact: $id" }
    }
  }

  private fun validateAccessArtifacts(artifacts: List<ArtifactEntry>) {
    check(artifacts.all { it.id == "dropbear-bundle" || it.id == "tailscale-bundle" }) {
      "Phone deployment supports only Dropbear/Tailscale access artifacts; other workloads belong on the VPS"
    }
  }
}
