package lv.jolkins.pixelorchestrator.app.ticket

import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationViviAuthSurface
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketViviReauthTest {
  @Test
  fun payloadRequiresExactSafeOrFullResetShape() {
    val safe = ticketViviReauthRequest(command("""{"version":1,"requestId":"request-1","credentialRevision":"rev-2"}"""))
    assertEquals("request-1", safe?.requestId)
    assertEquals("rev-2", safe?.credentialRevision)
    assertFalse(safe?.resetAppData ?: true)
    val fullReset = ticketViviReauthRequest(
      command("""{"version":2,"requestId":"vivi-full-reset-request-1","credentialRevision":"rev-2","resetAppData":true}""")
    )
    assertEquals("vivi-full-reset-request-1", fullReset?.requestId)
    assertEquals("rev-2", fullReset?.credentialRevision)
    assertTrue(fullReset?.resetAppData == true)
    assertNull(ticketViviReauthRequest(command("""{"version":2,"requestId":"request-1","credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":2,"requestId":"request-1","credentialRevision":"rev-2","resetAppData":false}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":2,"requestId":"request-1","credentialRevision":"rev-2","resetAppData":"true"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":2,"requestId":"request-1","credentialRevision":"rev-2","resetAppData":true}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":"vivi-full-reset-request-1","credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":"request-1","credentialRevision":"rev-2","resetAppData":true}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":3,"requestId":"request-1","credentialRevision":"rev-2","resetAppData":true}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":"1","requestId":"request-1","credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":1,"credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":"request-1","credentialRevision":2}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":true,"requestId":"request-1","credentialRevision":"rev-2"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":1,"requestId":"request-1","credentialRevision":"rev-2","password":"secret"}""")))
    assertNull(ticketViviReauthRequest(command("""{"version":2,"requestId":"vivi-full-reset-request-1","credentialRevision":"rev-2","resetAppData":true,"extra":1}""")))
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
    assertNull(
      retainedTicketViviReauthSnapshot(
        journal,
        TicketViviReauthRequest("request-1", "rev-2", resetAppData = true)
      )
    )
    val fullResetJournal = journal.copy(resetAppData = true)
    assertEquals(
      true,
      retainedTicketViviReauthSnapshot(
        fullResetJournal,
        TicketViviReauthRequest("request-1", "rev-2", resetAppData = true)
      )?.resetAppData
    )
    assertNull(
      retainedTicketViviReauthSnapshot(
        fullResetJournal,
        TicketViviReauthRequest("request-1", "rev-2")
      )
    )
  }

  @Test
  fun dispatchCheckpointsAreTreatedAsPossiblyMutated() {
    assertFalse(TicketViviReauthJournal().resetAppData)
    assertFalse(TicketViviReauthJournal(phase = "").mutationMayHaveDispatched)
    listOf(
      "clear_dispatching",
      "opening_vivi",
      "device_link_force_stop_dispatching",
      "device_link_relaunch_dispatching",
      "email_dispatching",
      "password_dispatching",
      "submit_dispatching",
      "verifying_signed_in"
    ).forEach { phase -> assertTrue(phase, TicketViviReauthJournal(phase = phase).mutationMayHaveDispatched) }
  }

  @Test
  fun onlySafeInitialDeviceLinkCanRequestTheOneRefresh() {
    PhoneAutomationViviAuthSurface.entries.forEach { surface ->
      assertEquals(
        surface == PhoneAutomationViviAuthSurface.DEVICE_LINK,
        ticketViviSafeReauthShouldRefreshInitialDeviceLink(false, surface)
      )
      assertFalse(ticketViviSafeReauthShouldRefreshInitialDeviceLink(true, surface))
    }
  }

  @Test
  fun preflightSuccessAcceptsOnlyTicketBearingAuthenticatedSurfaces() {
    listOf(
      TicketVisualPhoneState.ACTIVATED_DETAIL,
      TicketVisualPhoneState.UNACTIVATED_DETAIL,
      TicketVisualPhoneState.TICKET_LIST
    ).forEach { state -> assertTrue(state.wireName, ticketViviReauthPreflightAuthenticatedState(state)) }
    assertFalse(ticketViviReauthPreflightAuthenticatedState(TicketVisualPhoneState.VIVI_HOME))
    assertFalse(ticketViviReauthPreflightAuthenticatedState(TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY))
    assertFalse(ticketViviReauthPreflightAuthenticatedState(TicketVisualPhoneState.LOGIN_REQUIRED))
    assertFalse(ticketViviReauthPreflightAuthenticatedState(TicketVisualPhoneState.BLOCKED))
    assertFalse(ticketViviReauthPreflightAuthenticatedState(TicketVisualPhoneState.UNKNOWN))
    assertFalse(ticketViviReauthPreflightAuthenticatedState(null))
  }

  @Test
  fun postSubmitSuccessRetainsTheBoundedSignedInSurfaceSet() {
    listOf(
      TicketVisualPhoneState.ACTIVATED_DETAIL,
      TicketVisualPhoneState.UNACTIVATED_DETAIL,
      TicketVisualPhoneState.TICKET_LIST,
      TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      TicketVisualPhoneState.TICKETS_TIME_EMPTY,
      TicketVisualPhoneState.VIVI_HOME
    ).forEach { state -> assertTrue(state.wireName, ticketViviReauthPostSubmitSignedInState(state)) }
    assertFalse(ticketViviReauthPostSubmitSignedInState(TicketVisualPhoneState.LOGIN_REQUIRED))
    assertFalse(ticketViviReauthPostSubmitSignedInState(TicketVisualPhoneState.BLOCKED))
    assertFalse(ticketViviReauthPostSubmitSignedInState(TicketVisualPhoneState.UNKNOWN))
    assertFalse(ticketViviReauthPostSubmitSignedInState(null))
  }

  @Test
  fun journalWriteRequiresCommitAndExactReadBack() {
    val expected = TicketViviReauthJournal(
      requestId = "request-1",
      credentialRevision = "rev-2",
      resetAppData = true
    )
    assertTrue(ticketViviReauthJournalWriteProved(expected, { true }, { expected }))
    assertFalse(ticketViviReauthJournalWriteProved(expected, { false }, { expected }))
    assertFalse(ticketViviReauthJournalWriteProved(expected, { true }, { expected.copy(phase = "changed") }))
    assertFalse(
      ticketViviReauthJournalWriteProved(
        expected,
        { true },
        { expected.copy(resetAppData = false) }
      )
    )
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
