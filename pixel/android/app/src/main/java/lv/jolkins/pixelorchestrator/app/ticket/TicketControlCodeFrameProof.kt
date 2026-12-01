package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.json.Json

/** Private THF2 metadata for the immutable picture that supplied this observation. */
@Serializable
data class TicketControlCodeFrameProof(
  val probeId: Long,
  val result: String,
  val closeBounds: List<Int>?,
  val visualSignature: String,
  val visualSignatureEpoch: String
) {
  companion object {
    private val json = Json { encodeDefaults = true }

    @JvmStatic
    fun encode(probeId: Long, result: String, closeBounds: String,
      visualSignature: String, visualSignatureEpoch: String): ByteArray = json.encodeToString(
      TicketControlCodeFrameProof(probeId, result,
        closeBounds.takeIf(String::isNotBlank)?.split(',')?.map(String::toInt),
        visualSignature, visualSignatureEpoch)
    ).toByteArray(Charsets.UTF_8)

    fun decode(bytes: ByteArray): TicketControlCodeFrameProof? = if (bytes.isEmpty()) null
      else json.decodeFromString(bytes.toString(Charsets.UTF_8))
  }
}
