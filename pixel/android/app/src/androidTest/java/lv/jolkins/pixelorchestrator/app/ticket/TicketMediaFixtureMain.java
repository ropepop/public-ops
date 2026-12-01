package lv.jolkins.pixelorchestrator.app.ticket;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.PrintStream;
import android.os.SystemClock;
import java.util.Arrays;

/** Synthetic bytes only; no capture, network, input, state file or Android UI. */
public final class TicketMediaFixtureMain {
  public static void main(String[] args) {
    System.setOut(new PrintStream(new FileOutputStream(FileDescriptor.out), true));
    System.setErr(new PrintStream(new FileOutputStream(FileDescriptor.err), true));
    try {
      if (args.length == 1 && args[0].equals("--color")) {
        new TicketYuvEncoderInstrumentedTest().freshHardwarePicturesKeepTheirCropColorAndPresentationTimeThroughAvc();
        System.out.println("TICKET_CODEC_COLOR_OK");
      } else if (args.length > 0 && args[0].equals("--surface-timing")) {
        boolean softwareDraw = args.length == 2 && args[1].equals("software");
        if (args.length != 1 && !softwareDraw) throw new IllegalArgumentException("--surface-timing [software]");
        TicketSurfaceTimingFixture.run(softwareDraw, 16, 0);
        System.out.println("TICKET_SURFACE_TIMING_OK");
      } else if (args.length == 1 && args[0].equals("--steady-timing")) {
        TicketSurfaceTimingFixture.run(false, 601, 1_000);
        System.out.println("TICKET_SURFACE_TIMING_OK");
      } else run();
    } catch (Throwable failure) {
      failure.printStackTrace(System.err);
      System.exit(1);
    }
  }

  private static void run() throws Exception {
    byte[] config = {0, 0, 0, 1, 0x67, 0x42, 0x11, 0, 0, 0, 1, 0x68, 0x33};
    byte[] idr = {0, 0, 0, 1, 0x65, 0x55, 0x66};
    byte[] expected = {0, 0, 0, 1, 0x67, 0x42, 0x11, 0, 0, 0, 1, 0x68, 0x33,
      0, 0, 0, 1, 0x65, 0x55, 0x66, 0, 0, 0, 1, 9, 16};
    try (TicketH264EncoderOutputAssembler assembler = new TicketH264EncoderOutputAssembler()) {
      check(assembler.accept(config, false, true, false) != null, "config");
      check(assembler.accept(Arrays.copyOfRange(idr, 0, 3), true, false, true) == null, "partial");
      TicketH264EncoderOutputAssembler.EmittedAccessUnit unit =
        assembler.accept(Arrays.copyOfRange(idr, 3, idr.length), false, false, false);
      check(Arrays.equals(expected, unit.payload) && unit.keyFrame && unit.idrKeyFrame && unit.containsVcl, "assembly");
      ByteArrayOutputStream output = new ByteArrayOutputStream();
      TicketH264FrameRecord.write(output, new TicketH264FrameRecord(true, 1, 2, 3, 4, 5, 6, 7, unit.payload));
      TicketH264FrameRecord record = TicketH264FrameRecord.read(new ByteArrayInputStream(output.toByteArray()));
      check(record.keyFrame && record.captureAttemptId == 1 && record.recordEmissionUs == 7
        && Arrays.equals(expected, record.payload), "THF2");
      byte[] packet = TicketTsf3FrameEnvelope.encode(true, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, record.payload);
      check(packet.length == 93 + expected.length && packet[0] == 'T' && packet[3] == '3'
        && Arrays.equals(expected, Arrays.copyOfRange(packet, 93, packet.length)), "TSF3");
      try {
        TicketH264FrameRecord.read(new ByteArrayInputStream(Arrays.copyOf(output.toByteArray(), output.size() - 1)));
        throw new IllegalStateException("truncated payload accepted");
      } catch (EOFException expectedEof) { check("truncated THF2 payload".equals(expectedEof.getMessage()), "EOF"); }
      assembler.accept(new byte[2 * 1024 * 1024], true, false, false);
      assembler.accept(new byte[] {1}, true, false, false);
      check(assembler.consumeOverflowed() && !assembler.consumeOverflowed(), "overflow");
      assembler.reset();
      check(assembler.accept(idr, false, false, true) == null, "reset");
    }
    verifyDemandPublication(false);
    verifyDemandPublication(true);
    verifyActionCadence();
    verifyPrepublicationDemand();
    verifyFailedPublication();
    byte[] partial = new byte[512 * 1024];
    for (int i = 0; i < 16; i++) cycle(partial);
    for (int i = 0; i < 256; i++) cycle(partial);
    System.out.println("MEDIA_OK rounds=256 assembler=java frame_codec=java");
  }

