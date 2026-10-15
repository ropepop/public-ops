package lv.jolkins.pixelorchestrator.app.ticket;

import java.util.Arrays;
import org.junit.Test;
import static org.junit.Assert.*;

public class TicketControlCodeVisualClassifierTest {
  private static void paint(int[] pixels, int width, int left, int top, int right, int bottom, int color) {
    for (int y = top; y < bottom; y++) for (int x = left; x < right; x++) pixels[y * width + x] = color;
  }

  private static int[] detail() {
    int[] pixels = new int[48 * 72];
    Arrays.fill(pixels, 0xffb0b0b0);
    paint(pixels, 48, 0, 0, 48, 8, 0xff30353a);
    paint(pixels, 48, 1, 8, 47, 14, 0xffbf4020);
    for (int y = 14; y < 34; y++) for (int x = 8; x < 40; x++) pixels[y * 48 + x] = (x + y) % 2 == 0 ? -1 : 0xff202020;
    paint(pixels, 48, 7, 36, 41, 40, -1);
    for (int x = 9; x < 39; x += 3) pixels[38 * 48 + x] = 0xff202020;
    return pixels;
  }

  private static int[] submit() {
    int[] pixels = new int[96 * 144];
    Arrays.fill(pixels, 0xff303030);
    paint(pixels, 96, 16, 60, 80, 90, 0xffeeeeee);
    paint(pixels, 96, 62, 73, 84, 82, 0xffffa000);
    return pixels;
  }

  @Test public void valueSpanDiagnosticPreservesPopupAdmissionAndTargets() {
    int[] narrow = submit(), wide = submit(), multiline = submit();
    paint(narrow, 96, 32, 65, 40, 66, 0xff202020);
    paint(wide, 96, 32, 65, 58, 66, 0xff202020);
    paint(multiline, 96, 32, 65, 46, 66, 0xff202020);
    paint(multiline, 96, 46, 66, 58, 67, 0xff202020);
    int[][] probes = {narrow, wide, multiline};
    for (int i = 0; i < probes.length; i++) {
      boolean rejected = i == 1;
      assertEquals(rejected ? "control_popup_static_ready" : "control_popup_value_ready",
        TicketControlCodeVisualClassifier.classifySubmitLayout(probes[i]));
      assertEquals(rejected, TicketControlCodeVisualClassifier.submitValueSpanRejected(probes[i]));
      assertEquals("28,63,68,71", TicketControlCodeVisualClassifier.submitInputBounds(probes[i]));
      assertEquals("62,73,84,82", TicketControlCodeVisualClassifier.submitButtonBounds(probes[i]));
    }
  }

  @Test public void shortestHorizontalValueKeepsTargetsAndRejectsCaret() {
    for (int shade : new int[] {0xff3c3c3c, 0xff4b4b4b}) {
      int[] value = submit(), caret = submit();
      paint(value, 96, 32, 65, 34, 66, shade);
      paint(caret, 96, 32, 65, 33, 67, shade);
      assertEquals("control_popup_value_ready", TicketControlCodeVisualClassifier.classifySubmitLayout(value));
      assertEquals("28,63,68,71", TicketControlCodeVisualClassifier.submitInputBounds(value));
      assertEquals("62,73,84,82", TicketControlCodeVisualClassifier.submitButtonBounds(value));
      assertNotEquals("control_popup_value_ready", TicketControlCodeVisualClassifier.classifySubmitLayout(caret));
    }
  }

