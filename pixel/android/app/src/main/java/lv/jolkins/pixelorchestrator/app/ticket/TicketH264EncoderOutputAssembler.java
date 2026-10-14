package lv.jolkins.pixelorchestrator.app.ticket;

import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Bounded access-unit assembly owned by the existing synchronized encoder caller. */
final class TicketH264EncoderOutputAssembler implements AutoCloseable {
  static final int MAX_ASSEMBLY_BYTES = TicketH264FrameRecord.MAX_PAYLOAD_BYTES;
  private static final byte[] START_CODE = {0, 0, 0, 1};
  private static final byte[] DELIMITER = {0, 0, 0, 1, 9, 16};
  private enum Framing { UNKNOWN, ANNEX_B, LENGTH_PREFIXED }

  private ByteArrayOutputStream pending = new ByteArrayOutputStream();
  private boolean hasPending;
  private boolean pendingConfig;
  private boolean pendingKey;
  private boolean discardUntilFinal;
  private boolean overflowed;
  private boolean closed;
  private byte[] sps;
  private byte[] pps;
  private Framing framing = Framing.UNKNOWN;

  synchronized EmittedAccessUnit accept(byte[] data, boolean partialFrame, boolean codecConfig, boolean keyFrame) {
    requireOpen();
    if (data == null) data = new byte[0];
    if (data.length == 0 && !partialFrame) return null;
    if (discardUntilFinal) {
      if (!partialFrame) clearPending();
      return null;
    }
    if (hasPending || partialFrame) {
      if (data.length > MAX_ASSEMBLY_BYTES - pending.size()) {
        clearPending();
        discardUntilFinal = partialFrame;
        overflowed = true;
        return null;
      }
      pending.write(data, 0, data.length);
      hasPending = true;
      pendingConfig |= codecConfig;
      pendingKey |= keyFrame;
      if (partialFrame) return null;
      byte[] assembled = pending.toByteArray();
      boolean config = pendingConfig;
      boolean key = pendingKey;
      clearPending();
      return emit(assembled, config, key);
    }
    if (data.length > MAX_ASSEMBLY_BYTES) {
      overflowed = true;
      return null;
    }
    return emit(data, codecConfig, keyFrame);
  }

  synchronized void reset() {
    requireOpen();
    clearPending();
    overflowed = false;
    sps = null;
    pps = null;
    framing = Framing.UNKNOWN;
  }

  synchronized boolean consumeOverflowed() {
    requireOpen();
    boolean value = overflowed;
    overflowed = false;
    return value;
  }

  @Override public synchronized void close() {
    if (closed) return;
    closed = true;
    pending = null;
    sps = null;
    pps = null;
  }

  private void requireOpen() {
    if (closed) throw new IllegalStateException("assembler is closed");
  }

  private void clearPending() {
    pending.reset();
    hasPending = false;
    pendingConfig = false;
    pendingKey = false;
    discardUntilFinal = false;
  }

  private EmittedAccessUnit emit(byte[] data, boolean config, boolean key) {
    Nals units;
    if (framing == Framing.UNKNOWN) {
      if (!config) return null;
      Nals annex = parse(data, Framing.ANNEX_B);
      Nals lengths = parse(data, Framing.LENGTH_PREFIXED);
      boolean annexConfig = annex != null && annex.hasParameterSet();
      boolean lengthConfig = lengths != null && lengths.hasParameterSet();
      if (annexConfig == lengthConfig) return null;
      framing = annexConfig ? Framing.ANNEX_B : Framing.LENGTH_PREFIXED;
      units = annexConfig ? annex : lengths;
    } else {
      units = parse(data, framing);
      if (units == null) return null;
    }
    if (units.sps != null) sps = units.sps;
    if (units.pps != null) pps = units.pps;
    if (units.idr) {
      if (sps == null || pps == null) return null;
      if (units.sps == null) units.nals.add(0, sps);
      if (units.pps == null) {
        int afterSps = 0;
        for (int index = 0; index < units.nals.size(); index++) {
          byte[] nal = units.nals.get(index);
          if ((nal[startCodeAt(nal, 0)] & 31) == 7) afterSps = index + 1;
        }
        units.nals.add(afterSps, pps);
      }
    }
    int size = 0;
    for (byte[] nal : units.nals) {
      if (nal.length > MAX_ASSEMBLY_BYTES - size) {
        overflowed = true;
        return null;
      }
      size += nal.length;
    }
    byte[] payload = new byte[size];
    int offset = 0;
    for (byte[] nal : units.nals) {
      System.arraycopy(nal, 0, payload, offset, nal.length);
      offset += nal.length;
    }
    if (!endsWithDelimiter(payload)) {
      if (size > MAX_ASSEMBLY_BYTES - DELIMITER.length) {
        overflowed = true;
        return null;
      }
      payload = Arrays.copyOf(payload, size + DELIMITER.length);
      System.arraycopy(DELIMITER, 0, payload, size, DELIMITER.length);
    }
    return new EmittedAccessUnit(payload, config, key, units.vcl, units.idr);
  }

