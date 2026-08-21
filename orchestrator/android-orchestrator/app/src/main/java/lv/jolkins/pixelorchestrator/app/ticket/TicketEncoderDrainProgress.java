package lv.jolkins.pixelorchestrator.app.ticket;

/** Classifies encoder output without treating codec setup bytes as a captured frame. */
final class TicketEncoderDrainProgress {
  private TicketEncoderDrainProgress() {
  }

  static boolean isEncodedFrameOutput(int size, boolean codecConfig, boolean keyFrame) {
    return size > 0 && (!codecConfig || keyFrame);
  }
}
