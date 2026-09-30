package lv.jolkins.pixelorchestrator.app.health

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.nio.file.Files
import java.security.MessageDigest
import lv.jolkins.pixelorchestrator.runtimeinstaller.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

/** Real app-private files and installed JNI, without touching runtime releases or configuration. */
@RunWith(AndroidJUnit4::class)
class ArtifactNativeInstrumentedTest {
  @Test fun nativeChecksumCacheReplacementAndManifestAdmissionUseInstalledLibrary() {
    val root=Files.createTempDirectory(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir.toPath(),"native-artifact-")
    try {
      val source=root.resolve("source.bin");val bytes=ByteArray(8193){(it*31).toByte()};Files.write(source,bytes)
      val expected=MessageDigest.getInstance("SHA-256").digest(bytes).joinToString(""){"%02x".format(it.toInt() and 255)}
      val sync=ArtifactSyncer(root.resolve("cache"))
      assertEquals(expected,sync.sha256(source))
      val entry=ArtifactEntry("fixture",source.toString(),expected,"fixture.bin")
      val target=sync.sync(entry);assertArrayEquals(bytes,Files.readAllBytes(target))
      Files.write(target,byteArrayOf(1));assertArrayEquals(bytes,Files.readAllBytes(sync.sync(entry)))
      assertFalse(sync.release(source));assertTrue(Files.exists(source));assertTrue(sync.release(target))
      assertTrue(runCatching {sync.sync(entry.copy(url="https://example.invalid/fixture"))}.exceptionOrNull() is IllegalStateException)
      val manifest=ArtifactManifest(manifestVersion="fixture",signatureSchema="NONE",artifacts=listOf(entry.copy(id="dropbear-bundle"),entry.copy(id="tailscale-bundle")))
      ArtifactAdmission.validateBootstrap(manifest,listOf("dropbear-bundle","tailscale-bundle"),emptyList(),"none")
      ArtifactAdmission.validateRequired(manifest,null)
      val release=ComponentReleaseManifest(componentId="ssh",releaseId="fixture",signatureSchema="none",artifacts=listOf(entry.copy(id="dropbear-bundle")))
      ArtifactAdmission.validateComponent("ssh",release,true);ArtifactAdmission.validateComponent("ssh",release,false)
      assertEquals(release.artifacts,ArtifactAdmission.orderComponent("ssh",release.artifacts))
      assertTrue(runCatching {ArtifactAdmission.validateComponent("vpn",release,false)}.exceptionOrNull() is IllegalArgumentException)
    } finally {Files.walk(root).use {files->files.sorted(Comparator.reverseOrder()).forEach {Files.deleteIfExists(it)}}}
  }
}
