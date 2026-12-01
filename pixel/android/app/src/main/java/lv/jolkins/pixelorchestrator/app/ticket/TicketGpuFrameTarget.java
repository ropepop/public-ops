package lv.jolkins.pixelorchestrator.app.ticket;

import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.hardware.HardwareBuffer;
import android.media.Image;
import android.media.ImageReader;
import android.os.SystemClock;
import android.view.Surface;

/** One reusable GPU destination. Its owning thread posts and consumes one drawing at a time. */
final class TicketGpuFrameTarget implements AutoCloseable {
  final Surface surface;
  private final ImageReader reader;
  private final Rect bounds;

  TicketGpuFrameTarget(int width, int height) {
    this(width, height, HardwareBuffer.USAGE_CPU_READ_OFTEN);
  }

  TicketGpuFrameTarget(int width, int height, long usage) {
    bounds = new Rect(0, 0, width, height);
    reader = ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 2, usage);
    try {
      surface = reader.getSurface();
    } catch (RuntimeException failure) {
      reader.close();
      throw failure;
    }
  }

  boolean fits(int width, int height) {
    return bounds.width() >= width && bounds.height() >= height;
  }

  void drainQueuedImages() {
    Image stale;
    while ((stale = reader.acquireNextImage()) != null) stale.close();
  }

  Image acquire() {
    long deadline = SystemClock.elapsedRealtime() + 300L;
    Image image;
    while ((image = reader.acquireNextImage()) == null) {
      if (SystemClock.elapsedRealtime() >= deadline) throw new IllegalStateException("gpu_image_timeout");
      SystemClock.sleep(1L);
    }
    if (image.getFormat() != PixelFormat.RGBA_8888 || image.getWidth() != bounds.width() ||
        image.getHeight() != bounds.height() || !bounds.equals(image.getCropRect())) {
      image.close();
      throw new IllegalStateException("gpu_reader_layout");
    }
    return image;
  }

  Image.Plane rgbaPlane(Image image) {
    Image.Plane plane = image.getPlanes()[0];
    int stride = plane.getRowStride();
    long visibleRow = 4L * bounds.width();
    if (plane.getPixelStride() != 4 || stride < visibleRow || stride % 4 != 0 ||
        (long) stride * (bounds.height() - 1) + visibleRow > plane.getBuffer().remaining()) {
      throw new IllegalStateException("gpu_reader_stride");
    }
    return plane;
  }

  @Override public void close() {
    try {
      surface.release();
    } finally {
      reader.close();
    }
  }
}
