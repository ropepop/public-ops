package lv.jolkins.pixelorchestrator.app.ticket

import android.content.Context
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.time.Instant
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/** Visual renewal identity for ViVi versions without public accessibility semantics.
 * The anchor is the recognized dated-card key (24-hex, salted only by the build
 * constant over the two validity dates): stable across capture sessions, helper
 * epochs and processes. The raw detail anchors and currentAnchor embed the random
 * per-helper epoch and can never compare across sessions, so they are never bound.
 * Receipts from before this contract (d_-form keys) fail validation closed. */
@kotlinx.serialization.Serializable
internal data class TicketVisualRenewalBinding(
  val activatedCardAnchor: String,
  val datedCardKey: String
) {
  companion object {
    private val datedKey = Regex("[0-9a-f]{24}")

    fun fromKey(key: String): TicketVisualRenewalBinding? =
      key.takeIf(datedKey::matches)?.let { TicketVisualRenewalBinding(it, it) }

    fun fromDetail(observation: TicketVisualActionObservation, state: TicketVisualPhoneState): TicketVisualRenewalBinding? {
      if (observation.state != state || observation.detailValidityCurrent != true || observation.detailPastEnd) return null
      return fromKey(observation.detailCardAnchor)
    }
  }
}

/** The completed stroke binds the dated row. Opening a different selection revokes it. */
internal class TicketPublicRenewalSelectionStore(private val file: File) {
  constructor(context: Context) : this(File(context.noBackupFilesDir, "ticket_public_renewal_selection_v1.json"))

  @Serializable internal data class Receipt(
    val attempt: String,
    val revision: String,
    val completedAt: String,
    val visual: TicketVisualRenewalBinding? = null,
    val replaced: Boolean = false,
    val prepared: Boolean = false
  )

  private val codec = Json { ignoreUnknownKeys = true }
  private var writeFailed = false

  /** The visual binding together with its originating registration identity; a renewal
   * must correlate the request against this origin before using the binding. */
  @Synchronized fun loadVisualOrigin(): Receipt? =
    if (writeFailed) null else read()?.takeIf { it.visual != null }

  /** Only a safely completed trip can authorize the next close from a parked slider. */
  @Synchronized fun markPrepared(origin: Receipt): Boolean {
    val current = loadVisualOrigin() ?: return false
    val prepared = origin.copy(prepared = true)
    return current == prepared || current == origin && write(prepared)
  }

  @Synchronized fun selectionEnded(attemptId: String, activationRevision: String): Boolean =
    !writeFailed && read()?.let { it.replaced && it.attempt == attemptId && it.revision == activationRevision } == true

  @Synchronized fun saveRegistration(
    action: TicketVisualActionSnapshot,
    visual: TicketVisualRenewalBinding? = null
  ): Boolean {
    if (!action.terminal || !action.ok || action.status != "succeeded" || action.phase != "activation_proven" ||
      action.currentView != TicketVisualActionView.ACTIVATED_CURRENT || action.reason != "ticket_action_registered" ||
      TicketVisualActionTarget.fromWireName(action.target)?.activatesTicket != true ||
      action.activationAttemptId != action.actionId || !validOrigin(action.activationAttemptId, action.activationRevision))
      return false
    val completed = runCatching { Instant.parse(action.completedAt) }.getOrNull() ?: return false
    val prior = read()
    val visualCandidate = visual?.takeIf { validVisual(it) }
    if (prior != null) {
      val previous = Instant.parse(prior.completedAt)
      if (prior.attempt == action.activationAttemptId || prior.revision == action.activationRevision) {
        // Re-delivery cannot adopt another detail, resurrect a revoked choice, or mix two receipts.
        if (prior.attempt != action.activationAttemptId || prior.revision != action.activationRevision || previous != completed) return false
        if (prior.visual != null && visualCandidate != null && prior.visual != visualCandidate) {
          write(prior.copy(visual = null))
          return false
        }
        return !writeFailed
      }
      if (completed < previous) return false
      if (completed == previous) return write(prior.copy(visual = null, replaced = false))
    }
    return write(Receipt(action.activationAttemptId, action.activationRevision, action.completedAt, visualCandidate))
  }

  /** Only the owner of a successful explicit choice calls this. Unknown evidence revokes automation. */
  @Synchronized fun clearSelection(): Boolean {
    val prior = read() ?: return if (Files.notExists(file.toPath())) true else {
      // An unreadable record might hold the former selection. It cannot outlive this choice.
      val cleared = runCatching { Files.deleteIfExists(file.toPath()); Files.notExists(file.toPath()) }.getOrDefault(false)
      writeFailed = !cleared
      cleared
    }
    return prior.replaced && !writeFailed || write(prior.copy(visual = null, replaced = true))
  }

  private fun read(): Receipt? = runCatching {
    if (file.length() !in 1L..4096L) return null
    val receipt = codec.decodeFromString<Receipt>(file.readText())
    val visual = receipt.visual
    if (!validOrigin(receipt.attempt, receipt.revision) ||
      visual != null && (receipt.replaced || !validVisual(visual))) return null
    Instant.parse(receipt.completedAt)
    receipt
  }.getOrNull()

  private fun write(next: Receipt): Boolean {
    var temporary: File? = null
    val committed = try {
      temporary = Files.createTempFile(requireNotNull(file.parentFile).toPath(), ".ticket-public-renewal-", ".tmp").toFile()
      FileOutputStream(temporary).use {
        it.write(Json.encodeToString(next).toByteArray(Charsets.UTF_8))
        it.fd.sync()
      }
      Files.move(temporary.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
      read() == next
    } catch (_: Exception) {
      false
    } finally {
      temporary?.delete()
    }
    // A failed replacement must never leave a previous authorization usable after a restart.
    if (!committed) runCatching { Files.deleteIfExists(file.toPath()) }
    writeFailed = !committed
    return committed
  }

  private companion object {
    fun validOrigin(attempt: String, revision: String) =
      attempt.isNotBlank() && attempt.length <= 128 && revision.isNotBlank() && revision.length <= 160
    fun validVisual(binding: TicketVisualRenewalBinding) =
      TicketVisualRenewalBinding.fromKey(binding.datedCardKey) == binding
  }
}
