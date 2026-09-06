package lv.jolkins.pixelorchestrator.app.ticket;

/** One non-renewable pre-input window: two private samples, one second, 250 ms apart. */
final class TicketPreparationCaptureWindow {
  static final long UNAVAILABLE = Long.MAX_VALUE;
  private long owner;
  private long highestOwner;
  private long expires;
  private long lastCapture;
  private long pendingProbe;
  private long highestProbe;
  private int remaining;

  synchronized boolean begin(long token, long now) {
    if (token <= highestOwner || active(owner, now)) return false;
    highestOwner = owner = token;
    expires = now + 1_000L;
    remaining = 2;
    lastCapture = now - 250L;
    pendingProbe = highestProbe = 0L;
    return true;
  }

  synchronized boolean active(long token, long now) {
    return token > 0L && token == owner && now < expires;
  }

  synchronized void end(long token) {
    if (token == owner) owner = pendingProbe = 0L;
  }

  synchronized void request(long token, long probe, long now) {
    if (active(token, now) && probe > highestProbe) highestProbe = pendingProbe = probe;
  }

  synchronized long waitMillis(long token, long probe, long now) {
    if (!active(token, now) || probe <= 0L || probe != pendingProbe || remaining == 0) return UNAVAILABLE;
    long wait = Math.max(0L, lastCapture + 250L - now);
    return now + wait < expires ? wait : UNAVAILABLE;
  }

  synchronized boolean take(long token, long probe, long now) {
    if (waitMillis(token, probe, now) != 0L) return false;
    lastCapture = now;
    pendingProbe = 0L;
    remaining--;
    return true;
  }

  synchronized void ordinaryCapture(long probe) {
    if (probe == pendingProbe) pendingProbe = 0L;
  }
}
