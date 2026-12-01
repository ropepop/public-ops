package lv.jolkins.pixelorchestrator.app.ticket;

/** Synchronized monotonic capture clock with one pending ordinary demand opportunity. */
public final class TicketCaptureCadenceScheduler {
  public static final int FIXED_FPS = 1;
  static final long ACTIVE_INTERVAL_MILLIS = 10L;
  static final long CONTROL_SUBMIT_INTERVAL_MILLIS = 50L;
  static final long TRANSITION_RECHECK_MILLIS = 300L;
  static final long CONTROL_RESULT_INTERVAL_MILLIS = 200L;
  public static final long INTERVAL_MILLIS = 1_000L;
  public static final long WAIT_UNTIL_SIGNAL_MILLIS = -1L;
  // Spend at most 5% of an ordinary viewer interval on a fresher source picture.
  private static final long MAX_VIEWER_CAPTURE_SHIFT_MILLIS = INTERVAL_MILLIS / 20L;

  /** Round the remaining part of an interval up from the actual source or output timestamp. */
  static long intervalWaitMillis(long previousUs, long nowUs, long intervalMillis) {
    if (previousUs == 0L) return 0L;
    long remainingUs = intervalMillis * 1_000L - (nowUs - previousUs);
    return remainingUs <= 0L ? 0L : (remainingUs + 999L) / 1_000L;
  }

  private long nextDeadlineMillis;
  private long lastCaptureMillis = -1L;
  private long nextViewerDeadlineMillis;
  private boolean ordinaryCaptureDemandGated;
  private boolean ordinaryCaptureOpportunityPending;
  private long ordinaryCaptureOpportunityValidUntilMillis;

  public TicketCaptureCadenceScheduler(long nowMillis) {
    nextDeadlineMillis = nowMillis;
  }

  public synchronized long waitMillis(long nowMillis, boolean proofBypass) {
    return waitMillis(nowMillis, proofBypass, false);
  }

  public synchronized long waitMillis(long nowMillis, boolean proofBypass, boolean privateProof) {
    return waitMillis(nowMillis, proofBypass, privateProof, ACTIVE_INTERVAL_MILLIS);
  }

  synchronized long waitMillis(long nowMillis, boolean proofBypass, boolean privateProof, long interval) {
    expireOrdinaryCaptureOpportunity(nowMillis);
    if (ordinaryCaptureDemandGated && !ordinaryCaptureOpportunityPending && !proofBypass) {
      return WAIT_UNTIL_SIGNAL_MILLIS;
    }
    long available = lastCaptureMillis < 0L ? nextDeadlineMillis : lastCaptureMillis + interval;
    long deadline = privateProof ? available : Math.max(nextDeadlineMillis, available);
    if (ordinaryCaptureDemandGated && !proofBypass) deadline = Math.max(deadline, nextViewerDeadlineMillis);
    return Math.max(0L, deadline - nowMillis);
  }

  /** Returns whether this actual capture may also feed the ordinary one-FPS encoder. */
  public synchronized boolean beginCapture(long nowMillis, boolean proofBypass, boolean privateProof) {
    if (waitMillis(nowMillis, proofBypass, privateProof) != 0L) {
      throw new IllegalStateException("capture started before its deadline or demand");
    }
    boolean mediaEligible = nowMillis >= nextDeadlineMillis;
    if (mediaEligible) {
      ordinaryCaptureOpportunityPending = false;
      ordinaryCaptureOpportunityValidUntilMillis = 0L;
      nextDeadlineMillis = nowMillis + INTERVAL_MILLIS;
    }
    lastCaptureMillis = nowMillis;
    return mediaEligible;
  }

  public synchronized void restartPeriodFrom(long capturedAtMillis, boolean mediaEligible) {
    lastCaptureMillis = Math.max(lastCaptureMillis, capturedAtMillis);
    if (mediaEligible) nextDeadlineMillis = Math.max(nextDeadlineMillis, capturedAtMillis + INTERVAL_MILLIS);
  }

  public synchronized boolean enableDemandGateAndLatchOrdinaryCapture(long validUntilMillis, long nowMillis) {
    if (validUntilMillis <= 0L || nowMillis <= 0L) return false;
    expireOrdinaryCaptureOpportunity(nowMillis);
    ordinaryCaptureDemandGated = true;
    if (validUntilMillis < nowMillis) return false;
    boolean newlyPending = !ordinaryCaptureOpportunityPending;
    ordinaryCaptureOpportunityPending = true;
    ordinaryCaptureOpportunityValidUntilMillis = Math.max(ordinaryCaptureOpportunityValidUntilMillis, validUntilMillis);
    return newlyPending;
  }

  public synchronized void parkOrdinaryCapture() {
    ordinaryCaptureDemandGated = true;
    ordinaryCaptureOpportunityPending = false;
    ordinaryCaptureOpportunityValidUntilMillis = 0L;
  }

  public synchronized boolean notePictureEmitted(long nowMillis, long capturedAtMillis, long pacingWaitMillis) {
    // Feedback belongs only to the picture that set the current ordinary deadline.
    // An old encoder output cannot push a newer capture or a requested proof back.
    if (capturedAtMillis + INTERVAL_MILLIS == nextDeadlineMillis) {
      nextViewerDeadlineMillis = nextDeadlineMillis + Math.min(pacingWaitMillis, MAX_VIEWER_CAPTURE_SHIFT_MILLIS);
    }
    expireOrdinaryCaptureOpportunity(nowMillis);
    if (!ordinaryCaptureDemandGated || !ordinaryCaptureOpportunityPending) return false;
    ordinaryCaptureOpportunityPending = false;
    ordinaryCaptureOpportunityValidUntilMillis = 0L;
    return true;
  }

  public synchronized void restartPeriodFrom(long capturedAtMillis) {
    restartPeriodFrom(capturedAtMillis, true);
  }

  public synchronized void beginCapture(long nowMillis, boolean proofBypass) {
    beginCapture(nowMillis, proofBypass, false);
  }

  private void expireOrdinaryCaptureOpportunity(long nowMillis) {
    if (ordinaryCaptureOpportunityPending && nowMillis > ordinaryCaptureOpportunityValidUntilMillis) {
      ordinaryCaptureOpportunityPending = false;
      ordinaryCaptureOpportunityValidUntilMillis = 0L;
    }
  }
}
