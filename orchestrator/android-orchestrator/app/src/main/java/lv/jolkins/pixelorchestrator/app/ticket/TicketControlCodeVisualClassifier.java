package lv.jolkins.pixelorchestrator.app.ticket;

/**
 * Classifies the fixed-size, sanitized visual probe produced by the rooted ticket capture helper.
 *
 * <p>This class intentionally has no Android dependencies so its production thresholds can be
 * exercised by ordinary JVM unit tests.</p>
 */
public final class TicketControlCodeVisualClassifier {
  public static final int SAMPLE_WIDTH = 48;
  public static final int SAMPLE_HEIGHT = 72;

  public static final String CONTROL_POPUP = "control_popup";
  public static final String CONTROL_POPUP_STATIC_READY = "control_popup_static_ready";
  public static final String CONTROL_POPUP_KEYBOARD_READY = "control_popup_keyboard_ready";
  public static final String GENERATED = "generated";
  public static final String RAW_TICKET = "raw_ticket";
  public static final String UNKNOWN = "unknown";

  private TicketControlCodeVisualClassifier() {}

  public static String classify(int[] pixels) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) {
      return UNKNOWN;
    }
    if (frameHasControlCodeInputPopup(pixels)) {
      return CONTROL_POPUP;
    }
    if (frameHasGeneratedControlCodeResultChip(pixels)) {
      return GENERATED;
    }
    if (frameHasRawTicketCodeGraphic(pixels)) {
      return RAW_TICKET;
    }
    return UNKNOWN;
  }

  /**
   * Classifies the surface after the generated control-code row has been closed.
   *
   * <p>The ordinary ticket and the generated-code view share the same top header, so only the
   * inline dark result row that owns the small close X may prove generated state. This dedicated
   * cleanup entry point keeps that recovery contract explicit.</p>
   */
  public static String classifyForCleanup(int[] pixels) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) {
      return UNKNOWN;
    }
    if (frameHasControlCodeInputPopup(pixels)) {
      return CONTROL_POPUP;
    }
    if (frameHasGeneratedControlCodeResultChip(pixels)) {
      return GENERATED;
    }
    if (frameHasRawTicketCodeGraphic(pixels)) {
      return RAW_TICKET;
    }
    return UNKNOWN;
  }

  /**
   * Proves which stable popup layout and orange submit button are visible. The normal request
   * path uses the static layout so the keyboard never needs to open; the shifted result remains
   * distinguishable for recovery and diagnostics.
   */
  public static String classifySubmitLayout(int[] pixels) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) {
      return UNKNOWN;
    }
    if (frameHasStaticReadyControlCodePopup(pixels)) {
      return CONTROL_POPUP_STATIC_READY;
    }
    if (frameHasKeyboardReadyControlCodePopup(pixels)) {
      return CONTROL_POPUP_KEYBOARD_READY;
    }
    return UNKNOWN;
  }

  private static boolean frameHasStaticReadyControlCodePopup(int[] pixels) {
    VisualStats dialog = visualStats(pixels, 8, 30, 40, 45);
    boolean dialogVisible = dialog.mean >= 125.0 &&
      dialog.lightRatio >= 0.46 &&
      dialog.darkRatio <= 0.28 &&
      dialog.contrast <= 95.0;
    return dialogVisible && frameHasControlCodePopupOrangeOkButton(pixels);
  }

  private static boolean frameHasControlCodeInputPopup(int[] pixels) {
    VisualStats dialog = visualStats(pixels, 8, 30, 40, 45);
    VisualStats inputLine = visualStats(pixels, 13, 38, 36, 41);
    VisualStats shiftedDialog = visualStats(pixels, 8, 16, 40, 30);
    VisualStats shiftedInputLine = visualStats(pixels, 13, 21, 36, 25);
    boolean dialogVisible = dialog.mean >= 125.0 &&
      dialog.lightRatio >= 0.46 &&
      dialog.darkRatio <= 0.28 &&
      dialog.contrast <= 95.0;
    boolean inputLineVisible = inputLine.darkRatio >= 0.08 &&
      inputLine.contrast >= 22.0;
    boolean shiftedDialogVisible = shiftedDialog.mean >= 125.0 &&
      shiftedDialog.lightRatio >= 0.46 &&
      shiftedDialog.darkRatio <= 0.28 &&
      shiftedDialog.contrast <= 95.0;
    boolean shiftedInputLineVisible = shiftedInputLine.darkRatio >= 0.08 &&
      shiftedInputLine.contrast >= 22.0;
    return (dialogVisible && (frameHasControlCodePopupOrangeOkButton(pixels) || inputLineVisible)) ||
      (shiftedDialogVisible && (frameHasShiftedControlCodePopupOrangeOkButton(pixels) || shiftedInputLineVisible));
  }

  private static boolean frameHasKeyboardReadyControlCodePopup(int[] pixels) {
    VisualStats shiftedDialog = visualStats(pixels, 8, 16, 40, 30);
    boolean shiftedDialogVisible = shiftedDialog.mean >= 125.0 &&
      shiftedDialog.lightRatio >= 0.46 &&
      shiftedDialog.darkRatio <= 0.28 &&
      shiftedDialog.contrast <= 95.0;
    return shiftedDialogVisible && frameHasShiftedControlCodePopupOrangeOkButton(pixels);
  }

  private static boolean frameHasControlCodePopupOrangeOkButton(int[] pixels) {
    return frameHasOrangeControlCodePopupButton(pixels, 39, 44);
  }

  private static boolean frameHasShiftedControlCodePopupOrangeOkButton(int[] pixels) {
    return frameHasOrangeControlCodePopupButton(pixels, 24, 29);
  }

  private static boolean frameHasOrangeControlCodePopupButton(int[] pixels, int top, int bottom) {
    int sampled = 0;
    int orange = 0;
    for (int y = top; y < bottom; y++) {
      for (int x = 31; x < 42; x++) {
        int pixel = pixelAt(pixels, x, y);
        int red = (pixel >> 16) & 0xff;
        int green = (pixel >> 8) & 0xff;
        int blue = pixel & 0xff;
        if (red >= 155 && green >= 80 && green <= 190 && blue <= 95 && red - green >= 20 && green - blue >= 25) {
          orange += 1;
        }
        sampled += 1;
      }
    }
    return sampled > 0 && orange / (double) sampled >= 0.08;
  }

  private static boolean frameHasGeneratedControlCodeResultChip(int[] pixels) {
    if (!frameHasTicketDetailBase(pixels)) {
      return false;
    }
    int sampled = 0;
    int dark = 0;
    int light = 0;
    long sum = 0L;
    long sumSquares = 0L;
    int chipRows = 0;
    for (int y = 36; y < 40; y++) {
      int rowDark = 0;
      for (int x = 7; x < SAMPLE_WIDTH - 7; x++) {
        int luminance = luminance(pixelAt(pixels, x, y));
        sum += luminance;
        sumSquares += (long) luminance * luminance;
        if (luminance <= 80) {
          dark += 1;
          rowDark += 1;
        }
        if (luminance >= 175) {
          light += 1;
        }
        sampled += 1;
      }
      if (rowDark >= 30) {
        chipRows += 1;
      }
    }
    if (sampled == 0) {
      return false;
    }
    double mean = sum / (double) sampled;
    double variance = (sumSquares / (double) sampled) - (mean * mean);
    double contrast = Math.sqrt(Math.max(0.0, variance));
    double darkRatio = dark / (double) sampled;
    double lightRatio = light / (double) sampled;
    return darkRatio >= 0.58 &&
      lightRatio >= 0.02 &&
      lightRatio <= 0.42 &&
      contrast >= 25.0 &&
      chipRows >= 3;
  }

  private static boolean frameHasRawTicketCodeGraphic(int[] pixels) {
    VisualStats separator = visualStats(pixels, 7, 36, 41, 40);
    return frameHasTicketDetailBase(pixels) &&
      separator.lightRatio >= 0.50 &&
      separator.darkRatio >= 0.04 &&
      separator.darkRatio <= 0.45 &&
      separator.contrast >= 35.0;
  }

  private static boolean frameHasTicketDetailBase(int[] pixels) {
    VisualStats code = visualStats(pixels, 8, 14, 40, 34);
    return frameHasTicketDetailHeader(pixels) &&
      code.darkRatio >= 0.14 &&
      code.lightRatio >= 0.18 &&
      code.contrast >= 45.0;
  }

  private static boolean frameHasTicketDetailHeader(int[] pixels) {
    VisualStats label = visualStats(pixels, 2, 2, 19, 7);
    VisualStats topBand = visualStats(pixels, 0, 0, SAMPLE_WIDTH, 10);
    int redSamples = 0;
    int redPixels = 0;
    for (int y = 8; y < 15; y++) {
      for (int x = 1; x < SAMPLE_WIDTH - 1; x++) {
        int pixel = pixelAt(pixels, x, y);
        int red = (pixel >> 16) & 0xff;
        int green = (pixel >> 8) & 0xff;
        int blue = pixel & 0xff;
        if (red >= 135 && red - green >= 25 && red - blue >= 35 && green <= 110 && blue <= 115) {
          redPixels += 1;
        }
        redSamples += 1;
      }
    }
    double redRatio = redSamples == 0 ? 0.0 : redPixels / (double) redSamples;
    boolean labelPillVisible = label.mean >= 150.0 &&
      label.lightRatio >= 0.48 &&
      label.darkRatio <= 0.34 &&
      label.contrast <= 115.0;
    boolean ticketHeaderShape = topBand.lightRatio >= 0.10 &&
      topBand.darkRatio >= 0.10 &&
      redRatio >= 0.24;
    return labelPillVisible && ticketHeaderShape;
  }

  private static VisualStats visualStats(int[] pixels, int left, int top, int right, int bottom) {
    int sampled = 0;
    int dark = 0;
    int light = 0;
    long sum = 0L;
    long sumSquares = 0L;
    for (int y = Math.max(0, top); y < Math.min(SAMPLE_HEIGHT, bottom); y++) {
      for (int x = Math.max(0, left); x < Math.min(SAMPLE_WIDTH, right); x++) {
        int luminance = luminance(pixelAt(pixels, x, y));
        sum += luminance;
        sumSquares += (long) luminance * luminance;
        if (luminance <= 80) {
          dark += 1;
        }
        if (luminance >= 175) {
          light += 1;
        }
        sampled += 1;
      }
    }
    if (sampled == 0) {
      return new VisualStats(0.0, 0.0, 0.0, 0.0);
    }
    double mean = sum / (double) sampled;
    double variance = (sumSquares / (double) sampled) - (mean * mean);
    return new VisualStats(
      mean,
      Math.sqrt(Math.max(0.0, variance)),
      dark / (double) sampled,
      light / (double) sampled
    );
  }

  private static int pixelAt(int[] pixels, int x, int y) {
    return pixels[y * SAMPLE_WIDTH + x];
  }

  private static int luminance(int pixel) {
    int red = (pixel >> 16) & 0xff;
    int green = (pixel >> 8) & 0xff;
    int blue = pixel & 0xff;
    return (red * 299 + green * 587 + blue * 114) / 1000;
  }

  private static final class VisualStats {
    final double mean;
    final double contrast;
    final double darkRatio;
    final double lightRatio;

    VisualStats(double mean, double contrast, double darkRatio, double lightRatio) {
      this.mean = mean;
      this.contrast = contrast;
      this.darkRatio = darkRatio;
      this.lightRatio = lightRatio;
    }
  }
}