  private static boolean endsWithDelimiter(byte[] payload) {
    if (payload.length < DELIMITER.length) return false;
    for (int index = 0; index < DELIMITER.length; index++) {
      if (payload[payload.length - DELIMITER.length + index] != DELIMITER[index]) return false;
    }
    return true;
  }

  private static Nals parse(byte[] data, Framing framing) {
    Nals units = new Nals();
    ByteBuffer bytes = ByteBuffer.wrap(data);
    int offset = 0;
    while (offset < data.length) {
      int headerAt;
      int end;
      byte[] nal;
      if (framing == Framing.LENGTH_PREFIXED) {
        if (data.length - offset < 4) return null;
        int length = bytes.getInt(offset);
        if (length <= 0 || length > data.length - offset - 4) return null;
        headerAt = offset + 4;
        end = headerAt + length;
        nal = Arrays.copyOfRange(data, offset, end);
        System.arraycopy(START_CODE, 0, nal, 0, START_CODE.length);
      } else {
        int prefix = startCodeAt(data, offset);
        if (prefix == 0 || offset + prefix >= data.length) return null;
        headerAt = offset + prefix;
        end = data.length;
        for (int at = headerAt + 1; at < data.length; at++) {
          if (startCodeAt(data, at) > 0) { end = at; break; }
        }
        nal = Arrays.copyOfRange(data, offset, end);
      }
      int header = data[headerAt] & 255;
      int kind = header & 31;
      if ((header & 128) != 0 || kind == 0) return null;
      if (kind == 7) units.sps = nal;
      if (kind == 8) units.pps = nal;
      units.vcl |= kind >= 1 && kind <= 5;
      units.idr |= kind == 5;
      units.nals.add(nal);
      offset = end;
    }
    return units.nals.isEmpty() ? null : units;
  }

  private static int startCodeAt(byte[] data, int at) {
    if (data.length - at >= 3 && data[at] == 0 && data[at + 1] == 0 && data[at + 2] == 1) return 3;
    if (data.length - at >= 4 && data[at] == 0 && data[at + 1] == 0 && data[at + 2] == 0 && data[at + 3] == 1) return 4;
    return 0;
  }

  private static final class Nals {
    final List<byte[]> nals = new ArrayList<>();
    byte[] sps;
    byte[] pps;
    boolean vcl;
    boolean idr;
    boolean hasParameterSet() { return sps != null || pps != null; }
  }

  static final class EmittedAccessUnit {
    final byte[] payload;
    final boolean codecConfig;
    final boolean keyFrame;
    final boolean containsVcl;
    final boolean idrKeyFrame;

    EmittedAccessUnit(byte[] payload, boolean codecConfig, boolean keyFrame, boolean containsVcl, boolean idrKeyFrame) {
      this.payload = payload;
      this.codecConfig = codecConfig;
      this.keyFrame = keyFrame;
      this.containsVcl = containsVcl;
      this.idrKeyFrame = idrKeyFrame;
    }
  }
}
