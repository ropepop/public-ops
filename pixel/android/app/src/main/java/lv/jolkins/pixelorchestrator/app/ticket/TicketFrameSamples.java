package lv.jolkins.pixelorchestrator.app.ticket;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Rect;
import android.os.Debug;
import java.util.function.Supplier;

/** All recognition inputs for one immutable picture. The encoder owns its own reference. */
final class TicketFrameSamples {
  enum Probe {
    TICKET(TicketVisualActionClassifier.PROBE_WIDTH, TicketVisualActionClassifier.PROBE_HEIGHT, true),
    POPUP(TicketControlCodeVisualClassifier.SUBMIT_SAMPLE_WIDTH, TicketControlCodeVisualClassifier.SUBMIT_SAMPLE_HEIGHT, false),
    COMPACT(TicketControlCodeVisualClassifier.SAMPLE_WIDTH, TicketControlCodeVisualClassifier.SAMPLE_HEIGHT, false);

    final int width, height;
    final boolean filter;
    Probe(int width, int height, boolean filter) {
      this.width = width;
      this.height = height;
      this.filter = filter;
    }
  }

  final Rect crop;
  private final Bitmap source;
  private final Supplier<Bitmap> readable;
  private final TicketGpuFrameReadback gpu;
  private final Probe probe;
  private final boolean checkVisibility;
  private int[] primary, visibility;
  long normalizeUs, normalizeCpuUs, drawUs, waitUs, copyUs;

  TicketFrameSamples(Bitmap source, Supplier<Bitmap> readable, Rect crop, TicketGpuFrameReadback gpu,
      Probe probe, boolean checkVisibility) {
    this.source = source;
    this.readable = readable;
    this.crop = crop;
    this.gpu = gpu;
    this.probe = probe;
    this.checkVisibility = checkVisibility;
  }

  int[] probe() {
    if (primary == null) primary = read(crop, probe.width, probe.height, probe.filter, true, false);
    return primary;
  }

  boolean looksVisible() {
    if (!checkVisibility) throw new IllegalStateException("visibility was not requested");
    probe();
    return TicketCaptureVisibilityClassifier.looksVisible(visibility);
  }

  int[] sample(Rect region, int width, int height, boolean filter) {
    return read(region, width, height, filter, false, false);
  }

  int[] nativePixels(Rect region) {
    return read(region, region.width(), region.height(), false, false, true);
  }

  private int[] read(Rect region, int width, int height, boolean filter, boolean primaryRead, boolean exactNative) {
    long start = System.nanoTime(), cpu = Debug.threadCpuTimeNanos();
    try {
      boolean withVisibility = primaryRead && checkVisibility;
      TicketGpuFrameReadback.Views views = gpu.read(source, region, width, height, filter, primaryRead, withVisibility, exactNative);
      if (views != null) {
        if (withVisibility) visibility = views.visibility;
        drawUs += views.drawUs;
        waitUs += views.waitUs;
        copyUs += views.copyUs;
        return views.probe;
      }
      Bitmap bitmap = readable.get();
      if (withVisibility) {
        visibility = softwarePixels(bitmap, crop, TicketGpuFrameReadback.VISIBILITY_WIDTH,
          TicketGpuFrameReadback.VISIBILITY_HEIGHT, false);
      }
      if (!exactNative) return softwarePixels(bitmap, region, width, height, filter);
      int[] pixels = new int[width * height];
      bitmap.getPixels(pixels, 0, width, region.left, region.top, width, height);
      return pixels;
    } finally {
      normalizeUs += (System.nanoTime() - start) / 1000L;
      normalizeCpuUs += (Debug.threadCpuTimeNanos() - cpu) / 1000L;
    }
  }

  long gpuReadUs() { return drawUs + waitUs + copyUs; }

  static int[] softwarePixels(Bitmap source, Rect region, int width, int height, boolean filter) {
    Bitmap tile = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
    try {
      Paint paint = new Paint();
      paint.setFilterBitmap(filter);
      paint.setDither(false);
      Canvas canvas = new Canvas(tile);
      canvas.drawColor(Color.BLACK);
      canvas.drawBitmap(source, region, new Rect(0, 0, width, height), paint);
      int[] pixels = new int[width * height];
      tile.getPixels(pixels, 0, width, 0, 0, width, height);
      return pixels;
    } finally {
      tile.recycle();
    }
  }
}