  private static TicketH264FrameRecord picture() {
    return new TicketH264FrameRecord(true,1,1,1,2,3,4,5,new byte[] {0,0,0,1,0x65});
  }

  private static TicketCaptureCadenceScheduler cadence(long now) {
    TicketCaptureCadenceScheduler owner=new TicketCaptureCadenceScheduler(now);
    owner.parkOrdinaryCapture();owner.beginCapture(now,true);
    return owner;
  }

  private static void verifyActionCadence() {
    long now = SystemClock.elapsedRealtime();
    TicketCaptureCadenceScheduler owner = cadence(now);
    check(owner.waitMillis(now + 9, true, true) == 1, "ticket probe spacing");
    check(!owner.beginCapture(now + 10, true, true), "fast probe stays outside the media slot");
    check(owner.waitMillis(now + 10, true, true, TicketCaptureCadenceScheduler.CONTROL_SUBMIT_INTERVAL_MILLIS) == 50,
      "submission proof spacing");
    check(owner.waitMillis(now + 10, true, true, TicketCaptureCadenceScheduler.CONTROL_RESULT_INTERVAL_MILLIS) == 200,
      "result proof spacing");
    check(owner.waitMillis(now + 11, false) == TicketCaptureCadenceScheduler.WAIT_UNTIL_SIGNAL_MILLIS,
      "private scan does not start idle media");
  }

  private static void verifyDemandPublication(boolean atFlush) throws Exception {
    long now=SystemClock.elapsedRealtime();
    TicketCaptureCadenceScheduler owner=cadence(now);
    TicketH264FrameRecord frame=picture();
    ByteArrayOutputStream output=new ByteArrayOutputStream() {
      boolean granted;
      void nextDemand() {
        if(!granted) { granted=true;check(owner.enableDemandGateAndLatchOrdinaryCapture(now+2500,now),"post-publication demand"); }
      }
      @Override public synchronized void write(byte[] bytes,int offset,int length) {
        super.write(bytes,offset,length);
        if(!atFlush&&size()==TicketH264FrameRecord.HEADER_BYTES+frame.payload.length)nextDemand();
      }
      @Override public void flush() { if(atFlush)nextDemand(); }
    };
    TicketUserDisplayCaptureMain.writeFrameRecord(output,frame,owner);
    check(owner.waitMillis(now+999,false)==1,"post-publication demand keeps media pacing");
    check(owner.waitMillis(now+1000,false)==0,"post-publication demand survives writer completion");
    owner.beginCapture(now+1000,false);
    check(owner.waitMillis(now+1001,false)==TicketCaptureCadenceScheduler.WAIT_UNTIL_SIGNAL_MILLIS,"one demand grants only one picture");
  }

  private static void verifyPrepublicationDemand() throws Exception {
    for(int state=0;state<3;state++) {
      long now=SystemClock.elapsedRealtime();TicketCaptureCadenceScheduler owner=cadence(now);
      if(state!=0)check(owner.enableDemandGateAndLatchOrdinaryCapture(state==1?now+2500:now-1,now)==(state==1),"pre-publication demand validity");
      TicketUserDisplayCaptureMain.writeFrameRecord(new ByteArrayOutputStream(),picture(),owner);
      check(owner.waitMillis(now+1000,false)==TicketCaptureCadenceScheduler.WAIT_UNTIL_SIGNAL_MILLIS,"existing/no/expired demand cannot create extra picture");
    }
  }

  private static void verifyFailedPublication() throws Exception {
    long now=SystemClock.elapsedRealtime();TicketCaptureCadenceScheduler owner=cadence(now);
    int[] writes={0};
    OutputStream output=new OutputStream() {
      @Override public void write(int value) throws IOException {
        writes[0]++;owner.enableDemandGateAndLatchOrdinaryCapture(now+2500,now);
        throw new IOException("synthetic_output_failure");
      }
    };
    try {
      TicketUserDisplayCaptureMain.writeFrameRecord(output,picture(),owner);
      throw new AssertionError("failed publication accepted");
    } catch(IOException expected) { check(expected.getMessage().equals("synthetic_output_failure"),"output failure propagates"); }
    check(writes[0]==1,"failed output is never retried");
    check(owner.waitMillis(now+1000,false)==0,"failed output cannot clear a newer demand");
  }

  private static void cycle(byte[] partial) {
    TicketH264EncoderOutputAssembler owner = new TicketH264EncoderOutputAssembler();
    try { check(owner.accept(partial, true, false, false) == null, "pending"); }
    finally { owner.close(); }
    owner.close();
    try { owner.reset(); throw new IllegalStateException("closed owner accepted reset"); }
    catch (IllegalStateException closed) { check("assembler is closed".equals(closed.getMessage()), "close"); }
  }

  private static void check(boolean value, String operation) {
    if (!value) throw new IllegalStateException("media fixture failed: " + operation);
  }
}
