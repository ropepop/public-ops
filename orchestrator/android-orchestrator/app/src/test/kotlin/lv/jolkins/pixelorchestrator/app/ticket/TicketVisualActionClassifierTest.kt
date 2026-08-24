package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate
import java.time.format.DateTimeFormatter

class TicketVisualActionClassifierTest {
  @Test
  fun unknownAndOrientationDriftFailClosed() {
    val neutral = IntArray(TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT) {
      0xff777777.toInt()
    }
    assertEquals("unknown", TicketVisualActionClassifier.classify(neutral).state)
    assertEquals("unknown", TicketVisualActionClassifier.classify(IntArray(100)).state)
  }

  @Test
  fun routePlanningHomeProvesOnlyTheTicketsTabInBothProbeSizes() {
    listOf(DARK to LIGHT, LIGHT to DARK).forEach { (background, neutral) ->
      val frame = viviHomeFrame(background, neutral)
      val sample = TicketVisualActionClassifier.classify(frame)
      val current = TicketVisualActionClassifier.classifyCurrent(frame)
      val highResolution = TicketVisualActionClassifier.classify(upscaleToProbe(frame))

      for (result in listOf(sample, current, highResolution)) {
        assertEquals("vivi_home", result.state)
        assertTrue(result.ticketsTabBounds != null)
        assertBoundsInSampleSpace(result.ticketsTabBounds!!)
        assertTrue(result.sliderBounds == null)
        assertTrue(result.backBounds == null)
        assertTrue(result.cards.isEmpty())
      }
      assertBoundsNear(sample.ticketsTabBounds!!, highResolution.ticketsTabBounds!!)
      assertTrue(sample.ticketsTabBounds!!.left >= 60)
      assertTrue(sample.ticketsTabBounds!!.right <= 84)
    }
  }

