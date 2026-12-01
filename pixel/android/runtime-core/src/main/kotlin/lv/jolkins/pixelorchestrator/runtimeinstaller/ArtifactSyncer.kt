package lv.jolkins.pixelorchestrator.runtimeinstaller

import java.nio.file.Files
import java.nio.file.AccessDeniedException
import java.nio.file.NoSuchFileException
import java.nio.charset.StandardCharsets
import java.nio.file.Path
import java.nio.file.Paths
import java.nio.file.StandardCopyOption
import java.security.MessageDigest
import java.io.IOException
import kotlinx.coroutines.runBlocking
import lv.jolkins.pixelorchestrator.deviceexec.DeviceExecutor
import lv.jolkins.pixelorchestrator.deviceexec.ShellEscaper

class ArtifactSyncer(
  private val cacheDir: Path,
  private val deviceExecutor: DeviceExecutor? = null
) {

  init {
    Files.createDirectories(cacheDir)
  }

  fun sync(entry: ArtifactEntry): Path {
    val target = cacheDir.resolve(entry.fileName)
    if (Files.exists(target)) {
      val expectedSha = entry.sha256.trim().lowercase()
      if (expectedSha.isEmpty() || sha256(target) == expectedSha) {
        return target
      }
      Files.deleteIfExists(target)
    }

    val source = resolveLocalSource(entry.url, entry.id)
    copyFromSource(source = source, target = target, artifactId = entry.id)

    if (!Files.exists(target)) {
      error("Artifact sync failed for ${entry.id}: target file missing after copy")
    }

    val expectedSha = entry.sha256.trim().lowercase()
    if (expectedSha.isNotEmpty()) {
      val actualSha = sha256(target)
      if (actualSha != expectedSha) {
        Files.deleteIfExists(target)
        error("Artifact sync failed for ${entry.id}: sha256 mismatch (expected=$expectedSha actual=$actualSha)")
      }
    }

    return target
  }

  fun release(path: Path): Boolean {
    val normalizedCache = cacheDir.toAbsolutePath().normalize()
    val normalizedPath = path.toAbsolutePath().normalize()
    if (normalizedPath.parent?.toString() != normalizedCache.toString()) {
      return false
    }
    return runCatching { Files.deleteIfExists(normalizedPath) }.getOrDefault(false)
  }

  fun sha256(path: Path): String {
    val hash = MessageDigest.getInstance("SHA-256")
    try {
      Files.newInputStream(path).use { input ->
        val buffer = ByteArray(8192)
        while (true) {
          val count = input.read(buffer)
          if (count < 0) break
          hash.update(buffer, 0, count)
        }
      }
    } catch (error: NoSuchFileException) {
      throw error
    } catch (error: AccessDeniedException) {
      throw error
    } catch (_: IOException) {
      throw IOException("artifact hash read failed")
    }
    return hash.digest().joinToString("") { "%02x".format(it.toInt() and 255) }
  }

  private fun resolveLocalSource(rawUrl: String, artifactId: String): Path {
    val url = rawUrl.trim()
    check(url.isNotEmpty()) { "Artifact source url is blank for $artifactId" }
    val lower = url.lowercase()
    check(!lower.startsWith("http://") && !lower.startsWith("https://")) {
      "Remote artifact source is not allowed for $artifactId: $url"
    }
    val path = localArtifactPath(url)
    check(path != null) { "Artifact source must be an absolute local path for $artifactId: $url" }
    return Paths.get(path)
  }

  private fun copyFromSource(source: Path, target: Path, artifactId: String) {
    Files.createDirectories(target.parent)
    Files.deleteIfExists(target)
    runCatching {
      Files.copy(source, target, StandardCopyOption.REPLACE_EXISTING)
    }.getOrElse { copyError ->
      deviceCopyFromSource(source = source, target = target, artifactId = artifactId, copyError = copyError)
    }
  }

  private fun deviceCopyFromSource(source: Path, target: Path, artifactId: String, copyError: Throwable) {
    val executor = deviceExecutor
      ?: error(
        "Artifact sync failed for $artifactId from $source: ${copyError.message}. " +
          "Device executor unavailable for fallback copy."
      )

    val sourcePath = source.toAbsolutePath().toString()
    val targetPath = target.toAbsolutePath().toString()
    val script = """
      set -eu
      src=${ShellEscaper.singleQuote(sourcePath)}
      dst=${ShellEscaper.singleQuote(targetPath)}
      if [ ! -f "${'$'}src" ]; then
        echo "missing artifact source: ${'$'}src" >&2
        exit 41
      fi
      mkdir -p ${ShellEscaper.singleQuote(target.parent.toString())}
      cp "${'$'}src" "${'$'}dst"
      chmod 0644 "${'$'}dst" 2>/dev/null || true
    """.trimIndent()
    val result = runBlocking { executor.runScript(script) }
    if (!result.ok) {
      Files.deleteIfExists(target)
      error(
        "Artifact sync failed for $artifactId from $sourcePath. " +
          "copyError=${copyError.message}; deviceFallback=${result.stderr}"
      )
    }
  }

}

internal fun localArtifactPath(rawUrl: String): String? {
  val url = rawUrl.trim()
  val lower = url.lowercase()
  if (url.isEmpty() || lower.startsWith("http://") || lower.startsWith("https://")) return null
  val path = if (lower.startsWith("file://")) url.substring(7) else url
  if (!path.startsWith('/')) return null
  check(StandardCharsets.UTF_8.newEncoder().canEncode(path)) { "Artifact source contains malformed UTF-16" }
  return path
}
