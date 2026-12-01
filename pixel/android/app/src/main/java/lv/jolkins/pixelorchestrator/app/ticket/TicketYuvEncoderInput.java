package lv.jolkins.pixelorchestrator.app.ticket;

import android.annotation.TargetApi;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.BlendMode;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.ColorSpace;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.RuntimeShader;
import android.graphics.Shader;
import android.hardware.HardwareBuffer;
import android.media.Image;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.os.SystemClock;
import java.nio.ByteBuffer;

/** Feeds the Pixel hardware AVC encoder its native semi-planar input for each fresh picture. */
@TargetApi(33)
final class TicketYuvEncoderInput implements AutoCloseable {
  // Android's codec TransferSRGB enum. MediaFormat has no public constant for this value.
  static final int CODEC_TRANSFER_SRGB = 2;
  // These coefficients and top-left chroma sampling reproduce the Pixel's original calibrated
  // RGB Surface output, including its channel ordering. A generic BT.709 conversion differs.
  private static final String PACK = """
    uniform shader calibrated;
    uniform int visibleHeight;
    uniform int sliceHeight;

    float3 rgb(int x, int y) {
      return floor(float3(calibrated.eval(float2(x, y) + 0.5).rgb) * 255.0 + 0.5);
    }
    float luma(float3 c) {
      return floor(dot(c, float3(67, 174, 15)) / 256.0);
    }
    float2 chroma(float3 c) {
      return 128.0 + floor(float2(dot(c, float3(128, -118, -10)),
                                  dot(c, float3(-36, -92, 128))) / 256.0);
    }
    half4 main(float2 pos) {
      int x = int(pos.x) * 4;
      int y = int(pos.y);
      if (y < visibleHeight) {
        return half4(luma(rgb(x, y)), luma(rgb(x+1, y)),
                     luma(rgb(x+2, y)), luma(rgb(x+3, y))) / 255.0;
      }
      if (y < sliceHeight) return half4(0);
      int sourceY = (y - sliceHeight) * 2;
      return half4(chroma(rgb(x, sourceY)), chroma(rgb(x+2, sourceY))) / 255.0;
    }
    """;

  private final MediaCodec codec;
  private final int width, stride, packedRows, visibleBytes;
  private final Rect destination;
  private final Paint correction = TicketUserDisplayCaptureMain.hardwareColorCorrectionPaint();
  private final RuntimeShader pack = new RuntimeShader(PACK);
  private final Paint bytes = new Paint();
  private final TicketGpuFrameTarget calibrated, packed;

  TicketYuvEncoderInput(MediaCodec codec, int width, int height) {
    this.codec = codec;
    this.width = width;
    MediaFormat layout = codec.getInputFormat();
    stride = layout.getInteger(MediaFormat.KEY_STRIDE);
    int sliceHeight = layout.getInteger(MediaFormat.KEY_SLICE_HEIGHT);
    if (layout.getInteger(MediaFormat.KEY_COLOR_FORMAT) != MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar ||
        width <= 0 || height <= 0 || ((width | height) & 1) != 0 ||
        stride < width || stride % 4 != 0 || sliceHeight < height) {
      throw new IllegalArgumentException("encoder_input_layout");
    }
    packedRows = Math.addExact(sliceHeight, height / 2);
    Math.multiplyExact(packedRows, stride);
    visibleBytes = Math.toIntExact((long) width * height * 3 / 2);
    destination = new Rect(0, 0, width, height);
    pack.setIntUniform("visibleHeight", height);
    pack.setIntUniform("sliceHeight", sliceHeight);
    bytes.setBlendMode(BlendMode.SRC); // All four RGBA channels carry independent byte values.
    bytes.setShader(pack);
    calibrated = new TicketGpuFrameTarget(width, height,
      HardwareBuffer.USAGE_GPU_COLOR_OUTPUT | HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE);
    try {
      packed = new TicketGpuFrameTarget(stride / 4, packedRows,
        HardwareBuffer.USAGE_GPU_COLOR_OUTPUT | HardwareBuffer.USAGE_CPU_READ_OFTEN);
    } catch (RuntimeException failure) {
      calibrated.close();
      throw failure;
    }
  }

