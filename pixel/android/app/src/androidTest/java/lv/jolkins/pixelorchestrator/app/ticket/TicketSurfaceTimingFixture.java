package lv.jolkins.pixelorchestrator.app.ticket;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.ColorSpace;
import android.graphics.Paint;
import android.graphics.Rect;
import android.hardware.HardwareBuffer;
import android.media.Image;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.os.Process;
import android.os.SystemClock;
import java.util.concurrent.FutureTask;

/** Times only a chart drawn by this test. No device display, network, input or media output. */
final class TicketSurfaceTimingFixture {
  private static final int[] BARS = {
      Color.WHITE, Color.YELLOW, Color.CYAN, Color.GREEN, Color.MAGENTA, Color.RED, Color.BLUE, Color.BLACK
  };

  private static long nowUs() { return SystemClock.elapsedRealtimeNanos() / 1_000L; }

  static void run(boolean softwareDraw, int frames, long intervalMillis) throws Exception {
    int width = 1080, height = 2424;
    TicketSourceCrop bounds = TicketCaptureGeometry.INSTANCE.sourceCrop(width, height);
    Rect crop = new Rect(bounds.getLeft(), bounds.getTop(), bounds.getRight(), bounds.getBottom());
    long start = nowUs();
    long cpuStart = Process.getElapsedCpuTime();
    long lastEncoded = 0;
    long nextFrameAt = 0;
    FutureTask<PreparedEncoder> preparation = new FutureTask<>(PreparedEncoder::new);
    new Thread(preparation, "SyntheticAvcSetup").start();
    try (TicketGpuFrameTarget chart = new TicketGpuFrameTarget(width, height,
             HardwareBuffer.USAGE_GPU_COLOR_OUTPUT | HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE);
         TicketGpuFrameReadback sampler = new TicketGpuFrameReadback(crop)) {
      Paint paint = new Paint();
      for (int frame = 0; frame < frames; frame++) {
        SystemClock.sleep(Math.max(0, nextFrameAt - SystemClock.elapsedRealtime()));
        nextFrameAt = SystemClock.elapsedRealtime() + intervalMillis;
        long begin = nowUs();
        Canvas canvas = softwareDraw ? chart.surface.lockCanvas(null) : chart.surface.lockHardwareCanvas();
        try {
          canvas.drawColor(Color.GREEN);
          for (int bar = 0; bar < BARS.length; bar++) {
            paint.setColor(BARS[(bar + frame) % BARS.length]);
            canvas.drawRect(crop.left + bar * crop.width() / BARS.length, crop.top,
                crop.left + (bar + 1) * crop.width() / BARS.length, crop.bottom, paint);
          }
        } finally {
          chart.surface.unlockCanvasAndPost(canvas);
        }
        try (Image image = chart.acquire(); HardwareBuffer buffer = image.getHardwareBuffer()) {
          Bitmap picture = Bitmap.wrapHardwareBuffer(buffer, ColorSpace.get(ColorSpace.Named.SRGB));
          if (picture == null) throw new AssertionError("missing chart");
          try {
            long captured = nowUs();
            TicketFrameSamples samples = new TicketFrameSamples(picture, () -> {
              throw new AssertionError("full chart software copy");
            }, crop, sampler, TicketFrameSamples.Probe.TICKET, true);
            if (!samples.looksVisible()) throw new AssertionError("chart not visible");
            // The rotating white and black bars prove this is the requested chart.
            // Visibility and recognition already share this GPU sample.
            int[] probe = samples.probe();
            int probeWidth = TicketFrameSamples.Probe.TICKET.width;
            int midRow = TicketFrameSamples.Probe.TICKET.height / 2 * probeWidth;
            int white = (BARS.length - frame % BARS.length) % BARS.length;
            int black = (white + BARS.length - 1) % BARS.length;
            if (probe[midRow + (2 * white + 1) * probeWidth / (2 * BARS.length)] != Color.WHITE ||
                probe[midRow + (2 * black + 1) * probeWidth / (2 * BARS.length)] != Color.BLACK) {
              throw new AssertionError("stale or incorrect chart");
            }
            TicketUserDisplayCaptureMain.VisualProbeClassification result =
                TicketUserDisplayCaptureMain.classifyTicketActionVisualState(samples, false);
            if (!result.sliderBounds.isEmpty() || !result.submitBounds.isEmpty()) {
              throw new AssertionError("actionable control on plain chart");
            }
            long classified = nowUs();
            PreparedEncoder ready = preparation.get();
            long packing = nowUs();
            long submitted = ready.input.submit(picture, crop);
            awaitKeyFrame(ready.encoder, submitted);
            long encoded = nowUs();
            lastEncoded = encoded;
            System.out.println("SURFACE_TIMING frame=" + frame + " display_ready_us=" + (captured - start) +
                " setup_us=" + (ready.readyAt - start) + " codec_create_us=" + ready.createUs +
                " codec_start_us=" + ready.startUs + " input_create_us=" + ready.inputUs +
                " capture_us=" + (captured - begin) + " classify_us=" + (classified - captured) +
                " pack_us=" + (submitted - packing) + " codec_us=" + (encoded - submitted) +
                " frame_us=" + (encoded - begin) + " elapsed_us=" + (encoded - start));
          } finally {
            picture.recycle();
          }
        }
      }
    } finally {
      preparation.get().close();
    }
    System.out.println("SURFACE_SUMMARY frames=" + frames + " elapsed_us=" + (nowUs() - start) +
        " cpu_ms=" + (Process.getElapsedCpuTime() - cpuStart) + " release_us=" + (nowUs() - lastEncoded));
  }

