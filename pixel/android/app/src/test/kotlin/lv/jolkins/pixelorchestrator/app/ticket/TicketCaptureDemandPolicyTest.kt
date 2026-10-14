package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class TicketCaptureDemandPolicyTest {
  private val request = TicketCaptureDemandRequest(7, 1, 2500)

  @Test fun relayRequestKeepsItsExactTypedScopeAndBounds() {
    val wire = Json.parseToJsonElement("""{"type":"capture_demand","version":1,"streamEpoch":7,"generation":1,"ttlMillis":2500}""").jsonObject
    assertEquals(request, TicketCaptureDemandProtocol.parseRequest(wire))
    for (invalid in listOf(
      JsonObject(wire + ("streamEpoch" to JsonPrimitive("7"))),
      JsonObject(wire + ("generation" to JsonPrimitive(9007199254740992L))),
      JsonObject(wire + ("ttlMillis" to JsonPrimitive(2501))),
      JsonObject(wire + ("extra" to JsonPrimitive(true)))
    )) assertNull(TicketCaptureDemandProtocol.parseRequest(invalid))
  }

  @Test fun helperRejectionDoesNotConsumeGenerationAndExpiryNeverDispatches() {
    val session = TicketCaptureDemandSession()
    var delivered = 0
    fun admit(request: TicketCaptureDemandRequest = this.request, epoch: Long = 7,
      received: Long = 1000, now: Long = 3500, available: Boolean = true) =
      session.admit(request, epoch, received, now) { deadline ->
        assertEquals(3500L, deadline)
        delivered++
        available
      }
    assertEquals(TicketCaptureDemandAdmissionResult.HELPER_UNAVAILABLE, admit(available = false))
    assertEquals(0L, session.lastAcceptedGeneration())
    assertEquals(TicketCaptureDemandAdmissionResult.ACCEPTED, admit())
    assertEquals(1L, session.lastAcceptedGeneration())
    assertEquals(TicketCaptureDemandAdmissionResult.NON_MONOTONIC_GENERATION, admit())
    assertEquals(TicketCaptureDemandAdmissionResult.WRONG_EPOCH, admit(epoch = 8))
    assertEquals(TicketCaptureDemandAdmissionResult.EXPIRED, admit(request.copy(generation = 2), now = 3501))
    assertEquals(TicketCaptureDemandAdmissionResult.EXPIRED,
      admit(request.copy(generation = 2), received = Long.MAX_VALUE, now = 1))
    assertEquals(2, delivered)
    assertEquals(1L, session.lastAcceptedGeneration())
  }

  @Test fun proofCleanupKeepsTheExactNoViewerLeaseAndDefersForAnOwner() {
    fun decision(expected: Long? = 1, current: Long = 1, active: Boolean = true,
      clients: Int = 0, owner: Boolean = false) =
      ticketProofStreamCleanupDecision(expected, current, active, clients, false, owner, false, false)
    assertEquals(TicketProofStreamCleanupDecision.STOP, decision())
    assertEquals(TicketProofStreamCleanupDecision.RETRY, decision(owner = true))
    assertEquals(TicketProofStreamCleanupDecision.DROP, decision(current = 2, owner = true))
    assertEquals(TicketProofStreamCleanupDecision.DROP, decision(clients = 1, owner = true))
    assertEquals(TicketProofStreamCleanupDecision.DROP, decision(active = false))
    assertEquals(TicketProofStreamCleanupDecision.DROP, decision(expected = 0))
  }
}