  @Test public void enteredValueAndMeasuredPlaceholderKeepDistinctAdmissionAndTargets() {
    int[] empty = submit(), placeholder = empty.clone(), entered = empty.clone();
    paint(placeholder, 96, 32, 65, 41, 66, 0xff202020);
    paint(placeholder, 96, 32, 66, 39, 67, 0xff202020);
    placeholder[66 * 96 + 57] = 0xff202020;
    placeholder[67 * 96 + 32] = 0xff202020;
    paint(entered, 96, 32, 65, 40, 66, 0xff202020);
    paint(entered, 96, 40, 66, 46, 67, 0xff202020);
    entered[66 * 96 + 56] = 0xff202020;
    paint(entered, 96, 32, 67, 35, 68, 0xff202020);
    assertEquals("control_popup_static_ready", TicketControlCodeVisualClassifier.classifySubmitLayout(placeholder));
    assertEquals("control_popup_value_ready", TicketControlCodeVisualClassifier.classifySubmitLayout(entered));
    assertEquals("28,63,68,71", TicketControlCodeVisualClassifier.submitInputBounds(entered));
    assertEquals("62,73,84,82", TicketControlCodeVisualClassifier.submitButtonBounds(entered));
    assertNotEquals("control_popup_value_ready", TicketControlCodeVisualClassifier.classifySubmitLayout(empty));
    paint(entered, 96, 62, 73, 84, 82, 0xffeeeeee);
    for (int[] invalid : new int[][] {entered, null, new int[96 * 144 - 1]}) {
      assertNotEquals("control_popup_value_ready", TicketControlCodeVisualClassifier.classifySubmitLayout(invalid));
      assertEquals("", TicketControlCodeVisualClassifier.submitInputBounds(invalid));
      assertEquals("", TicketControlCodeVisualClassifier.submitButtonBounds(invalid));
    }
  }

  @Test public void sparseResultCloseUsesHighResolutionProofWithoutGivingCompactAuthority() {
    int[] coarse = detail();
    paint(coarse, 48, 7, 30, 41, 35, 0xff202020);
    int[] pixels = new int[96 * 144];
    for (int y = 0; y < 144; y++) for (int x = 0; x < 96; x++) pixels[y * 96 + x] = coarse[(y / 2) * 48 + x / 2];
    paint(pixels, 96, 40, 64, 42, 66, -1);
    paint(pixels, 96, 44, 64, 46, 66, -1);
    pixels[63 * 96 + 72] = -1;
    pixels[63 * 96 + 74] = -1;
    pixels[64 * 96 + 73] = -1;
    assertEquals("generated", TicketControlCodeVisualClassifier.classifyForCleanupHighResolution(pixels));
    assertEquals("34,30,39,34", TicketControlCodeVisualClassifier.generatedResultCloseBoundsHighResolution(pixels));
    for (int y = 0; y < 72; y++) for (int x = 0; x < 48; x++) coarse[y * 48 + x] = pixels[(y * 2) * 96 + x * 2];
    assertEquals("", TicketControlCodeVisualClassifier.generatedResultCloseBounds(coarse));
    pixels[64 * 96 + 73] = 0xff202020;
    assertEquals("", TicketControlCodeVisualClassifier.generatedResultCloseBoundsHighResolution(pixels));
  }

  @Test public void staticIdentityExcludesRotatingPixelsAndIncludesTheMetadataBand() {
    int[] pixels = new int[192 * 288];
    Arrays.fill(pixels, 0xff707070);
    String identity = TicketControlCodeVisualClassifier.ticketDetailStaticVisualSignature(pixels, 192, 288);
    assertTrue(identity.matches("[0-9a-f]{24}"));
    paint(pixels, 192, 0, 0, 192, 288 * 34 / 72, -1);
    assertEquals(identity, TicketControlCodeVisualClassifier.ticketDetailStaticVisualSignature(pixels, 192, 288));
    paint(pixels, 192, 16, 140, 32, 156, 0xff000000);
    assertNotEquals(identity, TicketControlCodeVisualClassifier.ticketDetailStaticVisualSignature(pixels, 192, 288));
  }

  @Test public void malformedProbesCannotGrantCleanupGeometryOrIdentity() {
    for (int[] pixels : new int[][] {null, new int[0], new int[48 * 72 - 1]}) {
      assertSame(TicketControlCodeVisualClassifier.UNKNOWN, TicketControlCodeVisualClassifier.classifyForCleanup(pixels));
      assertEquals("", TicketControlCodeVisualClassifier.generatedResultCloseBounds(pixels));
      assertEquals("", TicketControlCodeVisualClassifier.registrationSliderBounds(pixels));
      assertEquals("", TicketControlCodeVisualClassifier.ticketCodeVisualSignature(pixels));
    }
    assertEquals("", TicketControlCodeVisualClassifier.ticketDetailStaticVisualSignature(new int[0], Integer.MAX_VALUE, Integer.MAX_VALUE));
    assertTrue(TicketVisualDateGlyphRecognizer.recognize(new int[0], Integer.MAX_VALUE, Integer.MAX_VALUE).isEmpty());
  }
}