  @Test
  fun ticketSelectedOrIncompleteBottomNavigationCannotMasqueradeAsHome() {
    val ticketSelected = viviHomeFrame(DARK, LIGHT)
    fill(ticketSelected, 8, 258, 38, 283, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(ticketSelected, 50, 260, 74, 280, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(ticketSelected).state)

    val missingSeparator = viviHomeFrame(DARK, LIGHT)
    fill(missingSeparator, 0, 250, 192, 261, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(missingSeparator).state)

    val missingTicketGlyph = viviHomeFrame(DARK, LIGHT)
    fill(missingTicketGlyph, 46, 258, 82, 283, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(missingTicketGlyph).state)
  }

  @Test
  fun emptySingleUseTicketsShellProvesOnlyTheTimeTabInBothThemesAndProbeSizes() {
    listOf(
      Triple(DARK, LIGHT, MID),
      Triple(LIGHT, DARK, MID)
    ).forEach { (background, foreground, muted) ->
      val frame = emptySingleUseTicketsFrame(background, foreground, muted)
      val sample = TicketVisualActionClassifier.classify(frame)
      val current = TicketVisualActionClassifier.classifyCurrent(frame)
      val highResolution = TicketVisualActionClassifier.classify(upscaleToProbe(frame))

      for ((source, result) in listOf(
        "sample" to sample,
        "current" to current,
        "probe" to highResolution
      )) {
        assertEquals("background=$background source=$source", "tickets_single_use_empty", result.state)
        assertTrue(result.timeTicketsTabBounds != null)
        assertBoundsInSampleSpace(result.timeTicketsTabBounds!!)
        assertTrue(result.ticketsTabBounds == null)
        assertTrue(result.sliderBounds == null)
        assertTrue(result.backBounds == null)
        assertTrue(result.cards.isEmpty())
      }
      assertBoundsNear(sample.timeTicketsTabBounds!!, highResolution.timeTicketsTabBounds!!)

      val target = sample.timeTicketsTabBounds!!
      val mapped = TicketCaptureGeometry.mapProbeBoundsToDevice(
        TicketVisualProbeBounds(target.left, target.top, target.right, target.bottom),
        TicketVisualActionClassifier.SAMPLE_WIDTH,
        TicketVisualActionClassifier.SAMPLE_HEIGHT,
        1080,
        2424
      )
      val centerX = (mapped.left + mapped.right) / 2
      val centerY = (mapped.top + mapped.bottom) / 2
      assertTrue(centerX in 540..1017)
      assertTrue(centerY in 349..475)
    }
  }

  @Test
  fun selectedTimeTabWrongBottomSelectionAndNonemptyOrRedesignedShellFailClosed() {
    val timeSelected = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(timeSelected, 5, 33, 187, 41, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(timeSelected, 96, 36, 181, 38, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(timeSelected).state)

    val shiftedUnderline = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(shiftedUnderline, 5, 33, 100, 41, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(shiftedUnderline, 25, 36, 90, 38, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(shiftedUnderline).state)

    val ticketsUnselected = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(ticketsUnselected, 8, 262, 84, 280, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(ticketsUnselected, 18, 265, 31, 274, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(ticketsUnselected, 64, 266, 80, 274, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(ticketsUnselected, 65, 267, 79, 273, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(ticketsUnselected).state)

    val oversizedTicketSelection = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(oversizedTicketSelection, 46, 262, 84, 280, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(oversizedTicketSelection).state)

    val noLongerEmpty = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(noLongerEmpty, 20, 90, 172, 104, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(noLongerEmpty).state)

    val missingEmptySilhouette = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(missingEmptySilhouette, 24, 125, 170, 170, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(missingEmptySilhouette).state)

    val missingTimeLabel = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(missingTimeLabel, 100, 18, 184, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(missingTimeLabel).state)

    val missingNavigationSeparator = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(missingNavigationSeparator, 0, 255, 192, 263, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(missingNavigationSeparator).state)

    val redesignedOverlay = emptySingleUseTicketsFrame(DARK, LIGHT, MID)
    fill(redesignedOverlay, 24, 125, 170, 170, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classifyCurrent(redesignedOverlay).state)
  }

  @Test
  fun unreadableYellowCardNeverBecomesAnonymousLatestTicket() {
    val pixels = IntArray(TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT) {
      0xfff5f5f5.toInt()
    }
    for (y in 145 until 158) {
      for (x in 12 until TicketVisualActionClassifier.SAMPLE_WIDTH - 12) {
        pixels[y * TicketVisualActionClassifier.SAMPLE_WIDTH + x] = 0xffe4a21c.toInt()
      }
    }
    assertTrue(TicketVisualActionClassifier.classify(pixels).cards.isEmpty())
  }

  @Test
  fun classifierAndGlyphLoopStayInsideProbeBudget() {
    val today = LocalDate.now()
    val highResolution = upscaleToProbe(
      listFrame(
        listOf(
          Triple(today.minusDays(2), today.minusDays(1), 60),
          Triple(today, today.plusDays(1), 135),
          Triple(today.plusDays(1), today.plusDays(2), 215)
        ),
        registrationCenters = setOf(60, 135, 215)
      )
    )
    repeat(3) { TicketVisualActionClassifier.classify(highResolution) }
    val highResolutionSamples = LongArray(20) {
      val started = System.nanoTime()
      TicketVisualActionClassifier.classify(highResolution)
      (System.nanoTime() - started) / 1_000_000L
    }
    assertTrue(
      "high-resolution visual probe p95 was ${highResolutionSamples.sorted()[18]}ms",
      highResolutionSamples.sorted()[18] < 250L
    )
  }

  @Test
  fun highResolutionListPreservesSelectionAndSampleSpaceGeometry() {
    val today = LocalDate.now()
    val sampleFrame = listFrame(
      listOf(
        Triple(today, today.plusDays(1), 100),
        Triple(today.plusDays(1), today.plusDays(2), 205)
      ),
      registrationCenters = setOf(100, 205)
    )

    val sample = TicketVisualActionClassifier.classify(sampleFrame)
    val highResolution = TicketVisualActionClassifier.classify(upscaleToProbe(sampleFrame))

    assertEquals("ticket_list", highResolution.state)
    assertEquals(sample.cards.size, highResolution.cards.size)
    assertEquals(1, highResolution.cards.count { it.latest })
    assertEquals(sample.cards.single { it.latest }.anchor, highResolution.cards.single { it.latest }.anchor)
    sample.cards.zip(highResolution.cards).forEach { (expected, actual) ->
      assertEquals(expected.anchor, actual.anchor)
      assertEquals(expected.latest, actual.latest)
      assertBoundsNear(expected.bounds, actual.bounds)
      assertBoundsInSampleSpace(actual.bounds)
      assertBoundsNear(expected.registrationBounds!!, actual.registrationBounds!!)
      assertBoundsInSampleSpace(actual.registrationBounds)
    }
  }

  @Test
  fun highResolutionUnactivatedDetailKeepsDatesOutOfIdentityAndPreservesGeometry() {
    val low = rawTicketFrame()
    fill(low, 4, 43, 44, 47, YELLOW)
    fill(low, 8, 43, 12, 47, DARK)
    val sampleFrame = scale(low)
    fill(sampleFrame, 0, 196, 192, 288, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    renderDateRange(sampleFrame, LocalDate.now(), LocalDate.now().plusDays(1), 220)
    drawDetailClose(sampleFrame)

    val sample = TicketVisualActionClassifier.classify(sampleFrame)
    val highResolution = TicketVisualActionClassifier.classify(upscaleToProbe(sampleFrame))

    assertEquals("unactivated_detail", highResolution.state)
    assertTrue(highResolution.currentAnchor.matches(Regex("d_[0-9a-f]{28}")))
    assertEquals(sample.currentAnchor, highResolution.currentAnchor)
    assertBoundsNear(sample.sliderBounds!!, highResolution.sliderBounds!!)
    assertBoundsInSampleSpace(highResolution.sliderBounds)
    assertBoundsNear(sample.backBounds!!, highResolution.backBounds!!)
    assertBoundsInSampleSpace(highResolution.backBounds)
    sample.controlCodeBounds?.let { expected ->
      assertBoundsNear(expected, highResolution.controlCodeBounds!!)
      assertBoundsInSampleSpace(highResolution.controlCodeBounds)
    }
  }

  @Test
  fun rotatingTicketCodeDoesNotReplaceTheStaticDetailIdentity() {
    val original = unactivatedDetailFrame()
    drawDetailClose(original)
    val originalAnchor = TicketVisualActionClassifier.classify(original).currentAnchor
    val rotatedCode = original.copyOf()
    fill(
      rotatedCode,
      32,
      56,
      160,
      136,
      RED,
      TicketVisualActionClassifier.SAMPLE_WIDTH
    )
    val changedMetadata = original.copyOf()
    fill(
      changedMetadata,
      40,
      144,
      72,
      160,
      DARK,
      TicketVisualActionClassifier.SAMPLE_WIDTH
    )

    assertTrue(originalAnchor.matches(Regex("d_[0-9a-f]{28}")))
    assertEquals(originalAnchor, TicketVisualActionClassifier.classify(rotatedCode).currentAnchor)
    assertFalse(originalAnchor == TicketVisualActionClassifier.classify(changedMetadata).currentAnchor)
  }

  @Test
  fun currentViviWordmarkProvidesControlCodeGeometryInBothHeaderThemes() {
    listOf(
      DARK to LIGHT,
      LIGHT to DARK
    ).forEach { (header, logo) ->
      val frame = unactivatedDetailFrame()
      fill(frame, 4, 2, 96, 34, header, TicketVisualActionClassifier.SAMPLE_WIDTH)
      drawViviWordmark(frame, logo)
      // The current route strip can leave a neutral two-pixel separator at the bottom of the
      // bounded header probe. It must not stretch or suppress the wordmark geometry.
      fill(frame, 16, 20, 96, 22, logo, TicketVisualActionClassifier.SAMPLE_WIDTH)
      drawDetailClose(frame, if (header == DARK) LIGHT else DARK)

      val sample = TicketVisualActionClassifier.classify(frame)
      val highResolution = TicketVisualActionClassifier.classify(upscaleToProbe(frame))

      assertEquals("unactivated_detail", sample.state)
      assertTrue(sample.controlCodeBounds != null)
      assertBoundsInSampleSpace(sample.controlCodeBounds!!)
      assertBoundsNear(sample.controlCodeBounds!!, highResolution.controlCodeBounds!!)
      assertTrue(sample.controlCodeBounds!!.right <= TicketVisualActionClassifier.SAMPLE_WIDTH / 2)
      assertTrue(sample.controlCodeBounds!!.bottom <= 34)
    }
  }

  @Test
  fun arbitraryTopLeftHeaderInkCannotAuthorizeControlCodeTap() {
    val solid = unactivatedDetailFrame()
    fill(solid, 4, 2, 96, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(solid, 12, 7, 58, 20, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertTrue(TicketVisualActionClassifier.classify(solid).controlCodeBounds == null)

    val singleIcon = unactivatedDetailFrame()
    fill(singleIcon, 4, 2, 96, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(singleIcon, 14, 8, 25, 19, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(singleIcon, 16, 20, 96, 22, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertTrue(TicketVisualActionClassifier.classify(singleIcon).controlCodeBounds == null)
  }

  @Test
  fun detailFixturesSeparateActivatedUnactivatedAndBlockedStates() {
    val activated = scale(rawTicketFrame())
    fill(activated, 0, 164, 192, 288, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    renderDateRange(activated, LocalDate.now(), LocalDate.now().plusDays(1), 205)
    assertEquals(1, TicketVisualDateGlyphRecognizer.recognize(activated, 192, 288).size)
    val activatedResult = TicketVisualActionClassifier.classify(activated)
    assertEquals("activated_detail", activatedResult.state)
    assertTrue(activatedResult.currentAnchor.matches(Regex("d_[0-9a-f]{28}")))

    val unactivatedLow = rawTicketFrame()
    fill(unactivatedLow, 4, 43, 44, 47, YELLOW)
    fill(unactivatedLow, 8, 43, 12, 47, DARK)
    val unactivatedPixels = scale(unactivatedLow)
    fill(unactivatedPixels, 0, 196, 192, 288, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    renderDateRange(unactivatedPixels, LocalDate.now(), LocalDate.now().plusDays(1), 220)
    val unactivated = TicketVisualActionClassifier.classify(unactivatedPixels)
    assertEquals("unactivated_detail", unactivated.state)
    assertTrue(unactivated.sliderBounds != null)
    assertTrue(unactivated.currentAnchor.matches(Regex("d_[0-9a-f]{28}")))

    val redesignedLow = rawTicketFrame()
    fill(redesignedLow, 7, 36, 41, 40, MID)
    fill(redesignedLow, 4, 43, 44, 47, YELLOW)
    fill(redesignedLow, 8, 43, 12, 47, DARK)
    val redesigned = scale(redesignedLow)
    drawDetailClose(redesigned)
    assertFalse(
      TicketControlCodeVisualClassifier.classify(redesignedLow) ==
        TicketControlCodeVisualClassifier.RAW_TICKET
    )
    val redesignedResult = TicketVisualActionClassifier.classify(redesigned)
    assertEquals("unactivated_detail", redesignedResult.state)
    assertTrue(redesignedResult.sliderBounds != null)
    assertTrue(redesignedResult.backBounds != null)
    assertEquals(160, redesignedResult.backBounds!!.left)
    assertEquals(0, redesignedResult.backBounds!!.top)
    assertEquals(188, redesignedResult.backBounds!!.right)
    assertEquals(24, redesignedResult.backBounds!!.bottom)

    val currentThumbBeforeTrackLow = rawTicketFrame()
    fill(currentThumbBeforeTrackLow, 11, 46, 44, 52, YELLOW)
    fill(currentThumbBeforeTrackLow, 4, 46, 11, 52, DARK)
    val currentThumbBeforeTrack = TicketVisualActionClassifier.classify(scale(currentThumbBeforeTrackLow))
    assertEquals("unactivated_detail", currentThumbBeforeTrack.state)
    assertTrue(currentThumbBeforeTrack.sliderBounds != null)
    assertTrue(currentThumbBeforeTrack.sliderBounds!!.left <= 16)

    val refreshingDetailLow = IntArray(48 * 72) { MID }
    fill(refreshingDetailLow, 0, 0, 48, 6, DARK)
    fill(refreshingDetailLow, 1, 6, 47, 13, RED)
    fill(refreshingDetailLow, 11, 46, 44, 52, YELLOW)
    fill(refreshingDetailLow, 4, 46, 11, 52, DARK)
    val refreshingDetail = TicketVisualActionClassifier.classify(scale(refreshingDetailLow))
    assertEquals("unknown", refreshingDetail.state)
    assertTrue(refreshingDetail.sliderBounds == null)

    val blockedLow = rawTicketFrame()
    fill(blockedLow, 8, 30, 40, 45, LIGHT)
    fill(blockedLow, 13, 39, 36, 40, DARK)
    fill(blockedLow, 31, 39, 42, 44, ORANGE)
    assertEquals("blocked", TicketVisualActionClassifier.classify(scale(blockedLow)).state)

    val oldGeneratedResult = rawTicketFrame()
    fill(oldGeneratedResult, 7, 36, 41, 40, DARK)
    fill(oldGeneratedResult, 36, 37, 40, 39, LIGHT)
    assertTrue(TicketControlCodeVisualClassifier.generatedResultCloseBounds(oldGeneratedResult).isNotBlank())
    assertEquals("blocked", TicketVisualActionClassifier.classify(scale(oldGeneratedResult)).state)
  }

  @Test
  fun detailCloseDetectorSupportsLightAndDarkHeadersAndCentersTheSafeTap() {
    val darkHeader = unactivatedDetailFrame()
    fill(darkHeader, 144, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    drawDetailClose(darkHeader, LIGHT)
    val darkHeaderResult = TicketVisualActionClassifier.classify(darkHeader)

    assertEquals("unactivated_detail", darkHeaderResult.state)
    assertEquals(174, (darkHeaderResult.backBounds!!.left + darkHeaderResult.backBounds!!.right) / 2)
    assertEquals(12, (darkHeaderResult.backBounds!!.top + darkHeaderResult.backBounds!!.bottom) / 2)

    val lightHeader = unactivatedDetailFrame()
    fill(lightHeader, 144, 2, 190, 34, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    drawDetailClose(lightHeader, DARK)
    val lightHeaderResult = TicketVisualActionClassifier.classify(lightHeader)

    assertEquals("unactivated_detail", lightHeaderResult.state)
    assertEquals(174, (lightHeaderResult.backBounds!!.left + lightHeaderResult.backBounds!!.right) / 2)
    assertEquals(12, (lightHeaderResult.backBounds!!.top + lightHeaderResult.backBounds!!.bottom) / 2)
    assertBoundsNear(
      lightHeaderResult.backBounds!!,
      TicketVisualActionClassifier.classify(upscaleToProbe(lightHeader)).backBounds!!
    )

    val shifted = unactivatedDetailFrame()
    fill(shifted, 144, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    drawDetailClose(shifted, LIGHT, 166, 16)
    val shiftedBounds = TicketVisualActionClassifier.classify(shifted).backBounds!!
    assertEquals(166, (shiftedBounds.left + shiftedBounds.right) / 2)
    assertEquals(16, (shiftedBounds.top + shiftedBounds.bottom) / 2)
  }

  @Test
  fun detailCloseDetectorFailsClosedForNonXAndAmbiguousHeaderControls() {
    val solidControl = unactivatedDetailFrame()
    fill(solidControl, 144, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(solidControl, 169, 7, 180, 18, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertTrue(TicketVisualActionClassifier.classify(solidControl).backBounds == null)

    val singleSlash = unactivatedDetailFrame()
    fill(singleSlash, 144, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    for (offset in -5..5) {
      singleSlash[(12 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + 174 + offset] = LIGHT
    }
    assertTrue(TicketVisualActionClassifier.classify(singleSlash).backBounds == null)

    val ambiguous = unactivatedDetailFrame()
    fill(ambiguous, 144, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    drawDetailClose(ambiguous, LIGHT, 160, 12)
    drawDetailClose(ambiguous, LIGHT, 178, 12)
    assertTrue(TicketVisualActionClassifier.classify(ambiguous).backBounds == null)
  }

  @Test
  fun detailCloseDetectorAcceptsCurrentLowContrastAntialiasing() {
    val pixels = unactivatedDetailFrame()
    val header = rgb(54, 55, 56)
    val close = rgb(86, 87, 88)
    fill(pixels, 144, 2, 190, 34, header, TicketVisualActionClassifier.SAMPLE_WIDTH)
    drawDetailClose(pixels, close, 174, 12)

    val result = TicketVisualActionClassifier.classify(pixels)

    assertEquals("unactivated_detail", result.state)
    assertEquals(174, (result.backBounds!!.left + result.backBounds!!.right) / 2)
    assertEquals(12, (result.backBounds!!.top + result.backBounds!!.bottom) / 2)
  }

  @Test
  fun detailCloseTemplateAcceptsFragmentedAntialiasingButKeepsExactCentre() {
    val pixels = unactivatedDetailFrame()
    fill(pixels, 144, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    for (offset in -6..6 step 2) {
      pixels[(12 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + 174 + offset] = LIGHT
      pixels[(12 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + 174 - offset] = LIGHT
    }

    val bounds = TicketVisualActionClassifier.classify(pixels).backBounds!!

    assertEquals(174, (bounds.left + bounds.right) / 2)
    assertEquals(12, (bounds.top + bounds.bottom) / 2)
  }

  @Test
  fun detailCloseTemplateRejectsNegativeAndBottomEdgeSamplesBeforeIndexing() {
    listOf(
      100 to 5,
      100 to (TicketVisualActionClassifier.SAMPLE_HEIGHT - 6),
      5 to 100,
      (TicketVisualActionClassifier.SAMPLE_WIDTH - 6) to 100
    ).forEach { (centerX, centerY) ->
      val pixels = IntArray(
        TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT
      ) { DARK }
      val radius = 9
      pixels[centerY * TicketVisualActionClassifier.SAMPLE_WIDTH + centerX] = LIGHT
      for (step in 1..radius) {
        listOf(-step to -step, step to -step, -step to step, step to step).forEach { (dx, dy) ->
          val x = (centerX + dx).coerceIn(0, TicketVisualActionClassifier.SAMPLE_WIDTH - 1)
          val y = (centerY + dy).coerceIn(0, TicketVisualActionClassifier.SAMPLE_HEIGHT - 1)
          pixels[y * TicketVisualActionClassifier.SAMPLE_WIDTH + x] = LIGHT
        }
      }

      assertEquals(0, invokeDetailCloseTemplateScore(pixels, centerX, centerY, radius))
    }
  }

  @Test
  fun currentFarRightCompactCloseIsProvedAfterActionProbeScaling() {
    val pixels = unactivatedDetailFrame()
    fill(pixels, 144, 2, 190, 34, rgb(54, 55, 56), TicketVisualActionClassifier.SAMPLE_WIDTH)
    for (offset in -2..2) {
      pixels[(9 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + 166 + offset] = LIGHT
      pixels[(9 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + 166 - offset] = LIGHT
    }

    val bounds = TicketVisualActionClassifier.classify(pixels).backBounds!!

    assertEquals(166, (bounds.left + bounds.right) / 2)
    assertEquals(9, (bounds.top + bounds.bottom) / 2)
  }

  @Test
  fun twoCompactFarRightClosesRemainAmbiguous() {
    val pixels = unactivatedDetailFrame()
    fill(pixels, 144, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    for (centerX in listOf(160, 176)) {
      for (offset in -2..2) {
        pixels[(9 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + centerX + offset] = LIGHT
        pixels[(9 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + centerX - offset] = LIGHT
      }
    }

    assertTrue(TicketVisualActionClassifier.classify(pixels).backBounds == null)
  }

  @Test
  fun unrelatedLeftHeaderInkIsNeverAcceptedAsTheCloseControl() {
    val pixels = unactivatedDetailFrame()
    fill(pixels, 2, 2, 190, 34, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)
    for (offset in -5..5) {
      pixels[(14 + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + 18 + kotlin.math.abs(offset)] = LIGHT
    }
    for (x in 18..29) pixels[14 * TicketVisualActionClassifier.SAMPLE_WIDTH + x] = LIGHT

    assertTrue(TicketVisualActionClassifier.classify(pixels).backBounds == null)

    drawDetailClose(pixels, LIGHT, 174, 12)
    val exactClose = TicketVisualActionClassifier.classify(pixels).backBounds!!
    assertEquals(174, (exactClose.left + exactClose.right) / 2)
  }

  @Test
  fun nativeProbePreservesTheThinCurrentCloseThatNearestSamplingMisses() {
    val probe = upscaleToProbe(unactivatedDetailFrame())
    fill(probe, 288, 4, 380, 68, rgb(54, 55, 56), TicketVisualActionClassifier.PROBE_WIDTH)
    for (offset in -6..6) {
      probe[(18 + offset) * TicketVisualActionClassifier.PROBE_WIDTH + 333 + offset] = LIGHT
      probe[(18 + offset) * TicketVisualActionClassifier.PROBE_WIDTH + 333 - offset] = LIGHT
    }

    val bounds = TicketVisualActionClassifier.classify(probe).backBounds!!

    assertEquals(166, (bounds.left + bounds.right) / 2)
    assertEquals(9, (bounds.top + bounds.bottom) / 2)
  }

  @Test
  fun loginFixtureIsRecognizedButDesignDriftStillFailsClosed() {
    val login = IntArray(TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT) { DARK }
    fill(login, 30, 105, 162, 170, LIGHT, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(login, 35, 185, 157, 205, BLUE, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("login_required", TicketVisualActionClassifier.classify(login).state)

    val drift = login.copyOf()
    fill(drift, 35, 185, 157, 205, MID, TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertEquals("unknown", TicketVisualActionClassifier.classify(drift).state)
  }

  @Test
  fun latestSelectionIgnoresExpiredAndNonRegistrationCardsAcrossMidnight() {
    val today = LocalDate.now()
    val expired = today.minusDays(2) to today.minusDays(1)
    val current = today to today.plusDays(1)
    val upcoming = today.plusDays(1) to today.plusDays(2)
    val frame = listFrame(
      listOf(
        Triple(expired.first, expired.second, 60),
        Triple(current.first, current.second, 135),
        Triple(upcoming.first, upcoming.second, 215)
      ),
      registrationCenters = setOf(60, 135, 215)
    )
    val result = TicketVisualActionClassifier.classify(frame)
    assertEquals("ticket_list", result.state)
    assertEquals(3, result.cards.size)
    assertEquals(1, result.cards.count { it.latest })
    assertTrue(result.cards.single { it.latest }.bounds.top > 150)

    val newerWithoutRegistration = listFrame(
      listOf(
        Triple(current.first, current.second, 100),
        Triple(upcoming.first, upcoming.second, 205)
      ),
      registrationCenters = setOf(100)
    )
    val eligible = TicketVisualActionClassifier.classify(newerWithoutRegistration)
    assertEquals(1, eligible.cards.count { it.latest })
    assertTrue(eligible.cards.single { it.latest }.registrationBounds != null)
    assertTrue(eligible.cards.single { it.latest }.bounds.top < 100)
  }

  @Test
  fun currentOnlyProofRecognizesListLayoutWithoutResolvingDatesOrCards() {
    val today = LocalDate.now()
    val frame = listFrame(
      listOf(
        Triple(today, today.plusDays(1), 100),
        Triple(today.plusDays(1), today.plusDays(2), 205)
      ),
      registrationCenters = setOf(100, 205)
    )

    val result = TicketVisualActionClassifier.classifyCurrent(frame)

    assertEquals("ticket_list", result.state)
    assertTrue(result.cards.isEmpty())
    assertTrue(TicketVisualActionClassifier.currentVisualDiagnostic(frame).contains("date_probe_disabled"))
  }

  @Test
  fun currentListChromeWinsBeforeSliderLikeCardGeometry() {
    val frame = unactivatedDetailFrame()
    drawListChrome(frame)
    // Production-shaped list action geometry: a wide orange button with a separate dark marker.
    // It deliberately overlaps the detail slider scan window and retains an Aztec-like card body.
    fill(frame, 12, 148, 180, 168, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(frame, 16, 151, 34, 165, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)

    val current = TicketVisualActionClassifier.classifyCurrent(frame)

    assertEquals("ticket_list", current.state)
    assertTrue(current.sliderBounds == null)
    assertTrue(current.cards.isEmpty())
  }

  @Test
  fun currentProductionRedListHeaderWinsBeforeSliderLikeCardGeometry() {
    val frame = unactivatedDetailFrame()
    drawListChrome(frame, RED)
    fill(frame, 12, 148, 180, 168, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(frame, 16, 151, 34, 165, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)

    val current = TicketVisualActionClassifier.classifyCurrent(frame)

    assertEquals("ticket_list", current.state)
    assertTrue(current.sliderBounds == null)
  }

  @Test
  fun sliderLikeBandWithoutListChromeOrTicketDetailBaseFailsClosed() {
    val frame = IntArray(
      TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT
    ) { LIGHT }
    // Preserve only the broad current colored header plus the misleading list action geometry.
    // With no ticket-code graphic this is not sufficient proof of an unactivated detail.
    fill(frame, 4, 0, 188, 40, RED, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(frame, 12, 148, 180, 168, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(frame, 16, 151, 34, 165, DARK, TicketVisualActionClassifier.SAMPLE_WIDTH)

    val current = TicketVisualActionClassifier.classifyCurrent(frame)

    assertEquals("unknown", current.state)
    assertTrue(current.sliderBounds == null)
  }

  @Test
  fun activatedJourneyMarkerKeepsTheSeparateNextJourneyControlEligible() {
    val today = LocalDate.now()
    val center = 120
    val frame = listFrame(
      listOf(Triple(today, today.plusDays(30), center)),
      registrationCenters = setOf(center)
    )
    // Current ViVi paints a pale registered-status band with a compact orange check marker above
    // the full-width orange control for preparing the next journey on the same monthly card.
    fill(frame, 10, center + 5, 182, center + 17, rgb(230, 245, 245), TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(frame, 160, center + 7, 174, center + 16, ORANGE, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(frame, 12, center + 18, 180, center + 25, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)

    val result = TicketVisualActionClassifier.classify(frame)

    assertEquals("ticket_list", result.state)
    assertEquals(1, result.cards.size)
    assertTrue(result.cards.single().latest)
    assertTrue(result.cards.single().registrationBounds != null)
  }

  @Test
  fun identicalLatestDatesStayAmbiguous() {
    val tomorrow = LocalDate.now().plusDays(1)
    val frame = listFrame(
      listOf(
        Triple(tomorrow, tomorrow.plusDays(1), 85),
        Triple(tomorrow, tomorrow.plusDays(1), 205)
      ),
      registrationCenters = setOf(85, 205)
    )
    val result = TicketVisualActionClassifier.classify(frame)
    assertEquals("ticket_list", result.state)
    assertEquals(2, result.cards.size)
    assertFalse(result.cards.any { it.latest })
  }

  private fun listFrame(
    ranges: List<Triple<LocalDate, LocalDate, Int>>,
    registrationCenters: Set<Int>
  ): IntArray {
    val pixels = IntArray(TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT) { LIGHT }
    drawListChrome(pixels)
    ranges.forEach { (from, until, center) ->
      renderDateRange(pixels, from, until, center - 3)
      if (center in registrationCenters) {
        fill(pixels, 12, center + 18, 180, center + 25, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
      }
    }
    return pixels
  }

  private fun viviHomeFrame(background: Int, neutral: Int): IntArray {
    val pixels = IntArray(
      TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT
    ) { background }
    // Sanitized route-home chrome only: wide Search action, bottom separator, selected Home
    // mark, and the neutral Tickets glyph. It contains no app text, journey, or ticket data.
    fill(pixels, 14, 180, 178, 204, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 0, 255, 192, 257, MID, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 12, 262, 30, 279, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 64, 266, 80, 274, neutral, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 65, 267, 79, 273, background, TicketVisualActionClassifier.SAMPLE_WIDTH)
    return pixels
  }

  private fun emptySingleUseTicketsFrame(
    background: Int,
    foreground: Int,
    muted: Int
  ): IntArray {
    val pixels = IntArray(
      TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT
    ) { background }
    // Sanitized Tickets-shell chrome only. These strokes preserve the current selected-tab,
    // empty-state, and bottom-navigation silhouettes without retaining any app text or ticket data.
    fill(pixels, 20, 25, 87, 27, foreground, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 20, 27, 26, 30, foreground, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 80, 27, 87, 30, foreground, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 118, 26, 150, 28, muted, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 118, 28, 124, 29, muted, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 144, 28, 150, 29, muted, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 11, 36, 96, 38, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)

    fill(pixels, 34, 147, 159, 150, muted, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 34, 144, 40, 155, muted, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 153, 144, 159, 155, muted, TicketVisualActionClassifier.SAMPLE_WIDTH)

    fill(pixels, 0, 260, 192, 262, muted, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 19, 265, 31, 274, foreground, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 21, 267, 29, 274, background, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 64, 266, 80, 274, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 65, 267, 79, 273, background, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 115, 265, 126, 274, foreground, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 163, 266, 177, 268, foreground, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 163, 271, 177, 273, foreground, TicketVisualActionClassifier.SAMPLE_WIDTH)
    return pixels
  }

  private fun drawListChrome(pixels: IntArray, cardHeader: Int = YELLOW) {
    // Sanitized current-layout chrome only: selected-tab underline, separated top card header,
    // and the fixed lower navigation divider. No ticket text, dates, pixels, or identifiers.
    fill(pixels, 62, 36, 126, 38, YELLOW, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 8, 45, 184, 60, cardHeader, TicketVisualActionClassifier.SAMPLE_WIDTH)
    fill(pixels, 0, 260, 192, 262, MID, TicketVisualActionClassifier.SAMPLE_WIDTH)
  }

  private fun renderDateRange(pixels: IntArray, from: LocalDate, until: LocalDate, top: Int) {
    val format = DateTimeFormatter.ofPattern("ddMMyyyy")
    val value = from.format(format) + until.format(format)
    value.forEachIndexed { index, character ->
      templates.getValue(character).forEachIndexed { y, row ->
        row.forEachIndexed { x, bit ->
          if (bit == '#') pixels[(top + y) * TicketVisualActionClassifier.SAMPLE_WIDTH + 30 + index * 6 + x] = DARK
        }
      }
    }
  }

  private fun rawTicketFrame(): IntArray {
    val pixels = IntArray(48 * 72) { MID }
    fill(pixels, 0, 0, 48, 10, DARK, 48)
    fill(pixels, 2, 2, 19, 7, LIGHT, 48)
    fill(pixels, 1, 8, 47, 15, RED, 48)
    for (y in 14 until 34) for (x in 8 until 40) pixels[y * 48 + x] = if ((x + y) % 2 == 0) DARK else LIGHT
    for (y in 36 until 40) for (x in 7 until 41) pixels[y * 48 + x] = if (x % 5 == 0) DARK else LIGHT
    return pixels
  }

  private fun scale(source: IntArray): IntArray = IntArray(
    TicketVisualActionClassifier.SAMPLE_WIDTH * TicketVisualActionClassifier.SAMPLE_HEIGHT
  ) { index ->
    val x = index % TicketVisualActionClassifier.SAMPLE_WIDTH
    val y = index / TicketVisualActionClassifier.SAMPLE_WIDTH
    source[(y / 4) * 48 + x / 4]
  }

  private fun upscaleToProbe(source: IntArray): IntArray = IntArray(
    TicketVisualActionClassifier.PROBE_WIDTH * TicketVisualActionClassifier.PROBE_HEIGHT
  ) { index ->
    val x = index % TicketVisualActionClassifier.PROBE_WIDTH
    val y = index / TicketVisualActionClassifier.PROBE_WIDTH
    source[(y / 2) * TicketVisualActionClassifier.SAMPLE_WIDTH + x / 2]
  }

  private fun assertBoundsNear(
    expected: TicketVisualActionClassifier.Bounds,
    actual: TicketVisualActionClassifier.Bounds,
    tolerance: Int = 1
  ) {
    assertTrue(kotlin.math.abs(expected.left - actual.left) <= tolerance)
    assertTrue(kotlin.math.abs(expected.top - actual.top) <= tolerance)
    assertTrue(kotlin.math.abs(expected.right - actual.right) <= tolerance)
    assertTrue(kotlin.math.abs(expected.bottom - actual.bottom) <= tolerance)
  }

  private fun assertBoundsInSampleSpace(bounds: TicketVisualActionClassifier.Bounds) {
    assertTrue(bounds.left >= 0)
    assertTrue(bounds.top >= 0)
    assertTrue(bounds.right <= TicketVisualActionClassifier.SAMPLE_WIDTH)
    assertTrue(bounds.bottom <= TicketVisualActionClassifier.SAMPLE_HEIGHT)
    assertTrue(bounds.right > bounds.left)
    assertTrue(bounds.bottom > bounds.top)
  }

  private fun unactivatedDetailFrame(): IntArray {
    val low = rawTicketFrame()
    fill(low, 4, 43, 44, 47, YELLOW)
    fill(low, 8, 43, 12, 47, DARK)
    return scale(low)
  }

  private fun drawDetailClose(
    pixels: IntArray,
    color: Int = LIGHT,
    centerX: Int = 174,
    centerY: Int = 12
  ) {
    for (offset in -5..5) {
      pixels[(centerY + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + centerX + offset] = color
      pixels[(centerY + offset) * TicketVisualActionClassifier.SAMPLE_WIDTH + centerX - offset] = color
    }
  }

  private fun drawViviWordmark(pixels: IntArray, color: Int) {
    val top = 7
    val height = 11
    fun drawV(left: Int) {
      for (row in 0 until height) {
        val inset = row / 3
        for (stroke in 0..1) {
          pixels[(top + row) * TicketVisualActionClassifier.SAMPLE_WIDTH + left + inset + stroke] = color
          pixels[(top + row) * TicketVisualActionClassifier.SAMPLE_WIDTH + left + 9 - inset - stroke] = color
        }
      }
    }
    drawV(12)
    fill(pixels, 25, top, 28, top + height, color, TicketVisualActionClassifier.SAMPLE_WIDTH)
    drawV(32)
    fill(pixels, 45, top, 48, top + height, color, TicketVisualActionClassifier.SAMPLE_WIDTH)
  }

  private fun invokeDetailCloseTemplateScore(
    pixels: IntArray,
    centerX: Int,
    centerY: Int,
    radius: Int
  ): Int {
    val method = TicketVisualActionClassifier::class.java.getDeclaredMethod(
      "detailCloseTemplateScore",
      IntArray::class.java,
      Int::class.javaPrimitiveType,
      Int::class.javaPrimitiveType,
      Int::class.javaPrimitiveType,
      Int::class.javaPrimitiveType,
      Int::class.javaPrimitiveType
    )
    method.isAccessible = true
    return method.invoke(null, pixels, 0, centerX, centerY, radius, 1) as Int
  }

  private fun fill(pixels: IntArray, left: Int, top: Int, right: Int, bottom: Int, color: Int, width: Int = 48) {
    for (y in top until bottom) for (x in left until right) pixels[y * width + x] = color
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

  private companion object {
    fun rgb(red: Int, green: Int, blue: Int): Int =
      (0xff shl 24) or (red shl 16) or (green shl 8) or blue
    val DARK = rgb(0, 0, 0)
    val LIGHT = rgb(240, 240, 240)
    val MID = rgb(112, 112, 112)
    val RED = rgb(190, 45, 35)
    val ORANGE = rgb(230, 130, 30)
    val YELLOW = rgb(255, 190, 0)
    val BLUE = rgb(30, 60, 180)
  }
}
