package lv.jolkins.pixelorchestrator.app.ticket;

import java.io.IOException;

/** One packaged library; the root process names the same APK used for its classes. */
final class NativeTicketMedia {
  static {
    String library = System.getProperty("pixel.media.native.library");
    if (library == null) System.loadLibrary("pixel_health");
    else System.load(library);
  }

  static native long assemblerCreate();
  static native void assemblerClose(long handle);
  static native void assemblerReset(long handle);
  static native boolean assemblerOverflowed(long handle);
  static native TicketH264EncoderOutputAssembler.EmittedAccessUnit assemblerAccept(
    long handle, byte[] data, boolean partial, boolean config, boolean key
  );
  static native byte[] thfHeader(boolean key, long[] stages, int payloadLength) throws IOException;
  static native int thfPayloadLength(byte[] header) throws IOException;
  static native TicketH264FrameRecord thfRecord(byte[] header, byte[] payload) throws IOException;
  static native byte[] tsfHeader(boolean key, long[] stages, int payloadLength);
}
