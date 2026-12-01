package lv.jolkins.pixelorchestrator.app.ticket;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.media.Image;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.IntBuffer;

/** Samples regions of an already acquired picture using two lazily sized GPU targets. */
final class TicketGpuFrameReadback implements AutoCloseable {
  static final int VISIBILITY_WIDTH = 12, VISIBILITY_HEIGHT = 20;

  static final class Views {
    final int[] probe, visibility;
    final long drawUs, waitUs, copyUs;

    Views(int[] probe, int[] visibility, long drawUs, long waitUs, long copyUs) {
      this.probe = probe;
      this.visibility = visibility;
      this.drawUs = drawUs;
      this.waitUs = waitUs;
      this.copyUs = copyUs;
    }
  }

  private final Rect crop;
  private final Paint filtered = new Paint();
  private final Paint nearest = new Paint();
  private TicketGpuFrameTarget primary, detail;
  private int failures;

  TicketGpuFrameReadback(Rect sourceCrop) {
    crop = new Rect(sourceCrop);
    filtered.setFilterBitmap(true);
    filtered.setDither(false);
    nearest.setFilterBitmap(false);
    nearest.setDither(false);
  }

  Views read(Bitmap source, Rect region, int width, int height, boolean filter,
      boolean primaryRead, boolean visibility, boolean nativePixels) {
    if (failures >= 3 || source.getConfig() != Bitmap.Config.HARDWARE) return null;
    if (!crop.contains(region) || width <= 0 || height <= 0 || region.left < 0 || region.top < 0 ||
        region.right > source.getWidth() || region.bottom > source.getHeight()) {
      throw new IllegalArgumentException("region outside picture");
    }
    // Exact native reads use Bitmap.getPixels' sRGB, unpremultiplied contract.
    if (nativePixels && (source.getColorSpace() == null || !source.getColorSpace().isSrgb())) return null;
    int targetHeight = height + (primaryRead ? VISIBILITY_HEIGHT : 0);
    try {
      TicketGpuFrameTarget target = primaryRead ? primary : detail;
      if (target == null || !target.fits(width, targetHeight)) {
        closeQuietly(target);
        if (primaryRead) primary = null; else detail = null;
        target = new TicketGpuFrameTarget(width, targetHeight);
        if (primaryRead) primary = target; else detail = target;
      }
      return readTiles(target, source, region, width, height, filter, visibility, nativePixels);
    } catch (SecurityException denied) {
      throw denied;
    } catch (RuntimeException failure) {
      // Retire the queue on any failure so its late image cannot satisfy the next request.
      close();
      if (++failures == 1) System.err.println("READBACK result=software reason=gpu_unavailable");
      return null;
    }
  }

  private Views readTiles(TicketGpuFrameTarget target, Bitmap source, Rect region, int width, int height,
      boolean filter, boolean visibility, boolean nativePixels) {
    target.drainQueuedImages();
    long start = System.nanoTime();
    Canvas canvas = target.surface.lockHardwareCanvas();
    try {
      canvas.clipRect(0, 0, width, height + (visibility ? VISIBILITY_HEIGHT : 0));
      canvas.drawColor(nativePixels ? Color.TRANSPARENT : Color.BLACK, PorterDuff.Mode.SRC);
      canvas.drawBitmap(source, region, new Rect(0, 0, width, height), filter ? filtered : nearest);
      if (visibility) {
        canvas.drawBitmap(source, crop, new Rect(0, height, VISIBILITY_WIDTH, height + VISIBILITY_HEIGHT), nearest);
      }
    } finally {
      target.surface.unlockCanvasAndPost(canvas);
    }
    long posted = System.nanoTime();
    try (Image image = target.acquire()) {
      long acquired = System.nanoTime();
      Image.Plane plane = target.rgbaPlane(image);
      int row = plane.getRowStride();
      ByteBuffer buffer = plane.getBuffer().order(ByteOrder.LITTLE_ENDIAN);
      IntBuffer words = buffer.asIntBuffer();
      int[] pixels = TicketGpuTileLayout.readArgb(words, row / 4, 0, width, height);
      if (nativePixels && source.hasAlpha()) {
        for (int pixel : pixels) if ((pixel >>> 24) != 255) return null;
      }
      int[] visibilityPixels = visibility
        ? TicketGpuTileLayout.readArgb(words, row / 4, height, VISIBILITY_WIDTH, VISIBILITY_HEIGHT) : null;
      return new Views(pixels, visibilityPixels, (posted - start) / 1000L, (acquired - posted) / 1000L,
        (System.nanoTime() - acquired) / 1000L);
    }
  }

  @Override public void close() {
    closeQuietly(primary);
    closeQuietly(detail);
    primary = null;
    detail = null;
  }

  private static void closeQuietly(TicketGpuFrameTarget target) {
    if (target == null) return;
    try { target.close(); } catch (RuntimeException ignored) { /* Optional recognition target. */ }
  }
}
