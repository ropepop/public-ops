package lv.jolkins.pixelorchestrator.app.ticket

internal interface TicketViviReauthJournalStore {
  fun load(): TicketViviReauthJournal
  fun save(value: TicketViviReauthJournal): Boolean
}

internal class TicketViviReauthState(
  private val store: TicketViviReauthJournalStore,
  private val nowMillis: () -> Long,
  private val onChanged: () -> Unit
) {
  @Volatile var snapshot = TicketViviReauthSnapshot()
    private set
  @Volatile var completedAtMillis = 0L
    private set
  val journal: TicketViviReauthJournal get() = store.load()

  fun reconcile(request: TicketViviReauthRequest): TicketViviReauthSnapshot? {
    val journal = store.load()
    if (ticketViviReauthRequestIdHasSemanticMismatch(journal, request)) {
      return ticketViviReauthSnapshot(request, "failed", "complete", "internal_failure")
    }
    retainedTicketViviReauthSnapshot(journal, request)?.let { retained ->
      snapshot = retained
      onChanged()
      return retained
    }
    if (ticketViviReauthJournalMatchesRequest(journal, request) &&
      !journal.terminal && journal.requestId.isNotBlank()
    ) {
      val status = if (journal.mutationMayHaveDispatched) "needs_attention" else "failed"
      return persistTerminal(ticketViviReauthSnapshot(request, status, "complete", "visual_proof_failed"))
    }
    return null
  }

  fun updatePhase(request: TicketViviReauthRequest, status: String, phase: String, reason: String) {
    snapshot = ticketViviReauthSnapshot(request, status, phase, reason)
    onChanged()
  }

  fun persistPhase(request: TicketViviReauthRequest, phase: String): Boolean =
    store.save(
      TicketViviReauthJournal(
        requestId = request.requestId,
        credentialRevision = request.credentialRevision,
        resetAppData = request.resetAppData,
        logoutInApp = request.logoutInApp,
        redetectAfterLogin = request.redetectAfterLogin,
        phase = phase
      )
    )

  fun persistTerminal(snapshot: TicketViviReauthSnapshot): TicketViviReauthSnapshot {
    val value = TicketViviReauthJournal(
      requestId = snapshot.requestId,
      credentialRevision = snapshot.credentialRevision,
      resetAppData = snapshot.resetAppData,
      logoutInApp = snapshot.logoutInApp,
      redetectAfterLogin = snapshot.redetectAfterLogin,
      phase = "terminal",
      terminalStatus = snapshot.status,
      terminalReason = snapshot.reason,
      proofSource = snapshot.proofSource,
      streamEpoch = snapshot.streamEpoch,
      frameSequence = snapshot.frameSequence,
      terminalOk = snapshot.ok
    )
    val terminal = if (store.save(value)) snapshot else snapshot.copy(
      status = "needs_attention",
      reason = "internal_failure",
      ok = false
    )
    this.snapshot = terminal
    onChanged()
    completedAtMillis = nowMillis()
    return terminal
  }
}

internal fun ticketViviReauthSnapshot(
  request: TicketViviReauthRequest,
  status: String,
  phase: String,
  reason: String,
  proofSource: String = "",
  streamEpoch: Long = 0L,
  frameSequence: Long = 0L,
  ok: Boolean = false
) = TicketViviReauthSnapshot(
  requestId = request.requestId,
  credentialRevision = request.credentialRevision,
  resetAppData = request.resetAppData,
  logoutInApp = request.logoutInApp,
  redetectAfterLogin = request.redetectAfterLogin,
  status = status,
  phase = phase,
  reason = reason,
  proofSource = proofSource,
  streamEpoch = streamEpoch,
  frameSequence = frameSequence,
  terminal = phase == "complete",
  ok = ok
)
