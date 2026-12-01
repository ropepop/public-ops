package lv.jolkins.pixelorchestrator.app.ticket;

import java.util.function.BiConsumer;
import java.util.function.Function;
import java.util.function.LongSupplier;

/** One optional classifier and one newest pending normalized picture; never owns capture or input. */
final class TicketPassiveObservationOwner implements AutoCloseable {
  static final class Sample {
    final int[] pixels;
    final long captureStartUs, captureCompleteUs, context, readUs, drawUs, waitUs, copyUs;
    Sample(int[] pixels, long startUs, long completeUs, long context, long readUs,
        long drawUs, long waitUs, long copyUs) {
      this.pixels = pixels;
      captureStartUs = startUs;
      captureCompleteUs = completeUs;
      this.context = context;
      this.readUs = readUs;
      this.drawUs = drawUs;
      this.waitUs = waitUs;
      this.copyUs = copyUs;
    }
  }

  private final LongSupplier nowMillis;
  private final Function<int[], String> classify;
  private final BiConsumer<Sample, String> publish;
  private final Thread worker;
  private Sample pending;
  private long context;
  private boolean paused, closed;

  TicketPassiveObservationOwner(LongSupplier nowMillis, Function<int[], String> classify,
    BiConsumer<Sample, String> publish) {
    this.nowMillis = nowMillis;
    this.classify = classify;
    this.publish = publish;
    worker = new Thread(this::run, "ticket-passive-observation");
    worker.setDaemon(true);
    worker.start();
  }

  /** Transfers a newly normalized immutable array; no capture bitmap crosses this boundary. */
  synchronized void offer(int[] pixels, long captureStartUs, long captureCompleteUs) {
    offer(pixels, captureStartUs, captureCompleteUs, 0L);
  }

  synchronized void offer(int[] pixels, long captureStartUs, long captureCompleteUs, long readUs) {
    offer(pixels, captureStartUs, captureCompleteUs, readUs, 0L, 0L, 0L);
  }

  synchronized void offer(int[] pixels, long captureStartUs, long captureCompleteUs, long readUs,
      long drawUs, long waitUs, long copyUs) {
    if (closed || paused) return;
    if (pixels == null || pixels.length != TicketVisualActionClassifier.PROBE_WIDTH * TicketVisualActionClassifier.PROBE_HEIGHT)
      throw new IllegalArgumentException("invalid normalized observation");
    pending = new Sample(pixels, captureStartUs, captureCompleteUs, context, readUs,
      drawUs, waitUs, copyUs);
    notifyAll();
  }

  synchronized void pause() {
    paused = true;
    context++;
    pending = null;
  }

  synchronized void resume() { paused = false; }

  private boolean current(Sample sample) {
    long age = nowMillis.getAsLong() - sample.captureStartUs / 1_000L;
    return !closed && !paused && sample.context == context && sample.captureStartUs > 0L && age >= 0L && age < 3_000L;
  }

  private void run() {
    try {
      while (true) {
        Sample sample;
        synchronized (this) {
          while (pending == null && !closed) wait();
          if (closed) return;
          sample = pending;
          pending = null;
          if (!current(sample)) continue;
        }
        String result;
        try { result = classify.apply(sample.pixels); }
        catch (RuntimeException ignored) { continue; }
        synchronized (this) {
          if (current(sample)) publish.accept(sample, result);
        }
      }
    } catch (InterruptedException ignored) {
      Thread.currentThread().interrupt();
    }
  }

  @Override public synchronized void close() {
    closed = true;
    context++;
    pending = null;
    notifyAll();
  }

  void awaitTermination(long timeoutMillis) throws InterruptedException { worker.join(timeoutMillis); }
}
