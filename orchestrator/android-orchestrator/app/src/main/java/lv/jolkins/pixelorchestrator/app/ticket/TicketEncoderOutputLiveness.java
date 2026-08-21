package lv.jolkins.pixelorchestrator.app.ticket;

/**
 * Requests one bounded sync-frame recovery when the static encoder stops producing media.
 *
 * <p>At one frame per second, one empty dequeue can be ordinary encoder latency: the next
 * scheduled drain can still collect that output. Two consecutive steady-state captures without a
 * complete media access unit are a real output drought. Recovery remains armed until media output
 * resumes so the helper cannot create a keyframe or immediate-capture storm.</p>
 */
final class TicketEncoderOutputLiveness {
  private static final int STATIC_EMPTY_DRAIN_THRESHOLD = 2;

  private int consecutiveStaticEmptyDrains;
  private boolean recoveryArmed;

  boolean noteDrain(int targetFps, boolean steadyState, int encodedFrameOutputs) {
    if (encodedFrameOutputs > 0) {
      resetDrought();
      return false;
    }
    if (!steadyState || targetFps != TicketCaptureCadenceScheduler.STATIC_FPS) {
      if (!recoveryArmed) {
        consecutiveStaticEmptyDrains = 0;
      }
      return false;
    }
    if (recoveryArmed) {
      return false;
    }
    consecutiveStaticEmptyDrains += 1;
    if (consecutiveStaticEmptyDrains < STATIC_EMPTY_DRAIN_THRESHOLD) {
      return false;
    }
    recoveryArmed = true;
    return true;
  }

  int consecutiveStaticEmptyDrains() {
    return consecutiveStaticEmptyDrains;
  }

  private void resetDrought() {
    consecutiveStaticEmptyDrains = 0;
    recoveryArmed = false;
  }
}
