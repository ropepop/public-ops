package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

internal data class TicketSpacetimeViviCredentials(
  val email: String,
  val password: String,
  val revision: String
) {
  val valid: Boolean get() = email.isNotBlank() && password.isNotBlank() && revision.isNotBlank()
}

internal data class TicketViviReauthRequest(
  val requestId: String,
  val credentialRevision: String
)

internal fun ticketViviReauthRequest(command: TicketSpacetimeCommand): TicketViviReauthRequest? {
  if (command.commandType != "vivi_reauth") return null
  return runCatching {
    val payload = Json.parseToJsonElement(command.payloadJson).jsonObject
    if (payload.keys != setOf("version", "requestId", "credentialRevision")) return@runCatching null
    val version = payload["version"]?.jsonPrimitive ?: return@runCatching null
    if (version.isString || version.intOrNull != 1) return@runCatching null
    val requestIdValue = payload["requestId"]?.jsonPrimitive ?: return@runCatching null
    val credentialRevisionValue = payload["credentialRevision"]?.jsonPrimitive ?: return@runCatching null
    if (!requestIdValue.isString || !credentialRevisionValue.isString) return@runCatching null
    val requestId = requestIdValue.content.trim()
    val credentialRevision = credentialRevisionValue.content.trim()
    if (requestId.isBlank() || credentialRevision.isBlank() || requestId.length > 160 ||
      credentialRevision.length > 160
    ) return@runCatching null
    TicketViviReauthRequest(requestId, credentialRevision)
  }.getOrNull()
}

internal data class TicketViviReauthSnapshot(
  val requestId: String = "",
  val credentialRevision: String = "",
  val status: String = "idle",
  val phase: String = "idle",
  val reason: String = "",
  val proofSource: String = "",
  val streamEpoch: Long = 0L,
  val frameSequence: Long = 0L,
  val terminal: Boolean = false,
  val ok: Boolean = false
)

internal data class TicketViviReauthJournal(
  val requestId: String = "",
  val credentialRevision: String = "",
  val phase: String = "",
  val terminalStatus: String = "",
  val terminalReason: String = "",
  val proofSource: String = "",
  val streamEpoch: Long = 0L,
  val frameSequence: Long = 0L,
  val terminalOk: Boolean = false
) {
  val terminal: Boolean get() = terminalStatus.isNotBlank()
  val mutationMayHaveDispatched: Boolean get() = phase in setOf(
    "clear_dispatching",
    "opening_vivi",
    "email_dispatching",
    "password_dispatching",
    "submit_dispatching",
    "verifying_signed_in"
  )
}

internal fun retainedTicketViviReauthSnapshot(
  journal: TicketViviReauthJournal,
  request: TicketViviReauthRequest
): TicketViviReauthSnapshot? {
  if (!journal.terminal || journal.requestId != request.requestId ||
    journal.credentialRevision != request.credentialRevision
  ) return null
  return TicketViviReauthSnapshot(
    requestId = journal.requestId,
    credentialRevision = journal.credentialRevision,
    status = journal.terminalStatus,
    phase = "complete",
    reason = journal.terminalReason,
    proofSource = journal.proofSource,
    streamEpoch = journal.streamEpoch,
    frameSequence = journal.frameSequence,
    terminal = true,
    ok = journal.terminalOk
  )
}

internal fun ticketViviReauthJournalWriteProved(
  value: TicketViviReauthJournal,
  commit: () -> Boolean,
  readBack: () -> TicketViviReauthJournal
): Boolean = commit() && readBack() == value

@Serializable
data class TicketViviReauthHealth(
  val supported: Boolean = true,
  val commandType: String = "vivi_reauth",
  val status: String = "idle",
  val phase: String = "idle",
  val reason: String = "",
  val credentialRevisionObserved: Boolean = false,
  val completedAgoMillis: Long? = null
)
