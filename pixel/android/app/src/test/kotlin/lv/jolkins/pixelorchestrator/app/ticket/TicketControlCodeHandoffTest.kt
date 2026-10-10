package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.*
import org.junit.Test

class TicketControlCodeHandoffTest {
  private fun picture(id: Long, now: Long, generation: Long = 1) = TicketRootCaptureFrame(
    generation, true, id, 1, now * 1000, now * 1000, now * 1000, now * 1000, now * 1000,
    byteArrayOf(id.toByte()), 994, 2046,
    TicketControlCodeFrameProof(id, "generated", listOf(1, 2, 3, 4), "a".repeat(24), "b".repeat(12))
  )

  private fun offer(owner: TicketControlCodeHandoff, selection: TicketControlCodeHandoff.Selection,
    id: Long, now: Long, generation: Long = 1): TicketControlCodeCandidate? {
    owner.requestProbe(selection, id)
    return owner.offer(picture(id, now, generation), 7, id + 100, now)
  }

  @Test fun onlyTheSecondMatchingEncodedPictureOwnsTheExactMarker() {
    val owner = TicketControlCodeHandoff("request")
    val selection = owner.beginSelection(1000)!!
    assertNull(offer(owner, selection, 1, 1000))
    assertEquals(0, owner.deadlineMillis)
    val selected = offer(owner, selection, 2, 2000)!!
    assertEquals(102, selected.sequence)
    assertEquals(2000, selected.captureStartMillis)
    assertEquals(22000, selected.deadlineMillis)
    assertFalse(owner.accepts(7, 101, 2000))
    assertTrue(owner.accepts(7, 102, 2000))
    assertNull(owner.offer(picture(2, 2000), 7, 103, 2000))
    assertFalse(owner.accepts(7, 103, 2000))
  }

  @Test fun sixOffersRetainOneDeadlineAndEarlierAcknowledgementAuthority() {
    val owner = TicketControlCodeHandoff("request")
    repeat(6) { index ->
      val now = 1000L + index * 3000
      val selection = owner.beginSelection(now)!!
      val id = index * 2L + 1
      assertNull(offer(owner, selection, id, now))
      val candidate = offer(owner, selection, id + 1, now + 1000)!!
      assertEquals(22000, candidate.deadlineMillis)
    }
    assertNull(owner.beginSelection(21000))
    assertTrue(owner.accepts(7, 102, 21999))
    assertTrue(owner.accepts(7, 112, 21999))
    assertFalse(owner.accepts(8, 102, 21999))
    assertFalse(owner.accepts(7, 102, 22000))
  }

  @Test fun changedSourceMissingFrameAndEndedSelectionCannotGrantProof() {
    val owner = TicketControlCodeHandoff("request")
    val selection = owner.beginSelection(1000)!!
    assertNull(offer(owner, selection, 1, 1000))
    assertNull(offer(owner, selection, 2, 2000, 2))
    assertNotNull(offer(owner, selection, 3, 3000, 2))
    val next = owner.beginSelection(6000)!!
    owner.requestProbe(next, 4)
    assertNull(owner.offer(picture(4, 2000), 7, 104, 6000))
    assertNull(owner.offer(picture(4, 6000).copy(controlProof = null), 7, 105, 6000))
    assertNull(owner.offer(picture(5, 6000), 7, 106, 6000))
    assertNull(owner.observed(next))
    owner.endSelection(next)
    assertNull(offer(owner, next, 4, 7000))
    assertFalse(owner.accepts(7, 104, 7000))
  }
}
