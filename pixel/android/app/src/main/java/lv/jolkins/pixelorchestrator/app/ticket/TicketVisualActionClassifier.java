package lv.jolkins.pixelorchestrator.app.ticket;

import java.time.LocalDate;
import java.time.ZoneId;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

/** Fixed-size, phone-local visual state and action-anchor classifier for Ticket action v3. */
public final class TicketVisualActionClassifier {
  public static final int PROBE_WIDTH = 384;
  public static final int PROBE_HEIGHT = 576;
  public static final int DETAIL_VALIDITY_WIDTH = PROBE_WIDTH * 2 * 3 / 4;
  public static final int DETAIL_VALIDITY_HEIGHT = PROBE_HEIGHT * 2 * 7 / 72;
  public static final int SAMPLE_WIDTH = 192;
  public static final int SAMPLE_HEIGHT = 288;
  private static final int LIST_CONTROL_FIRST_ROW = 40;
  private static final int HEADER_CONTROL_END_ROW = 60;
  private static final int LIST_CONTROL_END_ROW = SAMPLE_HEIGHT - 30;
  private static final int MAX_LIST_OPENER_HEIGHT = 32;

  public static final class Bounds {
    public final int left;
    public final int top;
    public final int right;
    public final int bottom;

    Bounds(int left, int top, int right, int bottom) {
      this.left = left;
      this.top = top;
      this.right = right;
      this.bottom = bottom;
    }

    String wire() { return left + "," + top + "," + right + "," + bottom; }
  }

  private static final class EmptyTicketsDetection {
    final Bounds singleUseTabTarget;
    final Bounds timeTabTarget;
    final Bounds timeLabelGlyph;
    final boolean timeTicketsSelected;

    EmptyTicketsDetection(
      Bounds singleUseTabTarget,
      Bounds timeTabTarget,
      Bounds timeLabelGlyph,
      boolean timeTicketsSelected
    ) {
      this.singleUseTabTarget = singleUseTabTarget;
      this.timeTabTarget = timeTabTarget;
      this.timeLabelGlyph = timeLabelGlyph;
      this.timeTicketsSelected = timeTicketsSelected;
    }
  }

  public static final class Card {
    public final Bounds bounds;
    public final Bounds registrationBounds;
    public final Bounds activatedDetailBounds;
    public final String anchor;
    public final boolean latest;
    public final boolean validityCurrent;
    public final long validityDay;
    public final boolean pastEnd;
    private final int dateCenterY;

    Card(
      Bounds bounds,
      Bounds registrationBounds,
      Bounds activatedDetailBounds,
      String anchor,
      boolean latest,
      boolean validityCurrent,
      long validityDay,
      boolean pastEnd,
      int dateCenterY
    ) {
      this.bounds = bounds;
      this.registrationBounds = registrationBounds;
      this.activatedDetailBounds = activatedDetailBounds;
      this.anchor = anchor;
      this.latest = latest;
      this.validityCurrent = validityCurrent;
      this.validityDay = validityDay;
      this.pastEnd = pastEnd;
      this.dateCenterY = dateCenterY;
    }
  }

  public static final class Result {
    public final String state;
    /** Private visual identity; only backBounds grants dismissal of a proved notice. */
    public final String currentAnchor;
    public String detailCardAnchor = "";
    public Boolean detailValidityCurrent = null;
    public Long detailValidityDay = null;
    public boolean detailPastEnd;
    public final Bounds sliderBounds;
    public final Bounds controlCodeBounds;
    public final Bounds backBounds;
    public final Bounds ticketsTabBounds;
    public final Bounds timeTicketsTabBounds;
    public final List<Card> cards;
    /** Provisional unused-detail opener; never a dated card or registration authority. */
    public Bounds discoveryBounds;
    /** The list edge obscures a potentially latest opener or its date. */
    public String listOpenerClip = "";
    private Bounds nearTopOpenerNeedsDate;
    private ProbeDiagnostics diagnostics = new ProbeDiagnostics(false);

    /** Counts and durations only; deliberately excluded from visual identity and action wire. */
    public String diagnosticWire() { return diagnostics.wire(); }
    String dateWorkDiagnosticWire() { return diagnostics.dateWork == null ? "" : " " + diagnostics.dateWork.wire(); }

    Result(String state, String currentAnchor, Bounds sliderBounds, Bounds controlCodeBounds, Bounds backBounds, List<Card> cards) {
      this(state, currentAnchor, sliderBounds, controlCodeBounds, backBounds, null, null, cards);
    }

    Result(String state, String currentAnchor, Bounds sliderBounds, Bounds controlCodeBounds, Bounds backBounds, Bounds ticketsTabBounds, List<Card> cards) {
      this(state, currentAnchor, sliderBounds, controlCodeBounds, backBounds, ticketsTabBounds, null, cards);
    }

    Result(String state, String currentAnchor, Bounds sliderBounds, Bounds controlCodeBounds, Bounds backBounds, Bounds ticketsTabBounds, Bounds timeTicketsTabBounds, List<Card> cards) {
      this.state = state;
      this.currentAnchor = currentAnchor;
      this.sliderBounds = sliderBounds;
      this.controlCodeBounds = controlCodeBounds;
      this.backBounds = backBounds;
      this.ticketsTabBounds = ticketsTabBounds;
      this.timeTicketsTabBounds = timeTicketsTabBounds;
      this.cards = cards;
    }

    public String wire() {
      StringBuilder value = new StringBuilder();
      value.append("state=").append(state);
      if (!currentAnchor.isEmpty()) value.append(" anchor=").append(currentAnchor);
      if (!detailCardAnchor.isEmpty()) value.append(" detail_card=").append(detailCardAnchor);
      if (detailValidityDay != null) value.append(" detail_valid_day=").append(detailValidityDay).append(" detail_valid_current=")
        .append(detailValidityCurrent == null ? "unknown" : detailValidityCurrent);
      if (detailPastEnd) value.append(" detail_past_end=true");
      if (sliderBounds != null) value.append(" slider=").append(sliderBounds.wire());
      if (controlCodeBounds != null) value.append(" control=").append(controlCodeBounds.wire());
      if (backBounds != null) value.append(" back=").append(backBounds.wire());
      if (ticketsTabBounds != null) value.append(" tickets=").append(ticketsTabBounds.wire());
      if (timeTicketsTabBounds != null) value.append(" time=").append(timeTicketsTabBounds.wire());
      if (discoveryBounds != null) value.append(" discovery=").append(discoveryBounds.wire());
      if (!listOpenerClip.isEmpty()) value.append(" list_opener_clip=").append(listOpenerClip);
      if (!cards.isEmpty()) {
        value.append(" cards=");
        for (int index = 0; index < cards.size(); index++) {
          if (index > 0) value.append(';');
          Card card = cards.get(index);
          value.append(card.anchor).append('@').append(card.bounds.wire()).append('@');
          value.append(card.registrationBounds == null ? "-" : card.registrationBounds.wire());
          value.append('@');
          value.append(card.activatedDetailBounds == null ? "-" : card.activatedDetailBounds.wire());
          value.append('@').append(card.latest ? '1' : '0')
            .append('@').append(card.validityCurrent ? '1' : '0').append('@').append(card.validityDay);
          if (card.pastEnd) value.append("@example_channel");
        }
      }
      return value.toString();
    }
  }

  private static final class NavigationGlyphStats {
    int pixels = 0;
    int left = SAMPLE_WIDTH;
    int top = SAMPLE_HEIGHT;
    int right = -1;
    int bottom = -1;

    void add(int x, int y) {
      pixels += 1;
      left = Math.min(left, x);
      top = Math.min(top, y);
      right = Math.max(right, x + 1);
      bottom = Math.max(bottom, y + 1);
    }

    int width() { return right - left; }
    int height() { return bottom - top; }
    int area() { return width() * height(); }
    boolean present() { return right > left && bottom > top; }
  }

  private TicketVisualActionClassifier() {}

  private static final class ProbeDiagnostics {
    final boolean full;
    int dateRanges = -1, controls = -1, cards = -1, associatedControls = -1;
    long classifierUs, dateUs;
    TicketVisualDateGlyphRecognizer.Work dateWork;
    EmptyTicketsDetection listDateResampleTabs;
    List<TicketVisualDateGlyphRecognizer.DateRange> listDatesToKeep = Collections.emptyList();
    ProbeDiagnostics(boolean full) { this.full = full; }
    String wire() {
      return "probe_mode=" + (full ? "full" : "current") + " date_ranges_count=" + dateRanges +
        " controls_count=" + controls + " candidate_cards_count=" + cards +
        " associated_controls_count=" + associatedControls + " classifier_us=" + bounded(classifierUs) +
        " date_reader_us=" + bounded(dateUs);
    }
    private static long bounded(long value) { return Math.min(60_000_000L, Math.max(0L, value)); }
  }

  public static Result classify(int[] pixels) {
    return classifyFrame(pixels, true).result;
  }

  /** Current surface proof without dated-card recognition. */
  public static Result classifyCurrent(int[] pixels) {
    return classifyFrame(pixels, false).result;
  }

  /** Ticket view and independent bottom-tab proof taken from the same sampled picture. */
  public static final class FrameVerdict {
    public Result result;
    public final String selectedTab;
    private final int[] listGeometry;
    private final List<Bounds> listOpeners;

    FrameVerdict(Result result, String selectedTab, int[] geometry, List<Bounds> openers) {
      this.result = result;
      this.selectedTab = selectedTab;
      this.listGeometry = needsListDateResample(result) ? geometry : null;
      this.listOpeners = listGeometry == null ? Collections.emptyList() : openers;
    }
  }

  public static FrameVerdict classifyFrame(int[] pixels, boolean resolveTicketList) {
    ProbeDiagnostics diagnostics = new ProbeDiagnostics(resolveTicketList);
    long started = System.nanoTime();
    int[] geometry = geometryPixels(pixels);
    int navBackground = geometry == null ? 0 : navigationBackground(geometry);
    Bounds home = geometry == null ? null : detectViviHome(geometry, navBackground);
    List<Bounds> registrationBands = geometry == null ? Collections.emptyList() : yellowBands(geometry);
    Result result = classifyWithGeometry(pixels, geometry, resolveTicketList, diagnostics, navBackground, home, registrationBands);
    diagnostics.classifierUs = Math.max(0L, (System.nanoTime() - started) / 1_000L - diagnostics.dateUs);
    result.diagnostics = diagnostics;
    return new FrameVerdict(result, geometry == null ? "" : selectedBottomNavigationTab(geometry, navBackground, home), geometry, registrationBands);
  }

  /**
   * Returns the one proved selected ViVi bottom tab without consulting any page-body pixels.
   *
   * <p>Exactly one lower glyph must be orange and the other three must independently retain
   * their neutral silhouettes. This route-only result is carried beside the richer Ticket view
   * classification so changing news, cards, headers, and account content cannot redirect the
   * non-destructive account flow.</p>
   */
  public static String selectedBottomNavigationTab(int[] pixels) {
    int[] geometryPixels = geometryPixels(pixels);
    if (geometryPixels == null) return "";
    int background = navigationBackground(geometryPixels);
    return selectedBottomNavigationTab(geometryPixels, background, detectViviHome(geometryPixels, background));
  }

  private static String selectedBottomNavigationTab(int[] geometryPixels, int navBackground, Bounds home) {
    if (home != null) return "home";
    if (detectViviProfile(geometryPixels, navBackground)) return "profile";
    if (detectViviOtherBottomTab(geometryPixels, false, navBackground)) return "menu";
    if (detectViviOtherBottomTab(geometryPixels, true, navBackground)) return "tickets";
    return "";
  }