  private static final class PreparedEncoder implements AutoCloseable {
    final MediaCodec encoder;
    final TicketYuvEncoderInput input;
    final long createUs, startUs, inputUs, readyAt;

    PreparedEncoder() throws Exception {
      int width = TicketScreenConfig.USER_DISPLAY_TARGET_WIDTH, height = 2046;
      long begin = nowUs();
      encoder = MediaCodec.createEncoderByType("video/avc");
      long created = nowUs();
      try {
        if (!encoder.getCodecInfo().isHardwareAccelerated()) throw new AssertionError("expected hardware AVC");
        MediaFormat format = MediaFormat.createVideoFormat("video/avc", width, height);
        format.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar);
        format.setInteger(MediaFormat.KEY_BIT_RATE, TicketScreenConfig.USER_DISPLAY_BITRATE);
        format.setInteger(MediaFormat.KEY_FRAME_RATE, TicketScreenConfig.USER_DISPLAY_FPS);
        format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 0);
        format.setInteger(MediaFormat.KEY_PRIORITY, 0);
        format.setInteger(MediaFormat.KEY_LATENCY, 0);
        format.setInteger(MediaFormat.KEY_OPERATING_RATE, 30);
        if (encoder.getCodecInfo().getCapabilitiesForType("video/avc").getEncoderCapabilities()
            .isBitrateModeSupported(MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR)) {
          format.setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR);
        }
        format.setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709);
        format.setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_FULL);
        format.setInteger(MediaFormat.KEY_COLOR_TRANSFER, TicketYuvEncoderInput.CODEC_TRANSFER_SRGB);
        format.setInteger(MediaFormat.KEY_PROFILE, MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline);
        format.setInteger(MediaFormat.KEY_LEVEL, MediaCodecInfo.CodecProfileLevel.AVCLevel4);
        encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
        encoder.start();
        long configured = nowUs();
        input = new TicketYuvEncoderInput(encoder, width, height);
        readyAt = nowUs();
        createUs = created - begin;
        startUs = configured - created;
        inputUs = readyAt - configured;
      } catch (RuntimeException | Error failure) {
        encoder.release();
        throw failure;
      }
    }

    @Override public void close() {
      try { input.close(); } finally { encoder.release(); }
    }
  }

  private static void awaitKeyFrame(MediaCodec codec, long timestamp) {
    MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
    long deadline = nowUs() + 3_000_000L;
    boolean keyFrame = false;
    while (nowUs() < deadline) {
      int index = codec.dequeueOutputBuffer(info, 50_000L);
      if (index < 0) continue;
      try {
        if ((info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0 || info.size == 0) continue;
        if (info.presentationTimeUs != timestamp) throw new AssertionError("unmatched synthetic picture");
        keyFrame |= (info.flags & MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0;
        if ((info.flags & MediaCodec.BUFFER_FLAG_PARTIAL_FRAME) != 0) continue;
        if (!keyFrame) throw new AssertionError("expected an independent synthetic picture");
        return;
      } finally {
        codec.releaseOutputBuffer(index, false);
      }
    }
    throw new AssertionError("timed out waiting for synthetic keyframe");
  }
}
