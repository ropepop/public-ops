package lv.jolkins.pixelorchestrator.app.ticket;

/** Test APK only: checks installed typed runtime owners in app_process. */
public final class TicketRootRuntimeFixtureMain {
  public static void main(String[] args) throws Exception {
    TicketEncoderStartupPrimer primer = new TicketEncoderStartupPrimer(3);
    if (!primer.canPostInput(1000L)) throw new AssertionError("initial prime input");
    primer.noteInputPosted(1000L);
    if (primer.canPostInput(1099L) || !primer.canPostInput(1100L)) throw new AssertionError("prime cadence");
    if (primer.classifyCompleteAccessUnit(true, true, 1100L) != TicketEncoderStartupPrimer.OutputDisposition.FORWARD) throw new AssertionError("first key");
    primer.beginBoundaryDrain();
    TicketH264FrameRecord frame = new TicketH264FrameRecord(true,1L,1L,1L,1L,1L,1L,1L,new byte[]{0,0,1,0x65});
    primer.bufferBoundaryAccessUnit(frame);
    if (primer.completeBoundaryDrain() != frame) throw new AssertionError("boundary frame reference");
    primer.noteBoundaryAccessUnitForwarded();
    if (!primer.boundaryAccessUnitForwarded()) throw new AssertionError("boundary forward");
    TicketCodecInputLedger ledger = new TicketCodecInputLedger();
    TicketCodecInputLedger.InputStage inputStage = new TicketCodecInputLedger.InputStage(1,1,1,2,3);
    ledger.add(inputStage);
    if (ledger.size() != 1 || !ledger.contains(inputStage)) throw new AssertionError("input admission");
    if (TicketRootHardwareH264CaptureMain.nextEncoderGeneration(Long.MAX_VALUE,1L) != 1L) throw new AssertionError("encoder generation rollover");
    if (TicketCaptureVisibilityClassifier.looksVisible(new int[]{0xff000000,0xff000000})) throw new AssertionError("blackout");
    // The existing visibility contract requires eight bright samples and a dark sample.
    if (!TicketCaptureVisibilityClassifier.looksVisible(new int[]{0xff000000,0xffffffff,0xffffffff,0xffffffff,0xffffffff,0xffffffff,0xffffffff,0xffffffff,0xffffffff})) throw new AssertionError("visible capture");
    System.out.println("ROOT_RUNTIME_OK");
  }
}
