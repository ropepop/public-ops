package lv.jolkins.pixelorchestrator.app.ticket

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.net.Socket
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class TicketVideoDeliveryWriterTest {
  @Test fun queuedConfigurationCannotPublishAnUptimeOlderThanAnEarlierClockReply() = runTest {
    var now = 100L
    val bytes = ByteArrayOutputStream()
    val socket = TicketWebSocket(Socket(), BufferedInputStream(ByteArrayInputStream(byteArrayOf())),
      BufferedOutputStream(bytes), {}, {}, binaryFramesInitiallyAllowed = false)
    val writer = TicketVideoDeliveryWriter(backgroundScope, 100, 1_000L, { now },
      sendConfig = socket::sendConfigAndAllowBinaryIf,
      sendFrame = { _, _ -> error("unexpected picture") },
      onConfigured = {}, onFailure = { error(it) }, requestRefresh = {}, sendControl = socket::sendTextIf)
    var retiredBuilds = 0
    writer.configure(6L) { retiredBuilds++; "retired" }
    writer.configure(7L) { "config epoch=7 width=10 phoneUptimeMillis=$now" }
    now = 200L
    assertTrue(socket.sendTextAtWrite { "clock phoneSendUptimeMicros=${now * 1_000L}" })
    now = 300L
    runCurrent()
    assertEquals(0, retiredBuilds)
    val input = DataInputStream(ByteArrayInputStream(bytes.toByteArray()))
    val sent = buildList {
      while (input.available() > 0) {
        assertEquals(0x81, input.readUnsignedByte())
        val size = input.readUnsignedByte()
        assertTrue(size < 126)
        add(String(input.readNBytes(size), Charsets.UTF_8))
      }
    }
    assertEquals("clock phoneSendUptimeMicros=200000", sent.first())
    assertTrue(sent.last().startsWith("config epoch=7 width=10 "))
    val queuedUptime = sent.last().substringAfter("phoneUptimeMillis=").toLong()
    assertTrue("queued config uptime $queuedUptime precedes already-sent clock 200", queuedUptime >= 200L)
    writer.close()
    socket.close()
  }

  private fun frame(sequence: Long, epoch: Long = 1L) = TicketVideoDeliveryFrame(
    byteArrayOf(sequence.toByte()), true, epoch, sequence
  )

  @Test
  fun configurationPrecedesPicturesAndOnlyNewestWaitsBehindBlockedWrite() = runTest {
    val unblock = CompletableDeferred<Unit>()
    val sent = mutableListOf<String>()
    val writer = TicketVideoDeliveryWriter(
      backgroundScope, 100, 1_000L, { testScheduler.currentTime },
      sendConfig = { value, current -> current().also { if (it) sent += value() } },
      sendFrame = { frame, current ->
        if (frame.bytes[0].toInt() == 1) unblock.await()
        current().also { if (it) sent += frame.bytes[0].toString() }
      },
      onConfigured = {}, onFailure = { error(it) }, requestRefresh = { error("invalid frame") }, sendControl = { _, _ -> error("unexpected control") }
    )
    writer.configure(1L) { "config" }
    writer.offer(frame(1))
    runCurrent()
    assertEquals(listOf("config"), sent)
    writer.offer(frame(2))
    writer.offer(frame(3))
    writer.offer(frame(2))
    unblock.complete(Unit)
    runCurrent()
    assertEquals(listOf("config", "1", "3"), sent)
    writer.close()
  }

  @Test
  fun supersededConfigurationCannotAuthorizeOldPictures() = runTest {
    val unblock = CompletableDeferred<Unit>()
    val sent = mutableListOf<String>()
    var configured = 0
    var configAttempts = 0
    val writer = TicketVideoDeliveryWriter(
      backgroundScope, 100, 1_000L, { testScheduler.currentTime },
      sendConfig = { value, current ->
        if (configAttempts++ == 0) unblock.await()
        current().also { if (it) sent += value() }
      },
      sendFrame = { frame, current -> current().also { if (it) sent += frame.bytes[0].toString() } },
      onConfigured = { configured++ }, onFailure = { error(it) }, requestRefresh = { error("invalid frame") }, sendControl = { _, _ -> error("unexpected control") }
    )
    writer.configure(1L) { "old" }
    runCurrent()
    writer.offer(frame(1))
    writer.configure(2L)
    writer.configure(1L) { "obsolete" }
    writer.offer(frame(2, 1L))
    writer.configure(2L) { "new" }
    writer.offer(frame(3, 2L))
    unblock.complete(Unit)
    runCurrent()
    assertEquals(listOf("new", "3"), sent)
    assertEquals(1, configured)
    writer.close()
  }

  @Test
  fun deadlineClosesStalledOldWriteEvenAfterConfigurationChanges() = runTest {
    val unblock = CompletableDeferred<Unit>()
    val failures = mutableListOf<String>()
    var configured = 0
    var attempts = 0
    val writer = TicketVideoDeliveryWriter(
      backgroundScope, 100, 1_000L, { testScheduler.currentTime },
      sendConfig = { _, _ ->
        attempts++
        withContext(NonCancellable) { unblock.await() }
        true
      },
      sendFrame = { _, _ -> error("no picture may be sent") },
      onConfigured = { configured++ }, onFailure = { failures += it }, requestRefresh = {}, sendControl = { _, _ -> error("unexpected control") }
    )
    writer.configure(1L) { "old" }
    runCurrent()
    writer.configure(2L) { "new" }
    advanceTimeBy(1_000L)
    runCurrent()
    assertEquals(listOf("write_timeout"), failures)
    unblock.complete(Unit)
    runCurrent()
    writer.offer(frame(1, 2L))
    runCurrent()
    assertEquals(0, configured)
    assertEquals(1, attempts)
  }

  @Test
  fun invalidPicturesRequestRefreshAndCurrentWriteFailureIsTerminal() = runTest {
    var refreshes = 0
    val failures = mutableListOf<String>()
    val writer = TicketVideoDeliveryWriter(
      backgroundScope, 1, 1_000L, { testScheduler.currentTime },
      sendConfig = { _, current -> current() }, sendFrame = { _, _ -> false },
      onConfigured = {}, onFailure = { failures += it }, requestRefresh = { refreshes++ }, sendControl = { _, _ -> error("unexpected control") }
    )
    writer.configure(1L) { "config" }
    writer.offer(frame(1).copy(keyFrame = false))
    writer.offer(frame(1).copy(bytes = byteArrayOf(1, 2)))
    writer.offer(frame(1).copy(bytes = byteArrayOf()))
    writer.offer(frame(1, 2L))
    writer.offer(frame(1))
    runCurrent()
    assertEquals(3, refreshes)
    assertEquals(listOf("write_failed"), failures)
    writer.offer(frame(2))
    runCurrent()
    assertEquals(1, failures.size)
  }

  @Test fun negotiatedCandidateIsOneOrderedItemAndOrdinaryFramesCannotReplaceIt() = runTest {
    val sent = mutableListOf<String>()
    val unblock = CompletableDeferred<Unit>()
    val writer = TicketVideoDeliveryWriter(backgroundScope, 100, 3000, { testScheduler.currentTime },
      sendConfig = { _, current -> current().also { if (it) sent += "config" } },
      sendFrame = { value, current ->
        if (value.sequence == 1L) unblock.await()
        current().also { if (it) {
          value.candidate?.let { candidate -> sent += "notice:${candidate.sequence}" }
          sent += "frame:${value.sequence}"
        } }
      }, onConfigured = {}, onFailure = { error(it) }, requestRefresh = {},
      sendControl = { _, current -> current().also { if (it) sent += "ready" } })
    writer.configure(1) { "config" }
    assertEquals(false, writer.negotiate(2))
    writer.negotiate(1)
    writer.offer(frame(1))
    runCurrent()
    writer.offer(frame(2).copy(candidate = TicketControlCodeCandidate("request", 1, 2, 20000, 0)))
    writer.offer(frame(3))
    writer.offer(frame(4))
    unblock.complete(Unit)
    runCurrent()
    assertEquals(listOf("config", "ready", "frame:1", "notice:2", "frame:2"), sent)
    writer.configure(1) { "same-epoch replacement" }
    writer.offer(frame(5).copy(candidate = TicketControlCodeCandidate("request", 1, 5, 20000, 0)))
    runCurrent()
    assertEquals(listOf("config", "frame:5"), sent.takeLast(2))
    writer.close()
  }

  @Test fun candidateWriteUsesRemainingSourceFreshnessInsteadOfANewThreeSeconds() = runTest {
    val unblock = CompletableDeferred<Unit>()
    val failures = mutableListOf<String>()
    val writer = TicketVideoDeliveryWriter(backgroundScope, 100, 3000, { testScheduler.currentTime },
      sendConfig = { _, current -> current() },
      sendFrame = { _, _ -> withContext(NonCancellable) { unblock.await() }; true },
      onConfigured = {}, onFailure = failures::add, requestRefresh = {}, sendControl = { _, current -> current() })
    writer.configure(1) { "config" }
    writer.negotiate(1)
    runCurrent()
    advanceTimeBy(2500)
    writer.offer(frame(1).copy(candidate = TicketControlCodeCandidate("request", 1, 1, 20000, 0)))
    runCurrent()
    advanceTimeBy(500)
    runCurrent()
    assertEquals(listOf("write_timeout"), failures)
    unblock.complete(Unit)
    runCurrent()
  }

  @Test fun onlyConfirmedNegotiationMayProtectACandidateFromNewerPictures() = runTest {
    for (negotiating in listOf(false, true)) {
      val unblock = CompletableDeferred<Unit>()
      val sent = mutableListOf<String>()
      val writer = TicketVideoDeliveryWriter(backgroundScope, 100, 3000, { testScheduler.currentTime },
        sendConfig = { _, current ->
          if (!negotiating) unblock.await()
          current()
        }, sendFrame = { value, current -> current().also { if (it) {
          value.candidate?.let { sent += "notice:${it.sequence}" }
          sent += "frame:${value.sequence}"
        } } }, onConfigured = {}, onFailure = { error(it) }, requestRefresh = {},
        sendControl = { _, current -> unblock.await(); current() })
      writer.configure(1) { "config" }
      if (negotiating) writer.negotiate(1)
      runCurrent()
      writer.offer(frame(1).copy(candidate = TicketControlCodeCandidate("request", 1, 1, 20000, 0)))
      writer.offer(frame(2))
      unblock.complete(Unit)
      runCurrent()
      assertEquals("negotiating=$negotiating", listOf("frame:2"), sent)
      writer.close()
    }
  }
}
