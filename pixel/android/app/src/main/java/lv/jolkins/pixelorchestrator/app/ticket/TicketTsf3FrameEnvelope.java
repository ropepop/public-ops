package lv.jolkins.pixelorchestrator.app.ticket;

import java.nio.ByteBuffer;

/** Exact phone-produced TSF3 envelope shared with the relay and browser. */
final class TicketTsf3FrameEnvelope {
  static final String VERSION = "tsf3";
  static final int MAGIC = 0x54534633;
  static final int HEADER_BYTES = 93;
  static final byte FLAG_KEY_FRAME = 1;
  static final long MAX_SAFE_INTEGER = 9_007_199_254_740_991L;

  private TicketTsf3FrameEnvelope() {}

  static byte[] encode(
    boolean keyFrame,
    long epoch,
    long sequence,
    long captureAttemptId,
    long codecGeneration,
    long captureStartUs,
    long captureCompleteUs,
    long codecInputUs,
    long codecOutputUs,
    long recordEmissionUs,
    long calibrationGeneration,
    long uncertaintyUs,
    byte[] payload
  ) {
    long[] stages = {
      epoch, sequence, captureAttemptId, codecGeneration, captureStartUs,
      captureCompleteUs, codecInputUs, codecOutputUs, recordEmissionUs, calibrationGeneration, uncertaintyUs
    };
    for (int index = 0; index < 2; index++) {
      if (stages[index] <= 0 || stages[index] > MAX_SAFE_INTEGER) throw new IllegalArgumentException("TSF3 epoch and sequence must be positive");
    }
    for (int index = 2; index < 5; index++) {
      if (stages[index] <= 0 || stages[index] > MAX_SAFE_INTEGER) throw new IllegalArgumentException("invalid TSF3 stage metadata");
    }
    for (int index = 5; index < 9; index++) {
      if (stages[index] < stages[index - 1] || stages[index] > MAX_SAFE_INTEGER) throw new IllegalArgumentException("invalid TSF3 stage metadata");
    }
    for (int index = 9; index < 11; index++) {
      if (stages[index] < 0 || stages[index] > MAX_SAFE_INTEGER) throw new IllegalArgumentException("invalid TSF3 stage metadata");
    }
    if (payload == null || payload.length == 0 || payload.length > TicketH264FrameRecord.MAX_PAYLOAD_BYTES) {
      throw new IllegalArgumentException("invalid TSF3 payload length");
    }
    ByteBuffer result = ByteBuffer.allocate(HEADER_BYTES + payload.length);
    result.putInt(MAGIC).put(keyFrame ? FLAG_KEY_FRAME : (byte) 0);
    for (long value : stages) result.putLong(value);
    result.put(payload);
    return result.array();
  }
}
