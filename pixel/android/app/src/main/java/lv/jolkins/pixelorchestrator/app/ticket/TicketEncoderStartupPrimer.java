package lv.jolkins.pixelorchestrator.app.ticket;

/** Bounds encoder priming; the caller owns capture, codec I/O and the selected frame. */
final class TicketEncoderStartupPrimer {
  static final int MAX_INPUTS = 3;
  static final long INPUT_SPACING_MILLIS = 100L;
  enum OutputDisposition { FORWARD, BUFFER_BOUNDARY, SUPPRESS }

  private final int inputLimit;
  private int inputPosts;
  private int mediaOutputs;
  private long lastInputAtMillis = -1L;
  private boolean firstKeyFrameForwarded;
  private boolean fallbackWaitingForFirstKeyFrame;
  private boolean boundaryDrainActive;
  private TicketH264FrameRecord boundaryAccessUnit;
  private boolean boundaryAccessUnitForwarded;
  private boolean finished;

  TicketEncoderStartupPrimer(int requestedFrames) {
    inputLimit = requestedFrames > 0 ? Math.min(MAX_INPUTS, requestedFrames) : MAX_INPUTS;
  }
  boolean canPostInput(long now) {
    return canPostAnotherInput() && millisUntilNextInput(now) == 0L;
  }
  boolean canPostAnotherInput() {
    return !finished && !firstKeyFrameForwarded && inputPosts < inputLimit;
  }
  long millisUntilNextInput(long now) {
    if (!canPostAnotherInput() || lastInputAtMillis < 0L) return 0L;
    return Math.max(0L, lastInputAtMillis + INPUT_SPACING_MILLIS - now);
  }
  void noteInputPosted(long now) {
    if (!canPostInput(now)) throw new IllegalStateException("startup primer input is not due");
    inputPosts += 1;
    lastInputAtMillis = now;
  }
  OutputDisposition classifyCompleteAccessUnit(boolean vcl, boolean key, long now) {
    // Configuration and delimiters do not consume a primed picture decision.
    if (finished || !vcl) return OutputDisposition.FORWARD;
    mediaOutputs += 1;
    if (key && !firstKeyFrameForwarded) {
      firstKeyFrameForwarded = true;
      return OutputDisposition.FORWARD;
    }
    return boundaryDrainActive && key ? OutputDisposition.BUFFER_BOUNDARY : OutputDisposition.SUPPRESS;
  }
  OutputDisposition classifyCompleteAccessUnit(TicketH264FrameRecord frame, boolean vcl, boolean key, long now) {
    OutputDisposition disposition = classifyCompleteAccessUnit(vcl, key, now);
    if (disposition == OutputDisposition.BUFFER_BOUNDARY) bufferBoundaryAccessUnit(frame);
    return disposition;
  }
  void beginBoundaryDrain() {
    if (finished || !firstKeyFrameForwarded || boundaryDrainActive) {
      throw new IllegalStateException("startup primer boundary drain is not available");
    }
    boundaryDrainActive = true;
    boundaryAccessUnit = null;
    boundaryAccessUnitForwarded = false;
  }
  void bufferBoundaryAccessUnit(TicketH264FrameRecord frame) {
    // The current adapter evaluates its frame argument before admitting the state transition.
    boolean validFrame = frame != null && frame.payload.length != 0;
    if (!boundaryDrainActive || !validFrame) {
      throw new IllegalStateException("startup primer boundary access unit is not valid");
    }
    boundaryAccessUnit = frame;
  }
  TicketH264FrameRecord completeBoundaryDrain() {
    if (!boundaryDrainActive) return null;
    boundaryDrainActive = false;
    TicketH264FrameRecord selected = boundaryAccessUnit;
    boundaryAccessUnit = null;
    return selected;
  }
  void noteBoundaryAccessUnitForwarded() { boundaryAccessUnitForwarded = true; }
  void finish() { boundaryDrainActive = false; boundaryAccessUnit = null; finished = true; }
  void beginFallbackWait() { fallbackWaitingForFirstKeyFrame = true; }
  boolean firstKeyFrameForwarded() { return firstKeyFrameForwarded; }
  boolean fallbackWaitingForFirstKeyFrame() { return fallbackWaitingForFirstKeyFrame; }
  boolean boundaryDrainActive() { return boundaryDrainActive; }
  boolean boundaryAccessUnitForwarded() { return boundaryAccessUnitForwarded; }
  boolean finished() { return finished; }
  int inputLimit() { return inputLimit; }
  int inputPosts() { return inputPosts; }
  int mediaOutputs() { return mediaOutputs; }
  long lastInputAtMillis() { return lastInputAtMillis; }
}
