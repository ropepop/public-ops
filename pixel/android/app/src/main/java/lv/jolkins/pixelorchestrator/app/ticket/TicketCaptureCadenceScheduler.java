package lv.jolkins.pixelorchestrator.app.ticket;

/** Synchronized monotonic capture clock with one pending ordinary demand opportunity. */
public final class TicketCaptureCadenceScheduler {
  public static final int FIXED_FPS = 1;
  public static final long INTERVAL_MILLIS = 1_000L;
  public static final long WAIT_UNTIL_SIGNAL_MILLIS = -1L;

  private long nextDeadlineMillis;
  private boolean ordinaryCaptureDemandGated;
  private boolean ordinaryCaptureOpportunityPending;
  private long ordinaryCaptureOpportunityValidUntilMillis;

  public TicketCaptureCadenceScheduler(long nowMillis) {
    nextDeadlineMillis = nowMillis;
  }

  public synchronized long waitMillis(long nowMillis, boolean proofBypass) {
    expireOrdinaryCaptureOpportunity(nowMillis);
    if (ordinaryCaptureDemandGated && !ordinaryCaptureOpportunityPending && !proofBypass) {
      return WAIT_UNTIL_SIGNAL_MILLIS;
    }
    return Math.max(0L, nextDeadlineMillis - nowMillis);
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

  public synchronized void restartPeriodFrom(long presentedAtMillis) {
    nextDeadlineMillis = Math.max(nextDeadlineMillis, presentedAtMillis + INTERVAL_MILLIS);
  }

  public synchronized void beginCapture(long nowMillis, boolean proofBypass) {
    expireOrdinaryCaptureOpportunity(nowMillis);
    if (ordinaryCaptureDemandGated && !ordinaryCaptureOpportunityPending && !proofBypass) {
      throw new IllegalStateException("ordinary capture is waiting for demand");
    }
    if (nowMillis < nextDeadlineMillis) {
      throw new IllegalStateException("capture started before its one-second deadline");
    }
    if (ordinaryCaptureDemandGated && ordinaryCaptureOpportunityPending) {
      ordinaryCaptureOpportunityPending = false;
      ordinaryCaptureOpportunityValidUntilMillis = 0L;
    }
    nextDeadlineMillis = nowMillis + INTERVAL_MILLIS;
  }

  private void expireOrdinaryCaptureOpportunity(long nowMillis) {
    if (ordinaryCaptureOpportunityPending && nowMillis > ordinaryCaptureOpportunityValidUntilMillis) {
      ordinaryCaptureOpportunityPending = false;
      ordinaryCaptureOpportunityValidUntilMillis = 0L;
    }
  }
}
