package lv.jolkins.pixelorchestrator.app.ticket;

import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;

/** Length-delimited, versioned IPC record between the root encoder helper and Android service. */
final class TicketH264FrameRecord {
  static final int MAGIC = 0x54484632; // THF2
  static final int HEADER_BYTES = 69;
  static final int MAX_PAYLOAD_BYTES = 2 * 1024 * 1024;
  static final int FLAG_KEY_FRAME = 1;

  final boolean keyFrame;
  final long captureAttemptId;
  final long codecGeneration;
  final long captureStartUs;
  final long captureCompleteUs;
  final long codecInputUs;
  final long codecOutputUs;
  final long recordEmissionUs;
  final byte[] payload;
  final byte[] controlProof;

  TicketH264FrameRecord(
    boolean keyFrame,
    long captureAttemptId,
    long codecGeneration,
    long captureStartUs,
    long captureCompleteUs,
    long codecInputUs,
    long codecOutputUs,
    long recordEmissionUs,
    byte[] payload
  ) {
    this(keyFrame, captureAttemptId, codecGeneration, captureStartUs, captureCompleteUs,
      codecInputUs, codecOutputUs, recordEmissionUs, new byte[0], payload);
  }

  TicketH264FrameRecord(boolean keyFrame, long captureAttemptId, long codecGeneration,
      long captureStartUs, long captureCompleteUs, long codecInputUs, long codecOutputUs,
      long recordEmissionUs, byte[] controlProof, byte[] payload) {
    this.keyFrame = keyFrame;
    this.captureAttemptId = captureAttemptId;
    this.codecGeneration = codecGeneration;
    this.captureStartUs = captureStartUs;
    this.captureCompleteUs = captureCompleteUs;
    this.codecInputUs = codecInputUs;
    this.codecOutputUs = codecOutputUs;
    this.recordEmissionUs = recordEmissionUs;
    this.payload = payload;
    this.controlProof = controlProof;
  }

  TicketH264FrameRecord withRecordEmissionUs(long value) {
    return new TicketH264FrameRecord(
      keyFrame,
      captureAttemptId,
      codecGeneration,
      captureStartUs,
      captureCompleteUs,
      codecInputUs,
      codecOutputUs,
      value,
      controlProof,
      payload
    );
  }

  static void write(OutputStream output, TicketH264FrameRecord record) throws IOException {
    if (record == null || record.payload == null || record.controlProof == null) throw new IOException("missing THF2 record");
    TicketFrameProofValidation.validate(record.controlProof);
    validateStages(record.payload.length, record.captureAttemptId, record.codecGeneration,
      record.captureStartUs, record.captureCompleteUs, record.codecInputUs, record.codecOutputUs, record.recordEmissionUs);
    ByteBuffer header = ByteBuffer.allocate(HEADER_BYTES);
    header.putInt(MAGIC).put((byte) (record.keyFrame ? FLAG_KEY_FRAME : 0));
    header.putLong(record.captureAttemptId).putLong(record.codecGeneration).putLong(record.captureStartUs)
      .putLong(record.captureCompleteUs).putLong(record.codecInputUs).putLong(record.codecOutputUs).putLong(record.recordEmissionUs);
    header.putInt(record.payload.length).putInt(record.controlProof.length);
    output.write(header.array());
    output.write(record.controlProof);
    output.write(record.payload);
  }

  static TicketH264FrameRecord read(InputStream input) throws IOException {
    byte[] header = new byte[HEADER_BYTES];
    int first = input.read();
    if (first < 0) return null;
    header[0] = (byte) first;
    readFully(input, header, 1, HEADER_BYTES - 1, "truncated THF2 header");
    ByteBuffer fields = parseHeader(header);
    int payloadBytes = fields.getInt(61);
    byte[] proof = new byte[fields.getInt(65)];
    readFully(input, proof, 0, proof.length, "truncated THF2 proof");
    TicketFrameProofValidation.validate(proof);
    byte[] payload = new byte[payloadBytes];
    readFully(input, payload, 0, payloadBytes, "truncated THF2 payload");
    fields = parseHeader(header);
    if (proof.length != fields.getInt(65)) throw new IOException("invalid THF2 proof length");
    TicketFrameProofValidation.validate(proof);
    if (payload.length != fields.getInt(61)) throw new IOException("invalid THF2 payload length");
    ((java.nio.Buffer) fields).position(5);
    long attempt = fields.getLong();
    long generation = fields.getLong();
    long start = fields.getLong();
    long complete = fields.getLong();
    long codecInput = fields.getLong();
    long codecOutput = fields.getLong();
    long emission = fields.getLong();
    // Full payload EOF retains precedence over invalid stage timestamps.
    validateStages(payload.length, attempt, generation, start, complete, codecInput, codecOutput, emission);
    return new TicketH264FrameRecord((header[4] & FLAG_KEY_FRAME) != 0, attempt, generation,
      start, complete, codecInput, codecOutput, emission, proof, payload);
  }

  private static ByteBuffer parseHeader(byte[] header) throws IOException {
    ByteBuffer fields = ByteBuffer.wrap(header);
    if (fields.getInt(0) != MAGIC) throw new IOException("invalid THF2 magic");
    if ((header[4] & ~FLAG_KEY_FRAME) != 0) throw new IOException("unsupported THF2 flags");
    int size = fields.getInt(61);
    if (size <= 0 || size > MAX_PAYLOAD_BYTES) throw new IOException("invalid THF2 payload length");
    int proof = fields.getInt(65);
    if (proof < 0 || proof > 4096) throw new IOException("invalid THF2 proof length");
    return fields;
  }

  private static void validateStages(int size, long attempt, long generation, long start, long complete,
      long input, long output, long emission) throws IOException {
    if (size <= 0 || size > MAX_PAYLOAD_BYTES) throw new IOException("invalid THF2 payload length");
    if (attempt <= 0 || generation <= 0 || start <= 0 || complete < start || input < complete || output < input || emission < output) {
      throw new IOException("invalid THF2 stage timestamps");
    }
  }

  private static void readFully(
    InputStream input,
    byte[] destination,
    int offset,
    int length,
    String message
  ) throws IOException {
    int readTotal = 0;
    while (readTotal < length) {
      int read = input.read(destination, offset + readTotal, length - readTotal);
      if (read < 0) throw new EOFException(message);
      if (read == 0) continue;
      readTotal += read;
    }
  }
}
