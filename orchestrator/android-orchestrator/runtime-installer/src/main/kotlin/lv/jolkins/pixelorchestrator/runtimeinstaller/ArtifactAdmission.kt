package lv.jolkins.pixelorchestrator.runtimeinstaller

import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*

/** Manifest decisions share the artifact owner; callers retain platform effects and exception types. */
object ArtifactAdmission {
  private val json = Json
  fun validateBootstrap(manifest: ArtifactManifest, required: List<String>, optional: List<String>, signature: String) {
    val args = buildJsonObject {
      put("manifest", json.encodeToJsonElement(manifest))
      put("required", JsonArray(required.map(::JsonPrimitive)))
      put("optional", JsonArray(optional.map(::JsonPrimitive)))
      put("signature", signature)
    }
    checkError("bootstrap_manifest", args)
  }
  fun validateRequired(manifest: ArtifactManifest, rootfs: String?) {
    checkError("required_manifest", buildJsonObject {put("manifest",json.encodeToJsonElement(manifest));put("rootfs",rootfs)})
  }
  fun validateComponent(component: String, manifest: ComponentReleaseManifest, facade: Boolean) {
    val failure = NativeArtifact.call("component_manifest", buildJsonObject {
      put("component",component);put("manifest",json.encodeToJsonElement(manifest));put("facade",facade)
    }).jsonPrimitive.contentOrNull
    if (facade) check(failure == null) {failure.orEmpty()} else require(failure == null) {failure.orEmpty()}
  }
  fun orderComponent(component: String, artifacts: List<ArtifactEntry>): List<ArtifactEntry> {
    val result = NativeArtifact.call("component_order",buildJsonObject {
      put("component",component);put("artifacts",json.encodeToJsonElement(artifacts))
    }).jsonObject
    val failure = result.getValue("error").jsonPrimitive.contentOrNull
    check(failure == null) {failure.orEmpty()}
    return result.getValue("indices").jsonArray.map {artifacts[it.jsonPrimitive.int]}
  }
  private fun checkError(operation: String, args: JsonObject) {
    val failure = NativeArtifact.call(operation,args).jsonPrimitive.contentOrNull
    check(failure == null) {failure.orEmpty()}
  }
}
