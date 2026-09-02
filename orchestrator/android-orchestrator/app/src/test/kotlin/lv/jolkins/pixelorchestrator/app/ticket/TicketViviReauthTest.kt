package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketViviReauthTest {
  @Test
  fun payloadRequiresExactVersionRequestAndCredentialRevision() {
    val valid = ticketViviReauthRequest(command("""{"version":1,"requestId":"request-1","credentialRevision":"rev-2"}"""))
    assertEquals("request-1", valid?.requestId)
    assertEquals("rev-2", valid?.credentialRevision)
    assertNull(ticketViviReauthRequest(command("""{"version":2,"requestId":"request-1","credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":"1","requestId":"request-1","credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":1,"credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":"request-1","credentialRevision":2}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":true,"requestId":"request-1","credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":"request-1","credentialRevision":"rev-2","password":"secret"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":"","credentialRevision":"rev-2"}""")))
  }

  @Test
  fun terminalReplayRequiresSameRequestAndExactCredentialRevision() {
    val journal = TicketViviReauthJournal(
      requestId = "request-1",
      credentialRevision = "rev-2",
      phase = "verifying_signed_in",
      terminalStatus = "succeeded",
      terminalReason = "signed_in_proven",
      proofSource = "phone_visual",
      streamEpoch = 7,
      frameSequence = 11,
      terminalOk = true
    )
    val retained = retainedTicketViviReauthSnapshot(journal, TicketViviReauthRequest("request-1", "rev-2"))
    assertEquals("succeeded", retained?.status)
    assertEquals("phone_visual", retained?.proofSource)
    assertNull(retainedTicketViviReauthSnapshot(journal, TicketViviReauthRequest("request-2", "rev-2")))
    assertNull(retainedTicketViviReauthSnapshot(journal, TicketViviReauthRequest("request-1", "rev-3")))
  }

  @Test
  fun dispatchCheckpointsAreTreatedAsPossiblyMutated() {
    assertFalse(TicketViviReauthJournal(phase = "").mutationMayHaveDispatched)
    listOf(
      "clear_dispatching",
      "opening_vivi",
      "email_dispatching",
      "password_dispatching",
      "submit_dispatching",
      "verifying_signed_in"
    ).forEach { phase -> assertTrue(phase, TicketViviReauthJournal(phase = phase).mutationMayHaveDispatched) }
  }

  @Test
  fun journalWriteRequiresCommitAndExactReadBack() {
    val expected = TicketViviReauthJournal(requestId = "request-1", credentialRevision = "rev-2")
    assertTrue(ticketViviReauthJournalWriteProved(expected, { true }, { expected }))
    assertFalse(ticketViviReauthJournalWriteProved(expected, { false }, { expected }))
    assertFalse(ticketViviReauthJournalWriteProved(expected, { true }, { expected.copy(phase = "changed") }))
  }

  private fun command(payload: String) = TicketSpacetimeCommand(
    id = "command-1",
    ticketId = "ticket-1",
    backendId = "backend-1",
    commandType = "vivi_reauth",
    status = "pending",
    revision = "command-revision",
    reason = "requested",
    payloadJson = payload,
    createdAt = "",
    updatedAt = "",
    expiresAt = ""
  )
}
