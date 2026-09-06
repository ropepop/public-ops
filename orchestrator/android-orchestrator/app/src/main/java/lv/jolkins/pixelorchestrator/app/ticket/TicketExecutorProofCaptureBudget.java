package lv.jolkins.pixelorchestrator.app.ticket;

/** Private classification credits. Never changes the ordinary media scheduler. */
final class TicketExecutorProofCaptureBudget {
  static final long UNAVAILABLE = Long.MAX_VALUE;
  static final long ACTION_LIMIT_MILLIS = 90_000L;
  private long owner;
  private long highestOwner;
  private long expires;
  private long windowEnds;
  private long lastCapture = -250L;
  private long pendingProbe;
  private long highestProbe;
  private int windowUsed;
  private int actionUsed;

  synchronized boolean begin(long token, long now) {
    if (token <= highestOwner || active(owner, now)) return false;
    highestOwner = owner = token;
    expires = now + ACTION_LIMIT_MILLIS;
    windowEnds = 0L;
    pendingProbe = highestProbe = 0L;
    actionUsed = windowUsed = 0;
    lastCapture = now - 250L;
    return true;
  }

  synchronized boolean active(long token, long now) {
    return token > 0L && token == owner && now < expires;
  }

  synchronized void end(long token) {
    if (token == owner) {
      owner = pendingProbe = 0L;
    }
  }

  synchronized boolean request(long token, long probe, long now) {
    if (!active(token, now) || probe <= highestProbe) return false;
    highestProbe = pendingProbe = probe;
    if (now >= windowEnds) {
      windowEnds = now + 1_000L;
      windowUsed = 0;
    }
    return true;
  }

  synchronized long waitMillis(long token, long probe, long now) {
    if (!active(token, now) || probe != pendingProbe || probe <= 0L ||
        actionUsed >= 8 || windowUsed >= 2 || now >= windowEnds) return UNAVAILABLE;
    long wait = Math.max(0L, lastCapture + 250L - now);
    return now + wait < windowEnds ? wait : UNAVAILABLE;
  }

  synchronized boolean take(long token, long probe, long now) {
    if (waitMillis(token, probe, now) != 0L) return false;
    pendingProbe = 0L;
    lastCapture = now;
    actionUsed++;
    windowUsed++;
    return true;
  }

  synchronized void ordinaryCapture(long probe) {
    if (probe == pendingProbe) pendingProbe = 0L;
  }
}
