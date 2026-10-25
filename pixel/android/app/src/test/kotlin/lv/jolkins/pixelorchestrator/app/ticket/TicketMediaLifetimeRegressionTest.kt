package lv.jolkins.pixelorchestrator.app.ticket

import java.nio.ByteBuffer
import org.junit.Assert.*
import org.junit.Test

class TicketMediaLifetimeRegressionTest {
  @Test fun primerCapsInputsAndRequiresTheFullSpacingInterval() {
    for ((requested, limit) in listOf(-1 to 3, 0 to 3, 1 to 1, 2 to 2, 3 to 3, 4 to 3)) {
      val primer = TicketEncoderStartupPrimer(requested)
      assertEquals(limit, primer.inputLimit())
      repeat(limit) { index ->
        val now = index * 100L
        assertTrue(primer.canPostInput(now))
        primer.noteInputPosted(now)
        if (index + 1 < limit) {
          assertFalse(primer.canPostInput(now + 99))
          assertEquals(1, primer.millisUntilNextInput(now + 99))
          assertThrows(IllegalStateException::class.java) { primer.noteInputPosted(now + 99) }
        }
      }
      assertFalse(primer.canPostAnotherInput())
      assertThrows(IllegalStateException::class.java) { primer.noteInputPosted(1000) }
    }
  }

  @Test fun codecLedgerRejectsInvalidInputWithoutConsumingItsBoundedOrderedQueue() {
    val ledger = TicketCodecInputLedger()
    for (stage in listOf(
      TicketCodecInputLedger.InputStage(0, 1, 1, 2, 3),
      TicketCodecInputLedger.InputStage(1, 0, 1, 2, 3),
      TicketCodecInputLedger.InputStage(1, 1, 0, 2, 3),
      TicketCodecInputLedger.InputStage(1, 1, 2, 1, 3),
      TicketCodecInputLedger.InputStage(1, 1, 1, 3, 2)
    )) {
      assertThrows(IllegalArgumentException::class.java) { ledger.add(stage) }
      assertEquals(0, ledger.size())
    }
    val stages = (0..7).map { TicketCodecInputLedger.InputStage(it + 1L, 1, 1, 2, it + 10L) }
    stages.forEach { ledger.add(it) }
    assertThrows(IllegalArgumentException::class.java) {
      ledger.add(TicketCodecInputLedger.InputStage(9, 1, 1, 2, 16))
    }
    assertThrows(IllegalStateException::class.java) {
      ledger.add(TicketCodecInputLedger.InputStage(9, 1, 1, 2, 20))
    }
    assertEquals(8, ledger.size())
    assertSame(stages[0], ledger.take(100))
    assertThrows(IllegalStateException::class.java) { ledger.take(100) }
    assertSame(stages[1], ledger.take(101))
    ledger.clear()
    assertEquals(0, ledger.size())
    ledger.add(stages[0])
    assertSame(stages[0], ledger.take(100))
  }

  @Test fun captureVisibilityRequiresSparseHighlightsAndSubstantialBackground() {
    fun samples(bright: Int, background: Int) = IntArray(3456) { index ->
      if (index < bright) -1 else 0xff000000.toInt() or (background shl 16) or (background shl 8) or background
    }
    assertFalse(TicketCaptureVisibilityClassifier.looksVisible(null))
    assertFalse(TicketCaptureVisibilityClassifier.looksVisible(intArrayOf()))
    assertFalse(TicketCaptureVisibilityClassifier.looksVisible(samples(0, 0)))
    assertFalse(TicketCaptureVisibilityClassifier.looksVisible(samples(0, 60)))
    assertFalse(TicketCaptureVisibilityClassifier.looksVisible(samples(7, 35)))
    assertFalse(TicketCaptureVisibilityClassifier.looksVisible(samples(8, 34)))
    assertFalse(TicketCaptureVisibilityClassifier.looksVisible(samples(3455, 0)))
    assertTrue(TicketCaptureVisibilityClassifier.looksVisible(samples(8, 35)))
    assertTrue(TicketCaptureVisibilityClassifier.looksVisible(samples(17, 35)))
  }

  private class Picture : AutoCloseable {
    var releases = 0
    override fun close() { releases++ }
  }

  @Test fun replacingPendingAndStoppingCannotReleaseTheConsumerPicture() {
    val handoff = TicketNewestFrameHandoff<Picture>()
    val active = Picture()
    val replaced = Picture()
    val newest = Picture()
    handoff.offer(active)
    assertSame(active, handoff.take())
    handoff.offer(replaced)
    handoff.offer(newest)
    assertEquals(1, replaced.releases)
    handoff.close()
    assertEquals(1, newest.releases)
    assertEquals(0, active.releases)
    active.close()
    assertEquals(1, active.releases)
    assertNull(handoff.take())
  }

