package lv.jolkins.pixelorchestrator.app.ticket;

/** Synchronized monotonic capture clock with one pending ordinary demand opportunity. */
public final class TicketCaptureCadenceScheduler {
  public static final int FIXED_FPS = 1;
  public static final long INTERVAL_MILLIS = 1_000L;
  public static final long WAIT_UNTIL_SIGNAL_MILLIS = -1L;

  private long nextDeadlineMillis;
  private long nextCaptureDeadlineMillis;
  private boolean ordinaryCaptureDemandGated;
  private boolean ordinaryCaptureOpportunityPending;
  private long ordinaryCaptureOpportunityValidUntilMillis;

  public TicketCaptureCadenceScheduler(long nowMillis) {
    nextDeadlineMillis = nowMillis;
    nextCaptureDeadlineMillis = nowMillis;
  }

  public synchronized long waitMillis(long nowMillis, boolean proofBypass) {
    return waitMillis(nowMillis, proofBypass, false);
  }

  public synchronized long waitMillis(long nowMillis, boolean proofBypass, boolean navigationProof) {
    return waitMillis(nowMillis, proofBypass, navigationProof, 0L);
  }

  public synchronized long waitMillis(long nowMillis, boolean proofBypass, boolean navigationProof,
      long ordinaryReservationUntilMillis) {
    expireOrdinaryCaptureOpportunity(nowMillis);
    if (ordinaryCaptureDemandGated && !ordinaryCaptureOpportunityPending && !proofBypass) {
      return WAIT_UNTIL_SIGNAL_MILLIS;
    }
    long deadline = navigationProof ? nextCaptureDeadlineMillis
      : Math.max(nextDeadlineMillis, nextCaptureDeadlineMillis);
    long waitMillis = Math.max(0L, deadline - nowMillis);
    // Keep ordinary work out of a navigation batch's bounded post-proof input gap.
    return !proofBypass && ordinaryReservationUntilMillis > 0L && nowMillis <= ordinaryReservationUntilMillis
      ? Math.max(waitMillis, ordinaryReservationUntilMillis - nowMillis + 1L) : waitMillis;
  }

  /** Returns whether this actual capture may also feed the ordinary one-FPS encoder. */
  public synchronized boolean beginCapture(long nowMillis, boolean proofBypass, boolean navigationProof) {
    return beginCapture(nowMillis, proofBypass, navigationProof, 0L);
  }

  public synchronized boolean beginCapture(long nowMillis, boolean proofBypass, boolean navigationProof,
      long ordinaryReservationUntilMillis) {
    if (waitMillis(nowMillis, proofBypass, navigationProof, ordinaryReservationUntilMillis) != 0L) {
      throw new IllegalStateException("capture started before its deadline or demand");
    }
    boolean mediaEligible = nowMillis >= nextDeadlineMillis;
    if (mediaEligible) {
      ordinaryCaptureOpportunityPending = false;
      ordinaryCaptureOpportunityValidUntilMillis = 0L;
      nextDeadlineMillis = nowMillis + INTERVAL_MILLIS;
    }
    nextCaptureDeadlineMillis = nowMillis + 500L;
    return mediaEligible;
  }

  public synchronized void restartPeriodFrom(long capturedAtMillis, boolean mediaEligible) {
    nextCaptureDeadlineMillis = Math.max(nextCaptureDeadlineMillis, capturedAtMillis + 500L);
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

  public synchronized boolean notePictureEmitted(long nowMillis) {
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