  private static Result classifyWithGeometry(int[] pixels, int[] geometryPixels,
      boolean resolveTicketList, ProbeDiagnostics diagnostics, int navBackground, Bounds home, List<Bounds> registrationBands) {
    if (pixels == null || geometryPixels == null) {
      return unknown();
    }
    int[] headerGeometryPixels = pixels.length == PROBE_WIDTH * PROBE_HEIGHT
      ? preserveProbeHeaderContrast(pixels, geometryPixels)
      : geometryPixels;
    int[] compact = downsample(geometryPixels, SAMPLE_WIDTH, SAMPLE_HEIGHT,
      TicketControlCodeVisualClassifier.SAMPLE_WIDTH,
      TicketControlCodeVisualClassifier.SAMPLE_HEIGHT);
    boolean popup = TicketControlCodeVisualClassifier.frameHasControlCodeInputPopup(compact);
    boolean coarseDetailBase = !popup && TicketControlCodeVisualClassifier.frameHasTicketDetailBase(compact);
    boolean generated = coarseDetailBase && TicketControlCodeVisualClassifier.detailHasGeneratedControlCodeResultChip(compact);
    String slider = TicketControlCodeVisualClassifier.registrationSliderBounds(compact);
    Bounds back = detectDetailCloseBounds(headerGeometryPixels);
    diagnostics.controls = Math.min(64, registrationBands.size());
    boolean strongListChrome = hasStrongTicketListChrome(geometryPixels);
    Result notice = home != null || !generated ? detectViviNotice(pixels, geometryPixels) : null;
    // A proved detail with a slider and no list chrome reaches the detail branch even on
    // a login-color match. Only a possible notice can still depend on that match here.
    boolean login = home == null && (notice != null || !coarseDetailBase || slider.isEmpty() || strongListChrome)
      && looksLikeLogin(geometryPixels);
    if (notice != null && !login) return notice;

    // Four undimmed navigation glyphs prove the Home route before interpreting its changing
    // public body as a ticket, slider or coarse popup/result/login color match. An exact-X
    // notice above still owns its interruption; a modal scrim defeats Home proof. Login and
    // input/result views without this route retain their existing fail-closed classification.
    if (home != null) {
      return new Result(
        "vivi_home",
        "",
        null,
        null,
        null,
        home,
        new ArrayList<>()
      );
    }

    // The current list can contain a large ticket card whose orange action button and nearby dark
    // marker resemble the detail slider after reduction. Prove the separated tab underline and
    // card-header bands first, then keep all list-shaped frames out of the detail fallback.
    if (strongListChrome && !resolveTicketList) {
      return new Result("ticket_list", "", null, null, back, new ArrayList<>());
    }
    // The compatibility detail match can mistake a clipped card header and its text for Aztec.
    boolean verifyListDespiteCoarseDetail = coarseDetailBase && back == null && slider.isEmpty() &&
      !login && !generated && !popup &&
      detectViviOtherBottomTab(geometryPixels, true, navBackground);
    EmptyTicketsDetection listTabs = (strongListChrome ||
      (!coarseDetailBase || verifyListDespiteCoarseDetail) && !login && !generated)
      ? detectTicketsTabs(geometryPixels, false, navBackground) : null;
    boolean pinnedListOverridesCoarseDetail = verifyListDespiteCoarseDetail && listTabs != null;
    boolean hasTicketDetailBase = coarseDetailBase && !pinnedListOverridesCoarseDetail;
    // A scrolled card header can leave the top band. Require the pinned undimmed tabs,
    // a readable dated card below them, and the same detail/overlay exclusions.
    boolean tabChromeSafe = listTabs != null && !hasTicketDetailBase &&
      (back == null || isTimeTicketsLabelCloseAlias(pixels, back, listTabs)) &&
      !login && !generated;
    // A fragment extending through a search edge is never a tap target. The pinned tabs
    // and selected bottom route independently prove its list and selected tab.
    boolean clippingRouteProved = resolveTicketList && tabChromeSafe && back == null && slider.isEmpty() &&
      !popup && detectViviOtherBottomTab(geometryPixels, true, navBackground);
    int clippedTopEnd = LIST_CONTROL_FIRST_ROW;
    int clippedBottomStart = LIST_CONTROL_END_ROW;
    if (clippingRouteProved) {
      while (clippedTopEnd < LIST_CONTROL_FIRST_ROW + MAX_LIST_OPENER_HEIGHT &&
          longestRegistrationRun(geometryPixels, clippedTopEnd) >= SAMPLE_WIDTH * 2 / 3) clippedTopEnd++;
      while (clippedBottomStart > LIST_CONTROL_END_ROW - MAX_LIST_OPENER_HEIGHT &&
          longestRegistrationRun(geometryPixels, clippedBottomStart - 1) >= SAMPLE_WIDTH * 2 / 3) {
        clippedBottomStart--;
      }
    }
    if (resolveTicketList && (strongListChrome || tabChromeSafe)) {
      LocalDate today = LocalDate.now(ZoneId.of("Europe/Riga"));
      diagnostics.dateWork = new TicketVisualDateGlyphRecognizer.Work();
      long dateStarted = System.nanoTime();
      List<TicketVisualDateGlyphRecognizer.DateRange> dates = (pixels.length == PROBE_WIDTH * PROBE_HEIGHT
          ? scaleDateRanges(
            TicketVisualDateGlyphRecognizer.recognize(pixels, PROBE_WIDTH, PROBE_HEIGHT, diagnostics.dateWork),
            PROBE_HEIGHT,
            SAMPLE_HEIGHT
          )
          : TicketVisualDateGlyphRecognizer.recognize(pixels, SAMPLE_WIDTH, SAMPLE_HEIGHT, diagnostics.dateWork));
      diagnostics.dateUs = (System.nanoTime() - dateStarted) / 1_000L;
      diagnostics.dateRanges = Math.min(64, dates.size());
      List<Card> cards = detectCards(geometryPixels, dates, registrationBands, today);
      diagnostics.cards = Math.min(64, cards.size());
      diagnostics.associatedControls = Math.min(64, cards.stream().mapToInt(card ->
        (card.registrationBounds == null ? 0 : 1) + (card.activatedDetailBounds == null ? 0 : 1)).sum());
      boolean clippedTop = clippedTopEnd >= LIST_CONTROL_FIRST_ROW + 2 &&
        clippedTopEnd < LIST_CONTROL_FIRST_ROW + MAX_LIST_OPENER_HEIGHT;
      boolean clippedBottom = clippedBottomStart > LIST_CONTROL_END_ROW - MAX_LIST_OPENER_HEIGHT &&
        clippedBottomStart <= LIST_CONTROL_END_ROW - 2 &&
        (diagnostics.dateWork.conflictedRows > 0 || clippedBottomCouldBeLatest(clippedBottomStart, cards, dates, today));
      // This opener is fully visible, but its standard date area overlaps the pinned tabs.
      // When a same-frame native date succeeds, that normal opener proof supersedes the clip.
      List<Bounds> undatedNearTop = clippingRouteProved && !clippedTop ? registrationBands.stream()
        .filter(opener -> opener.top < 64 && unmatchedWideOpener(opener, cards)).limit(2)
        .collect(java.util.stream.Collectors.toList()) : Collections.emptyList();
      Bounds nearTopOpenerNeedsDate = undatedNearTop.size() == 1 ? undatedNearTop.get(0) : null;
      String listOpenerClip = undatedNearTop.size() > 1 ? "ambiguous" : clippedTop || nearTopOpenerNeedsDate != null
        ? (clippedBottom ? "both" : "top") : (clippedBottom ? "bottom" : "");
      boolean hasListRegistrationGeometry = cards.stream()
        .anyMatch(card -> card.registrationBounds != null);
      // A registered card's separate next-journey button can match the coarse popup boxes.
      // The undimmed list/tab chrome, rather than those body colors, owns this route.
      Bounds discovery = strongListChrome && tabChromeSafe && registrationBands.size() == 1
        ? registrationBands.get(0) : null;
      if (discovery != null && (discovery.left < 8 || discovery.right > SAMPLE_WIDTH - 8 ||
          discovery.right - discovery.left < SAMPLE_WIDTH * 2 / 3 || discovery.top < 64 ||
          discovery.bottom > SAMPLE_HEIGHT - 36 || discovery.bottom - discovery.top > 32)) discovery = null;
      if (strongListChrome && hasListRegistrationGeometry || tabChromeSafe && !cards.isEmpty()) {
        Result result = new Result("ticket_list", "", null, null, back,
          tabChromeSafe && listTabs.timeTicketsSelected ? listTabs.singleUseTabTarget : null,
          tabChromeSafe && !listTabs.timeTicketsSelected ? listTabs.timeTabTarget : null,
          cards);
        result.discoveryBounds = discovery;
        result.listOpenerClip = listOpenerClip;
        result.nearTopOpenerNeedsDate = nearTopOpenerNeedsDate;
        if (tabChromeSafe && pixels.length == PROBE_WIDTH * PROBE_HEIGHT && registrationBands.stream()
            .anyMatch(opener -> unmatchedWideOpener(opener, cards))) diagnostics.listDatesToKeep = dates;
        return result;
      }
      // An old activated card can leave the Time-tickets list with no registration control.
      // Prove its tab chrome before allowing redetection to leave the list; no card gains a tap.
      if (tabChromeSafe && (strongListChrome || !listOpenerClip.isEmpty())) {
        Result result = new Result("ticket_list", "", null, null, null,
          listTabs.timeTicketsSelected ? listTabs.singleUseTabTarget : null,
          listTabs.timeTicketsSelected ? null : listTabs.timeTabTarget,
          new ArrayList<>());
        result.discoveryBounds = discovery;
        result.listOpenerClip = listOpenerClip;
        result.nearTopOpenerNeedsDate = nearTopOpenerNeedsDate;
        return result;
      }
      if (tabChromeSafe && cards.isEmpty()) diagnostics.listDateResampleTabs = listTabs;
      if (strongListChrome) return unknown();
    }

    EmptyTicketsDetection emptyTickets = slider.isEmpty() && !hasTicketDetailBase && !login && !generated &&
      !popup ? detectTicketsTabs(geometryPixels, true, navBackground) : null;
    Bounds timeTicketsTab = emptyTickets == null
      ? null
      : emptyTickets.timeTabTarget;
    // The right Time-tickets label can resemble the compact detail X after the high-resolution
    // header contrast pass. Suppress that conflict only when the candidate's centre stays inside
    // the unpadded label glyph and no native sample phase proves a real X. A genuine X at the same
    // location or elsewhere remains a blocker, as do popup, result, login, slider, and every shell
    // conflict.
    boolean closeIsAbsentOrTimeLabelAlias = back == null ||
      (emptyTickets != null && isTimeTicketsLabelCloseAlias(pixels, back, emptyTickets));
    if (emptyTickets != null && closeIsAbsentOrTimeLabelAlias) {
      return new Result(
        emptyTickets.timeTicketsSelected ? "tickets_time_empty" : "tickets_single_use_empty",
        "",
        null,
        null,
        null,
        emptyTickets.timeTicketsSelected ? emptyTickets.singleUseTabTarget : null,
        emptyTickets.timeTicketsSelected ? null : timeTicketsTab,
        new ArrayList<>()
      );
    }

    // Route proof can keep viewing live without granting an input target.
    if (pinnedListOverridesCoarseDetail ||
        !resolveTicketList && tabChromeSafe && detectViviOtherBottomTab(geometryPixels, true, navBackground)) {
      return new Result("ticket_list", "", null, null, null, new ArrayList<>());
    }

    // A wide orange band and nearby dark patch are not detail authority on their own. The same
    // fresh frame must also contain the ticket-detail graphic or its unique top-right close;
    // otherwise an incomplete/redesigned list remains unknown and cannot publish authorization.
    // The close alternative preserves proof while ViVi rotates the dynamic code graphic.
    if (!slider.isEmpty() && (hasTicketDetailBase || back != null)) {
      return new Result(
        "unactivated_detail",
        detailVisualAnchor(geometryPixels),
        refineRegistrationSliderBounds(geometryPixels, scaleBounds(slider), registrationBands),
        detectControlCodeButton(headerGeometryPixels),
        back,
        new ArrayList<>()
      );
    }
    if (!slider.isEmpty()) {
      return unknown();
    }
    // The compatibility activated-detail classifier deliberately tolerates the old dark status
    // strip. A proved close glyph inside that strip is instead an already-open generated result
    // and must block a new popup transaction.
    if (generated && !TicketControlCodeVisualClassifier.generatedResultCloseBounds(compact).isEmpty()) {
      return new Result("blocked", "", null, null, null, new ArrayList<>());
    }
    if (hasTicketDetailBase) {
      return new Result("activated_detail", detailVisualAnchor(geometryPixels), null, detectControlCodeButton(headerGeometryPixels), back, new ArrayList<>());
    }
    if (login) {
      return new Result("login_required", "", null, null, null, new ArrayList<>());
    }
    if (popup ||
        generated) {
      return new Result("blocked", "", null, null, null, new ArrayList<>());
    }
    if (detectViviProfile(geometryPixels, navBackground)) {
      return new Result("vivi_profile", "", null, null, null, new ArrayList<>());
    }
    if (detectViviOtherBottomTab(geometryPixels, false, navBackground)) {
      return new Result("vivi_other_tab", "", null, null, null, new ArrayList<>());
    }
    return unknown();
  }

  private static int[] geometryPixels(int[] pixels) {
    if (pixels == null) return null;
    if (pixels.length == SAMPLE_WIDTH * SAMPLE_HEIGHT) return pixels;
    if (pixels.length == PROBE_WIDTH * PROBE_HEIGHT) {
      return downsample(pixels, PROBE_WIDTH, PROBE_HEIGHT, SAMPLE_WIDTH, SAMPLE_HEIGHT);
    }
    return null;
  }

  private static List<TicketVisualDateGlyphRecognizer.DateRange> scaleDateRanges(
    List<TicketVisualDateGlyphRecognizer.DateRange> ranges,
    int sourceHeight,
    int targetHeight
  ) {
    List<TicketVisualDateGlyphRecognizer.DateRange> scaled = new ArrayList<>();
    for (TicketVisualDateGlyphRecognizer.DateRange range : ranges) {
      scaled.add(new TicketVisualDateGlyphRecognizer.DateRange(
        range.from,
        range.until,
        Math.max(0, Math.min(targetHeight - 1, range.centerY * targetHeight / sourceHeight))
      ));
    }
    return scaled;
  }

  private static Result unknown() {
    return new Result("unknown", "", null, null, null, new ArrayList<>());
  }