  /** Prepare both real render targets while the encoder is waiting for its first picture. */
  void prepareGraphics() {
    try (Image unused = render(null, null)) {
      // This blank draw belongs only to the GPU queues. It never enters MediaCodec.
    }
  }

  long submit(Bitmap source, Rect crop) {
    try (Image image = render(source, crop)) {
      Image.Plane plane = packed.rgbaPlane(image);
      int index = nextInputBuffer();
      ByteBuffer input = codec.getInputBuffer(index);
      if (input == null) throw new IllegalStateException("encoder_input_buffer_unavailable");
      input.clear();
      copyPackedRows(plane.getBuffer(), plane.getRowStride(), input, stride, packedRows, width);
      long submittedUs = SystemClock.elapsedRealtimeNanos() / 1000L;
      codec.queueInputBuffer(index, 0, visibleBytes, submittedUs, 0);
      return submittedUs;
    }
  }

  private Image render(Bitmap source, Rect crop) {
    Canvas canvas = calibrated.surface.lockHardwareCanvas();
    try {
      canvas.drawColor(Color.BLACK);
      if (source != null) TicketUserDisplayCaptureMain.drawScaledCrop(canvas, source, crop, destination, correction);
    } finally {
      calibrated.surface.unlockCanvasAndPost(canvas);
    }
    // Preserve the platform's crop, color management and 8-bit rounding before packing bytes.
    try (Image rgb = calibrated.acquire(); HardwareBuffer buffer = rgb.getHardwareBuffer()) {
      Bitmap picture = Bitmap.wrapHardwareBuffer(buffer, ColorSpace.get(ColorSpace.Named.SRGB));
      if (picture == null) throw new IllegalStateException("encoder_gpu_picture_unavailable");
      try {
        BitmapShader pixels = new BitmapShader(picture, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
        pixels.setFilterMode(BitmapShader.FILTER_MODE_NEAREST);
        pack.setInputShader("calibrated", pixels);
        Canvas output = packed.surface.lockHardwareCanvas();
        try {
          if (source == null) output.clipRect(0, 0, 1, 1);
          output.drawPaint(bytes);
        } finally {
          packed.surface.unlockCanvasAndPost(output);
        }
        return packed.acquire();
      } finally {
        picture.recycle();
      }
    }
  }

  /** The last codec row ends at its visible width. Other rows include the codec's padding. */
  static void copyPackedRows(ByteBuffer source, int sourceStride, ByteBuffer target, int targetStride,
      int rows, int width) {
    int last = rows - 1;
    long targetBytes = (long) last * targetStride + width;
    long sourceBytes = (long) last * sourceStride + width;
    if (rows <= 0 || width <= 0 || targetStride < width || sourceStride < targetStride ||
        sourceBytes > source.remaining() || targetBytes > target.remaining()) {
      throw new IllegalArgumentException("encoder_input_capacity");
    }
    int start = source.position();
    if (sourceStride == targetStride) {
      source.limit(start + (int) sourceBytes);
      target.put(source);
      return;
    }
    int end = source.limit();
    for (int row = 0; row < rows; row++) {
      int offset = start + row * sourceStride;
      source.limit(end).position(offset);
      source.limit(offset + (row == last ? width : targetStride));
      target.put(source);
    }
  }

  void endOfStream() {
    codec.queueInputBuffer(nextInputBuffer(), 0, 0, SystemClock.elapsedRealtimeNanos() / 1000L,
      MediaCodec.BUFFER_FLAG_END_OF_STREAM);
  }

  private int nextInputBuffer() {
    int index = codec.dequeueInputBuffer(1_000_000L);
    if (index < 0) throw new IllegalStateException("encoder_input_timeout");
    return index;
  }

  @Override public void close() {
    try {
      packed.close();
    } finally {
      calibrated.close();
    }
  }
}
