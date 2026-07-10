package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Test

class TicketControlCodeVisualClassifierTest {
  @Test
  fun sharedTicketHeaderCannotImpersonateGeneratedResult() {
    val frame = rawTicketFrame()
    frame.fill(left = 0, top = 0, right = 48, bottom = 10, color = DARK)
    frame.fill(left = 2, top = 2, right = 19, bottom = 7, color = LIGHT)
    frame.fill(left = 1, top = 8, right = 47, bottom = 15, color = RED)

    assertEquals(TicketControlCodeVisualClassifier.RAW_TICKET, classify(frame))
    assertEquals(TicketControlCodeVisualClassifier.RAW_TICKET, classifyForCleanup(frame))
  }

  @Test
  fun generatedResultWinsOverRawTicketGraphic() {
    val frame = rawTicketFrame()
    for (y in 36 until 40) {
      for (x in 7 until 41) {
        frame[x, y] = if (x < 37) DARK else LIGHT
      }
    }

    assertEquals(TicketControlCodeVisualClassifier.GENERATED, classify(frame))
    assertEquals(TicketControlCodeVisualClassifier.GENERATED, classifyForCleanup(frame))
  }

  @Test
  fun nearSolidGeneratedRowWithSparseWhiteDigitsIsRecognized() {
    val frame = rawTicketFrame()
    frame.fill(left = 7, top = 36, right = 41, bottom = 40, color = RESULT_DARK)
    frame[24, 37] = LIGHT
    frame[25, 37] = LIGHT
    frame[36, 38] = LIGHT
    frame[37, 38] = LIGHT

    assertEquals(TicketControlCodeVisualClassifier.GENERATED, classify(frame))
    assertEquals(TicketControlCodeVisualClassifier.GENERATED, classifyForCleanup(frame))
  }

  @Test
  fun normalPopupWinsOverRawTicketBehindDialog() {
    val frame = rawTicketFrame()
    frame.fill(left = 8, top = 30, right = 40, bottom = 45, color = LIGHT)
    frame.fill(left = 13, top = 39, right = 36, bottom = 40, color = DARK)

    assertEquals(TicketControlCodeVisualClassifier.CONTROL_POPUP, classify(frame))
    assertEquals(TicketControlCodeVisualClassifier.CONTROL_POPUP, classifyForCleanup(frame))
  }

  @Test
  fun keyboardShiftedPopupWinsOverRawTicketBehindDialog() {
    val frame = rawTicketFrame()
    frame.fill(left = 8, top = 16, right = 40, bottom = 30, color = LIGHT)
    frame.fill(left = 31, top = 24, right = 42, bottom = 29, color = ORANGE)

    assertEquals(TicketControlCodeVisualClassifier.CONTROL_POPUP, classify(frame))
    assertEquals(
      TicketControlCodeVisualClassifier.CONTROL_POPUP_KEYBOARD_READY,
      TicketControlCodeVisualClassifier.classifySubmitLayout(frame.pixels)
    )
  }

  @Test
  fun ordinaryPopupAuthorizesStaticSubmitGeometryWithoutKeyboard() {
    val frame = rawTicketFrame()
    frame.fill(left = 8, top = 30, right = 40, bottom = 45, color = LIGHT)
    frame.fill(left = 31, top = 39, right = 42, bottom = 44, color = ORANGE)

    assertEquals(TicketControlCodeVisualClassifier.CONTROL_POPUP, classify(frame))
    assertEquals(
      TicketControlCodeVisualClassifier.CONTROL_POPUP_STATIC_READY,
      TicketControlCodeVisualClassifier.classifySubmitLayout(frame.pixels)
    )
  }

  @Test
  fun rawTicketGraphicIsRecognizedWithoutPopupOrResultMarkers() {
    assertEquals(TicketControlCodeVisualClassifier.RAW_TICKET, classify(rawTicketFrame()))
  }

  @Test
  fun ticketListCardCannotImpersonateOpenTicketDetail() {
    val frame = SanitizedFrame()
    frame.fill(left = 8, top = 14, right = 40, bottom = 34, color = DARK)
    frame.fill(left = 31, top = 14, right = 40, bottom = 34, color = ORANGE)
    frame.fill(left = 7, top = 36, right = 41, bottom = 40, color = LIGHT)

    assertEquals(TicketControlCodeVisualClassifier.UNKNOWN, classify(frame))
    assertEquals(TicketControlCodeVisualClassifier.UNKNOWN, classifyForCleanup(frame))
  }

  @Test
  fun almostGeneratedDarkRowCannotFallThroughAsRawTicket() {
    val frame = rawTicketFrame()
    for (y in 36 until 40) {
      for (x in 7 until 41) {
        frame[x, y] = if (x < 25) DARK else LIGHT
      }
    }

    assertEquals(TicketControlCodeVisualClassifier.UNKNOWN, classifyForCleanup(frame))
  }

  @Test
  fun unrelatedLowContrastFrameStaysUnknown() {
    assertEquals(TicketControlCodeVisualClassifier.UNKNOWN, classify(SanitizedFrame()))
  }

  @Test
  fun malformedProbeStaysUnknown() {
    assertEquals(TicketControlCodeVisualClassifier.UNKNOWN, TicketControlCodeVisualClassifier.classify(IntArray(1)))
    assertEquals(
      TicketControlCodeVisualClassifier.UNKNOWN,
      TicketControlCodeVisualClassifier.classifySubmitLayout(IntArray(1))
    )
  }

  private fun classify(frame: SanitizedFrame): String = TicketControlCodeVisualClassifier.classify(frame.pixels)

  private fun classifyForCleanup(frame: SanitizedFrame): String =
    TicketControlCodeVisualClassifier.classifyForCleanup(frame.pixels)

  private fun rawTicketFrame(): SanitizedFrame {
    val frame = SanitizedFrame()
    frame.fill(left = 0, top = 0, right = 48, bottom = 10, color = DARK)
    frame.fill(left = 2, top = 2, right = 19, bottom = 7, color = LIGHT)
    frame.fill(left = 1, top = 8, right = 47, bottom = 15, color = RED)
    for (y in 14 until 34) {
      for (x in 8 until 40) {
        frame[x, y] = if ((x + y) % 2 == 0) DARK else LIGHT
      }
    }
    for (y in 36 until 40) {
      for (x in 7 until 41) {
        frame[x, y] = if (x % 5 == 0) DARK else LIGHT
      }
    }
    return frame
  }

  private class SanitizedFrame {
    val pixels = IntArray(
      TicketControlCodeVisualClassifier.SAMPLE_WIDTH * TicketControlCodeVisualClassifier.SAMPLE_HEIGHT
    ) { MID }

    operator fun set(x: Int, y: Int, color: Int) {
      pixels[y * TicketControlCodeVisualClassifier.SAMPLE_WIDTH + x] = color
    }

    fun fill(left: Int, top: Int, right: Int, bottom: Int, color: Int) {
      for (y in top until bottom) {
        for (x in left until right) {
          this[x, y] = color
        }
      }
    }
  }

  private companion object {
    val DARK = rgb(0, 0, 0)
    val LIGHT = rgb(240, 240, 240)
    val MID = rgb(112, 112, 112)
    val ORANGE = rgb(230, 130, 30)
    val RED = rgb(190, 45, 35)
    val RESULT_DARK = rgb(52, 52, 52)

    fun rgb(red: Int, green: Int, blue: Int): Int =
      (0xff shl 24) or (red shl 16) or (green shl 8) or blue
  }
}
