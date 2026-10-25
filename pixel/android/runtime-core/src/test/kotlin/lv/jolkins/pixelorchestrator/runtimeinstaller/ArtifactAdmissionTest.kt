package lv.jolkins.pixelorchestrator.runtimeinstaller

import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import org.junit.Test

class ArtifactAdmissionTest {
  private val ssh = ArtifactEntry("dropbear-bundle", "/fixture/dropbear.tar", "", "dropbear.tar")
  private val vpn = ArtifactEntry("tailscale-bundle", "file:///fixture/tailscale.tar", "", "tailscale.tar")
  private val manifest = ArtifactManifest(manifestVersion = "fixture", signatureSchema = "NONE", artifacts = listOf(ssh, vpn))

  @Test fun bootstrapRequiresBothAccessArtifactsAndRejectsRemoteOrRetiredOwners() {
    fun admit(value: ArtifactManifest) = ArtifactAdmission.validateBootstrap(
      value, listOf("dropbear-bundle", "tailscale-bundle"), emptyList(), "none")
    admit(manifest)
    ArtifactAdmission.validateRequired(manifest, null)
    for (entries in listOf(emptyList(), listOf(ssh), listOf(ssh.copy(required = false), vpn),
      listOf(ssh.copy(url = "https://example.invalid/dropbear"), vpn), listOf(ssh.copy(url = "relative"), vpn),
      listOf(ssh, vpn, ssh.copy(id = "adguardhome-rootfs")))) {
      assertFailsWith<IllegalStateException> { admit(manifest.copy(artifacts = entries)) }
    }
    assertFailsWith<IllegalStateException> { admit(manifest.copy(signatureSchema = "signed")) }
    assertFailsWith<IllegalStateException> { admit(manifest.copy(manifestVersion = "\u2007")) }
    assertFailsWith<IllegalStateException> { ArtifactAdmission.validateRequired(manifest.copy(artifacts = listOf(ssh)), null) }
    assertFailsWith<IllegalStateException> { ArtifactAdmission.validateRequired(manifest, "/fixture/rootfs") }
  }

  @Test fun componentAdmissionRetainsFacadeAndInstallerFailuresAndInputOrder() {
    for ((component, entry) in listOf("ssh" to ssh, "vpn" to vpn)) {
      val release = ComponentReleaseManifest(componentId = component, releaseId = "fixture", signatureSchema = "NONE", artifacts = listOf(entry))
      ArtifactAdmission.validateComponent(component, release, true)
      ArtifactAdmission.validateComponent(component, release, false)
      for (invalid in listOf(
        release.copy(schema = 2), release.copy(componentId = "wrong"), release.copy(signatureSchema = "signed"),
        release.copy(releaseId = "\u2007"), release.copy(artifacts = emptyList()),
        release.copy(artifacts = listOf(if (component == "ssh") vpn else ssh))
      )) {
        assertFailsWith<IllegalStateException> { ArtifactAdmission.validateComponent(component, invalid, true) }
        assertFailsWith<IllegalArgumentException> { ArtifactAdmission.validateComponent(component, invalid, false) }
      }
      assertFailsWith<IllegalStateException> {
        ArtifactAdmission.validateComponent(component, release.copy(artifacts = listOf(entry.copy(url = "https://example.invalid/access"))), true)
      }
      val entries = listOf(entry.copy(fileName = "second"), entry.copy(fileName = "first"))
      assertEquals(entries, ArtifactAdmission.orderComponent(component, entries))
    }
  }
}
