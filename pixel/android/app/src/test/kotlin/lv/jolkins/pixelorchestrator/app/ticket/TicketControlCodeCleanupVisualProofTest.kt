package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.*
import org.junit.Test

class TicketControlCodeCleanupVisualProofTest {
  private fun raw(id: Long, at: Long = id * 200 + 1_000) = TicketControlCodeVisualProbe(
    id, TicketControlCodeVisualClassifier.RAW_TICKET, "test", at,
    captureStartUs = at * 1_000, captureGeneration = 1)

  @Test fun onlyTwoDistinctFreshRawPicturesInOneSourceCanFinishCleanup() {
    val proof = TicketControlCodeCleanupVisualProof(2)
    assertFalse(proof.observe(raw(1), 1_200))
    assertFalse(proof.observe(raw(2, 1_200), 1_400))
    assertFalse(proof.observe(raw(3).copy(captureGeneration = 2), 1_600))
    assertTrue(proof.observe(raw(4).copy(captureGeneration = 2), 1_800))
    assertFalse(proof.observe(raw(5), 5_000))
  }

  @Test fun missingUnknownAndOldIdentitiesCannotBridgeRawProof() {
    val proof = TicketControlCodeCleanupVisualProof(2)
    assertFalse(proof.observe(raw(1), 1_200))
    assertFalse(proof.observe(null, 1_300))
    assertFalse(proof.observe(raw(2), 1_400))
    assertFalse(proof.observe(raw(4).copy(result = "unknown"), 1_800))
    assertFalse(proof.observe(raw(3), 1_800))
    assertFalse(proof.observe(raw(5), 2_000))
    assertTrue(proof.observe(raw(6), 2_200))
  }
}
