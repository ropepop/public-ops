package lv.jolkins.pixelorchestrator.app.ticket;

import java.nio.IntBuffer;

/** Converts a rectangular, possibly padded RGBA plane to the recognizer's ARGB words. */
final class TicketGpuTileLayout {
  private TicketGpuTileLayout() {}

  static int[] readArgb(IntBuffer words, int stride, int top, int width, int height) {
    int[] output = new int[width * height];
    if (width == stride) {
      words.position(top * stride);
      words.get(output);
    } else {
      for (int y = 0; y < height; y++) {
        words.position((top + y) * stride);
        words.get(output, y * width, width);
      }
    }
    for (int i = 0; i < output.length; i++) {
      int value = output[i];
      output[i] = (value & 0xff00ff00) | ((value & 0xff) << 16) | ((value >>> 16) & 0xff);
    }
    return output;
  }
}
