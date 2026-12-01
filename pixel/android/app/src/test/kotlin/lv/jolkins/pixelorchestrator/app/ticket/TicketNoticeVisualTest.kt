package lv.jolkins.pixelorchestrator.app.ticket

import java.io.DataInputStream
import java.util.zip.GZIPInputStream
import org.junit.Assert.*
import org.junit.Test

class TicketNoticeVisualTest {
  private val dark = 0xff505050.toInt()

  @Test fun suppliedAnnouncementGrantsOnlyItsWhiteCloseAndStablePrivateIdentity() {
    val pixels = suppliedNotice()
    val result = TicketVisualActionClassifier.classify(pixels)
    assertNotice(result)
    val close = result.backBounds!!
    assertTrue(close.left >= 149 && close.right <= 162 && close.top >= 49 && close.bottom <= 59)
    assertEquals(result.currentAnchor, TicketVisualActionClassifier.classifyCurrent(pixels).currentAnchor)
    assertEquals(result.currentAnchor, TicketVisualActionClassifier.classify(pixels.copyOf()).currentAnchor)
    // The low-resolution path cannot independently prove the tiny X.
    val coarse = IntArray(192 * 288) { pixels[it / 192 * 2 * 384 + it % 192 * 2] }
    assertNotEquals("vivi_notice", TicketVisualActionClassifier.classify(coarse).state)
  }

  @Test fun formsConsentPaymentAndMissingCloseNeverGrantDismissal() {
    val base = suppliedNotice()
    val variants = mapOf<String, (IntArray) -> Unit>(
      "login field" to { paint(it, 42, 120, 150, 136, -1) },
      "payment button" to { paint(it, 50, 150, 140, 165, 0xff0055ff.toInt()) },
      "consent checkbox" to { outline(it, 36, 160, 45, 169) },
      "missing close" to { paint(it, 149, 48, 163, 61, 0xfff18c00.toInt()) }
    )
    for ((name, mutate) in variants) {
      val pixels = base.copyOf().also(mutate)
      for (result in listOf(TicketVisualActionClassifier.classify(pixels),
          TicketVisualActionClassifier.classifyCurrent(pixels))) {
        assertNotEquals(name, "vivi_notice", result.state)
        assertFalse(name, result.currentAnchor.startsWith("n_"))
      }
    }
  }

  private fun assertNotice(result: TicketVisualActionClassifier.Result) {
    assertEquals("vivi_notice", result.state)
    assertTrue(result.currentAnchor.matches(Regex("n_[0-9a-f]{28}")))
    assertNotNull(result.backBounds)
    assertNull(result.sliderBounds)
    assertNull(result.controlCodeBounds)
    assertNull(result.ticketsTabBounds)
    assertNull(result.timeTicketsTabBounds)
    assertTrue(result.cards.isEmpty())
  }

  private fun suppliedNotice(): IntArray = DataInputStream(GZIPInputStream(
    javaClass.getResourceAsStream("/ticket/vivi-public-notice.argb.gz")!!
  )).use {
    IntArray(384 * 576) { _ -> it.readInt() }
  }

  private fun outline(pixels: IntArray, left: Int, top: Int, right: Int, bottom: Int) {
    paint(pixels, left, top, right, top + 1, dark)
    paint(pixels, left, bottom - 1, right, bottom, dark)
    paint(pixels, left, top, left + 1, bottom, dark)
    paint(pixels, right - 1, top, right, bottom, dark)
  }

  private fun paint(pixels: IntArray, left: Int, top: Int, right: Int, bottom: Int, color: Int) {
    for (y in top * 2 until bottom * 2) for (x in left * 2 until right * 2) pixels[y * 384 + x] = color
  }
}
