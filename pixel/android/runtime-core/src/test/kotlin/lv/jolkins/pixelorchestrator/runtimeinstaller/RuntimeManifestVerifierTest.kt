package lv.jolkins.pixelorchestrator.runtimeinstaller

import java.security.KeyPairGenerator
import java.security.Signature
import java.util.Base64
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Test

class RuntimeManifestVerifierTest {
  @Test fun verifiesOnlyTheSignedManifest() {
    val key = KeyPairGenerator.getInstance("EC").run {
      initialize(256)
      generateKeyPair()
    }
    val manifest = """{"schema":1,"artifacts":[]}""".toByteArray()
    val encoder = Base64.getEncoder()
    val signature = Signature.getInstance("SHA256withECDSA").run {
      initSign(key.private)
      update(manifest)
      encoder.encodeToString(sign())
    }
    val pemBody = encoder.encodeToString(key.public.encoded).chunked(64).joinToString("\n")
    val pem = "-----BEGIN PUBLIC KEY-----\n$pemBody\n-----END PUBLIC KEY-----"
    val verifier = RuntimeManifestVerifier()
    assertTrue(verifier.verifySha256WithEcdsa(manifest, signature, pem))
    assertFalse(verifier.verifySha256WithEcdsa("""{"schema":2}""".toByteArray(), signature, pem))
    assertFalse(verifier.verifySha256WithEcdsa(manifest, encoder.encodeToString(ByteArray(64)), pem))
  }
}
