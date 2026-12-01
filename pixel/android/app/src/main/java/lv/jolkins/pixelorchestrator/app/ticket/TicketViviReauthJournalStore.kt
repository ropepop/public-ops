package lv.jolkins.pixelorchestrator.app.ticket

import android.content.Context

internal class SharedPreferencesTicketViviReauthJournalStore(context: Context) : TicketViviReauthJournalStore {
  private val context = context.applicationContext

  override fun load(): TicketViviReauthJournal {
    val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
    return TicketViviReauthJournal(
      requestId = preferences.getString("request_id", "").orEmpty(),
      credentialRevision = preferences.getString("credential_revision", "").orEmpty(),
      resetAppData = preferences.getBoolean("reset_app_data", false),
      logoutInApp = preferences.getBoolean("logout_in_app", false),
      redetectAfterLogin = preferences.getBoolean("redetect_after_login", false),
      phase = preferences.getString("phase", "").orEmpty(),
      terminalStatus = preferences.getString("terminal_status", "").orEmpty(),
      terminalReason = preferences.getString("terminal_reason", "").orEmpty(),
      proofSource = preferences.getString("proof_source", "").orEmpty(),
      streamEpoch = preferences.getLong("stream_epoch", 0L),
      frameSequence = preferences.getLong("frame_sequence", 0L),
      terminalOk = preferences.getBoolean("terminal_ok", false)
    )
  }

  override fun save(value: TicketViviReauthJournal): Boolean {
    val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
    return ticketViviReauthJournalWriteProved(
      value,
      commit = {
        preferences.edit()
          .putString("request_id", value.requestId)
          .putString("credential_revision", value.credentialRevision)
          .putBoolean("reset_app_data", value.resetAppData)
          .putBoolean("logout_in_app", value.logoutInApp)
          .putBoolean("redetect_after_login", value.redetectAfterLogin)
          .putString("phase", value.phase)
          .putString("terminal_status", value.terminalStatus)
          .putString("terminal_reason", value.terminalReason)
          .putString("proof_source", value.proofSource)
          .putLong("stream_epoch", value.streamEpoch)
          .putLong("frame_sequence", value.frameSequence)
          .putBoolean("terminal_ok", value.terminalOk)
          .commit()
      },
      readBack = ::load
    )
  }

  private companion object {
    const val PREFERENCES = "ticket_vivi_reauth_journal_v1"
  }
}
