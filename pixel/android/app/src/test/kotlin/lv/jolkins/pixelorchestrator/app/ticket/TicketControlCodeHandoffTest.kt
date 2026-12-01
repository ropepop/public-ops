package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.*
import org.junit.Test

class TicketControlCodeHandoffTest {
  private fun picture(id: Long, now: Long, generation: Long = 1) = TicketDisplayCaptureFrame(
    generation, true, id, 1, now * 1000, now * 1000, now * 1000, now * 1000, now * 1000,
    byteArrayOf(id.toByte()), 994, 2046,
    TicketControlCodeFrameProof(id, "generated", listOf(1, 2, 3, 4), "a".repeat(24), "b".repeat(12))
  )

  private fun offer(owner: TicketControlCodeHandoff, selection: TicketControlCodeHandoff.Selection,
    id: Long, now: Long, generation: Long = 1): TicketControlCodeCandidate? {
    owner.requestPrivateProbe(selection, id, now)
    owner.observePrivate(selection, privateObservation(id, now, generation), 7, now)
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

  @Test fun changedSourceMissingFrameAndEndedSelectionCannotGrantProof() {
    val owner = TicketControlCodeHandoff("request")
    val selection = owner.beginSelection(1000)!!
    assertNull(offer(owner, selection, 1, 1000))
    assertNull(offer(owner, selection, 2, 2000, 2))
    assertNotNull(offer(owner, selection, 3, 3000, 2))
    val next = owner.beginSelection(6000)!!
    owner.requestPrivateProbe(next, 4, 6_000)
    assertNull(owner.offer(picture(4, 2000), 7, 104, 6000))
    assertNull(owner.offer(picture(4, 6000).copy(controlProof = null), 7, 105, 6000))
    assertNull(owner.offer(picture(5, 6000), 7, 106, 6000))
    assertNull(owner.observed(next))
    owner.endSelection(next)
    assertNull(offer(owner, next, 4, 7000))
    assertFalse(owner.accepts(7, 104, 7000))
  }

  private fun privateObservation(id: Long, at: Long, generation: Long = 1) = TicketControlCodeVisualProbe(
    id, "generated", "test", at, closeBounds = TicketControlCodeVisualBounds(1, 2, 3, 4),
    visualSignature = "a".repeat(24), visualSignatureEpoch = "b".repeat(12),
    captureStartUs = at * 1_000L, captureGeneration = generation)
}
