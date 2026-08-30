package lv.jolkins.pixelorchestrator.app.ticket;

/**
 * Bounded adaptive keyframe policy for preserving fine detail after a stream settles.
 *
 * <p>This policy is deliberately separate from viewer join, recovery, and explicit keyframe
 * requests. Its two-second limit applies only to the two quality-driven reasons owned here.</p>
 */
final class TicketAdaptiveKeyframeController {
  // Retained only so the staged rollout can delete this dormant policy separately.
  private static final int RETIRED_MODERATE_FPS = 5;
  private static final int RETIRED_ACTIVE_FPS = 10;
  static final int LARGE_DELTA_FRAME_BYTES = 30 * 1024;
  static final long MIN_REQUEST_INTERVAL_MILLIS = 2_000L;

  private long lastAdaptiveRequestAtMillis = -1L;
  private long lastKeyFrameAtMillis;
  private long adaptiveRequestCount;
  private String lastAdaptiveRequestReason = "none";
  private int lastKeyFrameBytes;
  private int lastDeltaFrameBytes;

  String requestForCadenceTransition(int previousFps, int currentFps, long nowMillis) {
    if (!isSettlingDownshift(previousFps, currentFps)) {
      return null;
    }
    return allow("cadence_downshift_" + previousFps + "_to_" + currentFps, nowMillis);
  }

  String noteDrain(TicketEncoderDrainProgress progress, long nowMillis) {
    if (progress == null || progress.encodedFrameOutputs == 0) {
      return null;
    }
    if (progress.keyFrameOutputs > 0) {
      lastKeyFrameAtMillis = nowMillis;
      lastKeyFrameBytes = progress.lastKeyFrameBytes;
    }
    if (progress.lastDeltaFrameBytes > 0) {
      lastDeltaFrameBytes = progress.lastDeltaFrameBytes;
    }
    // A keyframe that completed after the large delta has already refreshed the
    // prediction chain. Do not spend another adaptive request on the next input.
    // If the drain ends in a delta, the large transition still needs a refresh.
    if (progress.lastEncodedFrameKeyFrame) {
      return null;
    }
    if (progress.largestDeltaFrameBytes <= LARGE_DELTA_FRAME_BYTES) {
      return null;
    }
    return allow("large_delta_over_30kb", nowMillis);
  }

  long keyFrameAgeMillis(long nowMillis) {
    return lastKeyFrameAtMillis <= 0L ? -1L : Math.max(0L, nowMillis - lastKeyFrameAtMillis);
  }

  long adaptiveRequestCount() {
    return adaptiveRequestCount;
  }

  String lastAdaptiveRequestReason() {
    return lastAdaptiveRequestReason;
  }

  int lastKeyFrameBytes() {
    return lastKeyFrameBytes;
  }

  int lastDeltaFrameBytes() {
    return lastDeltaFrameBytes;
  }

  private String allow(String reason, long nowMillis) {
    if (
      lastAdaptiveRequestAtMillis >= 0L &&
      nowMillis - lastAdaptiveRequestAtMillis < MIN_REQUEST_INTERVAL_MILLIS
    ) {
      return null;
    }
    lastAdaptiveRequestAtMillis = nowMillis;
    adaptiveRequestCount += 1L;
    lastAdaptiveRequestReason = reason;
    return reason;
  }

  static boolean isSettlingDownshift(int previousFps, int currentFps) {
    return (previousFps == RETIRED_ACTIVE_FPS &&
      currentFps == RETIRED_MODERATE_FPS) ||
      (previousFps == RETIRED_MODERATE_FPS &&
        currentFps == TicketCaptureCadenceScheduler.STATIC_FPS);
  }
}
