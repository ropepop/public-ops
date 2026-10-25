package lv.jolkins.pixelorchestrator.app.ticket

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.EOFException
import java.io.IOException
import java.nio.ByteBuffer
import org.junit.Assert.*
import org.junit.Test

class TicketMediaContractTest {
  private val payload = byteArrayOf(0, 0, 0, 1, 0x65)
  private fun record(bytes: ByteArray = payload) = TicketH264FrameRecord(true, 1, 2, 3, 4, 5, 6, 7, bytes)
  private class Fragmented(input: ByteArray, private val chunk: Int) : ByteArrayInputStream(input) {
    private var count = 0
    override fun read(output: ByteArray, offset: Int, length: Int): Int {
      if (count++ % 3 == 0) return 0
      return super.read(output, offset, minOf(length, chunk))
    }
  }

  @Test fun thf2WireBytesBoundsAndPartialReads() {
    val output = ByteArrayOutputStream().also { TicketH264FrameRecord.write(it, record()) }.toByteArray()
    val golden = "5448463201" + "0000000000000001" + "0000000000000002" + "0000000000000003" +
      "0000000000000004" + "0000000000000005" + "0000000000000006" + "0000000000000007" +
      "00000005" + "00000000" + "0000000165"
    assertEquals(golden, output.joinToString("") { "%02x".format(it.toInt() and 255) })
    for (chunk in listOf(1, 7, 100)) {
      val input = Fragmented(output + output, chunk)
      repeat(2) {
        val decoded = TicketH264FrameRecord.read(input)!!
        assertEquals(1, decoded.captureAttemptId)
        assertEquals(7, decoded.recordEmissionUs)
        assertArrayEquals(payload, decoded.payload)
        assertTrue(decoded.controlProof.isEmpty())
      }
      assertNull(TicketH264FrameRecord.read(input))
      for (end in 1 until output.size) {
        assertThrows(EOFException::class.java) { TicketH264FrameRecord.read(Fragmented(output.copyOf(end), chunk)) }
      }
    }
    for (size in listOf(-1, 0, 2 * 1024 * 1024 + 1, Int.MAX_VALUE)) {
      val input = ByteArrayInputStream(output.clone().also { ByteBuffer.wrap(it).putInt(61, size) })
      assertThrows(IOException::class.java) { TicketH264FrameRecord.read(input) }
      assertEquals(payload.size, input.available())
    }
    for (size in listOf(-1, 4097, Int.MAX_VALUE)) {
      val input = ByteArrayInputStream(output.clone().also { ByteBuffer.wrap(it).putInt(65, size) })
      assertThrows(IOException::class.java) { TicketH264FrameRecord.read(input) }
      assertEquals(payload.size, input.available())
    }
    assertThrows(IOException::class.java) { TicketH264FrameRecord.write(ByteArrayOutputStream(), record(ByteArray(0))) }
    TicketH264FrameRecord.write(ByteArrayOutputStream(), record(ByteArray(2 * 1024 * 1024)))
    assertThrows(EOFException::class.java) {
      TicketH264FrameRecord.read(ByteArrayInputStream(output.copyOf(output.size - 1).also { ByteBuffer.wrap(it).putLong(5, -1) }))
    }
  }

  @Test fun thf2ProofIsPrivateBoundedAndValidatedBeforePictureRead() {
    val proof = TicketControlCodeFrameProof.encode(3, "generated", "1,2,3,4", "a".repeat(24), "b".repeat(12))
    for (body in listOf(proof, proof + ByteArray(4096 - proof.size) { 32 })) {
      val encoded = ByteArrayOutputStream().also {
        TicketH264FrameRecord.write(it, TicketH264FrameRecord(true, 1, 2, 3, 4, 5, 6, 7, body, payload))
      }.toByteArray()
      val decoded = TicketH264FrameRecord.read(Fragmented(encoded, 1))!!
      assertArrayEquals(body, decoded.controlProof)
      assertArrayEquals(payload, decoded.payload)
      assertEquals(3, TicketControlCodeFrameProof.decode(decoded.controlProof)!!.probeId)
      val public = envelope(payload = decoded.payload)
      assertEquals(93 + payload.size, public.size)
      assertArrayEquals(payload, public.copyOfRange(93, public.size))
    }
    for (body in listOf("{}", "{\"probeId\":1}", proof.toString(Charsets.UTF_8).replace("generated", "untrusted"),
        proof.toString(Charsets.UTF_8).replace("\"closeBounds\":[1,2,3,4],", ""))) {
      val bytes = body.toByteArray()
      val header = ByteArrayOutputStream().also { TicketH264FrameRecord.write(it, record()) }.toByteArray().copyOf(69)
      ByteBuffer.wrap(header).putInt(65, bytes.size)
      val input = ByteArrayInputStream(header + bytes + payload)
      assertThrows(IOException::class.java) { TicketH264FrameRecord.read(input) }
      assertEquals(payload.size, input.available())
    }
    assertThrows(IOException::class.java) {
      TicketH264FrameRecord.write(ByteArrayOutputStream(), TicketH264FrameRecord(true, 1, 2, 3, 4, 5, 6, 7, ByteArray(4097), payload))
    }
  }

  private fun envelope(stages: LongArray = LongArray(11) { it + 1L }, key: Boolean = true, payload: ByteArray? = this.payload) =
    TicketTsf3FrameEnvelope.encode(key, stages[0], stages[1], stages[2], stages[3], stages[4], stages[5],
      stages[6], stages[7], stages[8], stages[9], stages[10], payload)

  @Test fun tsf3GoldenBytesAndSafeIntegerMetadataAreIndependentOfPrivateProof() {
    val expected = "5453463301" + "0000000000000001" + "0000000000000002" + "0000000000000003" +
      "0000000000000004" + "0000000000000005" + "0000000000000006" + "0000000000000007" +
      "0000000000000008" + "0000000000000009" + "000000000000000a" + "000000000000000b" + "0000000165"
    val encoded = envelope()
    assertEquals(expected, encoded.joinToString("") { "%02x".format(it.toInt() and 255) })
    assertArrayEquals(encoded.clone().also { it[4] = 0 }, envelope(key = false))
    val maximum = 9_007_199_254_740_991L
    assertEquals("5453463301" + "001fffffffffffff".repeat(11) + "0000000165",
      envelope(LongArray(11) { maximum }).joinToString("") { "%02x".format(it.toInt() and 255) })
    for (index in 0..10) {
      for (invalid in listOf(-1L, maximum + 1)) {
        val stages = LongArray(11) { it + 1L }.also { it[index] = invalid }
        assertThrows(IllegalArgumentException::class.java) { envelope(stages) }
      }
    }
    for (index in 0..8) {
      val stages = LongArray(11) { it + 1L }.also { it[index] = 0 }
      assertThrows(IllegalArgumentException::class.java) { envelope(stages) }
    }
    envelope(LongArray(11) { if (it < 9) it + 1L else 0L })
    for (bytes in listOf(null, byteArrayOf(), ByteArray(2 * 1024 * 1024 + 1))) {
      assertThrows(IllegalArgumentException::class.java) { envelope(payload = bytes) }
    }
    assertEquals(93 + 2 * 1024 * 1024, envelope(payload = ByteArray(2 * 1024 * 1024)).size)
  }
}
