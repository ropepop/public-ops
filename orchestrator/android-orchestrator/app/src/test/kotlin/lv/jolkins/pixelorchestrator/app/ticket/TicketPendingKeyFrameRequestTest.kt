package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketPendingKeyFrameRequestTest {
  @Test
  fun repeatedOffersCoalesceToTheLatestRequestAndConsumeOnce() {
    val pending = TicketPendingKeyFrameRequest()

    pending.offer("first")
    pending.offer("latest")

    assertEquals("latest", pending.take()?.reason)
    assertNull(pending.take())
  }

  @Test
  fun failedFlushRestoreNeverOverwritesANewerRequest() {
    val pending = TicketPendingKeyFrameRequest()
    pending.offer("flushing")
    val flushing = pending.take()!!

    pending.offer("newer")
    val newer = pending.take()!!

    assertFalse(pending.restoreIfEmpty(flushing))
    assertTrue(pending.restoreIfEmpty(newer))
    assertEquals("newer", pending.take()?.reason)
  }
}
