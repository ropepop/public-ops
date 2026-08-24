package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TicketControlCodeVisualSignatureProofTest {
  @Test
  fun requiresTwoFreshMatchingRawTicketSignatures() {
    val before = "111111111111111111111111"
    val after = "222222222222222222222222"
    val epoch = "aaaaaaaaaaaa"
    val proof = TicketControlCodeVisualSignatureProof(
      rejectedSignature = before,
      expectedEpoch = epoch
    )

    assertNull(proof.observe(1L, TicketControlCodeVisualClassifier.RAW_TICKET, after, epoch))
    assertNull(proof.observe(1L, TicketControlCodeVisualClassifier.RAW_TICKET, after, epoch))
    assertEquals(
      TicketControlCodeVisualSignatureAnchor(after, epoch),
      proof.observe(2L, TicketControlCodeVisualClassifier.RAW_TICKET, after, epoch)
    )
  }

  @Test
  fun baselineUnknownConflictingAndRestartedSamplesFailClosed() {
    val before = "111111111111111111111111"
    val afterA = "222222222222222222222222"
    val afterB = "333333333333333333333333"
    val epoch = "aaaaaaaaaaaa"
    val proof = TicketControlCodeVisualSignatureProof(
      rejectedSignature = before,
      expectedEpoch = epoch
    )

    assertNull(proof.observe(1L, TicketControlCodeVisualClassifier.RAW_TICKET, before, epoch))
    assertNull(proof.observe(2L, TicketControlCodeVisualClassifier.UNKNOWN, afterA, epoch))
    assertNull(proof.observe(3L, TicketControlCodeVisualClassifier.RAW_TICKET, afterA, "bbbbbbbbbbbb"))
    assertNull(proof.observe(4L, TicketControlCodeVisualClassifier.RAW_TICKET, afterA, epoch))
    assertNull(proof.observe(5L, TicketControlCodeVisualClassifier.RAW_TICKET, afterB, epoch))
    assertNull(proof.observe(6L, TicketControlCodeVisualClassifier.RAW_TICKET, afterA, epoch))
    assertEquals(
      TicketControlCodeVisualSignatureAnchor(afterA, epoch),
      proof.observe(7L, TicketControlCodeVisualClassifier.RAW_TICKET, afterA, epoch)
    )
  }

  @Test
  fun exactBaselineModeRejectsEveryThirdSignature() {
    val baseline = "111111111111111111111111"
    val unrelated = "333333333333333333333333"
    val epoch = "aaaaaaaaaaaa"
    val proof = TicketControlCodeVisualSignatureProof(
      expectedSignature = baseline,
      expectedEpoch = epoch
    )

    assertNull(proof.observe(1L, TicketControlCodeVisualClassifier.RAW_TICKET, unrelated, epoch))
    assertNull(proof.observe(2L, TicketControlCodeVisualClassifier.RAW_TICKET, unrelated, epoch))
    assertNull(proof.observe(3L, TicketControlCodeVisualClassifier.RAW_TICKET, baseline, epoch))
    assertEquals(
      TicketControlCodeVisualSignatureAnchor(baseline, epoch),
      proof.observe(4L, TicketControlCodeVisualClassifier.RAW_TICKET, baseline, epoch)
    )
  }
}
