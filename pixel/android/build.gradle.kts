import java.nio.file.Files
import java.nio.file.attribute.PosixFilePermissions

plugins {
  id("com.android.application") version "8.5.2" apply false
  id("org.jetbrains.kotlin.android") version "2.1.10" apply false
  id("org.jetbrains.kotlin.jvm") version "2.1.10" apply false
  id("org.jetbrains.kotlin.plugin.compose") version "2.1.10" apply false
  id("org.jetbrains.kotlin.plugin.serialization") version "2.1.10" apply false
}

// Compiler run files and rotating diagnostics belong to the stable tool cache.
if (Files.getFileStore(gradle.gradleUserHomeDir.toPath()).supportsFileAttributeView("posix")) {
  val kotlinDaemonCache = gradle.gradleUserHomeDir.resolve("caches/ops-pixel-kotlin-daemon")
  require(kotlinDaemonCache.path.none { it in ",\r\n%\\\"'" }) {
    "The Gradle cache path cannot be represented in Kotlin daemon settings."
  }
  val privateDirectoryPermissions = PosixFilePermissions.fromString("rwx------")
  val cacheOwner = Files.getOwner(layout.projectDirectory.asFile.toPath())
  for (directory in listOf(kotlinDaemonCache, kotlinDaemonCache.resolve("run"), kotlinDaemonCache.resolve("logs"))) {
    val path = directory.toPath()
    require(!Files.isSymbolicLink(path)) { "The Pixel compiler cache must not be a symbolic link." }
    Files.createDirectories(path, PosixFilePermissions.asFileAttribute(privateDirectoryPermissions))
    require(Files.getOwner(path) == cacheOwner && Files.getPosixFilePermissions(path) == privateDirectoryPermissions) {
      "The Pixel compiler cache must be privately owned by the project user."
    }
  }
  val inheritedDaemonOptions = System.getProperty("kotlin.daemon.options").orEmpty().trim('"', '\'')
  System.setProperty(
    "kotlin.daemon.options",
    listOf(inheritedDaemonOptions, "runFilesPath=${kotlinDaemonCache.resolve("run").absolutePath}")
      .filter { it.isNotEmpty() }.joinToString(",")
  )
  System.setProperty("kotlin.daemon.log.path", kotlinDaemonCache.resolve("logs").absolutePath)
}
