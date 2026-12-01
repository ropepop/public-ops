package lv.jolkins.pixelorchestrator.app.ticket

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.media.Image
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class TicketYuvEncoderInstrumentedTest {
  @Test fun freshHardwarePicturesKeepTheirCropColorAndPresentationTimeThroughAvc() {
    val width = 994
    val height = 2046
    val format = MediaFormat.createVideoFormat("video/avc", width, height).apply {
      setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar)
      setInteger(MediaFormat.KEY_BIT_RATE, 8_000_000)
      setInteger(MediaFormat.KEY_FRAME_RATE, 1)
      setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 0)
      setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
      setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_FULL)
      setInteger(MediaFormat.KEY_COLOR_TRANSFER, TicketYuvEncoderInput.CODEC_TRANSFER_SRGB)
    }
    val encoder = MediaCodec.createEncoderByType("video/avc")
    val frames = mutableListOf<ByteArray>()
    val times = mutableListOf<Long>()
    val decoder = MediaCodec.createDecoderByType("video/avc")
    try {
      encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
      encoder.start()
      TicketYuvEncoderInput(encoder, width, height).use { input ->
        input.prepareGraphics()
        // A vivid green surround belongs entirely outside the production crop.
        val crop = Rect(4, 200, 1077, 2421)
        for (color in listOf(Color.RED, Color.BLUE)) {
          val original = Bitmap.createBitmap(1080, 2424, Bitmap.Config.ARGB_8888)
          original.eraseColor(Color.GREEN)
          Canvas(original).drawRect(crop, Paint().apply { this.color = color })
          val gpu = original.copy(Bitmap.Config.HARDWARE, false)!!
          original.recycle()
          try { times += input.submit(gpu, crop) } finally { gpu.recycle() }
          nextPicture(encoder) { index, info ->
            assertEquals(times.last(), info.presentationTimeUs)
            assertTrue(info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0)
            val bytes = encoder.getOutputBuffer(index)!!
            bytes.position(info.offset)
            frames += ByteArray(info.size).also { bytes.get(it) }
          }
        }
        input.endOfStream()
      }

      val output = encoder.outputFormat
      assertEquals(MediaFormat.COLOR_RANGE_FULL, output.getInteger(MediaFormat.KEY_COLOR_RANGE))
      assertEquals(TicketYuvEncoderInput.CODEC_TRANSFER_SRGB, output.getInteger(MediaFormat.KEY_COLOR_TRANSFER))
      output.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
      decoder.configure(output, null, null, 0)
      decoder.start()
      for ((n, frame) in frames.withIndex()) {
        val index = decoder.dequeueInputBuffer(2_000_000)
        assertTrue(index >= 0)
        decoder.getInputBuffer(index)!!.put(frame)
        decoder.queueInputBuffer(index, 0, frame.size, times[n], 0)
      }
      val eos = decoder.dequeueInputBuffer(2_000_000)
      assertTrue(eos >= 0)
      decoder.queueInputBuffer(eos, 0, 0, times.last() + 1, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
      for ((n, expected) in listOf(intArrayOf(14, 118, 255), intArrayOf(66, 255, 92)).withIndex()) {
        nextPicture(decoder) { index, info ->
          assertEquals(times[n], info.presentationTimeUs)
          decoder.getOutputImage(index)!!.use { decoded ->
            assertEquals(Rect(0, 0, width, height), decoded.cropRect)
            for ((x, y) in listOf(0 to 0, width / 2 to height / 2, width - 1 to height - 1)) {
              for (channel in 0..2) {
                val scale = if (channel == 0) 1 else 2
                val plane = decoded.planes[channel]
                val actual = sample(plane, x / scale, y / scale)
                assertTrue("decoded channel $channel at ($x,$y)", abs(actual - expected[channel]) <= 3)
              }
            }
          }
        }
      }
    } finally {
      try { decoder.release() } finally { encoder.release() }
    }
  }

  private fun sample(plane: Image.Plane, x: Int, y: Int) =
    plane.buffer.get(y * plane.rowStride + x * plane.pixelStride).toInt() and 255

  private fun nextPicture(codec: MediaCodec, read: (Int, MediaCodec.BufferInfo) -> Unit) {
    val info = MediaCodec.BufferInfo()
    val deadline = SystemClock.elapsedRealtime() + 3_000
    while (SystemClock.elapsedRealtime() < deadline) {
      val index = codec.dequeueOutputBuffer(info, 50_000)
      if (index < 0) continue
      try {
        if (info.size > 0 && info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
          read(index, info)
          return
        }
      } finally { codec.releaseOutputBuffer(index, false) }
    }
    fail("Hardware codec produced no fresh picture")
  }
}
