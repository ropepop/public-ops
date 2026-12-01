package lv.jolkins.pixelorchestrator.app.ticket

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/** The persisted first failure survives result retention and restarts; only an operator removes the file. */
internal class TicketIdleRefreshFailureLatch(
  private val file: File,
  scope: CoroutineScope,
  private val installedRelease: () -> String,
  private val onWriteFailure: () -> Unit = {}
) {
  @Serializable private data class Record(val reason: String, val failedAtEpochMillis: Long,
    val installedRelease: String, val failureCount: Long = 1L)
  private data class Failure(val reason: String, val failedAtEpochMillis: Long)
  private val pending = AtomicInteger()
  @Volatile private var writeUnproved = false
  // shortcut: process death can lose queued writes; add a durable handoff before claiming a complete control.
  private val writes = Channel<Failure>(Channel.UNLIMITED)
  private val writer = scope.launch {
    for (failure in writes) {
      if (!persist(failure)) {
        writeUnproved = true
        runCatching(onWriteFailure)
      }
      pending.decrementAndGet()
    }
  }

  fun record(target: String, reason: String, failedAtEpochMillis: Long) {
    if (target != "refresh_current_ticket" || reason !in REASONS) return
    pending.incrementAndGet()
    if (!writer.isActive || writes.trySend(Failure(reason, failedAtEpochMillis)).isFailure) {
      writeUnproved = true
      pending.decrementAndGet()
    }
  }

  private fun persist(failure: Failure): Boolean {
    var temporary: File? = null
    return try {
      check(failure.failedAtEpochMillis > 0L)
      val previous = if (file.exists()) readRecord() else null
      val record = if (previous == null) Record(failure.reason, failure.failedAtEpochMillis, installedRelease())
        else previous.copy(failureCount = Math.addExact(previous.failureCount, 1L))
      validate(record)
      temporary = Files.createTempFile(requireNotNull(file.parentFile).toPath(), ".ticket-idle-refresh-", ".tmp").toFile()
      FileOutputStream(temporary).use { output ->
        output.write(Json.encodeToString(record).toByteArray(Charsets.UTF_8))
        output.fd.sync()
      }
      Files.move(temporary.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE)
      readRecord() == record
    } catch (_: Exception) {
      false
    } finally {
      temporary?.delete()
    }
  }

  fun health(): TicketIdleRefreshFailureHealth {
    fun unproved() = TicketIdleRefreshFailureHealth(state = "unproved", operatorAction = OPERATOR_ACTION)
    if (pending.get() > 0 || writeUnproved) return unproved()
    return try {
      val record = if (file.exists()) readRecord() else null
      if (pending.get() > 0 || writeUnproved) unproved()
      else if (record == null) TicketIdleRefreshFailureHealth()
      else TicketIdleRefreshFailureHealth(state = "latched", reason = record.reason,
        failedAtEpochMillis = record.failedAtEpochMillis, installedRelease = record.installedRelease,
        failureCount = record.failureCount, operatorAction = OPERATOR_ACTION)
    } catch (_: Exception) {
      unproved()
    }
  }

  private fun readRecord(): Record {
    check(file.length() in 1L..4_096L)
    return Json.decodeFromString<Record>(file.readText(Charsets.UTF_8)).also(::validate)
  }

  private fun validate(record: Record) {
    check(record.reason in REASONS && record.failedAtEpochMillis > 0L && record.failureCount > 0L)
    check(record.installedRelease.matches(Regex("[A-Za-z0-9][A-Za-z0-9_.-]{0,127}")))
  }

  private companion object {
    val REASONS = setOf("ticket_action_visual_transition_unproved", "ticket_action_visual_target_ambiguous",
      "ticket_action_detail_identity_conflict")
    const val OPERATOR_ACTION = "Operator decision required. Review and verify an idle-refresh cadence rollback against current source, " +
      "preserving later monitoring and failure-latch changes. Deploy the verified release through the existing owner."
  }
}
