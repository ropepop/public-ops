package lv.jolkins.pixelorchestrator.app.ticket

import androidx.test.ext.junit.runners.AndroidJUnit4
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

/** Installed Android JNI contracts, with synthetic state and no socket, capture or phone input. */
@RunWith(AndroidJUnit4::class)
class TicketNativePolicyInstrumentedTest {
  @Test fun monitoringAndCommandAuthorityRemainFencedAcrossNativeTransitions() {
    val schedule = TicketMonitoringSchedule()
    assertTrue(schedule.configure(TicketMonitoringConfig(true,"synthetic"),1_000L))
    val problem = ticketMonitoringObservation(null,true,1_000L)
    assertTrue(schedule.shouldReport(problem,1_000L)); schedule.reported(problem,1_000L)
    assertFalse(schedule.checkDue(15_999L)); assertTrue(schedule.checkDue(16_000L))
    schedule.checked(16_000L)
    val stale = ticketMonitoringObservation(TicketVisualPhoneState.UNACTIVATED_DETAIL,false,15_999L)
    assertFalse(schedule.shouldReport(stale,16_000L))
    val ready = ticketMonitoringObservation(TicketVisualPhoneState.UNACTIVATED_DETAIL,false,16_001L)
    assertTrue(schedule.shouldReport(ready,16_001L)); schedule.reported(ready,16_001L)
    assertFalse(schedule.checkDue(31_000L)); assertTrue(schedule.checkDue(316_001L))
    val command = TicketSpacetimeCommand("synthetic","ticket","pixel","ticket_action_v3","pending","rev","reason","{}","date","date","2099-01-01T00:00:00Z")
    val inbox = TicketCommandInbox()
    assertNull(inbox.snapshot())
    inbox.apply(TicketSpacetimeCommandSubscriptionMessage(TicketSpacetimeCommandSubscriptionMessageKind.APPLIED,listOf(command)))
    assertTrue(inbox.contains(command)); assertFalse(inbox.contains(command.copy(revision="changed")))
    assertEquals(listOf(command),inbox.snapshot()); inbox.disconnected(); assertNull(inbox.snapshot())
    assertTrue(ticketSpacetimeCommandExpired("2026-01-01T00:00:00Z",Instant.parse("2026-01-01T00:00:00Z")))
    assertNull(ticketCommandAcknowledgement("ticket_action_v3",TicketSpacetimeCommandResult(true,"done","streaming",ticketActionV3=TicketVisualActionSnapshot())))
    assertEquals(TicketCommandAcknowledgement("failed","pixel_direct_failed"),ticketCommandAcknowledgement("start",TicketSpacetimeCommandResult(false,"","idle")))
  }
}
