package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.file.Files
import java.nio.file.Paths

class TicketVisualDateGlyphRecognizerTest {
  @Test
  fun recognizesSameDateRangeInLightAndDarkThemesWithoutExposingDate() {
    val light = render("2408202625082026", brightGlyph = false)
    val dark = render("2408202625082026", brightGlyph = true)
    val lightRanges = TicketVisualDateGlyphRecognizer.recognize(light, 96, 7)
    val darkRanges = TicketVisualDateGlyphRecognizer.recognize(dark, 96, 7)

    assertEquals(1, lightRanges.size)
    assertEquals(1, darkRanges.size)
    assertEquals(lightRanges.single().anchor, darkRanges.single().anchor)
    assertEquals(24, lightRanges.single().anchor.length)
    assertFalse(lightRanges.single().anchor.contains("2026"))
  }

  @Test
  fun invalidOrReversedDatesFailClosed() {
    assertTrue(TicketVisualDateGlyphRecognizer.recognize(render("9908202625082026", false), 96, 7).isEmpty())
    assertTrue(TicketVisualDateGlyphRecognizer.recognize(render("2508202624082026", false), 96, 7).isEmpty())
  }

  @Test
  fun validityEndpointsSplitAcrossTwoRowsRemainAssociated() {
    val pixels = IntArray(96 * 20) { 0xfff8f8f8.toInt() }
    renderInto(pixels, 96, "24082026", 0, brightGlyph = false)
    renderInto(pixels, 96, "25082026", 11, brightGlyph = false)

    val ranges = TicketVisualDateGlyphRecognizer.recognize(pixels, 96, 20)
    assertEquals(1, ranges.size)
  }

  @Test
  fun currentThinSansDateRangeIsRecognizedInBothThemes() {
    val value = "2408202622092026"
    val light = render(value, brightGlyph = false, glyphs = thinTemplates)
    val dark = render(value, brightGlyph = true, glyphs = thinTemplates)

    assertEquals(1, TicketVisualDateGlyphRecognizer.recognize(light, 96, 7).size)
    assertEquals(1, TicketVisualDateGlyphRecognizer.recognize(dark, 96, 7).size)
  }

  @Test
  fun antialiasedGrayThinDateRangeIsRecognizedWithoutGuessing() {
    val pixels = render("2408202622092026", brightGlyph = false, glyphs = thinTemplates)
    pixels.indices.forEach { index ->
      if (pixels[index] == 0xff101010.toInt()) pixels[index] = 0xffa0a0a0.toInt()
    }

    assertEquals(1, TicketVisualDateGlyphRecognizer.recognize(pixels, 96, 7).size)
  }

  @Test
  fun undersampledFivePixelThinDatesFailClosedInsteadOfBeingGuessed() {
    val source = render("2408202622092026", brightGlyph = false, glyphs = thinTemplates)
    val width = 72
    val height = 5
    val reduced = IntArray(width * height) { index ->
      val x = index % width
      val y = index / width
      source[(y * 7 / height) * 96 + x * 96 / width]
    }

    assertTrue(TicketVisualDateGlyphRecognizer.recognize(reduced, width, height).isEmpty())
  }

  @Test
  fun ambiguousCorruptedThinGlyphFailsClosed() {
    val ambiguous = booleanArrayOf(
      false, true, true, true, false,
      false, false, false, false, true,
      false, false, true, true, false,
      false, false, false, false, true,
      false, false, false, false, true,
      false, false, false, false, true,
      false, true, true, true, false
    )
    assertEquals('?', TicketVisualDateGlyphRecognizer.recognizeGlyph(ambiguous, 5, 7))
  }

  @Test
  fun opaqueAnchorUsesDurablePrivateSaltAndAtomicReplacement() {
    val source = String(Files.readAllBytes(Paths.get(
      "src/main/java/lv/jolkins/pixelorchestrator/app/ticket/TicketVisualDateGlyphRecognizer.java"
    )))
    assertTrue(source.contains("/data/local/pixel-stack/state/ticket-visual-anchor-salt.bin"))
    assertTrue(source.contains("existing.length == 32"))
    assertTrue(source.contains("MessageDigest.getInstance(\"SHA-256\")"))
    assertTrue(source.contains("StandardCopyOption.ATOMIC_MOVE"))
    assertTrue(source.contains("PosixFilePermissions.fromString(\"rw-------\")"))
  }

  private fun render(
    value: String,
    brightGlyph: Boolean,
    glyphs: Map<Char, List<String>> = templates
  ): IntArray {
    val background = if (brightGlyph) 0xff101010.toInt() else 0xfff8f8f8.toInt()
    val pixels = IntArray(96 * 7) { background }
    renderInto(pixels, 96, value, 0, brightGlyph, glyphs)
    return pixels
  }

  private fun renderInto(
    pixels: IntArray,
    width: Int,
    value: String,
    top: Int,
    brightGlyph: Boolean,
    glyphs: Map<Char, List<String>> = templates
  ) {
    val foreground = if (brightGlyph) 0xfff8f8f8.toInt() else 0xff101010.toInt()
    value.forEachIndexed { index, character ->
      val rows = glyphs.getValue(character)
      rows.forEachIndexed { y, row ->
        row.forEachIndexed { x, bit ->
          if (bit == '#') pixels[(top + y) * width + index * 6 + x] = foreground
        }
      }
    }
  }

  private val templates = mapOf(
    '0' to listOf(".###.", "##.##", "##.##", "##.##", "##.##", "##.##", ".###."),
    '1' to listOf("..##.", ".###.", "..##.", "..##.", "..##.", "..##.", ".####"),
    '2' to listOf(".###.", "##.##", "...##", "..##.", ".##..", "##...", "#####"),
    '3' to listOf("####.", "...##", "...##", ".###.", "...##", "...##", "####."),
    '4' to listOf("...##", "..###", ".#.##", "##.##", "#####", "...##", "...##"),
    '5' to listOf("#####", "##...", "##...", "####.", "...##", "...##", "####."),
    '6' to listOf(".###.", "##...", "##...", "####.", "##.##", "##.##", ".###."),
    '7' to listOf("#####", "...##", "..##.", "..##.", ".##..", ".##..", ".##.."),
    '8' to listOf(".###.", "##.##", "##.##", ".###.", "##.##", "##.##", ".###."),
    '9' to listOf(".###.", "##.##", "##.##", ".####", "...##", "...##", ".###.")
  )

  private val thinTemplates = mapOf(
    '0' to listOf(".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."),
    '1' to listOf("..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."),
    '2' to listOf(".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"),
    '3' to listOf("####.", "....#", "....#", ".###.", "....#", "....#", "####."),
    '4' to listOf("...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."),
    '5' to listOf("#####", "#....", "#....", "####.", "....#", "....#", "####."),
    '6' to listOf(".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."),
    '7' to listOf("#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."),
    '8' to listOf(".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."),
    '9' to listOf(".###.", "#...#", "#...#", ".####", "....#", "....#", ".###.")
  )
}
