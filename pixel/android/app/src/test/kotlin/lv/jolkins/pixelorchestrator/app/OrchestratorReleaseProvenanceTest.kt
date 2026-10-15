package lv.jolkins.pixelorchestrator.app

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import lv.jolkins.pixelorchestrator.runtimeinstaller.AssetProvider
import java.io.FileNotFoundException
import java.io.StringWriter
import java.util.Properties
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class OrchestratorReleaseProvenanceTest {
  @Test
  fun actionResultSerializesTheReleaseThatProducedIt() {
    val result = OrchestratorActionResult(
      pixelRunId = "run-123",
      action = "health",
      component = "ticket_screen",
      success = true,
      message = "healthy",
      recordedAt = "2026-07-10T10:11:12Z",
      releaseProvenance = OrchestratorReleaseProvenance(
        releaseId = "pixel-20260710-abc123",
        sourceCommit = "abc123def456",
        sourceDirty = false,
        builtAt = "2026-07-10T10:00:00Z"
      )
    )

    val encoded = Json.encodeToString(OrchestratorActionResult.serializer(), result)
    val provenance = Json.parseToJsonElement(encoded).jsonObject
      .getValue("releaseProvenance")
      .jsonObject

    assertEquals("pixel-20260710-abc123", provenance.getValue("releaseId").jsonPrimitive.content)
    assertEquals("abc123def456", provenance.getValue("sourceCommit").jsonPrimitive.content)
    assertFalse(provenance.getValue("sourceDirty").jsonPrimitive.content.toBoolean())
    assertEquals("2026-07-10T10:00:00Z", provenance.getValue("builtAt").jsonPrimitive.content)

    val legacy = Json.decodeFromString(OrchestratorActionResult.serializer(), """
      {"pixelRunId":"legacy-123","action":"health","component":"ticket_screen",
       "success":true,"message":"healthy legacy","outputPath":"/tmp/legacy-result",
       "recordedAt":"2026-07-01T10:00:00Z"}
    """.trimIndent())
    assertEquals("legacy-123", legacy.pixelRunId)
    assertEquals("health", legacy.action)
    assertEquals("ticket_screen", legacy.component)
    assertEquals(true, legacy.success)
    assertEquals("healthy legacy", legacy.message)
    assertEquals("/tmp/legacy-result", legacy.outputPath)
    assertEquals("2026-07-01T10:00:00Z", legacy.recordedAt)
    assertNull(legacy.releaseProvenance)
  }

  @Test
  fun packagedBuildIdentityIsInspectableFromAssets() {
    val provenance = OrchestratorReleaseProvenance.current(assets(packagedProperties))

    assertEquals(OrchestratorReleaseProvenance(
      releaseId = "pixel release=abc123",
      sourceCommit = "abc123def456",
      sourceDirty = false,
      builtAt = "2026-07-10T10:00:00Z"
    ), provenance)
  }

  @Test
  fun missingPackagedIdentityFails() {
    assertThrows(FileNotFoundException::class.java) { OrchestratorReleaseProvenance.current(assets(null)) }
  }

  @Test
  fun missingOrBlankPackagedFieldsFail() {
    for (name in listOf("releaseId", "sourceCommit", "sourceDirty", "builtAt")) {
      for (value in listOf(null, " ")) {
        val properties = Properties().apply { load(packagedProperties.reader()) }
        if (value == null) properties.remove(name) else properties.setProperty(name, value)
        val content = StringWriter().also { properties.store(it, null) }.toString()
        assertThrows(name, IllegalStateException::class.java) {
          OrchestratorReleaseProvenance.current(assets(content))
        }
      }
    }
  }

  @Test
  fun malformedPackagedDirtyStateFails() {
    assertThrows(IllegalArgumentException::class.java) {
      OrchestratorReleaseProvenance.current(assets(packagedProperties.replace("sourceDirty=false", "sourceDirty=unknown")))
    }
  }

  private fun assets(content: String?): AssetProvider = object : AssetProvider {
    override fun open(path: String) =
      if (path == "orchestrator-release.properties" && content != null) content.byteInputStream(Charsets.ISO_8859_1)
      else throw FileNotFoundException(path)
    override fun list(path: String): List<String> = emptyList()
  }

  private val packagedProperties = """
    releaseId=pixel\ release\=abc123
    sourceCommit=abc123def456
    sourceDirty=false
    builtAt=2026-07-10T10\:00\:00Z
  """.trimIndent()
}
