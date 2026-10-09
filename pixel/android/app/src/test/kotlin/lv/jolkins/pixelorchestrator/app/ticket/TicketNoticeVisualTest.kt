package lv.jolkins.pixelorchestrator.app.ticket

import java.io.DataInputStream
import java.util.zip.GZIPInputStream
import org.junit.Assert.*
import org.junit.Test

class TicketNoticeVisualTest {
  private val amber = 0xfff18c00.toInt()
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
    // A one-pixel phase shift must not turn thin text or an antialiased X into a blocker.
    for (dy in 0..1) for (dx in 0..1) {
      if (dx == 0 && dy == 0) continue
      val shifted = IntArray(pixels.size) { 0xff242428.toInt() }
      for (y in 0 until 576 - dy) for (x in 0 until 384 - dx) {
        shifted[(y + dy) * 384 + x + dx] = pixels[y * 384 + x]
      }
      assertNotice(TicketVisualActionClassifier.classify(shifted))
    }
  }

  @Test fun differentTextAndPanelHeightsRemainNoticesWithDifferentIdentities() {
    val identities = mutableSetOf<String>()
    for ((top, bottom, textOffset) in listOf(52 to 232, 70 to 204, 34 to 244).mapIndexed { i, p ->
      Triple(p.first, p.second, i)
    }) {
      val result = TicketVisualActionClassifier.classify(notice(top, bottom, textOffset))
      assertNotice(result)
      identities += result.currentAnchor
    }
    assertEquals(3, identities.size)
    val first = TicketVisualActionClassifier.classify(notice(52, 232, 0))
    val otherText = TicketVisualActionClassifier.classify(notice(52, 232, 1))
    assertNotice(otherText)
    assertNotEquals(first.currentAnchor, otherText.currentAnchor)
  }

  @Test fun brightAmberAnnouncementOverridesOnlyTheCoarsePopupColorMatch() {
    val pixels = notice(52, 232, 0)
    for (index in pixels.indices) if (pixels[index] == amber) pixels[index] = 0xffffb900.toInt()
    assertEquals("control_popup", TicketControlCodeVisualClassifier.classify(compact(pixels)))
    assertNotice(TicketVisualActionClassifier.classify(pixels))
    assertNotice(TicketVisualActionClassifier.classifyCurrent(pixels))
  }

  @Test fun actualControlPopupAndGeneratedLayoutsNeverBecomeAnnouncements() {
    for (generated in listOf(false, true)) {
      val pixels = IntArray(384 * 576) { 0xffb0b0b0.toInt() }
      paint(pixels, 0, 0, 192, 32, 0xff30353a.toInt())
      paint(pixels, 4, 32, 188, 56, 0xffbf4020.toInt())
      for (y in 14 until 34) for (x in 8 until 40) {
        paint(pixels, x * 4, y * 4, x * 4 + 4, y * 4 + 4,
          if ((x + y) % 2 == 0) -1 else 0xff202020.toInt())
      }
      if (generated) {
        paint(pixels, 28, 120, 164, 140, 0xff202020.toInt())
        for ((x, y) in listOf(20 to 32, 36 to 31, 38 to 31, 37 to 32)) {
          paint(pixels, x * 4, y * 4, x * 4 + 4, y * 4 + 4, -1)
        }
      } else {
        paint(pixels, 32, 120, 160, 180, -1)
        paint(pixels, 124, 156, 168, 176, 0xffffa000.toInt())
      }
      assertEquals(if (generated) "generated" else "control_popup",
        TicketControlCodeVisualClassifier.classify(compact(pixels)))
      for (result in listOf(TicketVisualActionClassifier.classify(pixels),
          TicketVisualActionClassifier.classifyCurrent(pixels))) {
        assertEquals("blocked", result.state)
        assertNull(result.backBounds)
      }
    }
  }

  @Test fun formsConsentPaymentCodeAndAmbiguousCloseNeverGrantDismissal() {
    val base = notice(52, 232, 0)
    val variants = linkedMapOf<String, (IntArray) -> Unit>(
      "login field" to { paint(it, 42, 120, 150, 136, -1) },
      "payment button" to { paint(it, 50, 190, 140, 209, 0xff0055ff.toInt()) },
      "bright action" to { paint(it, 50, 190, 140, 209, 0xff00dd22.toInt()) },
      "thin solid action" to { paint(it, 50, 191, 140, 195, dark) },
      "header action" to { outline(it, 36, 58, 100, 67) },
      "consent checkbox" to { outline(it, 36, 191, 45, 200) },
      "outlined action" to { outline(it, 45, 191, 148, 210) },
      "control code" to { p ->
        for (y in 120 until 155) for (x in 70 until 105) {
          paint(p, x, y, x + 1, y + 1, if ((x / 2 + y / 2) % 2 == 0) dark else -1)
        }
      },
      "second close" to { close(it, 130, 59) },
      "missing X" to { paint(it, 146, 59, 156, 68, -1) },
      "plus instead of X" to { p ->
        paint(p, 146, 59, 156, 68, -1)
        paint(p, 149, 61, 151, 67, dark)
        paint(p, 147, 63, 154, 65, dark)
      },
      "unbounded amber screen" to { paint(it, 0, 52, 24, 232, amber) },
      "undimmed outside" to { paint(it, 0, 52, 24, 232, -1) }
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

  private fun compact(pixels: IntArray) = IntArray(48 * 72) {
    pixels[it / 48 * 8 * 384 + it % 48 * 8]
  }

  // Public image projected to 1080x2424, cropped 4/200/3/3, sampled at 384x576; no phone capture.
  private fun suppliedNotice(): IntArray = DataInputStream(GZIPInputStream(
    javaClass.getResourceAsStream("/ticket/vivi-public-notice.argb.gz")!!
  )).use {
    IntArray(384 * 576) { _ -> it.readInt() }
  }

  private fun notice(top: Int, bottom: Int, textOffset: Int): IntArray {
    val pixels = IntArray(384 * 576) { 0xff242428.toInt() }
    paint(pixels, 24, top, 168, bottom, amber)
    close(pixels, 146, top + 7)
    for (y in top + 28 until bottom - 9 step 11) {
      for (x in 33 + textOffset until 155 step 7) {
        outline(pixels, x, y, x + 3, y + 4)
      }
    }
    return pixels
  }

  private fun close(pixels: IntArray, left: Int, top: Int) {
    paint(pixels, left, top, left + 10, top + 9, -1)
    val cx = left * 2 + 10
    val cy = top * 2 + 9
    for (delta in -3..3) {
      pixels[(cy + delta) * 384 + cx + delta] = dark
      pixels[(cy + delta) * 384 + cx - delta] = dark
    }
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
