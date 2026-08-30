package lv.jolkins.pixelorchestrator.app.ticket;

/** Summarizes encoder progress without treating codec setup bytes as a captured frame. */
final class TicketEncoderDrainProgress {
  final int encodedFrameOutputs;
  final boolean madeCodecProgress;
  final int lastEncodedFrameBytes;
  final boolean lastEncodedFrameKeyFrame;
  final int largestDeltaFrameBytes;
  final int lastDeltaFrameBytes;
  final int keyFrameOutputs;
  final int lastKeyFrameBytes;

  TicketEncoderDrainProgress(
    int encodedFrameOutputs,
    boolean madeCodecProgress,
    int lastEncodedFrameBytes,
    boolean lastEncodedFrameKeyFrame,
    int largestDeltaFrameBytes,
    int lastDeltaFrameBytes,
    int keyFrameOutputs,
    int lastKeyFrameBytes
  ) {
    this.encodedFrameOutputs = Math.max(0, encodedFrameOutputs);
    this.madeCodecProgress = madeCodecProgress;
    this.lastEncodedFrameBytes = Math.max(0, lastEncodedFrameBytes);
    this.lastEncodedFrameKeyFrame = lastEncodedFrameKeyFrame;
    this.largestDeltaFrameBytes = Math.max(0, largestDeltaFrameBytes);
    this.lastDeltaFrameBytes = Math.max(0, lastDeltaFrameBytes);
    this.keyFrameOutputs = Math.max(0, keyFrameOutputs);
    this.lastKeyFrameBytes = Math.max(0, lastKeyFrameBytes);
  }

  static TicketEncoderDrainProgress empty() {
    return new TicketEncoderDrainProgress(0, false, 0, false, 0, 0, 0, 0);
  }

  static TicketEncoderDrainProgress fromDequeuedOutput(
    int dequeuedSize,
    int emittedSize,
    boolean emittedCodecConfig,
    boolean emittedKeyFrame
  ) {
    boolean encodedFrame = isEncodedFrameOutput(emittedSize, emittedCodecConfig, emittedKeyFrame);
    return new TicketEncoderDrainProgress(
      encodedFrame ? 1 : 0,
      dequeuedSize > 0,
      encodedFrame ? emittedSize : 0,
      encodedFrame && emittedKeyFrame,
      encodedFrame && !emittedKeyFrame ? emittedSize : 0,
      encodedFrame && !emittedKeyFrame ? emittedSize : 0,
      encodedFrame && emittedKeyFrame ? 1 : 0,
      encodedFrame && emittedKeyFrame ? emittedSize : 0
    );
  }

  TicketEncoderDrainProgress plus(TicketEncoderDrainProgress other) {
    if (other == null) {
      return this;
    }
    return new TicketEncoderDrainProgress(
      encodedFrameOutputs + other.encodedFrameOutputs,
      madeCodecProgress || other.madeCodecProgress,
      other.encodedFrameOutputs > 0 ? other.lastEncodedFrameBytes : lastEncodedFrameBytes,
      other.encodedFrameOutputs > 0 ? other.lastEncodedFrameKeyFrame : lastEncodedFrameKeyFrame,
      Math.max(largestDeltaFrameBytes, other.largestDeltaFrameBytes),
      other.lastDeltaFrameBytes > 0 ? other.lastDeltaFrameBytes : lastDeltaFrameBytes,
      keyFrameOutputs + other.keyFrameOutputs,
      other.keyFrameOutputs > 0 ? other.lastKeyFrameBytes : lastKeyFrameBytes
    );
  }

  static boolean isEncodedFrameOutput(int size, boolean codecConfig, boolean keyFrame) {
    return size > 0 && (!codecConfig || keyFrame);
  }
}
