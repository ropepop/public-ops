package lv.jolkins.pixelorchestrator.app.ticket

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.OutputStream
import java.io.IOException
import java.net.Socket
import java.nio.ByteBuffer
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test

class TicketWebSocketTest {
  @Test fun retiredConfigurationNeverBuildsAndBinaryWaitsForItsCompletedFlush() {
    var builds = 0
    var binaryDuringFlush: Boolean? = null
    lateinit var socket: TicketWebSocket
    val output = object : ByteArrayOutputStream() {
      override fun flush() {
        if (binaryDuringFlush == null) binaryDuringFlush = socket.sendBinaryIf(byteArrayOf(1)) { true }
      }
    }
    socket = TicketWebSocket(Socket(), BufferedInputStream(ByteArrayInputStream(byteArrayOf())),
      BufferedOutputStream(output), {}, {}, binaryFramesInitiallyAllowed = false)
    val message = { builds++; "config" }
    assertFalse(socket.sendConfigAndAllowBinaryIf(message) { false })
    assertEquals(0, builds)
    assertEquals(0, output.size())
    assertFalse(socket.sendBinaryIf(byteArrayOf(1)) { true })
    assertTrue(socket.sendConfigAndAllowBinaryIf(message) { true })
    assertEquals(1, builds)
    assertEquals(false, binaryDuringFlush)
    assertTrue(socket.sendBinaryIf(byteArrayOf(1)) { true })
    socket.close()
  }

  private fun receive(length: Long, body: ByteArray): List<String> = runBlocking {
    val received = mutableListOf<String>()
    val header = ByteBuffer.allocate(14).put(0x81.toByte()).put(0xff.toByte())
      .putLong(length).putInt(0).array()
    var closes = 0
    val socket = TicketWebSocket(Socket(), BufferedInputStream(ByteArrayInputStream(header + body)),
      BufferedOutputStream(ByteArrayOutputStream()), { received += it }, { closes++ })
    socket.readLoop()
    assertFalse(socket.isOpen())
    assertEquals(1, closes)
    received
  }

  @Test fun negativeWireLengthCannotWrapIntoAnAdmittedSmallPayload() {
    // The vulnerable conversion would admit one byte; never allocate the 2 GiB attack variant.
    assertTrue(receive(Long.MIN_VALUE + 1, byteArrayOf('x'.code.toByte())).isEmpty())
  }

  @Test fun existingInboundLimitRemainsInclusive() {
    assertEquals(listOf("x".repeat(4096)), receive(4096, ByteArray(4096) { 'x'.code.toByte() }))
    assertTrue(receive(4097, byteArrayOf()).isEmpty())
  }

  @Test fun partialNoticeFailureClosesEvenAfterGenerationChanges() {
    var current = true
    var count = 0
    var closes = 0
    val output = object : OutputStream() {
      override fun write(value: Int) {
        if (++count == 3) { current = false; throw IOException("injected partial write") }
      }
    }
    val socket = TicketWebSocket(Socket(), BufferedInputStream(ByteArrayInputStream(byteArrayOf())),
      BufferedOutputStream(output), {}, { closes++ })
    assertFalse(socket.sendCandidateBinaryIf("candidate", byteArrayOf(1)) { current })
    assertFalse(socket.isOpen())
    assertEquals(1, closes)
  }

  @Test fun unsentStaleNoticeDoesNotCloseButAnAnnouncedCancelledPictureDoes() {
    var current = false
    var closes = 0
    val output = object : ByteArrayOutputStream() {
      override fun flush() { current = false }
    }
    val socket = TicketWebSocket(Socket(), BufferedInputStream(ByteArrayInputStream(byteArrayOf())),
      BufferedOutputStream(output), {}, { closes++ })
    assertFalse(socket.sendCandidateBinaryIf("candidate", byteArrayOf(1)) { current })
    assertTrue(socket.isOpen())
    assertEquals(0, output.size())
    current = true
    assertFalse(socket.sendCandidateBinaryIf("candidate", byteArrayOf(1)) { current })
    assertFalse(socket.isOpen())
    assertEquals(1, closes)
    assertTrue(output.size() > 0)
  }
}
