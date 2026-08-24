package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Test

class TicketStreamSizingTest {
  @Test
  fun rootHardwareStreamRemovesStatusStripAndNativeDisplayEdgePixels() {
    val size = TicketStreamSizing.rootHardwareH264(sourceWidth = 1080, sourceHeight = 2424)

    assertEquals(720, size.width)
    assertEquals(1482, size.height)
    assertEquals(1, size.sourceLeftCrop)
    assertEquals(200, size.sourceTopCrop)
    assertEquals(1, size.sourceRightCrop)
    assertEquals(1, size.sourceBottomCrop)
    assertEquals(1080, size.sourceWidth)
    assertEquals(2424, size.sourceHeight)
    assertEquals(1078, size.sourceVisibleWidth)
    assertEquals(2223, size.sourceVisibleHeight)
    assertEquals(1, size.sourceX(0))
    assertEquals(200, size.sourceY(0))
    assertEquals(1079, size.sourceX(size.width))
    assertEquals(2423, size.sourceY(size.height))
  }

  @Test
  fun croppedStreamStartsBelowSyntheticTopBand() {
    val size = TicketStreamSizing.rootHardwareH264(sourceWidth = 1080, sourceHeight = 2424)
    val syntheticTopBand = 0 until 200

    assertEquals(false, size.sourceY(0) in syntheticTopBand)
    assertEquals(200, size.sourceY(0))
    assertEquals(202, size.sourceY(1))
  }

  @Test
  fun ticketStreamKeepsTheFullVisibleHeightMapping() {
    val size = TicketStreamSizing.rootHardwareH264(sourceWidth = 1080, sourceHeight = 2424)

    assertEquals(1080, size.sourceWidth)
    assertEquals(2223, size.sourceVisibleHeight)
  }

  @Test
  fun saturatedOnePixelOuterRingIsOutsideTheSharedCaptureRectangle() {
    val width = 8
    val height = 210
    val saturated = 0x00ffff00
    val inner = 0x00112233
    val pixels = IntArray(width * height) { inner }
    for (y in 0 until height) {
      pixels[y * width] = saturated
      pixels[y * width + width - 1] = saturated
    }
    for (x in 0 until width) pixels[(height - 1) * width + x] = saturated

    val crop = TicketCaptureGeometry.sourceCrop(width, height)
    val croppedOuterRing = buildList {
      for (y in crop.top until crop.bottom) {
        add(pixels[y * width + crop.left])
        add(pixels[y * width + crop.right - 1])
      }
      for (x in crop.left until crop.right) add(pixels[(crop.bottom - 1) * width + x])
    }

    assertEquals(1, crop.left)
    assertEquals(width - 1, crop.right)
    assertEquals(height - 1, crop.bottom)
    assertEquals(false, croppedOuterRing.contains(saturated))
  }

  @Test
  fun probeGeometryRoundTripsThroughTheFourEdgeCrop() {
    val fullProbe = TicketVisualProbeBounds(0, 0, 192, 288)
    val mapped = TicketCaptureGeometry.mapProbeBoundsToDevice(
      fullProbe,
      probeWidth = 192,
      probeHeight = 288,
      sourceWidth = 1080,
      sourceHeight = 2424
    )
    assertEquals(1, mapped.left)
    assertEquals(200, mapped.top)
    assertEquals(1079, mapped.right)
    assertEquals(2423, mapped.bottom)

    val normalized = TicketCaptureGeometry.normalizeProbeBounds(
      TicketVisualProbeBounds(19, 144, 173, 176),
      probeWidth = 192,
      probeHeight = 288
    )!!
    assertEquals(990, normalized.leftBasisPoints)
    assertEquals(5000, normalized.topBasisPoints)
    assertEquals(9010, normalized.rightBasisPoints)
    assertEquals(6111, normalized.bottomBasisPoints)
  }
}