  @Test fun recognitionAndEncodingKeepIndependentPictureReferences() {
    var releases = 0
    val lifetime = TicketSharedFrameLifetime { releases++ }
    lifetime.retain()
    lifetime.close()
    assertEquals(0, releases)
    lifetime.close()
    assertEquals(1, releases)
    assertThrows(IllegalStateException::class.java) { lifetime.retain() }
  }

  @Test fun latePrimerSiblingsCannotReplaceTheNewestBoundaryPicture() {
    val primer = TicketEncoderStartupPrimer(0)
    primer.noteInputPosted(0)
    primer.noteInputPosted(100)
    primer.noteInputPosted(200)
    assertEquals(TicketEncoderStartupPrimer.OutputDisposition.FORWARD,
      primer.classifyCompleteAccessUnit(true, true, 210))
    assertEquals(TicketEncoderStartupPrimer.OutputDisposition.SUPPRESS,
      primer.classifyCompleteAccessUnit(true, true, 220))
    primer.beginBoundaryDrain()
    val older = record(1)
    val current = record(2)
    primer.classifyCompleteAccessUnit(older, true, true, 1000)
    primer.classifyCompleteAccessUnit(current, true, true, 1001)
    assertSame(current, primer.completeBoundaryDrain())
    primer.noteBoundaryAccessUnitForwarded()
    primer.finish()
    assertEquals(TicketEncoderStartupPrimer.OutputDisposition.FORWARD,
      primer.classifyCompleteAccessUnit(true, true, 2000))
  }

  @Test fun partialAccessUnitSurvivesImmediateCodecBufferReuse() = TicketH264EncoderOutputAssembler().use { assembler ->
    val config = byteArrayOf(0,0,0,1,0x67,0x42,0x11,0,0,0,1,0x68,0x33)
    assembler.accept(config, false, true, false)
    var releases = 0
    fun owned(bytes: ByteArray): ByteArray {
      val buffer = ByteBuffer.wrap(bytes)
      return TicketCodecOutputCopy.copyAndRelease({ buffer }, 0, bytes.size) {
        bytes.fill(0)
        releases++
      }
    }
    assertNull(assembler.accept(owned(byteArrayOf(0,0,0,1,0x65,0x55)), true, false, true))
    val frame = assembler.accept(owned(byteArrayOf(0x66)), false, false, false)!!
    assertTrue(frame.idrKeyFrame)
    assertTrue(frame.payload.toList().windowed(3).contains(listOf(0x65.toByte(),0x55.toByte(),0x66.toByte())))
    assertEquals(2, releases)
  }

  private fun record(attempt: Long) = TicketH264FrameRecord(
    true, attempt, 1, 1, 2, 3, 4, 5, byteArrayOf(1)
  )

  @Test fun droppedPrimerCannotGiveItsProofToALaterPicture() {
    val ledger = TicketCodecInputLedger()
    val proofX = byteArrayOf(1)
    val proofY = byteArrayOf(2)
    val x = TicketCodecInputLedger.InputStage(1, 1, 1000, 1001, 1002,
      ledger.proofForNextInput(proofX, false))
    ledger.add(x)
    val y = TicketCodecInputLedger.InputStage(2, 1, 2000, 2001, 2002,
      ledger.proofForNextInput(proofY, false))
    ledger.add(y)
    // X was dropped; the first actual output is Y. FIFO retirement cannot grant X's proof.
    assertTrue(ledger.take(5000).controlProof.isEmpty())
    assertTrue(ledger.contains(y)) // Existing input deadline must settle/restart before another post.
    assertTrue(ledger.proofForNextInput(byteArrayOf(3), true).isEmpty())
    assertThrows(IllegalStateException::class.java) { ledger.take(5000) }
    assertTrue(ledger.contains(y))
  }

  @Test fun onlyTheSoleSteadyInputAfterACompleteBoundaryOwnsProof() {
    val ledger = TicketCodecInputLedger()
    val boundary = TicketCodecInputLedger.InputStage(1, 1, 1000, 1001, 1002,
      ledger.proofForNextInput(byteArrayOf(1), false))
    ledger.add(boundary)
    assertTrue(ledger.take(5000).controlProof.isEmpty())
    val proof = byteArrayOf(2)
    val steady = TicketCodecInputLedger.InputStage(2, 1, 2000, 2001, 2002,
      ledger.proofForNextInput(proof, true))
    ledger.add(steady)
    assertSame(steady, ledger.take(6000))
    assertSame(proof, steady.controlProof)
  }
}