  private static Result detectViviNotice(int[] original, int[] pixels) {
    // The small close X needs the full probe; a coarse picture grants no dismissal.
    if (original.length != PROBE_WIDTH * PROBE_HEIGHT) return null;
    // A proved panel has two at-least-90%-amber inner edges at least this far apart.
    // Both span the central 18 columns; even the widest permitted edge has at most 16 holes.
    int firstAmberRow = -1;
    boolean spansPanel = false;
    for (int y = 15; y < SAMPLE_HEIGHT - 21 && !spansPanel; y++) {
      int center = y * SAMPLE_WIDTH + SAMPLE_WIDTH / 2;
      for (int i = center - 9; i < center + 9; i++) {
        if (!isRegistrationColor(pixels[i])) continue;
        if (firstAmberRow < 0) firstAmberRow = y;
        spansPanel = y - firstAmberRow >= SAMPLE_HEIGHT / 5 - 3;
        break;
      }
    }
    if (!spansPanel) return null;
    boolean[] amber = new boolean[pixels.length];
    for (int index = 0; index < pixels.length; index++) amber[index] = isRegistrationColor(pixels[index]);
    PixelComponent panel = null;
    for (PixelComponent part : pixelComponents(amber, new Bounds(4, 10, SAMPLE_WIDTH - 4, SAMPLE_HEIGHT - 16), false)) {
      Bounds b = part.bounds;
      if (b.right - b.left < SAMPLE_WIDTH * 3 / 5 || b.bottom - b.top < SAMPLE_HEIGHT / 5) continue;
      if (panel != null) return null;
      panel = part;
    }
    if (panel == null) return null;
    Bounds b = panel.bounds;
    int width = b.right - b.left;
    int height = b.bottom - b.top;
    if (b.left < 8 || b.right > SAMPLE_WIDTH - 8 || b.top < 14 || b.bottom > SAMPLE_HEIGHT - 20 ||
      width > SAMPLE_WIDTH * 9 / 10 || height > SAMPLE_HEIGHT * 4 / 5 ||
      Math.abs(b.left + b.right - SAMPLE_WIDTH) > 12 || panel.points.length * 100 < width * height * 78) return null;
    int edge = 0;
    int outside = 0;
    for (int y = b.top + 2; y < b.bottom - 2; y++) {
      if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + b.left + 1])) edge++;
      if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + b.right - 2])) edge++;
      if (luminance(pixels[y * SAMPLE_WIDTH + b.left - 2]) < 110) outside++;
      if (luminance(pixels[y * SAMPLE_WIDTH + b.right + 1]) < 110) outside++;
    }
    if (edge * 100 < (height - 4) * 2 * 90 || outside * 100 < (height - 4) * 2 * 90) return null;
    for (int y : new int[] {b.top + 1, b.bottom - 2}) {
      int colored = 0;
      for (int x = b.left + 2; x < b.right - 2; x++) if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) colored++;
      if (colored * 100 < (width - 4) * 90) return null;
    }
    boolean[] light = new boolean[pixels.length];
    for (int index = 0; index < pixels.length; index++) light[index] = saturation(pixels[index]) <= 48 && luminance(pixels[index]) >= 185;
    PixelComponent close = null;
    for (PixelComponent part : pixelComponents(light, b, false)) {
      if (part.points.length < 4) continue;
      if (close != null) return null;
      close = part;
    }
    if (close == null) return null;
    Bounds c = close.bounds;
    int closeWidth = c.right - c.left;
    int closeHeight = c.bottom - c.top;
    if (closeWidth < 6 || closeWidth > 16 || closeHeight < 5 || closeHeight > 16 ||
      closeWidth * 2 < closeHeight || closeHeight * 2 < closeWidth ||
      c.left < b.right - 26 || c.right > b.right - 3 || c.top < b.top + 3 || c.bottom > b.top + 30 ||
      close.points.length * 100 < closeWidth * closeHeight * 70) return null;

    int left = PROBE_WIDTH;
    int top = PROBE_HEIGHT;
    int right = -1;
    int bottom = -1;
    int count = 0;
    int[] ink = new int[(closeWidth * 2 - 4) * (closeHeight * 2 - 4)];
    for (int y = c.top * 2 + 2; y < c.bottom * 2 - 2; y++) {
      for (int x = c.left * 2 + 2; x < c.right * 2 - 2; x++) {
        int pixel = original[y * PROBE_WIDTH + x];
        if (saturation(pixel) > 64 || luminance(pixel) >= 195) continue;
        left = Math.min(left, x);
        top = Math.min(top, y);
        right = Math.max(right, x + 1);
        bottom = Math.max(bottom, y + 1);
        ink[count++] = y * PROBE_WIDTH + x;
      }
    }
    int inkWidth = right - left;
    int inkHeight = bottom - top;
    if (inkWidth < 4 || inkWidth > 12 || inkHeight < 4 || inkHeight > 12 ||
      Math.abs(inkWidth - inkHeight) > 3 || count < 7 || count * 100 > inkWidth * inkHeight * 70) return null;
    boolean[] corners = new boolean[4];
    boolean center = false;
    for (int index = 0; index < count; index++) {
      int x = ink[index] % PROBE_WIDTH - left;
      int y = ink[index] / PROBE_WIDTH - top;
      int main = Math.abs(x * (inkHeight - 1) - y * (inkWidth - 1));
      int anti = Math.abs(x * (inkHeight - 1) + y * (inkWidth - 1) - (inkWidth - 1) * (inkHeight - 1));
      if (Math.min(main, anti) > Math.max(inkWidth, inkHeight) * 2) return null;
      for (int corner = 0; corner < 4; corner++) {
        corners[corner] |= ((corner & 1) != 0 ? x * 3 >= inkWidth * 2 : x * 3 <= inkWidth) &&
          ((corner & 2) != 0 ? y * 3 >= inkHeight * 2 : y * 3 <= inkHeight);
      }
      center |= Math.abs(x * 2 - inkWidth + 1) <= 2 && Math.abs(y * 2 - inkHeight + 1) <= 2;
    }
    if (!center || !corners[0] || !corners[1] || !corners[2] || !corners[3]) return null;

    Bounds body = new Bounds(b.left + 4, b.top + 3, b.right - 4, b.bottom - 3);
    boolean[] content = new boolean[pixels.length];
    for (int index = 0; index < pixels.length; index++) {
      int x = index % SAMPLE_WIDTH;
      int y = index / SAMPLE_WIDTH;
      content[index] = !amber[index] && !(x >= c.left - 1 && x <= c.right && y >= c.top - 1 && y <= c.bottom);
    }
    for (PixelComponent part : pixelComponents(content, body, true)) {
      int partWidth = part.bounds.right - part.bounds.left;
      int partHeight = part.bounds.bottom - part.bounds.top;
      if (partHeight >= 8 || partWidth >= 16 && (partHeight >= 5 || part.points.length * 100 > partWidth * partHeight * 75)) return null;
    }
    int rows = 0;
    int bands = 0;
    boolean previous = false;
    MessageDigest digest;
    try {
      digest = MessageDigest.getInstance("SHA-256");
    } catch (NoSuchAlgorithmException unavailable) {
      return null;
    }
    for (int y = body.top; y < body.bottom; y++) {
      int colored = 0;
      for (int x = body.left; x < body.right; x++) if (content[y * SAMPLE_WIDTH + x]) colored++;
      boolean text = colored >= 3;
      if (text) rows++;
      if (text && !previous) bands++;
      previous = text;
      if (colored * 100 > (body.right - body.left) * 75) return null;
      for (int x = body.left; x < body.right; x++) digest.update((byte) (content[y * SAMPLE_WIDTH + x] ? 1 : 0));
    }
    if (rows < 10 || bands < 4) return null;
    StringBuilder anchor = new StringBuilder("n_");
    byte[] hash = digest.digest();
    for (int index = 0; index < 14; index++) anchor.append(String.format("%02x", hash[index] & 0xff));
    return new Result("vivi_notice", anchor.toString(), null, null, c, new ArrayList<>());
  }

  /** Excludes the rotating code, price and registration time from the native capture crop. */
  static Bounds detailValidityBounds(int width, int height) {
    return new Bounds(0, height * 35 / 72, width * 3 / 4, height * 42 / 72);
  }

  /** Filtered thin digits may be unreadable; an explicit conflicting reading is never retried. */
  static boolean needsListDateResample(Result result) {
    return (result.listOpenerClip.isEmpty() || result.diagnostics.controls > 0) && (result.state.equals("ticket_list") ||
      result.state.equals("unknown") && result.diagnostics.listDateResampleTabs != null) && result.diagnostics.full &&
      (result.diagnostics.dateRanges == 0 || !result.diagnostics.listDatesToKeep.isEmpty()) &&
      result.diagnostics.dateWork != null &&
      result.diagnostics.dateWork.conflictedRows == 0;
  }

  /** The native strip above one unpaired, fully visible button on the proved list. */
  static Bounds listDateStripBounds(FrameVerdict frame, int width, int height) {
    Bounds opener = listDateStripOpener(frame.result, frame.listOpeners);
    if (opener == null) return null;
    int top = Math.max(40, opener.top - 60);
    int bottom = opener.top - 5;
    if (bottom <= top) return null;
    return new Bounds(8 * width / SAMPLE_WIDTH, top * height / SAMPLE_HEIGHT,
      (SAMPLE_WIDTH - 8) * width / SAMPLE_WIDTH, bottom * height / SAMPLE_HEIGHT);
  }

  private static Bounds listDateStripOpener(Result result, List<Bounds> openers) {
    if (!needsListDateResample(result) || result.ticketsTabBounds == null &&
        result.timeTicketsTabBounds == null && result.diagnostics.listDateResampleTabs == null) return null;
    Bounds candidate = null;
    for (Bounds opener : openers) {
      if (!unmatchedWideOpener(opener, result.cards)) continue;
      if (candidate != null) return null;
      candidate = opener;
    }
    return candidate;
  }

  static Result applyListDateStrip(FrameVerdict frame, int[] datePixels, Bounds strip,
    int nativeHeight, java.time.Instant capturedAt) {
    Result result = frame.result;
    int[] geometry = frame.listGeometry;
    if (geometry == null) return result;
    List<Bounds> openers = frame.listOpeners;
    Bounds opener = listDateStripOpener(result, openers);
    if (opener == null) return result;
    long started = System.nanoTime();
    List<TicketVisualDateGlyphRecognizer.DateRange> ranges = TicketVisualDateGlyphRecognizer.recognize(
      datePixels, strip.right - strip.left, strip.bottom - strip.top, result.diagnostics.dateWork);
    long dateNanos = System.nanoTime() - started;
    result.diagnostics.dateUs += dateNanos / 1_000L;
    if (ranges.size() != 1 || result.diagnostics.dateWork.conflictedRows != 0) return result;
    TicketVisualDateGlyphRecognizer.DateRange row = ranges.get(0);
    TicketVisualDateGlyphRecognizer.DateRange recovered = new TicketVisualDateGlyphRecognizer.DateRange(
      row.from, row.until, (strip.top + row.centerY) * SAMPLE_HEIGHT / nativeHeight);
    List<TicketVisualDateGlyphRecognizer.DateRange> known = result.diagnostics.listDatesToKeep;
    if (known.stream().anyMatch(date -> date.anchor.equals(recovered.anchor) ||
      Math.abs(date.centerY - recovered.centerY) <= 2)) return result;
    List<TicketVisualDateGlyphRecognizer.DateRange> combined = new ArrayList<>(known);
    combined.add(recovered);
    combined.sort(Comparator.comparingInt(date -> date.centerY));
    LocalDate today = capturedAt.atZone(ZoneId.of("Europe/Riga")).toLocalDate();
    List<Card> cards = detectCards(geometry, combined, openers, today);
    if (cards.get(combined.indexOf(recovered)).registrationBounds != opener ||
        cards.stream().filter(card -> card.registrationBounds == opener).count() != 1) return result;
    result.diagnostics.listDatesToKeep = Collections.emptyList();
    frame.result = applyListDates(result, cards, started, dateNanos);
    return frame.result;
  }

  /** Date pixels are an unfiltered resample of this same immutable native capture. */
  static Result applyListDateResample(FrameVerdict frame, int[] datePixels, java.time.Instant capturedAt) {
    Result result = frame.result;
    if (!needsListDateResample(result) || datePixels.length != PROBE_WIDTH * PROBE_HEIGHT) return result;
    int[] geometry = frame.listGeometry;
    if (geometry == null) return result;
    long started = System.nanoTime();
    List<TicketVisualDateGlyphRecognizer.DateRange> resampledDates = scaleDateRanges(
      TicketVisualDateGlyphRecognizer.recognize(datePixels, PROBE_WIDTH, PROBE_HEIGHT, result.diagnostics.dateWork),
      PROBE_HEIGHT, SAMPLE_HEIGHT);
    long dateNanos = System.nanoTime() - started;
    result.diagnostics.dateUs += dateNanos / 1_000L;
    List<Bounds> openers = frame.listOpeners;
    LocalDate today = capturedAt.atZone(ZoneId.of("Europe/Riga")).toLocalDate();
    List<TicketVisualDateGlyphRecognizer.DateRange> known = result.diagnostics.listDatesToKeep;
    result.diagnostics.listDatesToKeep = Collections.emptyList();
    List<TicketVisualDateGlyphRecognizer.DateRange> dates = resampledDates;
    if (!known.isEmpty()) {
      if (result.diagnostics.dateWork.conflictedRows != 0 || known.stream().anyMatch(old ->
          resampledDates.stream().filter(date -> sameListDateRow(old, date)).count() != 1)) return result;
      List<Card> resampledCards = detectCards(geometry, resampledDates, openers, today);
      List<TicketVisualDateGlyphRecognizer.DateRange> combined = new ArrayList<>(known);
      for (int index = 0; index < resampledDates.size(); index++) {
        Bounds opener = resampledCards.get(index).registrationBounds;
        if (opener != null && unmatchedWideOpener(opener, result.cards) &&
            resampledCards.stream().filter(card -> card.registrationBounds == opener).count() == 1) {
          combined.add(resampledDates.get(index));
        }
      }
      if (combined.size() == known.size()) return result;
      combined.sort(Comparator.comparingInt(date -> date.centerY));
      dates = combined;
    }
    frame.result = applyListDates(result, detectCards(geometry, dates, openers, today), started, dateNanos);
    return frame.result;
  }

  private static Result applyListDates(Result result, List<Card> cards, long started, long dateNanos) {
    result.diagnostics.dateRanges = Math.min(64, cards.size());
    if (result.diagnostics.listDateResampleTabs != null && !cards.isEmpty()) {
      EmptyTicketsDetection tabs = result.diagnostics.listDateResampleTabs;
      Result list = new Result("ticket_list", "", null, null, null,
        tabs.timeTicketsSelected ? tabs.singleUseTabTarget : null,
        tabs.timeTicketsSelected ? null : tabs.timeTabTarget,
        new ArrayList<>());
      list.diagnostics = result.diagnostics;
      result = list;
    }
    Bounds pendingOpener = result.nearTopOpenerNeedsDate;
    if (pendingOpener != null && cards.stream().filter(card -> card.registrationBounds != null &&
        card.registrationBounds.left == pendingOpener.left && card.registrationBounds.right == pendingOpener.right &&
        card.registrationBounds.top == pendingOpener.top && card.registrationBounds.bottom == pendingOpener.bottom).count() == 1) {
      result.listOpenerClip = result.listOpenerClip.equals("both") ? "bottom" : "";
      result.nearTopOpenerNeedsDate = null;
    }
    result.cards.clear();
    result.cards.addAll(cards);
    result.diagnostics.cards = Math.min(64, cards.size());
    result.diagnostics.associatedControls = Math.min(64, cards.stream().mapToInt(card ->
      (card.registrationBounds == null ? 0 : 1) + (card.activatedDetailBounds == null ? 0 : 1)).sum());
    result.diagnostics.classifierUs += Math.max(0L, (System.nanoTime() - started - dateNanos) / 1_000L);
    return result;
  }

  private static boolean sameListDateRow(TicketVisualDateGlyphRecognizer.DateRange first,
    TicketVisualDateGlyphRecognizer.DateRange second) {
    return first.anchor.equals(second.anchor) && Math.abs(first.centerY - second.centerY) <= 2;
  }

  private static boolean unmatchedWideOpener(Bounds opener, List<Card> cards) {
    return opener.left >= 8 && opener.right <= SAMPLE_WIDTH - 8 &&
      opener.right - opener.left >= SAMPLE_WIDTH * 2 / 3 && opener.bottom - opener.top <= MAX_LIST_OPENER_HEIGHT &&
      cards.stream().noneMatch(card -> openerInsideCard(opener, card.bounds, card.dateCenterY));
  }

  private static boolean openerInsideCard(Bounds opener, Bounds card, int dateCenterY) {
    return opener.top > dateCenterY && opener.top >= card.top && opener.bottom <= card.bottom + 12;
  }

  private static boolean clippedBottomCouldBeLatest(int top, List<Card> cards,
      List<TicketVisualDateGlyphRecognizer.DateRange> dates, LocalDate today) {
    Bounds fragment = new Bounds(8, top, SAMPLE_WIDTH - 8, LIST_CONTROL_END_ROW);
    TicketVisualDateGlyphRecognizer.DateRange clipped = null;
    LocalDate visibleLatest = null;
    for (int i = 0; i < cards.size(); i++) {
      Card card = cards.get(i);
      TicketVisualDateGlyphRecognizer.DateRange date = dates.get(i);
      if (card.latest) visibleLatest = date.from;
      if (card.registrationBounds == null && openerInsideCard(fragment, card.bounds, card.dateCenterY)) {
        if (clipped != null) return true;
        clipped = date;
      }
    }
    return clipped == null || !today.isBefore(clipped.from) && !today.isAfter(clipped.until) &&
      (visibleLatest == null || !clipped.from.isBefore(visibleLatest));
  }

  /** One complete validity pair, sampled directly from the same picture at twice probe scale. */
  static void applyDetailValidity(Result result, int[] validityBand, java.time.Instant capturedAt) {
    LocalDate today = capturedAt.atZone(ZoneId.of("Europe/Riga")).toLocalDate();
    result.detailValidityDay = today.toEpochDay();
    if (result.diagnostics.dateWork == null) result.diagnostics.dateWork = new TicketVisualDateGlyphRecognizer.Work();
    long started = System.nanoTime();
    List<TicketVisualDateGlyphRecognizer.DateRange> ranges =
      TicketVisualDateGlyphRecognizer.recognize(validityBand, DETAIL_VALIDITY_WIDTH, DETAIL_VALIDITY_HEIGHT, result.diagnostics.dateWork);
    result.diagnostics.dateUs += (System.nanoTime() - started) / 1_000L;
    result.diagnostics.dateRanges = Math.min(64, ranges.size());
    if (ranges.size() != 1) return;
    TicketVisualDateGlyphRecognizer.DateRange range = ranges.get(0);
    result.detailCardAnchor = range.anchor;
    result.detailPastEnd = today.isAfter(range.until);
    result.detailValidityCurrent = !today.isBefore(range.from) && !result.detailPastEnd;
  }

  /**
   * Keeps detail identity phone-local and content-free. The salted signature is stable only for
   * this rooted capture-helper process (one protected episode for capture-only samples), so a
   * new source or a visually different open ticket invalidates proof instead of rebinding it.
   */
  private static String detailVisualAnchor(int[] geometryPixels) {
    String signature = TicketControlCodeVisualClassifier.ticketDetailStaticVisualSignature(
      geometryPixels,
      SAMPLE_WIDTH,
      SAMPLE_HEIGHT
    );
    String epoch = TicketControlCodeVisualClassifier.ticketDetailVisualSignatureEpoch();
    return signature.length() < 16 || epoch.length() < 12
      ? ""
      : "d_" + signature.substring(0, 16) + epoch.substring(0, 12);
  }

  private static Bounds detectControlCodeButton(int[] pixels) {
    Bounds legacyButton = detectLegacyControlCodeButton(pixels);
    return legacyButton != null ? legacyButton : detectViviLogoButton(pixels);
  }

  private static Bounds detectLegacyControlCodeButton(int[] pixels) {
    int start = -1;
    int left = SAMPLE_WIDTH;
    int right = -1;
    for (int y = 8; y < HEADER_CONTROL_END_ROW; y++) {
      int rowLeft = SAMPLE_WIDTH;
      int rowRight = -1;
      int colored = 0;
      for (int x = 4; x < SAMPLE_WIDTH / 2; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) {
          colored += 1;
          rowLeft = Math.min(rowLeft, x);
          rowRight = Math.max(rowRight, x);
        }
      }
      if (colored >= 12) {
        if (start < 0) start = y;
        left = Math.min(left, rowLeft);
        right = Math.max(right, rowRight);
      } else if (start >= 0) {
        if (y - start >= 3 && right - left >= 12) return new Bounds(left, start, right + 1, y);
        start = -1;
        left = SAMPLE_WIDTH;
        right = -1;
      }
    }
    return null;
  }

  /**
   * Current ViVi uses its top-left wordmark as the control-code entry. Detect the neutral,
   * sparse multi-letter mark against either a dark or light header and return only its bounded
   * visual geometry. This is evaluated only after the surrounding frame has already been typed
   * as a ticket detail, so a similarly shaped mark on another page cannot authorize a tap.
   */
  private static Bounds detectViviLogoButton(int[] pixels) {
    final int searchLeft = 4;
    final int searchTop = 2;
    final int searchRight = SAMPLE_WIDTH / 2;
    // The current wordmark is entirely above the colored route strip. Keeping the search in
    // this narrow header band prevents route text/icons below it from merging into the mark.
    final int searchBottom = 22;
    int background = medianLuminance(pixels, SAMPLE_WIDTH, searchLeft, searchTop, searchRight, searchBottom);
    boolean[] foreground = new boolean[SAMPLE_WIDTH * searchBottom];
    for (int y = searchTop; y < searchBottom; y++) {
      for (int x = searchLeft; x < searchRight; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        int red = (pixel >> 16) & 0xff;
        int green = (pixel >> 8) & 0xff;
        int blue = pixel & 0xff;
        int saturation = Math.max(red, Math.max(green, blue)) -
          Math.min(red, Math.min(green, blue));
        foreground[y * SAMPLE_WIDTH + x] = saturation <= 92 &&
          Math.abs(luminance(pixel) - background) >= 28;
      }
    }

    // A thin neutral edge from the colored route strip can appear in this bounded header band.
    // Build the wordmark from glyph-height connected components so that separator never stretches
    // the proved tap geometry. Multiple components are required by some antialiased/theme variants,
    // while the current production wordmark can rasterize as one connected component.
    boolean[] glyphForeground = new boolean[foreground.length];
    int candidateComponents = 0;
    int foregroundCount = 0;
    int left = searchRight;
    int top = searchBottom;
    int right = -1;
    int bottom = -1;
    for (PixelComponent component : pixelComponents(foreground,
      new Bounds(searchLeft, searchTop, searchRight, searchBottom), true)) {
      Bounds bounds = component.bounds;
      if (bounds.right - bounds.left < 2 || bounds.bottom - bounds.top < 4 || component.points.length < 6) continue;
      candidateComponents += 1;
      foregroundCount += component.points.length;
      left = Math.min(left, bounds.left);
      top = Math.min(top, bounds.top);
      right = Math.max(right, bounds.right);
      bottom = Math.max(bottom, bounds.bottom);
      for (int point : component.points) glyphForeground[point] = true;
    }
    if (candidateComponents == 0 || candidateComponents > 8) return null;

    int[] rowCounts = new int[searchBottom - searchTop];
    int[] columnCounts = new int[searchRight - searchLeft];
    for (int y = searchTop; y < searchBottom; y++) {
      for (int x = searchLeft; x < searchRight; x++) {
        if (!glyphForeground[y * SAMPLE_WIDTH + x]) continue;
        rowCounts[y - searchTop] += 1;
        columnCounts[x - searchLeft] += 1;
      }
    }
    if (right <= left || bottom <= top) return null;
    int width = right - left;
    int height = bottom - top;
    int area = width * height;
    if (width < 14 || width > 72 || height < 4 || height > 18 ||
      left > 30 || top > 14 || right > 90 || bottom > 22 ||
      width * 100 < height * 170 || width * 100 > height * 800 ||
      foregroundCount < 14 || foregroundCount * 100 < area * 7 ||
      foregroundCount * 100 > area * 75
    ) return null;

    int activeRows = 0;
    int activeColumns = 0;
    for (int count : rowCounts) if (count > 0) activeRows += 1;
    for (int count : columnCounts) if (count > 0) activeColumns += 1;
    if (activeRows * 3 < height * 2 || activeColumns * 2 < width) return null;

    int[] quartiles = new int[4];
    for (int x = left; x < right; x++) {
      int count = columnCounts[x - searchLeft];
      int quartile = Math.min(3, (x - left) * 4 / Math.max(1, width));
      quartiles[quartile] += count;
    }
    int minimumQuartileInk = Math.max(3, foregroundCount / 24);
    for (int count : quartiles) if (count < minimumQuartileInk) return null;

    return new Bounds(
      Math.max(searchLeft, left - 4),
      Math.max(searchTop, top - 4),
      Math.min(searchRight, right + 4),
      Math.min(searchBottom, bottom + 4)
    );
  }

  private static List<Card> detectCards(
    int[] pixels,
    List<TicketVisualDateGlyphRecognizer.DateRange> dates,
    List<Bounds> registrationBands,
    LocalDate today
  ) {
    List<Card> cards = new ArrayList<>();
    for (TicketVisualDateGlyphRecognizer.DateRange date : dates) {
      int top = Math.max(38, date.centerY - 34);
      int bottom = Math.min(SAMPLE_HEIGHT - 24, date.centerY + 58);
      Bounds cardBounds = new Bounds(8, top, SAMPLE_WIDTH - 8, bottom);
      List<Bounds> openers = registrationBands.stream()
        .filter(value -> openerInsideCard(value, cardBounds, date.centerY))
        .limit(2).collect(java.util.stream.Collectors.toList());
      Bounds registration = openers.size() == 1 ? openers.get(0) : null;
      Bounds activatedDetail = openers.size() > 1 ? null : detectActivatedDetailStatusBounds(
        pixels,
        date.centerY,
        cardBounds,
        registration
      );
      cards.add(new Card(
        cardBounds,
        registration,
        activatedDetail,
        date.anchor,
        false,
        !today.isBefore(date.from) && !today.isAfter(date.until),
        today.toEpochDay(),
        today.isAfter(date.until),
        date.centerY
      ));
    }
    LocalDate latestEligibleDate = null;
    int latestEligibleIndex = -1;
    boolean latestAmbiguous = false;
    for (int index = 0; index < cards.size(); index++) {
      Card card = cards.get(index);
      TicketVisualDateGlyphRecognizer.DateRange date = dates.get(index);
      if (card.registrationBounds == null || date.from.isAfter(today) || date.until.isBefore(today)) continue;
      int comparison = latestEligibleDate == null ? 1 : date.from.compareTo(latestEligibleDate);
      if (comparison > 0) {
        latestEligibleDate = date.from;
        latestEligibleIndex = index;
        latestAmbiguous = false;
      } else if (comparison == 0) {
        latestAmbiguous = true;
      }
    }
    if (latestEligibleIndex >= 0 && !latestAmbiguous) {
      Card selected = cards.get(latestEligibleIndex);
      cards.set(latestEligibleIndex, new Card(
        selected.bounds,
        selected.registrationBounds,
        selected.activatedDetailBounds,
        selected.anchor,
        true,
        selected.validityCurrent,
        selected.validityDay,
        selected.pastEnd,
        selected.dateCenterY
      ));
    }
    return cards;
  }

  /**
   * Detects the compact orange confirmation marker inside the registered-status row.
   *
   * <p>The marker is intentionally separate from both the generic card body and the wide
   * registration control below it. A unique compact component in the far-right quarter of the
   * card authorizes a tap only inside that proved status target. Theme background colors are not
   * authority, so the same geometry works for ViVi's light and dark ticket-list themes.</p>
   */
  private static Bounds detectActivatedDetailStatusBounds(
    int[] pixels,
    int dateCenterY,
    Bounds cardBounds,
    Bounds registrationBounds
  ) {
    int searchLeft = Math.max(cardBounds.left + (cardBounds.right - cardBounds.left) * 3 / 4, 120);
    int searchRight = Math.max(searchLeft, cardBounds.right - 2);
    int searchTop = Math.max(cardBounds.top + 2, dateCenterY + 1);
    int searchBottom = Math.min(
      cardBounds.bottom - 2,
      registrationBounds == null ? dateCenterY + 26 : registrationBounds.top
    );
    if (searchRight - searchLeft < 6 || searchBottom - searchTop < 4) return null;

    boolean[] visited = new boolean[SAMPLE_WIDTH * SAMPLE_HEIGHT];
    int[] queue = new int[(searchRight - searchLeft) * (searchBottom - searchTop)];
    Bounds candidate = null;
    for (int y = searchTop; y < searchBottom; y++) {
      for (int x = searchLeft; x < searchRight; x++) {
        int start = y * SAMPLE_WIDTH + x;
        if (visited[start] || !isRegistrationColor(pixels[start])) continue;
        int head = 0;
        int tail = 0;
        int left = x;
        int top = y;
        int right = x + 1;
        int bottom = y + 1;
        queue[tail++] = start;
        visited[start] = true;
        while (head < tail) {
          int current = queue[head++];
          int currentX = current % SAMPLE_WIDTH;
          int currentY = current / SAMPLE_WIDTH;
          left = Math.min(left, currentX);
          top = Math.min(top, currentY);
          right = Math.max(right, currentX + 1);
          bottom = Math.max(bottom, currentY + 1);
          for (int offsetY = -1; offsetY <= 1; offsetY++) {
            for (int offsetX = -1; offsetX <= 1; offsetX++) {
              if (offsetX == 0 && offsetY == 0) continue;
              int adjacentX = currentX + offsetX;
              int adjacentY = currentY + offsetY;
              if (adjacentX < searchLeft || adjacentX >= searchRight ||
                adjacentY < searchTop || adjacentY >= searchBottom) continue;
              int adjacent = adjacentY * SAMPLE_WIDTH + adjacentX;
              if (visited[adjacent] || !isRegistrationColor(pixels[adjacent])) continue;
              visited[adjacent] = true;
              queue[tail++] = adjacent;
            }
          }
        }
        int width = right - left;
        int height = bottom - top;
        int area = width * height;
        if (width < 5 || width > 28 || height < 4 || height > 22 || tail < 12 ||
          tail * 100 < area * 20 || (left + right) / 2 < cardBounds.right - 44
        ) continue;
        if (candidate != null) return null;
        candidate = new Bounds(
          Math.max(cardBounds.left + 2, left - 4),
          Math.max(searchTop, top - 3),
          Math.min(cardBounds.right - 2, right + 4),
          Math.min(searchBottom, bottom + 3)
        );
      }
    }
    return candidate;
  }

  /** Compact detection grants shape authority; this sample locates its actual unpadded edges. */
  private static Bounds refineRegistrationSliderBounds(int[] pixels, Bounds coarse, List<Bounds> bands) {
    if (coarse == null) return null;
    Bounds track = null;
    for (Bounds band : bands) {
      int center = (band.top + band.bottom) / 2;
      if (center < coarse.top || center >= coarse.bottom || band.right <= coarse.left || band.left >= coarse.right) continue;
      if (track != null) return null;
      track = band;
    }
    if (track == null) return null;
    int height = track.bottom - track.top;
    int left = Math.max(0, coarse.left - 4);
    int right = Math.min(SAMPLE_WIDTH, Math.max(track.left + height * 2, coarse.left + (coarse.right - coarse.left) / 3));
    int top = Math.max(0, coarse.top - 4);
    int bottom = Math.min(SAMPLE_HEIGHT, coarse.bottom + 4);
    boolean[] foreground = new boolean[SAMPLE_WIDTH * SAMPLE_HEIGHT];
    for (int y = top; y < bottom; y++) for (int x = left; x < right; x++) {
      int point = y * SAMPLE_WIDTH + x;
      foreground[point] = luminance(pixels[point]) <= 90 && !isRegistrationColor(pixels[point]);
    }
    Bounds thumb = null;
    int bestArea = 0;
    for (PixelComponent component : pixelComponents(foreground, new Bounds(left, top, right, bottom), false)) {
      Bounds bounds = component.bounds;
      // Page chrome touches the search boundary; text is too short to be the round thumb.
      if (bounds.left == left || bounds.right == right || bounds.top == top || bounds.bottom == bottom ||
          bounds.bottom - bounds.top < height * 2 / 3 || bounds.right - bounds.left > height * 3 ||
          bounds.bottom <= track.top || bounds.top >= track.bottom || component.points.length <= bestArea) continue;
      bestArea = component.points.length;
      thumb = bounds;
    }
    if (thumb == null) return null;
    return new Bounds(Math.min(track.left, thumb.left), Math.min(track.top, thumb.top),
      track.right, Math.max(track.bottom, thumb.bottom));
  }

  private static List<Bounds> yellowBands(int[] pixels) {
    List<Bounds> values = new ArrayList<>();
    int start = -1;
    int left = SAMPLE_WIDTH;
    int right = -1;
    // The pinned tabs and navigation can cut a button off at either edge.
    for (int y = LIST_CONTROL_FIRST_ROW; y < LIST_CONTROL_END_ROW; y++) {
      int rowLeft = SAMPLE_WIDTH;
      int rowRight = -1;
      int yellow = 0;
      for (int x = 5; x < SAMPLE_WIDTH - 5; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) {
          yellow += 1;
          rowLeft = Math.min(rowLeft, x);
          rowRight = Math.max(rowRight, x);
        }
      }
      if (yellow >= SAMPLE_WIDTH / 3) {
        if (start < 0) start = y;
        left = Math.min(left, rowLeft);
        right = Math.max(right, rowRight);
      } else if (start >= 0) {
        if (start > LIST_CONTROL_FIRST_ROW && y - start >= 4) values.add(new Bounds(left, start, right + 1, y));
        start = -1;
        left = SAMPLE_WIDTH;
        right = -1;
      }
    }
    return values;
  }

  /**
   * Proves an empty Tickets shell and distinguishes the selected tab.
   *
   * <p>This is a bounded chrome/silhouette proof, not text recognition. It requires exactly one
   * selected tab underline, both tab-label silhouettes, the short wide empty-state silhouette, the
   * lower navigation shell, and the selected Tickets glyph. The ordinary path proves the full
   * lower separator. If source-to-probe sampling loses only that one-pixel divider, a narrow
   * fallback additionally requires the neutral Home, Profile, and Menu glyphs with no competing
   * selected glyph. Any card/action color below the tabs, a selected Home tab, an overlay, or
   * redesigned geometry fails closed. The returned target is centred on the proved unselected
   * opposite label: Time-tickets from the Single-use state, or Single-use from the distinct
   * {@code tickets_time_empty} state. The caller still gates each direction by typed state and
   * command target.</p>
   */
  private static EmptyTicketsDetection detectTicketsTabs(int[] pixels, boolean requireEmpty, int navBackground) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) return null;



    int selectedSingleUseRows = 0;
    int selectedTimeRows = 0;
    for (int y = 33; y <= 40; y++) {
      // Measure each continuous run across the row. Cutting a wide clipped opener at each
      // tab boundary fabricates underlines that can invert the selected tab as the list scrolls.
      int start = -1;
      for (int x = 5; x <= SAMPLE_WIDTH - 5; x++) {
        if (x < SAMPLE_WIDTH - 5 && isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) {
          if (start < 0) start = x;
        } else if (start >= 0) {
          int width = x - start;
          if (width >= 60 && width <= 95) {
            if (start >= 8 && start <= 18 && x >= 90 && x <= 102) selectedSingleUseRows++;
            if (start >= 90 && start <= 110 && x >= 175 && x <= 187) selectedTimeRows++;
          }
          start = -1;
        }
      }
    }
    boolean singleUseSelected = selectedSingleUseRows >= 1 && selectedSingleUseRows <= 4;
    boolean timeTicketsSelected = selectedTimeRows >= 1 && selectedTimeRows <= 4;
    if (singleUseSelected == timeTicketsSelected) {
      return null;
    }

    int background = requireEmpty ? medianLuminance(pixels, SAMPLE_WIDTH, 0, 218, SAMPLE_WIDTH, 242)
      : navBackground;
    int leftLabelPixels = 0;
    int leftLabelLeft = 100;
    int leftLabelTop = 34;
    int leftLabelRight = -1;
    int leftLabelBottom = -1;
    int timeLabelPixels = 0;
    int timeLabelLeft = 184;
    int timeLabelTop = 34;
    int timeLabelRight = -1;
    int timeLabelBottom = -1;
    for (int y = 18; y < 34; y++) {
      for (int x = 10; x < 100; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        if (saturation(pixel) <= 64 && Math.abs(luminance(pixel) - background) >= 24) {
          leftLabelPixels += 1;
          leftLabelLeft = Math.min(leftLabelLeft, x);
          leftLabelTop = Math.min(leftLabelTop, y);
          leftLabelRight = Math.max(leftLabelRight, x + 1);
          leftLabelBottom = Math.max(leftLabelBottom, y + 1);
        }
      }
      for (int x = 100; x < 184; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        if (saturation(pixel) <= 64 && Math.abs(luminance(pixel) - background) >= 24) {
          timeLabelPixels += 1;
          timeLabelLeft = Math.min(timeLabelLeft, x);
          timeLabelTop = Math.min(timeLabelTop, y);
          timeLabelRight = Math.max(timeLabelRight, x + 1);
          timeLabelBottom = Math.max(timeLabelBottom, y + 1);
        }
      }
    }
    if (leftLabelRight <= leftLabelLeft || leftLabelBottom <= leftLabelTop ||
      timeLabelRight <= timeLabelLeft || timeLabelBottom <= timeLabelTop ||
      leftLabelPixels < 70 || leftLabelPixels > 420 ||
      leftLabelRight - leftLabelLeft < 50 || leftLabelRight - leftLabelLeft > 82 ||
      leftLabelBottom - leftLabelTop < 3 || leftLabelBottom - leftLabelTop > 9 ||
      timeLabelPixels < 40 || timeLabelPixels > 300 ||
      timeLabelRight - timeLabelLeft < 30 || timeLabelRight - timeLabelLeft > 72 ||
      timeLabelBottom - timeLabelTop < 3 || timeLabelBottom - timeLabelTop > 9
    ) return null;

    if (requireEmpty) {
    int emptyPixels = 0;
    int emptyLeft = 170;
    int emptyTop = 170;
    int emptyRight = -1;
    int emptyBottom = -1;
    boolean[] emptyRows = new boolean[45];
    boolean[] emptyColumns = new boolean[146];
    for (int y = 125; y < 170; y++) {
      for (int x = 24; x < 170; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        if (saturation(pixel) <= 64 && Math.abs(luminance(pixel) - background) >= 24) {
          emptyPixels += 1;
          emptyLeft = Math.min(emptyLeft, x);
          emptyTop = Math.min(emptyTop, y);
          emptyRight = Math.max(emptyRight, x + 1);
          emptyBottom = Math.max(emptyBottom, y + 1);
          emptyRows[y - 125] = true;
          emptyColumns[x - 24] = true;
        }
      }
    }
    if (emptyRight <= emptyLeft || emptyBottom <= emptyTop) return null;
    int emptyWidth = emptyRight - emptyLeft;
    int emptyHeight = emptyBottom - emptyTop;
    int emptyArea = emptyWidth * emptyHeight;
    int activeEmptyRows = 0;
    int activeEmptyColumns = 0;
    for (boolean active : emptyRows) if (active) activeEmptyRows += 1;
    for (boolean active : emptyColumns) if (active) activeEmptyColumns += 1;
    if (emptyPixels < 220 || emptyPixels > 900 ||
      emptyWidth < 100 || emptyWidth > 145 ||
      emptyHeight < 8 || emptyHeight > 20 ||
      activeEmptyRows < 8 || activeEmptyColumns < 80 ||
      emptyPixels * 100 < emptyArea * 12 ||
      emptyPixels * 100 > emptyArea * 65
    ) return null;

    int unexpectedActionPixels = 0;
    for (int y = 45; y < 255; y++) {
      for (int x = 5; x < SAMPLE_WIDTH - 5; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) unexpectedActionPixels += 1;
      }
    }
    if (unexpectedActionPixels > 8) return null;
    }

    int navigationSeparatorRows = 0;
    int separatorRow = -1;
    for (int y = 255; y <= 262; y++) {
      int contrastingNeutral = 0;
      for (int x = 2; x < SAMPLE_WIDTH - 2; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        if (saturation(pixel) <= 64 &&
          Math.abs(luminance(pixel) - background) >= 24
        ) contrastingNeutral += 1;
      }
      if (contrastingNeutral >= SAMPLE_WIDTH * 3 / 4) {
        navigationSeparatorRows += 1;
        separatorRow = y;
      }
    }
    if (navigationSeparatorRows > 4) {
      return null;
    }

    boolean navigationSeparatorProved = navigationSeparatorRows >= 1 && separatorRow >= 0;
    int navigationTop = navigationSeparatorProved ? Math.max(262, separatorRow + 2) : 262;
    int selectedTicketsPixels = 0;
    int selectedHomePixels = 0;
    int neutralHomePixels = 0;
    int otherSelectedPixels = 0;
    for (int y = navigationTop; y < 280; y++) {
      for (int x = 8; x < 40; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        if (isRegistrationColor(pixel)) selectedHomePixels += 1;
        if (saturation(pixel) <= 64 &&
          Math.abs(luminance(pixel) - background) >= 28
        ) neutralHomePixels += 1;
      }
      for (int x = 46; x < 84; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) selectedTicketsPixels += 1;
      }
      for (int x = 108; x < 184; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) otherSelectedPixels += 1;
      }
    }
    if (selectedTicketsPixels < 8 || selectedTicketsPixels > 120 ||
      selectedHomePixels > 4 || neutralHomePixels < 12 || otherSelectedPixels > 4
    ) {
      return null;
    }
    if (!navigationSeparatorProved &&
      !neutralProfileAndMenuProved(pixels, background, navigationTop)
    ) {
      return null;
    }

    Bounds timeLabelGlyph = new Bounds(
      timeLabelLeft,
      timeLabelTop,
      timeLabelRight,
      timeLabelBottom
    );
    return new EmptyTicketsDetection(
      timeTicketsSelected ? new Bounds(
          Math.max(10, leftLabelLeft - 4),
          Math.max(18, leftLabelTop - 4),
          Math.min(100, leftLabelRight + 4),
          Math.min(34, leftLabelBottom + 4)
        ) : null,
      timeTicketsSelected ? null : new Bounds(
          Math.max(100, timeLabelLeft - 4),
          Math.max(18, timeLabelTop - 4),
          Math.min(184, timeLabelRight + 4),
          Math.min(34, timeLabelBottom + 4)
        ),
      timeLabelGlyph,
      timeTicketsSelected
    );
  }

  private static boolean isTimeTicketsLabelCloseAlias(
    int[] originalPixels,
    Bounds close,
    EmptyTicketsDetection emptyTickets
  ) {
    if (originalPixels == null || originalPixels.length != PROBE_WIDTH * PROBE_HEIGHT ||
      close == null || emptyTickets == null
    ) return false;
    Bounds timeLabel = emptyTickets.timeLabelGlyph;
    int centerX = (close.left + close.right - 1) / 2;
    int centerY = (close.top + close.bottom - 1) / 2;
    if (centerX < timeLabel.left || centerX >= timeLabel.right ||
      centerY < timeLabel.top || centerY >= timeLabel.bottom
    ) return false;
    // Header preservation chooses the strongest of each native 2x2 cell so subdued label strokes
    // survive action-probe reduction. Separate strokes from adjacent letters can combine into a
    // low-resolution X even though no X exists in the native frame. A real close glyph remains an
    // X in at least one of the four native sample phases, so only the absence of every phase proof
    // permits this narrowly located label alias.
    return !hasNativeProbeDetailClose(originalPixels);
  }

  private static boolean hasNativeProbeDetailClose(int[] probe) {
    if (probe == null || probe.length != PROBE_WIDTH * PROBE_HEIGHT) return false;
    int[] phase = new int[SAMPLE_WIDTH * SAMPLE_HEIGHT];
    for (int offsetY = 0; offsetY < 2; offsetY++) {
      for (int offsetX = 0; offsetX < 2; offsetX++) {
        for (int y = 0; y < SAMPLE_HEIGHT; y++) {
          int sourceRow = Math.min(PROBE_HEIGHT - 1, y * 2 + offsetY) * PROBE_WIDTH;
          int targetRow = y * SAMPLE_WIDTH;
          for (int x = 0; x < SAMPLE_WIDTH; x++) {
            phase[targetRow + x] = probe[
              sourceRow + Math.min(PROBE_WIDTH - 1, x * 2 + offsetX)
            ];
          }
        }
        if (detectDetailCloseBounds(phase) != null) return true;
      }
    }
    return false;
  }

  /**
   * Proves the current ViVi route-planning home and returns only the bottom Tickets-tab target.
   *
   * <p>The proof deliberately ignores all dynamic page content above the bottom navigation. It
   * requires the orange selected Home glyph plus separate neutral Tickets, Profile, and Menu
   * glyphs in their fixed bottom-navigation regions. A selected peer tab, missing or ambiguous
   * peer or navigation overlay therefore cannot authorize this navigation tap.
   * The returned diagnostic is one bounded gate code with no pixels, text, coordinates, or ticket
   * data.</p>
   */
  private static Bounds detectViviHome(int[] pixels, int navigationBackground) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) {
      return null;
    }


    NavigationGlyphStats selectedHome = navigationGlyphStats(pixels, navigationBackground, 258, 8, 38, true);
    if (!validHomeNavigationGlyph(selectedHome)) return null;

    // Peer glyphs begin below the optional separator. Starting at 262 ignores that thin dynamic
    // edge without requiring it to exist or measuring any content above navigation.
    int ticketTop = 262;
    int selectedTicketPixels = 0;
    boolean[] neutralTicket = new boolean[SAMPLE_WIDTH * SAMPLE_HEIGHT];
    for (int y = ticketTop; y < 283; y++) {
      for (int x = 46; x < 82; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        if (isRegistrationColor(pixel)) selectedTicketPixels += 1;
        if (saturation(pixel) <= 64 &&
          Math.abs(luminance(pixel) - navigationBackground) >= 28
        ) {
          neutralTicket[y * SAMPLE_WIDTH + x] = true;
        }
      }
    }
    if (selectedTicketPixels >= 4) return null;

    boolean[] visited = new boolean[neutralTicket.length];
    boolean[] ticketGlyph = new boolean[neutralTicket.length];
    int[] queue = new int[(82 - 46) * (283 - ticketTop)];
    int ticketGlyphComponents = 0;
    for (int y = ticketTop; y < 283; y++) {
      for (int x = 46; x < 82; x++) {
        int start = y * SAMPLE_WIDTH + x;
        if (!neutralTicket[start] || visited[start]) continue;
        int head = 0;
        int tail = 0;
        visited[start] = true;
        queue[tail++] = start;
        while (head < tail) {
          int current = queue[head++];
          int currentX = current % SAMPLE_WIDTH;
          int currentY = current / SAMPLE_WIDTH;
          int[] neighbors = {
            currentX > 46 ? current - 1 : -1,
            currentX + 1 < 82 ? current + 1 : -1,
            currentY > ticketTop ? current - SAMPLE_WIDTH : -1,
            currentY + 1 < 283 ? current + SAMPLE_WIDTH : -1
          };
          for (int neighbor : neighbors) {
            if (neighbor >= 0 && neutralTicket[neighbor] && !visited[neighbor]) {
              visited[neighbor] = true;
              queue[tail++] = neighbor;
            }
          }
        }
        // The current anti-aliased ticket outline can become several short components after the
        // bounded 384-to-192 action-probe reduction. Retain real strokes while discarding isolated
        // one-pixel noise, then prove the aggregate horizontal ticket silhouette below.
        if (tail >= 2) {
          ticketGlyphComponents += 1;
          for (int index = 0; index < tail; index++) ticketGlyph[queue[index]] = true;
        }
      }
    }
    if (ticketGlyphComponents < 1) return null;
    if (ticketGlyphComponents > 6) return null;

    int glyphPixels = 0;
    int glyphLeft = 82;
    int glyphTop = 283;
    int glyphRight = -1;
    int glyphBottom = -1;
    int[] glyphRows = new int[283 - ticketTop];
    int[] glyphColumns = new int[82 - 46];
    for (int y = ticketTop; y < 283; y++) {
      for (int x = 46; x < 82; x++) {
        if (!ticketGlyph[y * SAMPLE_WIDTH + x]) continue;
        glyphPixels += 1;
        glyphLeft = Math.min(glyphLeft, x);
        glyphTop = Math.min(glyphTop, y);
        glyphRight = Math.max(glyphRight, x + 1);
        glyphBottom = Math.max(glyphBottom, y + 1);
        glyphRows[y - ticketTop] += 1;
        glyphColumns[x - 46] += 1;
      }
    }
    if (glyphRight <= glyphLeft || glyphBottom <= glyphTop) {
      return null;
    }
    int glyphWidth = glyphRight - glyphLeft;
    int glyphHeight = glyphBottom - glyphTop;
    int glyphArea = glyphWidth * glyphHeight;
    if (glyphPixels < 12) return null;
    if (glyphWidth < 14) return null;
    if (glyphWidth > 30) return null;
    if (glyphHeight < 5) return null;
    if (glyphHeight > 14) return null;
    if (glyphWidth * 100 < glyphHeight * 160) return null;
    if (glyphWidth * 100 > glyphHeight * 500) return null;
    if (glyphPixels * 100 < glyphArea * 8) return null;
    if (glyphPixels * 100 > glyphArea * 65) return null;

    int activeRows = 0;
    int activeColumns = 0;
    int leftThirdInk = 0;
    int rightThirdInk = 0;
    int firstThirdEnd = glyphLeft + Math.max(1, glyphWidth / 3);
    int lastThirdStart = glyphRight - Math.max(1, glyphWidth / 3);
    for (int count : glyphRows) if (count > 0) activeRows += 1;
    for (int x = glyphLeft; x < glyphRight; x++) {
      int count = glyphColumns[x - 46];
      if (count > 0) activeColumns += 1;
      if (x < firstThirdEnd) leftThirdInk += count;
      if (x >= lastThirdStart) rightThirdInk += count;
    }
    if (activeRows < 5) return null;
    if (activeColumns < 4) return null;
    if (leftThirdInk < 3) return null;
    if (rightThirdInk < 3) return null;

    if (!neutralProfileAndMenuProved(pixels, navigationBackground, ticketTop)) return null;

    // Input uses the box centre. Returning the proved silhouette rather than the whole tab keeps
    // the mapped device tap centred on the live Tickets glyph (about x=405 on the current Pixel).
    return new Bounds(glyphLeft, glyphTop, glyphRight, glyphBottom);
  }


  /**
   * Proves that Profile is the one selected ViVi bottom tab.
   *
   * <p>Only the fixed lower navigation participates. The profile glyph must be orange while Home,
   * Tickets, and Menu remain separately present and neutral; the page body is deliberately ignored.
   * This is the logout workflow's authority to inspect account controls, not generic Ticket tap
   * authority.</p>
   */
  private static boolean detectViviProfile(int[] pixels, int navigationBackground) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) {
      return false;
    }
    int navigationTop = 262;

    NavigationGlyphStats selectedProfile = navigationGlyphStats(
      pixels,
      navigationBackground,
      navigationTop,
      106,
      140,
      true
    );
    if (!selectedProfile.present() || selectedProfile.pixels < 8 ||
      selectedProfile.pixels > 180 || selectedProfile.width() < 7 ||
      selectedProfile.width() > 24 || selectedProfile.height() < 7 ||
      selectedProfile.height() > 22 || selectedProfile.area() < 49 ||
      selectedProfile.pixels * 100 > selectedProfile.area() * 70
    ) return false;

    int selectedPeerPixels = selectedNavigationPixels(pixels, navigationTop, 8, 40) +
      selectedNavigationPixels(pixels, navigationTop, 46, 84) +
      selectedNavigationPixels(pixels, navigationTop, 152, 186);
    if (selectedPeerPixels >= 4) return false;

    NavigationGlyphStats home = navigationGlyphStats(
      pixels,
      navigationBackground,
      navigationTop,
      8,
      40,
      false
    );
    if (!validHomeNavigationGlyph(home)) return false;

    NavigationGlyphStats tickets = navigationGlyphStats(
      pixels,
      navigationBackground,
      navigationTop,
      46,
      84,
      false
    );
    if (!tickets.present() || tickets.pixels < 12 || tickets.pixels > 180 ||
      tickets.width() < 14 || tickets.width() > 30 || tickets.height() < 5 ||
      tickets.height() > 14 || tickets.area() < 70 ||
      tickets.pixels * 100 < tickets.area() * 8 ||
      tickets.pixels * 100 > tickets.area() * 65
    ) return false;

    NavigationGlyphStats menu = navigationGlyphStats(pixels, navigationBackground, navigationTop, 152, 186, false);
    return validMenuNavigationGlyph(pixels, menu, navigationBackground, navigationTop, false);
  }


  /**
   * Proves either the Tickets or Menu lower tab as selected while the other three glyphs remain
   * neutral. The two routes deliberately share one state: re-authentication only needs proof that
   * it may select Profile, and no Ticket action is authorized from this generic state.
   */
  private static boolean detectViviOtherBottomTab(
    int[] pixels,
    boolean ticketsSelected,
    int navigationBackground
  ) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) {
      return false;
    }
    int navigationTop = 262;

    NavigationGlyphStats home = navigationGlyphStats(
      pixels, navigationBackground, navigationTop, 8, 40, false
    );
    if (!validHomeNavigationGlyph(home)) return false;
    NavigationGlyphStats tickets = navigationGlyphStats(
      pixels, navigationBackground, navigationTop, 46, 84, ticketsSelected
    );
    if (!validTicketNavigationGlyph(tickets)) return false;
    NavigationGlyphStats profile = navigationGlyphStats(
      pixels, navigationBackground, navigationTop, 106, 140, false
    );
    if (!validProfileNavigationGlyph(profile)) return false;
    NavigationGlyphStats menu = navigationGlyphStats(
      pixels, navigationBackground, navigationTop, 152, 186, !ticketsSelected
    );
    if (!validMenuNavigationGlyph(pixels, menu, navigationBackground, navigationTop, !ticketsSelected)) return false;

    int selectedPeers = selectedNavigationPixels(pixels, navigationTop, 8, 40) +
      selectedNavigationPixels(pixels, navigationTop, 106, 140) +
      (ticketsSelected
        ? selectedNavigationPixels(pixels, navigationTop, 152, 186)
        : selectedNavigationPixels(pixels, navigationTop, 46, 84));
    return selectedPeers < 4;
  }

  private static boolean validHomeNavigationGlyph(NavigationGlyphStats value) {
    return value.present() && value.pixels >= 6 && value.pixels <= 96 &&
      value.width() >= 4 && value.width() <= 24 && value.height() >= 3 &&
      value.height() <= 20 && value.area() >= 20 &&
      value.pixels * 100 <= value.area() * 65;
  }

  private static boolean validTicketNavigationGlyph(NavigationGlyphStats value) {
    return value.present() && value.pixels >= 12 && value.pixels <= 180 &&
      value.width() >= 14 && value.width() <= 30 && value.height() >= 5 &&
      value.height() <= 14 && value.area() >= 70 &&
      value.pixels * 100 >= value.area() * 8 && value.pixels * 100 <= value.area() * 70;
  }

  private static boolean validProfileNavigationGlyph(NavigationGlyphStats value) {
    return value.present() && value.pixels >= 10 && value.pixels <= 180 &&
      value.width() >= 7 && value.width() <= 24 && value.height() >= 7 &&
      value.height() <= 22;
  }

  private static boolean validMenuNavigationGlyph(
    int[] pixels,
    NavigationGlyphStats value,
    int navigationBackground,
    int navigationTop,
    boolean selected
  ) {
    int rows = 0;
    for (int y = navigationTop; y < 283; y++) {
      int run = 0;
      int longestRun = 0;
      for (int x = 152; x < 186; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        boolean ink = selected
          ? isRegistrationColor(pixel)
          : isNeutralNavigationInk(pixel, navigationBackground);
        if (ink) {
          run += 1;
          longestRun = Math.max(longestRun, run);
        } else {
          run = 0;
        }
      }
      if (longestRun >= 10) rows += 1;
    }
    return value.present() && rows >= 2 && rows <= 8 && value.pixels >= 20 &&
      value.width() >= 10 && value.width() <= 30;
  }

  private static NavigationGlyphStats navigationGlyphStats(
    int[] pixels,
    int navigationBackground,
    int navigationTop,
    int left,
    int right,
    boolean selected
  ) {
    NavigationGlyphStats stats = new NavigationGlyphStats();
    for (int y = navigationTop; y < 283; y++) {
      for (int x = left; x < right; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        if (selected ? isRegistrationColor(pixel) :
          isNeutralNavigationInk(pixel, navigationBackground)
        ) stats.add(x, y);
      }
    }
    return stats;
  }

  private static int selectedNavigationPixels(
    int[] pixels,
    int navigationTop,
    int left,
    int right
  ) {
    int selected = 0;
    for (int y = navigationTop; y < 283; y++) {
      for (int x = left; x < right; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) selected += 1;
      }
    }
    return selected;
  }

  private static boolean neutralProfileAndMenuProved(int[] pixels, int background, int top) {
    if (selectedNavigationPixels(pixels, top, 106, 140) +
      selectedNavigationPixels(pixels, top, 152, 186) >= 4) return false;
    NavigationGlyphStats profile = navigationGlyphStats(pixels, background, top, 106, 140, false);
    NavigationGlyphStats menu = navigationGlyphStats(pixels, background, top, 152, 186, false);
    return validProfileNavigationGlyph(profile) && validMenuNavigationGlyph(pixels, menu, background, top, false);
  }

  private static int navigationBackground(int[] pixels) {
    return medianLuminance(pixels, SAMPLE_WIDTH, 0, 262, SAMPLE_WIDTH, 284);
  }

  private static boolean isNeutralNavigationInk(int pixel, int navigationBackground) {
    return saturation(pixel) <= 64 &&
      Math.abs(luminance(pixel) - navigationBackground) >= 28;
  }

  /**
   * Proves current ViVi list chrome without OCR or card content.
   *
   * <p>The list has a short selected-tab underline followed, after a neutral gap, by a much wider
   * red/orange card-header band. Ticket detail may have one continuous colored route strip in the same
   * upper area, so neither color nor one band is sufficient. These ranges are sanitized action-
   * probe coordinates and deliberately exclude the card body and registration button.</p>
   */
  private static boolean hasStrongTicketListChrome(int[] pixels) {
    if (pixels == null || pixels.length != SAMPLE_WIDTH * SAMPLE_HEIGHT) return false;
    int underlineRow = -1;
    for (int y = 32; y <= 40; y++) {
      int run = longestRegistrationRun(pixels, y);
      if (run >= 10 && run <= 112) {
        underlineRow = y;
        break;
      }
    }
    if (underlineRow < 0) return false;

    int gapRows = 0;
    for (int y = Math.max(underlineRow + 1, 39); y <= 44; y++) {
      if (longestRegistrationRun(pixels, y) < 8) gapRows += 1;
    }
    if (gapRows < 2) return false;

    int wideHeaderRows = 0;
    int widestHeaderRun = 0;
    for (int y = 44; y <= 64; y++) {
      int run = longestListHeaderRun(pixels, y);
      widestHeaderRun = Math.max(widestHeaderRun, run);
      if (run >= 80) wideHeaderRows += 1;
    }
    return wideHeaderRows >= 6 && widestHeaderRun >= 120;
  }

  private static int longestRegistrationRun(int[] pixels, int y) {
    int longest = 0;
    int current = 0;
    for (int x = 5; x < SAMPLE_WIDTH - 5; x++) {
      if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) {
        current += 1;
        longest = Math.max(longest, current);
      } else {
        current = 0;
      }
    }
    return longest;
  }

  private static int longestListHeaderRun(int[] pixels, int y) {
    int longest = 0;
    int current = 0;
    for (int x = 5; x < SAMPLE_WIDTH - 5; x++) {
      if (isTicketListHeaderColor(pixels[y * SAMPLE_WIDTH + x])) {
        current += 1;
        longest = Math.max(longest, current);
      } else {
        current = 0;
      }
    }
    return longest;
  }

  private static Bounds detectDetailCloseBounds(int[] pixels) {
    final int searchLeft = SAMPLE_WIDTH * 3 / 4;
    final int searchTop = 2;
    final int searchRight = SAMPLE_WIDTH - 2;
    final int searchBottom = 34;
    int backgroundLuminance = medianLuminance(pixels, SAMPLE_WIDTH, searchLeft, searchTop, searchRight, searchBottom);

    List<Bounds> closeGlyphs = new ArrayList<>();
    findDetailCloseComponents(
      pixels,
      backgroundLuminance,
      true,
      searchLeft,
      searchTop,
      searchRight,
      searchBottom,
      closeGlyphs
    );
    findDetailCloseComponents(
      pixels,
      backgroundLuminance,
      false,
      searchLeft,
      searchTop,
      searchRight,
      searchBottom,
      closeGlyphs
    );
    if (closeGlyphs.size() > 1) return null;
    int centerX;
    int centerY;
    if (closeGlyphs.size() == 1) {
      Bounds glyph = closeGlyphs.get(0);
      centerX = (glyph.left + glyph.right - 1) / 2;
      centerY = (glyph.top + glyph.bottom - 1) / 2;
    } else {
      Bounds template = detectDetailCloseTemplate(
        pixels,
        backgroundLuminance,
        searchLeft,
        searchTop,
        searchRight,
        searchBottom
      );
      if (template == null) return null;
      centerX = (template.left + template.right - 1) / 2;
      centerY = (template.top + template.bottom - 1) / 2;
    }
    // The action path taps the center of this box. Keep that center on the visually proved X;
    // the previous fixed box was centred 8 sample pixels to its left and could miss the button.
    int horizontalRadius = Math.min(14, Math.min(centerX, SAMPLE_WIDTH - centerX));
    int verticalRadius = Math.min(14, Math.min(centerY, 36 - centerY));
    if (horizontalRadius < 8 || verticalRadius < 8) return null;
    return new Bounds(
      centerX - horizontalRadius,
      centerY - verticalRadius,
      centerX + horizontalRadius,
      centerY + verticalRadius
    );
  }

  private static Bounds detectDetailCloseTemplate(
    int[] pixels,
    int backgroundLuminance,
    int searchLeft,
    int searchTop,
    int searchRight,
    int searchBottom
  ) {
    CloseTemplateSamples samples = new CloseTemplateSamples(pixels, searchLeft, searchTop, searchRight, searchBottom);
    int bestScore = 0;
    int bestX = -1;
    int bestY = -1;
    int competingScore = 0;
    int[] scores = new int[10];
    for (int centerY = searchTop + 5; centerY < searchBottom - 5; centerY++) {
      for (int centerX = searchLeft + 5; centerX < searchRight - 5; centerX++) {
        int center = centerY * SAMPLE_WIDTH + centerX;
        for (int polarity = 1; polarity >= -1; polarity -= 2) {
          if (samples.contrast(center, backgroundLuminance, polarity) < 10) continue;
          // The current ViVi header renders a compact 12-14 source-pixel X. After the
          // bounded two-stage action probe that is only a 5-7 pixel glyph, so include
          // the two smaller radii while retaining four-arm, centre, clear-axis and
          // unique-candidate proof.
          detailCloseTemplateScores(samples, backgroundLuminance, centerX, centerY, polarity, scores);
          for (int radius = 2; radius < scores.length; radius++) {
            int score = scores[radius];
            if (score <= 0) continue;
            if (score > bestScore) {
              if (bestX >= 0 && (Math.abs(centerX - bestX) > 5 || Math.abs(centerY - bestY) > 5)) {
                competingScore = Math.max(competingScore, bestScore);
              }
              bestScore = score;
              bestX = centerX;
              bestY = centerY;
            } else if (bestX >= 0 &&
              (Math.abs(centerX - bestX) > 5 || Math.abs(centerY - bestY) > 5)) {
              competingScore = Math.max(competingScore, score);
            }
          }
        }
      }
    }
    if (bestScore < 120 || competingScore * 100 >= bestScore * 88) return null;
    return new Bounds(bestX - 1, bestY - 1, bestX + 2, bestY + 2);
  }

  /** Header-local samples preserve the original clamped 3x3 contrast without repeated pixel work. */
  private static final class CloseTemplateSamples {
    final int[] luminance, minimum, maximum;
    CloseTemplateSamples(int[] pixels, int left, int top, int right, int bottom) {
      // The largest radius is nine; the last centre is six pixels inside the search edge.
      int height = Math.min(SAMPLE_HEIGHT, bottom + 5);
      luminance = new int[SAMPLE_WIDTH * height];
      minimum = new int[luminance.length];
      maximum = new int[luminance.length];
      for (int i = 0; i < luminance.length; i++) luminance[i] = luminance(pixels[i]);
      for (int y = Math.max(0, top - 4); y < Math.min(SAMPLE_HEIGHT, bottom + 4); y++) {
        for (int x = Math.max(0, left - 4); x < Math.min(SAMPLE_WIDTH, right + 4); x++) {
          int low = 255, high = 0;
          for (int dy = -1; dy <= 1; dy++) {
            int row = Math.max(0, Math.min(SAMPLE_HEIGHT - 1, y + dy)) * SAMPLE_WIDTH;
            for (int dx = -1; dx <= 1; dx++) {
              int light = luminance[row + Math.max(0, Math.min(SAMPLE_WIDTH - 1, x + dx))];
              low = Math.min(low, light);
              high = Math.max(high, light);
            }
          }
          minimum[y * SAMPLE_WIDTH + x] = low;
          maximum[y * SAMPLE_WIDTH + x] = high;
        }
      }
    }
    int contrast(int index, int background, int polarity) {
      return polarity > 0 ? maximum[index] - background : background - minimum[index];
    }
  }

  private static void detailCloseTemplateScores(
    CloseTemplateSamples samples,
    int backgroundLuminance,
    int centerX,
    int centerY,
    int polarity,
    int[] scores
  ) {
    // Nested radii share the same four arms. Each radius keeps its own clear-axis test.
    Arrays.fill(scores, 0);
    int limit = Math.min(scores.length - 1, Math.min(Math.min(centerX, SAMPLE_WIDTH - centerX - 1),
      Math.min(centerY, SAMPLE_HEIGHT - centerY - 1)));
    int northWest = 0, northEast = 0, southWest = 0, southEast = 0;
    int contrastScore = 0;
    int center = centerY * SAMPLE_WIDTH + centerX;
    for (int radius = 1; radius <= limit; radius++) {
      int upper = (centerY - radius) * SAMPLE_WIDTH, lower = (centerY + radius) * SAMPLE_WIDTH;
      int first = samples.contrast(upper + centerX - radius, backgroundLuminance, polarity);
      int second = samples.contrast(upper + centerX + radius, backgroundLuminance, polarity);
      int third = samples.contrast(lower + centerX - radius, backgroundLuminance, polarity);
      int fourth = samples.contrast(lower + centerX + radius, backgroundLuminance, polarity);
      if (first >= 12) { northWest++; contrastScore += Math.min(first, 48); }
      if (second >= 12) { northEast++; contrastScore += Math.min(second, 48); }
      if (third >= 12) { southWest++; contrastScore += Math.min(third, 48); }
      if (fourth >= 12) { southEast++; contrastScore += Math.min(fourth, 48); }
      int required = Math.max(2, radius * 2 / 3);
      if (northWest < required || northEast < required || southWest < required || southEast < required) continue;
      int clear = 0;
      for (int pass = 0; pass < 2; pass++) {
        int distance = pass == 0 ? Math.max(3, radius / 2) : radius;
        if (polarity * (samples.luminance[center - distance] - backgroundLuminance) < 12) clear++;
        if (polarity * (samples.luminance[center + distance] - backgroundLuminance) < 12) clear++;
        if (polarity * (samples.luminance[center - distance * SAMPLE_WIDTH] - backgroundLuminance) < 12) clear++;
        if (polarity * (samples.luminance[center + distance * SAMPLE_WIDTH] - backgroundLuminance) < 12) clear++;
      }
      if (clear < 6) continue;
      int strongest = Math.max(Math.max(northWest, northEast), Math.max(southWest, southEast));
      int weakest = Math.min(Math.min(northWest, northEast), Math.min(southWest, southEast));
      scores[radius] = contrastScore - (strongest - weakest) * 12;
    }
  }

  private static void findDetailCloseComponents(
    int[] pixels,
    int backgroundLuminance,
    boolean brightForeground,
    int searchLeft,
    int searchTop,
    int searchRight,
    int searchBottom,
    List<Bounds> closeGlyphs
  ) {
    boolean[] foreground = new boolean[SAMPLE_WIDTH * searchBottom];
    for (int y = searchTop; y < searchBottom; y++) {
      for (int x = searchLeft; x < searchRight; x++) {
        int index = y * SAMPLE_WIDTH + x;
        int pixel = pixels[index];
        int red = (pixel >> 16) & 0xff;
        int green = (pixel >> 8) & 0xff;
        int blue = pixel & 0xff;
        int maximum = Math.max(red, Math.max(green, blue));
        int minimum = Math.min(red, Math.min(green, blue));
        int delta = luminance(pixel) - backgroundLuminance;
        // ViVi's current anti-aliased close glyph is intentionally subdued in both themes.
        // Geometry remains the authority: the lower contrast threshold is still gated by a
        // nearly neutral color, a sparse square component, both diagonals, all four arms, a
        // covered centre, and exactly one candidate in the header-only search region.
        foreground[index] = maximum - minimum <= 112 &&
          (brightForeground ? delta >= 24 : delta <= -24);
      }
    }

    for (PixelComponent component : pixelComponents(foreground,
      new Bounds(searchLeft, searchTop, searchRight, searchBottom), true)) {
      if (looksLikeDetailCloseX(component.points, component.points.length, component.bounds)) {
        closeGlyphs.add(component.bounds);
      }
    }
  }

  private static final class PixelComponent {
    final Bounds bounds;
    final int[] points;

    PixelComponent(Bounds bounds, int[] points) {
      this.bounds = bounds;
      this.points = points;
    }
  }

  /** One bounded component walk; each detector retains its own color and shape proof. */
  private static List<PixelComponent> pixelComponents(boolean[] foreground, Bounds search, boolean diagonal) {
    List<PixelComponent> components = new ArrayList<>();
    int width = search.right - search.left, height = search.bottom - search.top;
    // An empty border clips the flood to the search rectangle. The caller retains its mask.
    int stride = width + 2;
    boolean[] remaining = new boolean[stride * (height + 2)];
    for (int y = 0; y < height; y++) {
      System.arraycopy(foreground, (search.top + y) * SAMPLE_WIDTH + search.left,
        remaining, (y + 1) * stride + 1, width);
    }
    int[] points = new int[width * height];
    int margin = diagonal ? 1 : 0;
    for (int seed = stride + 1; seed < (height + 1) * stride; seed++) {
      if (!remaining[seed]) continue;
      int head = 0;
      int tail = takeForegroundRun(remaining, seed, points, 0);
      int left = search.right, right = search.left, top = search.bottom, bottom = search.top;
      while (head < tail) {
        int start = head;
        int first = points[head++], last = first;
        while (head < tail && points[head] == last + 1) last = points[head++];
        int row = first / stride;
        int y = search.top + row - 1, x = search.left + first - row * stride - 1;
        left = Math.min(left, x);
        right = Math.max(right, x + last - first + 1);
        top = Math.min(top, y);
        bottom = Math.max(bottom, y + 1);
        for (int offset = -stride; offset <= stride; offset += 2 * stride) {
          int end = last + offset + margin;
          for (int next = first + offset - margin; next <= end; next++) {
            if (!remaining[next]) continue;
            tail = takeForegroundRun(remaining, next, points, tail);
            next = points[tail - 1];
          }
        }
        // Store the original absolute indices as each run leaves the queue.
        int absolute = y * SAMPLE_WIDTH + x;
        for (int i = start; i < head; i++) points[i] = absolute++;
      }
      components.add(new PixelComponent(new Bounds(left, top, right, bottom), Arrays.copyOf(points, tail)));
    }
    return components;
  }

  private static int takeForegroundRun(boolean[] remaining, int seed, int[] points, int tail) {
    int first = seed;
    while (remaining[first - 1]) first--;
    for (int point = first; remaining[point]; point++) {
      remaining[point] = false;
      points[tail++] = point;
    }
    return tail;
  }

  private static boolean looksLikeDetailCloseX(int[] component, int count, Bounds bounds) {
    int width = bounds.right - bounds.left;
    int height = bounds.bottom - bounds.top;
    if (width < 5 || height < 5 || width > 19 || height > 19 ||
      Math.abs(width - height) > 4 || count < 7 || count * 100 > width * height * 58) {
      return false;
    }
    int centerX = (bounds.left + bounds.right - 1) / 2;
    int centerY = (bounds.top + bounds.bottom - 1) / 2;
    if (centerX < 158 || centerX > SAMPLE_WIDTH - 5 || centerY < 7 || centerY > 26) {
      return false;
    }

    int mainDiagonal = 0;
    int antiDiagonal = 0;
    boolean mainTopLeft = false;
    boolean mainBottomRight = false;
    boolean antiTopRight = false;
    boolean antiBottomLeft = false;
    boolean centerCovered = false;
    int diagonalTolerance = Math.max(width, height) * 2;
    int diagonalScale = (width - 1) * (height - 1);
    for (int index = 0; index < count; index++) {
      int x = component[index] % SAMPLE_WIDTH;
      int y = component[index] / SAMPLE_WIDTH;
      int relativeX = x - bounds.left;
      int relativeY = y - bounds.top;
      int mainDistance = Math.abs(relativeX * (height - 1) - relativeY * (width - 1));
      int antiDistance = Math.abs(
        relativeX * (height - 1) + relativeY * (width - 1) - diagonalScale
      );
      if (mainDistance <= diagonalTolerance) {
        mainDiagonal += 1;
        if (relativeX * 3 <= width && relativeY * 3 <= height) mainTopLeft = true;
        if (relativeX * 3 >= width * 2 && relativeY * 3 >= height * 2) mainBottomRight = true;
      }
      if (antiDistance <= diagonalTolerance) {
        antiDiagonal += 1;
        if (relativeX * 3 >= width * 2 && relativeY * 3 <= height) antiTopRight = true;
        if (relativeX * 3 <= width && relativeY * 3 >= height * 2) antiBottomLeft = true;
      }
      if (Math.abs(x - centerX) <= 1 && Math.abs(y - centerY) <= 1) centerCovered = true;
    }
    int minimumDiagonalEvidence = Math.max(4, Math.min(width, height) * 2 / 3);
    return mainDiagonal >= minimumDiagonalEvidence && antiDiagonal >= minimumDiagonalEvidence &&
      mainTopLeft && mainBottomRight && antiTopRight && antiBottomLeft && centerCovered;
  }

  private static boolean looksLikeLogin(int[] pixels) {
    int editableWhite = 0;
    int blueButton = 0;
    for (int y = SAMPLE_HEIGHT / 3; y < SAMPLE_HEIGHT * 4 / 5; y++) {
      for (int x = SAMPLE_WIDTH / 8; x < SAMPLE_WIDTH * 7 / 8; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        int red = (pixel >> 16) & 0xff;
        int green = (pixel >> 8) & 0xff;
        int blue = pixel & 0xff;
        if (red > 220 && green > 220 && blue > 220) editableWhite += 1;
        if (blue > 125 && blue - red > 30 && blue - green > 15) blueButton += 1;
      }
    }
    if (editableWhite > 2_000 && blueButton > 300) return true;
    return looksLikeCurrentDarkLogin(pixels);
  }

  /**
   * Proves ViVi 1.0.99's current dark login layout without reading rendered text.
   *
   * <p>The screen combines three independently bounded shapes which do not occur together on a
   * ticket: the compact orange ViVi mark, a large neutral two-field panel with almost no orange,
   * and the edge-to-edge orange guest bar above the system navigation area. Requiring all three
   * keeps a ticket card, registration slider, or route-home navigation from becoming login proof.</p>
   */
  private static boolean looksLikeCurrentDarkLogin(int[] pixels) {
    int logoOrange = 0;
    int logoOrangeRows = 0;
    for (int y = 55; y < 102; y++) {
      int rowOrange = 0;
      for (int x = 38; x < 158; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) {
          logoOrange += 1;
          rowOrange += 1;
        }
      }
      if (rowOrange >= 10) logoOrangeRows += 1;
    }

    int neutralDarkForm = 0;
    int formOrange = 0;
    for (int y = 90; y < 175; y++) {
      for (int x = 10; x < 182; x++) {
        int pixel = pixels[y * SAMPLE_WIDTH + x];
        int lightness = luminance(pixel);
        if (saturation(pixel) <= 48 && lightness >= 20 && lightness <= 100) {
          neutralDarkForm += 1;
        }
        if (isRegistrationColor(pixel)) formOrange += 1;
      }
    }

    int bottomOrange = 0;
    int bottomWideRows = 0;
    for (int y = 240; y < 283; y++) {
      int rowOrange = 0;
      for (int x = 0; x < SAMPLE_WIDTH; x++) {
        if (isRegistrationColor(pixels[y * SAMPLE_WIDTH + x])) {
          bottomOrange += 1;
          rowOrange += 1;
        }
      }
      if (rowOrange >= 180) bottomWideRows += 1;
    }

    return logoOrange >= 400 && logoOrange <= 2_000 && logoOrangeRows >= 10 &&
      neutralDarkForm >= 11_000 && formOrange <= 200 &&
      bottomOrange >= 3_200 && bottomWideRows >= 16;
  }

  private static Bounds scaleBounds(String wire) {
    String[] values = wire.split(",");
    if (values.length != 4) return null;
    try {
      int left = Integer.parseInt(values[0]) * SAMPLE_WIDTH /
        TicketControlCodeVisualClassifier.SAMPLE_WIDTH;
      int top = Integer.parseInt(values[1]) * SAMPLE_HEIGHT /
        TicketControlCodeVisualClassifier.SAMPLE_HEIGHT;
      int right = Integer.parseInt(values[2]) * SAMPLE_WIDTH /
        TicketControlCodeVisualClassifier.SAMPLE_WIDTH;
      int bottom = Integer.parseInt(values[3]) * SAMPLE_HEIGHT /
        TicketControlCodeVisualClassifier.SAMPLE_HEIGHT;
      return new Bounds(left, top, right, bottom);
    } catch (NumberFormatException ignored) {
      return null;
    }
  }

  private static int[] downsample(int[] source, int sourceWidth, int sourceHeight, int width, int height) {
    // Both probe reductions use exact integer strides with the top-left sampling phase.
    int columnStep = sourceWidth / width;
    int rowStep = (sourceHeight / height) * sourceWidth;
    int[] output = new int[width * height];
    int index = 0;
    for (int row = 0; row < source.length; row += rowStep) {
      for (int x = 0; x < sourceWidth; x += columnStep) output[index++] = source[row + x];
    }
    return output;
  }

  /** Preserve thin neutral header controls from the native probe in both bounded corners. */
  private static int[] preserveProbeHeaderContrast(int[] probe, int[] geometryPixels) {
    int[] output = Arrays.copyOf(geometryPixels, HEADER_CONTROL_END_ROW * SAMPLE_WIDTH);
    preserveProbeHeaderRegion(probe, output, 4, 2, SAMPLE_WIDTH / 2, 34);
    preserveProbeHeaderRegion(
      probe,
      output,
      SAMPLE_WIDTH * 3 / 4,
      2,
      SAMPLE_WIDTH - 2,
      34
    );
    return output;
  }

  private static void preserveProbeHeaderRegion(
    int[] probe,
    int[] output,
    int left,
    int top,
    int right,
    int bottom
  ) {
    int background = medianLuminance(probe, PROBE_WIDTH, left * 2, top * 2, right * 2, bottom * 2);
    for (int y = top; y < bottom; y++) {
      for (int x = left; x < right; x++) {
        int strongest = output[y * SAMPLE_WIDTH + x];
        int source = y * 2 * PROBE_WIDTH + x * 2;
        if (probe[source + 1] == strongest && probe[source + PROBE_WIDTH] == strongest &&
          probe[source + PROBE_WIDTH + 1] == strongest) continue;
        int strongestContrast = -1;
        for (int offsetY = 0; offsetY < 2; offsetY++) {
          for (int offsetX = 0; offsetX < 2; offsetX++) {
            int pixel = probe[(y * 2 + offsetY) * PROBE_WIDTH + x * 2 + offsetX];
            int red = (pixel >> 16) & 0xff;
            int green = (pixel >> 8) & 0xff;
            int blue = pixel & 0xff;
            int saturation = Math.max(red, Math.max(green, blue)) -
              Math.min(red, Math.min(green, blue));
            if (saturation > 112) continue;
            int contrast = Math.abs(luminance(pixel) - background);
            if (contrast > strongestContrast) {
              strongestContrast = contrast;
              strongest = pixel;
            }
          }
        }
        output[y * SAMPLE_WIDTH + x] = strongest;
      }
    }
  }

  private static boolean isRegistrationColor(int pixel) {
    int red = (pixel >> 16) & 0xff;
    int green = (pixel >> 8) & 0xff;
    int blue = pixel & 0xff;
    return red >= 175 && green >= 95 && green <= 238 && blue <= 110 && red - green >= 22;
  }

  private static int saturation(int pixel) {
    int red = (pixel >> 16) & 0xff;
    int green = (pixel >> 8) & 0xff;
    int blue = pixel & 0xff;
    return Math.max(red, Math.max(green, blue)) - Math.min(red, Math.min(green, blue));
  }

  private static boolean isTicketListHeaderColor(int pixel) {
    int red = (pixel >> 16) & 0xff;
    int green = (pixel >> 8) & 0xff;
    int blue = pixel & 0xff;
    return isRegistrationColor(pixel) ||
      (red >= 165 && green >= 40 && green <= 150 && blue <= 120 &&
        red - green >= 50 && red - blue >= 50);
  }

  /** Exact upper median of the existing eight-bit samples, with fixed-size scratch space. */
  private static int medianLuminance(int[] pixels, int stride, int left, int top, int right, int bottom) {
    int[] counts = new int[256];
    for (int y = top; y < bottom; y++) {
      for (int i = y * stride + left, end = y * stride + right; i < end; i++) counts[luminance(pixels[i])]++;
    }
    int rank = (right - left) * (bottom - top) / 2;
    int value = 0;
    while (rank >= counts[value]) {
      rank -= counts[value];
      value++;
    }
    return value;
  }

  private static int luminance(int pixel) {
    int red = (pixel >> 16) & 0xff;
    int green = (pixel >> 8) & 0xff;
    int blue = pixel & 0xff;
    return (red * 54 + green * 183 + blue * 19) >> 8;
  }

}
