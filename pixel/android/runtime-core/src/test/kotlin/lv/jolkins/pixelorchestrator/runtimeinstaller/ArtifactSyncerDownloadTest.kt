package lv.jolkins.pixelorchestrator.runtimeinstaller

import java.nio.file.Files
import java.security.MessageDigest
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class ArtifactSyncerDownloadTest {
  @get:Rule val temporaryFolder = TemporaryFolder.builder().assureDeletion().build()

  @Test
  fun syncCopiesArtifactFromAbsoluteLocalPath() {
    val sourceDir = temporaryFolder.newFolder("artifact-syncer-source").toPath()
    val cacheDir = temporaryFolder.newFolder("artifact-syncer-cache").toPath()
    val source = sourceDir.resolve("artifact.tar")
    Files.writeString(source, "artifact-bytes")

    val syncer = ArtifactSyncer(cacheDir)
    val entry = ArtifactEntry(
      id = "artifact",
      url = source.toString(),
      sha256 = "",
      fileName = "artifact.tar",
      sizeBytes = 0,
      required = true
    )

    val target = syncer.sync(entry)
    assertTrue(Files.exists(target))
    assertEquals("artifact-bytes", Files.readString(target))
  }

  @Test
  fun syncRejectsRemoteOrMalformedSourceBeforeCopy() {
    val cacheDir = temporaryFolder.newFolder("artifact-syncer-http").toPath()
    val syncer = ArtifactSyncer(cacheDir)

    for ((url, reason) in listOf(
      "https://example.invalid/artifact.tar" to "Remote artifact source is not allowed",
      "/synthetic-\uD800🔒" to "Artifact source contains malformed UTF-16"
    )) {
      val entry = ArtifactEntry(
        id = "artifact",
        url = url,
        sha256 = "",
        fileName = "artifact.tar",
        sizeBytes = 0,
        required = true
      )

      val error = assertFailsWith<IllegalStateException> {
        syncer.sync(entry)
      }

      assertTrue(error.message.orEmpty().contains(reason))
      assertFalse(Files.exists(cacheDir.resolve(entry.fileName)))
    }
  }

  @Test
  fun syncFailsWhenLocalSourceMissing() {
    val cacheDir = temporaryFolder.newFolder("artifact-syncer-missing").toPath()
    val syncer = ArtifactSyncer(cacheDir)

    val entry = ArtifactEntry(
      id = "artifact",
      url = "/tmp/does-not-exist-artifact.tar",
      sha256 = "",
      fileName = "artifact.tar",
      sizeBytes = 0,
      required = true
    )

    val error = assertFailsWith<IllegalStateException> {
      syncer.sync(entry)
    }

    assertTrue(error.message.orEmpty().contains("Artifact sync failed"))
  }

  @Test
  fun syncReplacesStaleCachedArtifactWhenShaChangesUnderSameFileName() {
    val sourceDir = temporaryFolder.newFolder("artifact-syncer-refresh-source").toPath()
    val cacheDir = temporaryFolder.newFolder("artifact-syncer-refresh-cache").toPath()
    val source = sourceDir.resolve("artifact.tar")
    Files.writeString(source, "fresh-artifact")

    val target = cacheDir.resolve("artifact.tar")
    Files.writeString(target, "stale-artifact")

    val syncer = ArtifactSyncer(cacheDir)
    val entry = ArtifactEntry(
      id = "artifact",
      url = source.toString(),
      sha256 = sha256("fresh-artifact".toByteArray()),
      fileName = "artifact.tar",
      sizeBytes = 0,
      required = true
    )

    val synced = syncer.sync(entry)

    assertEquals(target, synced)
    assertEquals("fresh-artifact", Files.readString(synced))
  }

  @Test
  fun releaseDeletesOnlyThePrivateStagingCopy() {
    val sourceDir = temporaryFolder.newFolder("artifact-syncer-release-source").toPath()
    val cacheDir = temporaryFolder.newFolder("artifact-syncer-release-cache").toPath()
    val source = sourceDir.resolve("artifact.tar")
    Files.writeString(source, "artifact-bytes")
    val syncer = ArtifactSyncer(cacheDir)
    val entry = ArtifactEntry(
      id = "artifact",
      url = source.toString(),
      sha256 = sha256("artifact-bytes".toByteArray()),
      fileName = "artifact.tar",
      sizeBytes = Files.size(source),
      required = true
    )

    val staged = syncer.sync(entry)
    syncer.release(staged)
    syncer.release(source)

    assertFalse(Files.exists(staged))
    assertTrue(Files.exists(source))
  }

  private fun sha256(bytes: ByteArray): String {
    return MessageDigest.getInstance("SHA-256")
      .digest(bytes)
      .joinToString("") { "%02x".format(it) }
  }
}
