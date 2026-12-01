package lv.jolkins.pixelorchestrator.app.ticket;

import android.annotation.TargetApi;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.ColorMatrix;
import android.graphics.ColorMatrixColorFilter;
import android.graphics.ColorSpace;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.hardware.HardwareBuffer;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.os.Bundle;
import android.os.Debug;
import android.os.OutcomeReceiver;
import android.os.SystemClock;
import java.io.BufferedReader;
import java.io.BufferedOutputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;

public final class TicketUserDisplayCaptureMain {
  static final String START_MARKER = "CAPTURE_MAIN_STARTED";
  static final String REQUEST_MARKER = "CAPTURE_REQUESTED";
  static final String COMPLETE_MARKER = "CAPTURE_MAIN_COMPLETED";
  static final String UNCAUGHT_MARKER = "CAPTURE_UNCAUGHT_EXCEPTION";
  private static final AtomicBoolean captureRequestMarked = new AtomicBoolean(false);
  private static final int SCREEN_CAPTURE_MODE_REQUIRE_OPTIMIZED = 1;
  private static final long VISIBILITY_PROBE_INTERVAL_MILLIS = 2_000L;
  private static final long CONTROL_CODE_VISUAL_PROBE_MILLIS = 2_500L;
  private static final long CONTROL_CODE_VISUAL_GENERATED_HOLD_MILLIS = 1_200L;
  private static final long CONTROL_CODE_VISUAL_REPORT_INTERVAL_MILLIS = 150L;
  private static final long STARTUP_PRIMER_DRAIN_POLL_MILLIS = 20L;
  private static final long STARTUP_PRIMER_FINAL_DRAIN_MILLIS = 300L;
  private static final long STARTUP_PRIMER_SETTLE_MILLIS = 100L;
  private static final long ARM_ACTIVATION_TIMEOUT_MILLIS = 5_000L;
  private static final long ENCODER_INPUT_TIMEOUT_US = 3_000_000L;
  // The public viewer is an SDR canvas. Keep the encoder metadata truthful and apply only a
  // conservative display-referred lift here, after correcting the capture surface's R/B order.
  // No offset is used so black UI surfaces remain black instead of turning gray.
  private static final float HIGH_BRIGHTNESS_SDR_RED_GAIN = 1.08f;
  private static final float HIGH_BRIGHTNESS_SDR_GREEN_GAIN = 1.05f;
  private static final float HIGH_BRIGHTNESS_SDR_BLUE_GAIN = 1.03f;

  private TicketUserDisplayCaptureMain() {}

  static long nextEncoderGeneration(long current, long now) {
    return Math.max(current + 1L, now);
  }

  public static void main(String[] args) throws Exception {
    System.err.println(START_MARKER + " pid=" + android.os.Process.myPid());
    Thread.UncaughtExceptionHandler previous = installUncaughtExceptionMarker();
    boolean completedPrivatePair = runCapture(args);
    Thread.setDefaultUncaughtExceptionHandler(previous);
    System.err.println(COMPLETE_MARKER + " pid=" + android.os.Process.myPid());
    if (completedPrivatePair) {
      // Avoid returning a completed private proof through Android's ExecInit teardown.
      System.out.flush();
      System.err.flush();
      System.exit(0);
    }
  }

  static Thread.UncaughtExceptionHandler installUncaughtExceptionMarker() {
    Thread.UncaughtExceptionHandler previous = Thread.getDefaultUncaughtExceptionHandler();
    Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
      System.err.println(UNCAUGHT_MARKER);
      if (previous != null) previous.uncaughtException(thread, error);
    });
    return previous;
  }

  private static boolean runCapture(String[] args) throws Exception {
    configureCaptureOnlyDetailIdentity(args);
    int width = intArg(args, "--width", 0);
    int height = intArg(args, "--height", 0);
    int sourceWidth = intArg(args, "--source-width", width);
    int sourceHeight = intArg(args, "--source-height", height);
    int cropLeftSource = intArg(args, "--crop-left-source", 0);
    int cropTopSource = intArg(args, "--crop-top-source", 0);
    int cropRightSource = intArg(args, "--crop-right-source", 0);
    int cropBottomSource = intArg(args, "--crop-bottom-source", 0);
    int captureFps = intArg(args, "--fps", TicketCaptureCadenceScheduler.FIXED_FPS);
    if (captureFps != TicketCaptureCadenceScheduler.FIXED_FPS) {
      throw new IllegalArgumentException("fixed all-intra capture requires 1 FPS");
    }
    int encoderFps = TicketCaptureCadenceScheduler.FIXED_FPS;
    int bitrate = Math.max(
      500_000,
      intArg(args, "--bitrate", TicketScreenConfig.USER_DISPLAY_BITRATE)
    );
    int frames = intArg(args, "--frames", 0);
    boolean awaitActivation = hasFlag(args, "--await-activation");
    long activationToken = longArg(args, "--activation-token", 0L);
    long codecGeneration = longArg(args, "--codec-generation", 0L);
    if (width <= 0 || height <= 0 || sourceWidth <= 0 || sourceHeight <= 0) {
      throw new IllegalArgumentException("source and target dimensions are required");
    }
    if (codecGeneration <= 0L) {
      throw new IllegalArgumentException("codec generation is required");
    }
    cropLeftSource = Math.max(0, Math.min(cropLeftSource, Math.max(0, sourceWidth - 1)));
    cropRightSource = Math.max(
      0,
      Math.min(cropRightSource, Math.max(0, sourceWidth - cropLeftSource - 1))
    );
    cropTopSource = Math.max(0, Math.min(cropTopSource, Math.max(0, sourceHeight - 1)));
    cropBottomSource = Math.max(
      0,
      Math.min(cropBottomSource, Math.max(0, sourceHeight - cropTopSource - 1))
    );

    // The native Android display composition can carry a one-pixel colored ring at the
    // physical left, right, and bottom edges. The configured rectangle also leaves two source
    // pixels of sampling guard on the live-proven left edge and one on the right and bottom.
    // Use the same rectangle for encoding, visibility, and every Ticket visual
    // classifier so proof geometry and visible media always describe the same cropped source.
    Rect sourceCrop = sourceCropRect(
      cropLeftSource,
      cropTopSource,
      cropRightSource,
      cropBottomSource,
      sourceWidth,
      sourceHeight
    );
    // Construction only reflects hidden APIs and builds immutable capture parameters. It does
    // not acquire pixels; the first capture() remains below the exact activation-token gate.
    SurfaceCapture capture = new SecureScreenCapture(sourceWidth, sourceHeight);
    // Monitoring and private action proofs share this one-shot capture before encoder construction.
    // Full geometry stays with its requesting owner; no media or capture loop is created.
    if (hasFlag(args, "--monitor-once")) {
      int samples = hasFlag(args, "--capture-only-detail-salt") ? 2 : 1;
      boolean action = hasFlag(args, "--ticket-action-once");
      try (TicketGpuFrameReadback gpu = new TicketGpuFrameReadback(sourceCrop)) {
        long previousStartUs = 0L;
        for (int index = 0; index < samples; index++) {
          long wait = TicketCaptureCadenceScheduler.intervalWaitMillis(previousStartUs, monotonicTimeUs(),
            TicketCaptureCadenceScheduler.ACTIVE_INTERVAL_MILLIS);
          if (wait > 0L) Thread.sleep(wait);
          long capturedAtUs = monotonicTimeUs();
          previousStartUs = capturedAtUs;
          String observation;
          try (CapturedFrame source = captureMeasured(capture)) {
            if (source == null) return false;
            TicketFrameSamples pixels = source.samples(sourceCrop, gpu, TicketFrameSamples.Probe.TICKET, true);
            if (!pixels.looksVisible()) return false;
            VisualProbeClassification current = classifyTicketActionVisualState(pixels, !action);
            observation = "MONITOR_OBSERVATION capture_start_us=" + capturedAtUs +
              " result=" + current.state + (action
                ? " method=ticket_action_visual_probe " + current.extraDiagnostic + source.workDiagnostic() +
                    gpuDiagnostic(pixels) + current.dateWorkDiagnostic : "");
          }
          System.out.println(observation + (samples == 2
            ? " sample_complete_us=" + monotonicTimeUs() : ""));
        }
      }
      return samples == 2;
    }
    AtomicBoolean syncFrameRequested = new AtomicBoolean(true);
    AtomicBoolean captureActivated = new AtomicBoolean(!awaitActivation);
    CountDownLatch activationLatch = new CountDownLatch(awaitActivation ? 1 : 0);
    AtomicReference<ControlCodeVisualProbeRequest> controlCodeVisualProbeRequest =
      new AtomicReference<>(ControlCodeVisualProbeRequest.idle());
    Object frameWaitLock = new Object();
    AtomicLong captureAttemptSequence = new AtomicLong(0L);
    TicketCaptureCadenceScheduler cadenceScheduler = new TicketCaptureCadenceScheduler(
      SystemClock.elapsedRealtime()
    );
    if (frames <= 0) {
      cadenceScheduler.parkOrdinaryCapture();
      System.err.println("CAPTURE_POLICY demand_gated=true");
    }
    TicketNewestFrameHandoff<PendingCapture> pendingFrames = new TicketNewestFrameHandoff<>();
    EncodingOwner encoding = new EncodingOwner(pendingFrames, width, height, bitrate, frames,
      codecGeneration, cadenceScheduler, captureActivated);
    encoding.start();
    TicketPassiveObservationOwner passive = new TicketPassiveObservationOwner(SystemClock::elapsedRealtime,
      TicketUserDisplayCaptureMain::classifyPassivePixels,
      (sample, result) -> System.err.println("PHONE_CONTROL_OBSERVATION method=ticket_action_visual_probe" +
        " capture_start_us=" + sample.captureStartUs + " capture_complete_us=" + sample.captureCompleteUs +
        " classify_done_us=" + SystemClock.elapsedRealtimeNanos() / 1_000L +
        (sample.readUs > 0L
          ? " gpu_readback_us=" + boundedWorkUs(sample.readUs) +
            " gpu_draw_us=" + boundedWorkUs(sample.drawUs) +
            " gpu_wait_us=" + boundedWorkUs(sample.waitUs) +
            " gpu_copy_us=" + boundedWorkUs(sample.copyUs)
          : "") + " " + result));
    Thread commandThread = null;
    try (TicketGpuFrameReadback gpu = new TicketGpuFrameReadback(sourceCrop)) {
      commandThread = startCommandReader(
        syncFrameRequested,
        controlCodeVisualProbeRequest,
        captureActivated,
        activationLatch,
        activationToken,
        frameWaitLock,
        cadenceScheduler,
        encoding,
        passive
      );

      // This is the hard privacy and admission boundary. Before activation the helper may load
      // classes and configure MediaCodec, but it must not acquire a screen capture, post the
      // codec input, dequeue codec output, or write anything to stdout.
      if (awaitActivation && !activationLatch.await(ARM_ACTIVATION_TIMEOUT_MILLIS, TimeUnit.MILLISECONDS)) {
        System.err.println("capture_activation_timeout");
        return false;
      }
      if (!captureActivated.get()) {
        return false;
      }

      int sent = 0;
      int startupVisibilityFrames = 1;
      int blockedOrBlankFrames = 0;
      long lastVisibilityProbeAt = 0L;
      boolean lastVisibilityVisible = true;
      while (frames <= 0 || sent < frames) {
        long started;
        ControlCodeVisualProbeRequest visualProbeRequest;
        boolean controlCodeVisualProbeActive;
        boolean mediaEligible;
        synchronized (frameWaitLock) {
          while (true) {
            started = SystemClock.elapsedRealtime();
            visualProbeRequest = controlCodeVisualProbeRequest.get();
            controlCodeVisualProbeActive = started <= visualProbeRequest.untilMillis.get();
            boolean proofBypass =
              sent == 0 || syncFrameRequested.get() || controlCodeVisualProbeActive;
            boolean privateProof = controlCodeVisualProbeActive && visualProbeRequest.privateProof;
            long interval = !privateProof || visualProbeRequest.ticketAction
              ? TicketCaptureCadenceScheduler.ACTIVE_INTERVAL_MILLIS
              : visualProbeRequest.cleanup ? TicketCaptureCadenceScheduler.CONTROL_RESULT_INTERVAL_MILLIS
                : TicketCaptureCadenceScheduler.CONTROL_SUBMIT_INTERVAL_MILLIS;
            long waitMillis = cadenceScheduler.waitMillis(started, proofBypass, privateProof, interval);
            if (waitMillis == 0L) {
              mediaEligible = cadenceScheduler.beginCapture(started, proofBypass, privateProof);
              break;
            }
            if (waitMillis == TicketCaptureCadenceScheduler.WAIT_UNTIL_SIGNAL_MILLIS) {
              frameWaitLock.wait();
            } else {
              frameWaitLock.wait(waitMillis);
            }
          }
          syncFrameRequested.set(false);
          if (controlCodeVisualProbeActive) passive.pause(); else passive.resume();
        }
        long captureAttemptId = captureAttemptSequence.incrementAndGet();
        long captureStartUs = monotonicTimeUs();
        // Anchor the minimum interval to the actual capture boundary, including sync-call cost.
        cadenceScheduler.restartPeriodFrom((captureStartUs + 999L) / 1_000L, mediaEligible);
        CapturedFrame source = captureMeasured(capture);
        long captureCompleteUs = monotonicTimeUs();
        if (source == null) {
          throw new IllegalStateException("ScreenCapture returned no bitmap");
        }
        boolean ticketTiles = !controlCodeVisualProbeActive || visualProbeRequest.ticketAction;
        boolean visible = lastVisibilityVisible;
        boolean handedToEncoder = false;
        byte[] controlProof = new byte[0];
        try {
          boolean shouldProbeVisibility =
            (sent < startupVisibilityFrames || started - lastVisibilityProbeAt >= VISIBILITY_PROBE_INTERVAL_MILLIS);
          TicketFrameSamples.Probe probe = ticketTiles ? TicketFrameSamples.Probe.TICKET
            : visualProbeRequest.cleanup || visualProbeRequest.submitLayout
              ? TicketFrameSamples.Probe.POPUP : TicketFrameSamples.Probe.COMPACT;
          TicketFrameSamples pixels = source.samples(sourceCrop, gpu, probe, shouldProbeVisibility);
          if (shouldProbeVisibility) {
            lastVisibilityProbeAt = started;
            visible = pixels.looksVisible();
            lastVisibilityVisible = visible;
            if (visible) {
              blockedOrBlankFrames = 0;
              System.err.println("VISIBILITY result=visible");
            } else {
              blockedOrBlankFrames += 1;
              boolean failure = sent >= startupVisibilityFrames && blockedOrBlankFrames >= 4;
              System.err.println(
                "VISIBILITY result=blocked invisible_frames=" + blockedOrBlankFrames +
                  " failure=" + failure +
                  " reason=display_capture_blocked_or_blank"
              );
              if (failure) {
                throw new IllegalStateException("display_capture_blocked_or_blank");
              }
            }
          }
          // Ticket recognition and codec work read the same immutable capture.
          // Publish media promptly instead of waiting for CPU recognition. The
          // code-generation probe retains its diagnostic-before-media ordering.
          if (mediaEligible && ticketTiles) {
            source.retain();
            handedToEncoder = true;
            pendingFrames.offer(new PendingCapture(source, sourceCrop, captureAttemptId,
              captureStartUs, captureCompleteUs, controlProof));
          }
          if (controlCodeVisualProbeActive) {
            VisualProbeClassification visual = visualProbeRequest.ticketAction
              ? classifyTicketActionVisualState(pixels, visualProbeRequest.ticketCurrentOnly)
              : classifyControlCodeVisualState(pixels, visualProbeRequest.cleanup, visualProbeRequest.submitLayout);
            String state = visual.state;
            if (visualProbeRequest.cleanup) {
              controlProof = TicketControlCodeFrameProof.encode(visualProbeRequest.id, state,
                visual.closeBounds, visual.visualSignature, visual.visualSignatureEpoch);
            }
            String boundsDiagnostic = visual.sliderBounds.isEmpty()
              ? ""
              : " slider_bounds=" + visual.sliderBounds;
            if (!visual.closeBounds.isEmpty()) {
              boundsDiagnostic += " close_bounds=" + visual.closeBounds;
            }
            if (!visual.inputBounds.isEmpty()) {
              boundsDiagnostic += " input_bounds=" + visual.inputBounds;
            }
            if (!visual.submitBounds.isEmpty()) {
              boundsDiagnostic += " submit_bounds=" + visual.submitBounds;
            }
            String extraDiagnostic = visual.extraDiagnostic.isEmpty()
              ? ""
              : " " + visual.extraDiagnostic;
            String visualSignatureDiagnostic = visual.visualSignature.isEmpty() ||
              visual.visualSignatureEpoch.isEmpty()
              ? ""
              : " visual_signature=" + visual.visualSignature +
                " visual_signature_epoch=" + visual.visualSignatureEpoch;
            String methodDiagnostic = visualProbeRequest.ticketAction
              ? " method=ticket_action_visual_probe capture_start_us=" + captureStartUs +
                (visualProbeRequest.nextId == 0L && visualProbeRequest.pairRequestedAtMillis > 0L
                  ? " pair_requested_ms=" + visualProbeRequest.pairRequestedAtMillis : "") +
                " capture_complete_us=" + captureCompleteUs + extraDiagnostic + source.workDiagnostic() +
                gpuDiagnostic(pixels) + visual.dateWorkDiagnostic
              : " method=h264_bitmap_probe capture_start_us=" + captureStartUs + visualSignatureDiagnostic + extraDiagnostic;
            if (state.equals("generated")) {
              if (visualProbeRequest.generated.compareAndSet(false, true)) {
                visualProbeRequest.lastReportMillis.set(started);
                extendUntil(visualProbeRequest.untilMillis, started + CONTROL_CODE_VISUAL_GENERATED_HOLD_MILLIS);
                System.err.println(
                  "CONTROL_CODE_VISUAL result=generated reason=" + safeDiagnosticValue(visualProbeRequest.reason) +
                    " probe_id=" + visualProbeRequest.id +
                    methodDiagnostic + boundsDiagnostic
                );
              } else if (started - visualProbeRequest.lastReportMillis.get() >= CONTROL_CODE_VISUAL_REPORT_INTERVAL_MILLIS) {
                visualProbeRequest.lastReportMillis.set(started);
                System.err.println(
                  "CONTROL_CODE_VISUAL result=generated reason=" + safeDiagnosticValue(visualProbeRequest.reason) +
                    " probe_id=" + visualProbeRequest.id +
                    methodDiagnostic + boundsDiagnostic
                );
              }
            } else if (started - visualProbeRequest.lastReportMillis.get() >= CONTROL_CODE_VISUAL_REPORT_INTERVAL_MILLIS) {
              visualProbeRequest.lastReportMillis.set(started);
              System.err.println(
                "CONTROL_CODE_VISUAL result=" + state +
                  " reason=" + safeDiagnosticValue(visualProbeRequest.reason) +
                  " probe_id=" + visualProbeRequest.id +
                  methodDiagnostic + boundsDiagnostic
              );
              if (visualProbeRequest.ticketAction) {
                // Ticket action probes are explicit, one-frame observations. Keeping the request
                // active would rerun the date recognizer on every later fixed-cadence frame even though the
                // action executor can consume only one result for this probe id.
                visualProbeRequest.untilMillis.set(0L);
              }
            }
          }
          if (controlCodeVisualProbeActive && visualProbeRequest.privateProof) visualProbeRequest.untilMillis.set(0L);
          if (!controlCodeVisualProbeActive) {
            passive.offer(pixels.probe(), captureStartUs, captureCompleteUs, pixels.gpuReadUs(),
              pixels.drawUs, pixels.waitUs, pixels.copyUs);
          }
          if (mediaEligible && !handedToEncoder) {
            source.retain();
            handedToEncoder = true;
            pendingFrames.offer(new PendingCapture(source, sourceCrop, captureAttemptId,
              captureStartUs, captureCompleteUs, controlProof));
          }
        } finally {
          // Release the recognition reader; the encoder retains its independent
          // reference until drain, replacement, shutdown, or codec failure cleanup.
          source.releaseReadableBitmap();
          source.close();
        }
        if (controlCodeVisualProbeActive && visualProbeRequest.privateProof) {
          completePrivateProbe(controlCodeVisualProbeRequest, visualProbeRequest, SystemClock.elapsedRealtime());
        }
        // Primer posts are internal encoder work for one captured source picture. Keep --frames
        // probe semantics and the public frame count tied to captured pictures, not primer posts.
        sent += 1;

      }
      pendingFrames.finish();
      encoding.join(8_000L);
    } finally {
      if (commandThread != null) {
        commandThread.interrupt();
      }
      passive.close();
      pendingFrames.close();
      encoding.interrupt();
      try { passive.awaitTermination(100L); }
      catch (InterruptedException ignored) { Thread.currentThread().interrupt(); }
    }
    return false;
  }

  static void configureCaptureOnlyDetailIdentity(String[] args) {
    String salt = null;
    for (int i = 0; i < args.length; i++) {
      if (!"--capture-only-detail-salt".equals(args[i])) continue;
      if (salt != null || i + 1 >= args.length) {
        throw new IllegalArgumentException("invalid capture-only detail identity");
      }
      salt = args[++i];
    }
    if (salt == null) return;
    if (!hasFlag(args, "--monitor-once") || !hasFlag(args, "--ticket-action-once")) {
      throw new IllegalArgumentException("invalid capture-only detail identity");
    }
    TicketControlCodeVisualClassifier.useCaptureOnlyDetailSalt(salt);
  }


  private static final class PendingCapture implements AutoCloseable {
    final CapturedFrame source;
    final Rect sourceCrop;
    final long captureAttemptId, captureStartUs, captureCompleteUs;
    final byte[] controlProof;
    PendingCapture(CapturedFrame source, Rect sourceCrop, long captureAttemptId,
        long captureStartUs, long captureCompleteUs, byte[] controlProof) {
      this.source = source; this.sourceCrop = sourceCrop;
      this.captureAttemptId = captureAttemptId; this.captureStartUs = captureStartUs;
      this.captureCompleteUs = captureCompleteUs;
      this.controlProof = controlProof;
    }
    @Override public void close() { source.close(); }
  }

  /** Codec setup, GPU lifetime, drain and output have exactly one separate owner. */
  private static final class EncodingOwner extends Thread {
    final AtomicBoolean restartRequested = new AtomicBoolean(false);
    final FrameOutput output = new FrameOutput();
    final TicketNewestFrameHandoff<PendingCapture> pendingFrames;
    final int width, height, bitrate, frames;
    final int encoderFps = TicketCaptureCadenceScheduler.FIXED_FPS;
    long codecGeneration;
    final TicketCaptureCadenceScheduler cadenceScheduler;
    final AtomicBoolean captureActivated;
    EncodingOwner(TicketNewestFrameHandoff<PendingCapture> pendingFrames, int width, int height,
        int bitrate, int frames, long codecGeneration,
        TicketCaptureCadenceScheduler cadenceScheduler, AtomicBoolean captureActivated) {
      super("ticket-encoder");
      setDaemon(true);
      this.pendingFrames = pendingFrames; this.width = width; this.height = height;
      this.bitrate = bitrate; this.frames = frames; this.codecGeneration = codecGeneration;
      this.cadenceScheduler = cadenceScheduler;
      this.captureActivated = captureActivated;
    }
    @Override public void run() {
      while (!isInterrupted()) {
        try {
          encodeSession();
          return;
        } catch (InterruptedException stopped) {
          interrupt();
          return;
        } catch (TicketEncoderTeardown.UnsafeReleaseException unsafeRelease) {
          // The process owner observes EOF/exit and performs its existing full helper cleanup.
          // Never accumulate replacement codecs while native ownership is uncertain.
          System.err.println("ENCODER_SESSION state=failed reason=encoder_resources_not_released");
          System.exit(70);
          return;
        } catch (Exception failure) {
          // Encoder failure leaves capture and observation alive. Do not log private
          // exception text; failed output and unavailable capture are distinct signals.
          System.err.println("ENCODER_SESSION state=failed");
          if (pendingFrames.isClosed()) return;
          codecGeneration = nextEncoderGeneration(codecGeneration, SystemClock.elapsedRealtime());
          try { Thread.sleep(500L); } catch (InterruptedException stopped) { interrupt(); return; }
        }
      }
    }
    private void encodeSession() throws Exception {
      try (TicketH264EncoderOutputAssembler outputAssembler = new TicketH264EncoderOutputAssembler()) {
      MediaCodec encoder = MediaCodec.createEncoderByType("video/avc");
      TicketYuvEncoderInput input = null;
      TicketCodecInputLedger codecInputLedger = new TicketCodecInputLedger();
      TicketEncoderStartupPrimer startupPrimer = new TicketEncoderStartupPrimer(frames);
      int sent = 0;
      PendingCapture failedInput = null;
      try {
      if (!encoder.getCodecInfo().isHardwareAccelerated() || android.os.Build.VERSION.SDK_INT < 33) {
        throw new IllegalStateException("hardware_encoder_input_unavailable");
      }
      MediaFormat format = MediaFormat.createVideoFormat("video/avc", width, height);
      format.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar);
      format.setInteger(MediaFormat.KEY_BIT_RATE, bitrate);
      format.setInteger(MediaFormat.KEY_FRAME_RATE, encoderFps);
      format.setInteger(MediaFormat.KEY_PRIORITY, 0);
      format.setInteger(MediaFormat.KEY_LATENCY, 0);
      // Operating rate reserves codec processing capacity, not capture/output cadence.
      // A 1 fps resource hint lets this vendor encoder spend most of a second on
      // each picture. Process promptly; the capture scheduler and output pacer
      // still enforce the single-frame-per-second contract.
      format.setInteger(MediaFormat.KEY_OPERATING_RATE, 30);
      if (supportsCbrBitrateMode(encoder)) {
        format.setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR);
      }
      format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 0);
      format.setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709);
      format.setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_FULL);
      format.setInteger(MediaFormat.KEY_COLOR_TRANSFER, TicketYuvEncoderInput.CODEC_TRANSFER_SRGB);
      format.setInteger(MediaFormat.KEY_PROFILE, MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline);
      format.setInteger(MediaFormat.KEY_LEVEL, MediaCodecInfo.CodecProfileLevel.AVCLevel4);
      encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
      encoder.start();
      input = new TicketYuvEncoderInput(encoder, width, height);
      if (!captureActivated.get()) input.prepareGraphics();
      System.err.println(
        "ENCODER_CONFIG name=" + safeDiagnosticValue(encoder.getName()) +
          " configured_profile=baseline configured_level=4 configured_bitrate_mode=" +
          (supportsCbrBitrateMode(encoder) ? "cbr" : "encoder_default") +
          " bitrate=" + bitrate +
          " configured_fps=" + encoderFps +
          " keyframe_interval_frames=1 frame_dependency_mode=all_intra" +
          " helper_frame_record=thf2 max_payload_bytes=" + TicketH264FrameRecord.MAX_PAYLOAD_BYTES
      );

        PendingCapture packet;
        while ((packet = pendingFrames.take()) != null) {
          boolean inputResolved = false;
          try {
            if (restartRequested.getAndSet(false)) throw new IllegalStateException("encoder_restart_requested");
            // A stalled encoder resumes with the newest still-current picture.
            if (monotonicTimeUs() - packet.captureStartUs >= 3_000_000L) {
              inputResolved = true;
              continue;
            }
            if (sent > 0) requestSyncFrame(encoder);
          if (sent == 0) {
            runStartupPrimer(
              encoder,
              input,
              packet.source.bitmap,
              packet.sourceCrop,
              output,
              outputAssembler,
              startupPrimer,
              codecInputLedger,
              packet.captureAttemptId,
              codecGeneration,
              packet.captureStartUs,
              packet.captureCompleteUs,
              packet.controlProof,
              cadenceScheduler
            );
          } else {
            boolean closeStartupPrimerAfterDrain =
              startupPrimer.firstKeyFrameForwarded() && !startupPrimer.finished();
            if (closeStartupPrimerAfterDrain) {
              startupPrimer.beginBoundaryDrain();
            }
            byte[] admittedProof = codecInputLedger.proofForNextInput(packet.controlProof, startupPrimer.finished());
            long codecInputUs = input.submit(packet.source.bitmap, packet.sourceCrop);
            TicketCodecInputLedger.InputStage inputStage = new TicketCodecInputLedger.InputStage(
              packet.captureAttemptId,
              codecGeneration,
              packet.captureStartUs,
              packet.captureCompleteUs,
              codecInputUs,
              admittedProof
            );
            codecInputLedger.add(inputStage);
            drainEncoderUntilInputResolved(
                encoder,
                output,
                outputAssembler,
                startupPrimer.finished() ? null : startupPrimer,
                codecInputLedger,
                cadenceScheduler,
                inputStage
            );
            if (
              closeStartupPrimerAfterDrain &&
              startupPrimer.boundaryAccessUnitForwarded() &&
              !startupPrimer.finished()
            ) {
              // A delayed vendor encoder can release old primer pictures only after this steady
              // input. Keep the newest IDR from the whole resulting drain, expose exactly
              // that one boundary picture, then open the following steady period.
              startupPrimer.finish();
            }
          }

            inputResolved = true;
            sent++;
          } finally {
            // GPU input retains the bitmap through drain; capture never closes an
            // in-flight picture, even if its pending successor is replaced.
            if (inputResolved) packet.close();
            else failedInput = packet;
          }
        }
      input.endOfStream();
      drainEncoder(
        encoder,
        output,
        outputAssembler,
        true,
        100_000L,
        startupPrimer.finished() ? null : startupPrimer,
        codecInputLedger,
        cadenceScheduler,
        monotonicTimeUs() + ENCODER_INPUT_TIMEOUT_US
      );
      if (!startupPrimer.finished()) {
        startupPrimer.finish();
      }
      outputAssembler.reset();
      codecInputLedger.clear();
      } finally {
        TicketYuvEncoderInput ownedInputTargets = input;
        PendingCapture ownedInput = failedInput;
        TicketEncoderTeardown.release(
          () -> { if (ownedInputTargets != null) ownedInputTargets.close(); },
          encoder::stop,
          encoder::release,
          () -> { if (ownedInput != null) ownedInput.close(); }
        );
      }
      }
    }
  }

  private static Thread startCommandReader(
    AtomicBoolean syncFrameRequested,
    AtomicReference<ControlCodeVisualProbeRequest> controlCodeVisualProbeRequest,
    AtomicBoolean captureActivated,
    CountDownLatch activationLatch,
    long activationToken,
    Object frameWaitLock,
    TicketCaptureCadenceScheduler cadenceScheduler,
    EncodingOwner encoding,
    TicketPassiveObservationOwner passive
  ) {
    Thread thread = new Thread(() -> {
      try (BufferedReader reader = new BufferedReader(new InputStreamReader(System.in))) {
        String line;
        while ((line = reader.readLine()) != null) {
          String cmd = line.trim();
          if (cmd.equals("restart_encoder")) {
            encoding.restartRequested.set(true);
            requestNextSyncFrame(syncFrameRequested, frameWaitLock);
            continue;
          }
          if (cmd.equals("activate:" + activationToken) && activationToken > 0L) {
            if (captureActivated.compareAndSet(false, true)) {
              activationLatch.countDown();
            }
          } else if (cmd.equals("keyframe")) {
            requestNextSyncFrame(syncFrameRequested, frameWaitLock);
          } else if (cmd.startsWith("capture_demand:")) {
            long validUntilMillis = parseLong(
              cmd.substring("capture_demand:".length()),
              0L
            );
            synchronized (frameWaitLock) {
              if (
                cadenceScheduler.enableDemandGateAndLatchOrdinaryCapture(
                  validUntilMillis,
                  SystemClock.elapsedRealtime()
                )
              ) {
                frameWaitLock.notifyAll();
              }
            }
          } else if (
            cmd.startsWith("control_code_visual_probe:") ||
            cmd.startsWith("control_code_submit_visual_probe:") ||
            cmd.startsWith("control_code_submit_private_probe:") ||
            cmd.startsWith("control_code_submit_private_probe_pair:") ||
            cmd.startsWith("control_code_cleanup_visual_probe:") ||
            cmd.startsWith("control_code_cleanup_private_probe:") ||
            cmd.startsWith("control_code_cleanup_private_probe_pair:") ||
            cmd.startsWith("ticket_action_visual_probe:") ||
            cmd.startsWith("ticket_navigation_visual_probe:") ||
            cmd.startsWith("ticket_navigation_visual_probe_pair:") ||
            cmd.startsWith("ticket_readiness_visual_probe_pair:") ||
            cmd.startsWith("ticket_current_visual_probe:")
          ) {
            ControlCodeVisualProbeRequest requested = visualProbeRequest(cmd, SystemClock.elapsedRealtime());
            if (requested == null) continue;
            synchronized (frameWaitLock) {
              if (!installVisualProbeRequest(controlCodeVisualProbeRequest, requested,
                  cmd.startsWith("ticket_readiness_visual_probe_pair:"), SystemClock.elapsedRealtime())) continue;
              passive.pause();
              requestNextSyncFrame(syncFrameRequested, frameWaitLock);
            }
          }
        }
      } catch (Throwable ignored) {
        // Closing stdin is expected when the Kotlin-side engine stops the helper.
      }
    }, "ticket-h264-command-reader");
    thread.setDaemon(true);
    thread.start();
    return thread;
  }

  private static ControlCodeVisualProbeRequest visualProbeRequest(String command, long nowMillis) {
    String[] parts = command.split(":", -1);
    boolean pair = parts[0].equals("ticket_navigation_visual_probe_pair") ||
      parts[0].equals("ticket_readiness_visual_probe_pair") ||
      parts[0].equals("control_code_submit_private_probe_pair") ||
      parts[0].equals("control_code_cleanup_private_probe_pair");
    if (parts.length != (pair ? 3 : 2)) return null;
    long id = parseLong(parts[1], 0L);
    long nextId = pair ? parseLong(parts[2], 0L) : 0L;
    if (id <= 0L || (pair && (nextId <= 0L || nextId != id + 1L))) return null;
    boolean cleanup = parts[0].equals("control_code_cleanup_visual_probe") ||
      parts[0].equals("control_code_cleanup_private_probe") || parts[0].equals("control_code_cleanup_private_probe_pair");
    boolean submit = parts[0].equals("control_code_submit_visual_probe") ||
      parts[0].equals("control_code_submit_private_probe") || parts[0].equals("control_code_submit_private_probe_pair");
    boolean current = parts[0].equals("ticket_current_visual_probe");
    boolean navigation = parts[0].equals("ticket_navigation_visual_probe_pair") ||
      parts[0].equals("ticket_readiness_visual_probe_pair") || parts[0].equals("ticket_navigation_visual_probe");
    boolean privateProof = navigation || parts[0].equals("control_code_submit_private_probe") ||
      parts[0].equals("control_code_submit_private_probe_pair") || parts[0].equals("control_code_cleanup_private_probe") ||
      parts[0].equals("control_code_cleanup_private_probe_pair");
    boolean action = parts[0].equals("ticket_action_visual_probe") || current || navigation;
    if (!action && !cleanup && !submit && !parts[0].equals("control_code_visual_probe")) return null;
    return new ControlCodeVisualProbeRequest(id,
      action ? "ticket_action" : (cleanup ? "control_code_cleanup" : (submit ? "control_code_submit_layout" : "control_code_after_ok")),
      cleanup, submit, action, current, privateProof, nowMillis + CONTROL_CODE_VISUAL_PROBE_MILLIS, nextId,
      nextId > 0L ? nowMillis : 0L);
  }

  private static boolean installVisualProbeRequest(AtomicReference<ControlCodeVisualProbeRequest> current,
      ControlCodeVisualProbeRequest requested, boolean optional, long nowMillis) {
    if (!optional) { current.set(requested); return true; }
    ControlCodeVisualProbeRequest prior = current.get();
    // The first picture can be complete while its reserved sibling is being installed.
    // Treat that entire unexpired reservation, plus generated-code holds, as occupied.
    if (prior != null && (nowMillis <= prior.untilMillis.get() ||
        (prior.nextId > 0L && nowMillis <= prior.deadlineMillis))) return false;
    return current.compareAndSet(prior, requested);
  }

  private static void completePrivateProbe(AtomicReference<ControlCodeVisualProbeRequest> current,
    ControlCodeVisualProbeRequest completed, long nowMillis) {
    completed.untilMillis.set(0L);
    if (completed.nextId > 0L && nowMillis <= completed.deadlineMillis) {
      // Reserve the next legal capture before returning to ordinary work, without reviving an overwritten batch.
      current.compareAndSet(completed, new ControlCodeVisualProbeRequest(completed.nextId,
        completed.reason, completed.cleanup, completed.submitLayout, completed.ticketAction,
        completed.ticketCurrentOnly, completed.privateProof, completed.deadlineMillis, 0L, completed.pairRequestedAtMillis));
    }
  }

  private static final class ControlCodeVisualProbeRequest {
    final long id;
    final String reason;
    final boolean cleanup;
    final boolean submitLayout;
    final boolean ticketAction;
    final boolean ticketCurrentOnly;
    final boolean privateProof;
    final long nextId;
    final long deadlineMillis;
    final long pairRequestedAtMillis;
    final AtomicLong untilMillis;
    final AtomicLong lastReportMillis = new AtomicLong(0L);
    final AtomicBoolean generated = new AtomicBoolean(false);

    ControlCodeVisualProbeRequest(long id, String reason, boolean cleanup, boolean submitLayout,
      boolean ticketAction, boolean ticketCurrentOnly, boolean privateProof, long untilMillis, long nextId,
      long pairRequestedAtMillis) {
      this.id = id;
      this.reason = reason;
      this.cleanup = cleanup;
      this.submitLayout = submitLayout;
      this.ticketAction = ticketAction;
      this.ticketCurrentOnly = ticketCurrentOnly;
      this.privateProof = privateProof;
      this.nextId = nextId;
      this.deadlineMillis = untilMillis;
      this.pairRequestedAtMillis = pairRequestedAtMillis;
      this.untilMillis = new AtomicLong(untilMillis);
    }

    static ControlCodeVisualProbeRequest idle() {
      return new ControlCodeVisualProbeRequest(0L, "idle", false, false, false, false, false, 0L, 0L, 0L);
    }
  }

  private static void requestNextSyncFrame(
    AtomicBoolean syncFrameRequested,
    Object frameWaitLock
  ) {
    synchronized (frameWaitLock) {
      syncFrameRequested.set(true);
      // Wake a parked helper for the next legal cadence boundary. A proof request bypasses
      // viewer demand only; it never moves the one-second deadline forward.
      frameWaitLock.notifyAll();
    }
  }

  private static void runStartupPrimer(
    MediaCodec encoder,
    TicketYuvEncoderInput input,
    Bitmap source,
    Rect sourceCrop,
    OutputStream output,
    TicketH264EncoderOutputAssembler outputAssembler,
    TicketEncoderStartupPrimer primer,
    TicketCodecInputLedger codecInputLedger,
    long captureAttemptId,
    long codecGeneration,
    long captureStartUs,
    long captureCompleteUs,
    byte[] controlProof,
    TicketCaptureCadenceScheduler cadenceScheduler
  ) throws Exception {

    while (primer.canPostAnotherInput() && !primer.firstKeyFrameForwarded()) {
      long nowMillis = SystemClock.elapsedRealtime();
      long waitMillis = primer.millisUntilNextInput(nowMillis);
      if (waitMillis > 0L) {
        drainEncoder(
          encoder,
          output,
          outputAssembler,
          false,
          Math.min(STARTUP_PRIMER_DRAIN_POLL_MILLIS, waitMillis) * 1_000L,
          primer,
          codecInputLedger,
          cadenceScheduler,
          monotonicTimeUs() + ENCODER_INPUT_TIMEOUT_US
        );
        continue;
      }

      requestSyncFrame(encoder);
      byte[] admittedProof = codecInputLedger.proofForNextInput(controlProof, false);
      long codecInputUs = input.submit(source, sourceCrop);
      long inputPostedAt = codecInputUs / 1_000L;
      codecInputLedger.add(new TicketCodecInputLedger.InputStage(
        captureAttemptId,
        codecGeneration,
        captureStartUs,
        captureCompleteUs,
        codecInputUs,
        admittedProof
      ));
      primer.noteInputPosted(inputPostedAt);
      drainEncoder(
        encoder,
        output,
        outputAssembler,
        false,
        STARTUP_PRIMER_DRAIN_POLL_MILLIS * 1_000L,
        primer,
        codecInputLedger,
        cadenceScheduler,
        monotonicTimeUs() + ENCODER_INPUT_TIMEOUT_US
      );
    }

    if (!primer.firstKeyFrameForwarded() && primer.inputPosts() >= primer.inputLimit()) {
      long finalDrainDeadline = primer.lastInputAtMillis() + STARTUP_PRIMER_FINAL_DRAIN_MILLIS;
      while (!primer.firstKeyFrameForwarded() && SystemClock.elapsedRealtime() < finalDrainDeadline) {
        long remainingMillis = Math.max(1L, finalDrainDeadline - SystemClock.elapsedRealtime());
        drainEncoder(
          encoder,
          output,
          outputAssembler,
          false,
          Math.min(STARTUP_PRIMER_DRAIN_POLL_MILLIS, remainingMillis) * 1_000L,
          primer,
          codecInputLedger,
          cadenceScheduler,
          monotonicTimeUs() + ENCODER_INPUT_TIMEOUT_US
        );
      }
    }

    if (primer.firstKeyFrameForwarded()) {
      // A successful primer may have already queued more complete pictures. Consume those now,
      // then keep the gate active until the first steady-cadence boundary for one final sweep.
      long settleDeadline = SystemClock.elapsedRealtime() + STARTUP_PRIMER_SETTLE_MILLIS;
      while (
        primer.mediaOutputs() < primer.inputPosts() &&
        SystemClock.elapsedRealtime() < settleDeadline
      ) {
        long remainingMillis = Math.max(1L, settleDeadline - SystemClock.elapsedRealtime());
        drainEncoder(
          encoder,
          output,
          outputAssembler,
          false,
          Math.min(STARTUP_PRIMER_DRAIN_POLL_MILLIS, remainingMillis) * 1_000L,
          primer,
          codecInputLedger,
          cadenceScheduler,
          monotonicTimeUs() + ENCODER_INPUT_TIMEOUT_US
        );
      }
    } else {
      // Do not open the gate here. The vendor may have delayed rather than dropped these
      // inputs. The first ordinary one-FPS drain will forward one complete keyframe, suppress every
      // sibling it dequeues, and then finish the gate without relying on a residual frame count.
      primer.beginFallbackWait();
    }

  }

  private static void extendUntil(AtomicLong value, long untilMillis) {
    long current;
    do {
      current = value.get();
      if (current >= untilMillis) {
        return;
      }
    } while (!value.compareAndSet(current, untilMillis));
  }

  private static void requestSyncFrame(MediaCodec encoder) {
    try {
      Bundle params = new Bundle();
      params.putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0);
      encoder.setParameters(params);
    } catch (Throwable ignored) {
      // Pixel-side output filtering prevents a rejected request from leaking a dependent frame.
    }
  }

  private static boolean supportsCbrBitrateMode(MediaCodec encoder) {
    try {
      MediaCodecInfo.CodecCapabilities capabilities =
        encoder.getCodecInfo().getCapabilitiesForType("video/avc");
      MediaCodecInfo.EncoderCapabilities encoderCapabilities = capabilities.getEncoderCapabilities();
      return encoderCapabilities != null &&
        encoderCapabilities.isBitrateModeSupported(MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR);
    } catch (Throwable ignored) {
      return false;
    }
  }

  static Paint hardwareColorCorrectionPaint() {
    Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.DITHER_FLAG);
    paint.setFilterBitmap(true);
    paint.setDither(true);
    paint.setColorFilter(new ColorMatrixColorFilter(new ColorMatrix(new float[] {
      0f, 0f, HIGH_BRIGHTNESS_SDR_RED_GAIN, 0f, 0f,
      0f, HIGH_BRIGHTNESS_SDR_GREEN_GAIN, 0f, 0f, 0f,
      HIGH_BRIGHTNESS_SDR_BLUE_GAIN, 0f, 0f, 0f, 0f,
      0f, 0f, 0f, 1f, 0f
    })));
    return paint;
  }

  static void drawScaledCrop(
    Canvas canvas,
    Bitmap source,
    Rect sourceCrop,
    Rect destination,
    Paint paint
  ) {
    canvas.drawBitmap(source, sourceCrop, destination, paint);
  }

  static Rect sourceCropRect(
    int cropLeftSource,
    int cropTopSource,
    int cropRightSource,
    int cropBottomSource,
    int sourceWidth,
    int sourceHeight
  ) {
    return new Rect(
      cropLeftSource,
      cropTopSource,
      sourceWidth - cropRightSource,
      sourceHeight - cropBottomSource
    );
  }

  private static String gpuDiagnostic(TicketFrameSamples frame) {
    return frame.gpuReadUs() == 0L ? "" : " gpu_readback_us=" + boundedWorkUs(frame.gpuReadUs()) +
      " gpu_wait_us=" + boundedWorkUs(frame.waitUs);
  }

  static VisualProbeClassification classifyControlCodeVisualState(
      TicketFrameSamples frame, boolean cleanupProbe, boolean submitLayoutProbe) {
    int[] pixels = frame.probe();
    Rect sourceCrop = frame.crop;
    if (submitLayoutProbe) {
      TicketControlCodeVisualClassifier.SubmitLayout popup = new TicketControlCodeVisualClassifier.SubmitLayout(pixels);
      String layout = popup.state;
      if (popup.needsNativeInput()) {
        // Same immutable source, native input interior only; never export/store this strip.
        int left = sourceCrop.left + sourceCrop.width() * 28 / 96;
        int top = sourceCrop.top + sourceCrop.height() * 64 / 144;
        int right = sourceCrop.left + sourceCrop.width() * 68 / 96;
        int bottom = sourceCrop.top + sourceCrop.height() * 72 / 144;
        int width = right - left, height = bottom - top;
        if (width > 0 && height > 0 && width <= 1_024 && height <= 256) {
          int[] nativeInput = frame.nativePixels(new Rect(left, top, right, bottom));
          try {
            layout = popup.refine(nativeInput, width, height);
          } finally {
            java.util.Arrays.fill(nativeInput, 0);
          }
        }
      }
      return new VisualProbeClassification(
        layout,
        "",
        "",
        popup.inputBounds,
        popup.buttonBounds,
        "",
        "",
        "value_span_rejected=" + (popup.spanRejected && !layout.equals(TicketControlCodeVisualClassifier.CONTROL_POPUP_VALUE_READY))
      );
    }
    TicketControlCodeVisualClassifier.CleanupView cleanup = cleanupProbe
      ? new TicketControlCodeVisualClassifier.CleanupView(pixels) : null;
    String state = cleanup == null ? TicketControlCodeVisualClassifier.classify(pixels) : cleanup.state;
    String closeBounds = cleanup == null ? "" : cleanup.closeBounds;
    String visualSignature = cleanup == null ? TicketControlCodeVisualClassifier.ticketCodeVisualSignature(pixels) : cleanup.signature;
    String visualSignatureEpoch = visualSignature.isEmpty()
      ? ""
      : TicketControlCodeVisualClassifier.ticketCodeVisualSignatureEpoch();
    return new VisualProbeClassification(
      state,
      "",
      closeBounds,
      "",
      "",
      visualSignature,
      visualSignatureEpoch,
      ""
    );
  }

  static VisualProbeClassification classifyTicketActionVisualState(TicketFrameSamples frame, boolean ticketCurrentOnly) {
    Rect sourceCrop = frame.crop;
    int[] pixels = frame.probe();
    RecognitionWork recognition = new RecognitionWork();
    TicketVisualActionClassifier.FrameVerdict verdict = TicketVisualActionClassifier.classifyFrame(pixels, !ticketCurrentOnly);
    TicketVisualActionClassifier.Result result = verdict.result;
    if (!ticketCurrentOnly && TicketVisualActionClassifier.needsListDateResample(result)) {
      TicketVisualActionClassifier.Bounds strip = TicketVisualActionClassifier.listDateStripBounds(
        verdict, sourceCrop.width(), sourceCrop.height());
      if (strip != null) {
        recognition.pause();
        int[] nativeDates = frame.nativePixels(new Rect(sourceCrop.left + strip.left, sourceCrop.top + strip.top,
          sourceCrop.left + strip.right, sourceCrop.top + strip.bottom));
        recognition.resume();
        result = TicketVisualActionClassifier.applyListDateStrip(
          verdict, nativeDates, strip, sourceCrop.height(), java.time.Instant.now());
      }
    }
    if (!ticketCurrentOnly && TicketVisualActionClassifier.needsListDateResample(result)) {
      recognition.pause();
      int[] datePixels = frame.sample(sourceCrop, TicketVisualActionClassifier.PROBE_WIDTH,
        TicketVisualActionClassifier.PROBE_HEIGHT, false);
      recognition.resume();
      result = TicketVisualActionClassifier.applyListDateResample(verdict, datePixels, java.time.Instant.now());
    }
    if (!ticketCurrentOnly &&
        (result.state.equals("unactivated_detail") || result.state.equals("activated_detail"))) {
      recognition.pause();
      TicketVisualActionClassifier.Bounds band = TicketVisualActionClassifier.detailValidityBounds(
        sourceCrop.width(), sourceCrop.height());
      Rect validity = new Rect(sourceCrop.left + band.left, sourceCrop.top + band.top,
        sourceCrop.left + band.right, sourceCrop.top + band.bottom);
      int[] validityPixels = frame.sample(validity, TicketVisualActionClassifier.DETAIL_VALIDITY_WIDTH,
        TicketVisualActionClassifier.DETAIL_VALIDITY_HEIGHT, true);
      recognition.resume();
      TicketVisualActionClassifier.applyDetailValidity(result, validityPixels, java.time.Instant.now());
    }
    recognition.pause();
    String wire = result.wire() + " " + result.diagnosticWire() +
      (verdict.selectedTab.isEmpty() ? "" : " bottom_tab=" + verdict.selectedTab) +
      " normalize_us=" + boundedWorkUs(frame.normalizeUs) + " normalize_cpu_us=" + boundedWorkUs(frame.normalizeCpuUs) +
      recognition.wire();
    VisualProbeClassification visual = new VisualProbeClassification(
      result.state,
      "",
      "",
      "",
      "",
      "",
      "",
      wire.substring(("state=" + result.state).length()).trim()
    );
    visual.dateWorkDiagnostic = result.dateWorkDiagnosticWire();
    return visual;
  }

  private static String classifyPassivePixels(int[] pixels) {
    TicketVisualActionClassifier.FrameVerdict verdict =
      TicketVisualActionClassifier.classifyFrame(pixels, false);
    TicketVisualActionClassifier.Result result = verdict.result;
    return "result=" + result.state + " " + result.wire().substring(("state=" + result.state).length()).trim() +
      " " + result.diagnosticWire() +
      (verdict.selectedTab.isEmpty() ? "" : " bottom_tab=" + verdict.selectedTab);
  }

  static final class VisualProbeClassification {
    final String state;
    final String sliderBounds;
    final String closeBounds;
    final String inputBounds;
    final String submitBounds;
    final String visualSignature;
    final String visualSignatureEpoch;
    final String extraDiagnostic;
    String dateWorkDiagnostic = "";

    VisualProbeClassification(
      String state,
      String sliderBounds,
      String closeBounds,
      String inputBounds,
      String submitBounds,
      String visualSignature,
      String visualSignatureEpoch,
      String extraDiagnostic
    ) {
      this.state = state;
      this.sliderBounds = sliderBounds == null ? "" : sliderBounds;
      this.closeBounds = closeBounds == null ? "" : closeBounds;
      this.inputBounds = inputBounds == null ? "" : inputBounds;
      this.submitBounds = submitBounds == null ? "" : submitBounds;
      this.visualSignature = visualSignature == null ? "" : visualSignature;
      this.visualSignatureEpoch = visualSignatureEpoch == null ? "" : visualSignatureEpoch;
      this.extraDiagnostic = extraDiagnostic == null ? "" : extraDiagnostic;
    }
  }

  private static String safeDiagnosticValue(String value) {
    if (value == null || value.isEmpty()) {
      return "unknown";
    }
    return value.replace(' ', '_').replace('\n', '_').replace('\r', '_');
  }

  private static void drainEncoder(
    MediaCodec encoder,
    OutputStream output,
    TicketH264EncoderOutputAssembler outputAssembler,
    boolean endOfStream,
    long timeoutUs,
    TicketEncoderStartupPrimer startupPrimer,
    TicketCodecInputLedger codecInputLedger,
    TicketCaptureCadenceScheduler cadenceScheduler,
    long deadlineUs
  )
    throws Exception {
    MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
    while (true) {
      if (Thread.currentThread().isInterrupted()) throw new InterruptedException();
      if (monotonicTimeUs() >= deadlineUs) throw new IllegalStateException("encoder_drain_deadline_exceeded");
      int index = encoder.dequeueOutputBuffer(info, timeoutUs);
      if (index == MediaCodec.INFO_TRY_AGAIN_LATER) {
        if (endOfStream) {
          continue;
        }
        // A short empty poll can occur between queued primer siblings and the current picture.
        // Finalize the boundary only after every posted input has produced its complete AU.
        if (codecInputLedger.size() == 0) {
          forwardSelectedBoundaryAccessUnit(output, startupPrimer, cadenceScheduler);
        }
        return;
      }
      if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED || index == MediaCodec.INFO_OUTPUT_BUFFERS_CHANGED) {
        continue;
      }
      if (index < 0) {
        continue;
      }
      int flags = info.flags;
      long presentationTimeUs = info.presentationTimeUs;
      boolean eos = (flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0;
      byte[] data = TicketCodecOutputCopy.copyAndRelease(
        () -> encoder.getOutputBuffer(index), info.offset, info.size,
        () -> encoder.releaseOutputBuffer(index, false)
      );
      boolean codecConfig = (flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0;
      boolean keyFrame = (flags & MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0;
      boolean partialFrame = (flags & MediaCodec.BUFFER_FLAG_PARTIAL_FRAME) != 0;
      if (eos && data.length == 0) {
        // EOS with no bytes must not turn an unfinished partial access unit into a frame.
        outputAssembler.reset();
      } else {
        TicketH264EncoderOutputAssembler.EmittedAccessUnit emitted = outputAssembler.accept(
          data,
          partialFrame,
          codecConfig,
          keyFrame
        );
        if (outputAssembler.consumeOverflowed()) {
          throw new IllegalStateException("encoded access unit exceeds 2 MiB");
        }
        if (emitted == null && !partialFrame && !codecConfig && data.length > 0) {
          throw new IllegalStateException("completed media access unit could not be framed");
        }
        TicketH264FrameRecord frame = null;
        if (emitted != null && emitted.containsVcl) {
          TicketCodecInputLedger.InputStage inputStage = codecInputLedger.take(presentationTimeUs);
          frame = new TicketH264FrameRecord(
            emitted.idrKeyFrame,
            inputStage.captureAttemptId,
            inputStage.codecGeneration,
            inputStage.captureStartUs,
            inputStage.captureCompleteUs,
            inputStage.codecInputUs,
            monotonicTimeUs(),
            0L,
            inputStage.controlProof,
            emitted.payload
          );
        }
        TicketEncoderStartupPrimer.OutputDisposition disposition =
          TicketEncoderStartupPrimer.OutputDisposition.FORWARD;
        if (frame != null && startupPrimer != null) {
          disposition = startupPrimer.classifyCompleteAccessUnit(
              frame,
              emitted.containsVcl,
              emitted.idrKeyFrame,
              SystemClock.elapsedRealtime()
            );
        }
        if (
          frame != null &&
          disposition == TicketEncoderStartupPrimer.OutputDisposition.FORWARD
        ) {
          writeFrameRecord(output, frame, cadenceScheduler);
        }
        if (eos) {
          outputAssembler.reset();
        }
      }
      if (eos) {
        forwardSelectedBoundaryAccessUnit(output, startupPrimer, cadenceScheduler);
        return;
      }
      if (!endOfStream) {
        timeoutUs = 0L;
      }
    }
  }

  private static void drainEncoderUntilInputResolved(
    MediaCodec encoder,
    OutputStream output,
    TicketH264EncoderOutputAssembler outputAssembler,
    TicketEncoderStartupPrimer startupPrimer,
    TicketCodecInputLedger codecInputLedger,
    TicketCaptureCadenceScheduler cadenceScheduler,
    TicketCodecInputLedger.InputStage inputStage
  ) throws Exception {
    // Keep this input as the sole outstanding steady-state post. A stuck codec must
    // reach EncodingOwner's cleanup/restart path; waiting for another input first
    // would also prevent an externally requested encoder restart from taking effect.
    while (codecInputLedger.contains(inputStage)) {
      if (Thread.currentThread().isInterrupted()) throw new InterruptedException();
      if (monotonicTimeUs() - inputStage.codecInputUs > ENCODER_INPUT_TIMEOUT_US) {
        throw new IllegalStateException("encoder_input_deadline_exceeded");
      }
      drainEncoder(
        encoder,
        output,
        outputAssembler,
        false,
        STARTUP_PRIMER_DRAIN_POLL_MILLIS * 1_000L,
        startupPrimer,
        codecInputLedger,
        cadenceScheduler,
        inputStage.codecInputUs + ENCODER_INPUT_TIMEOUT_US
      );
    }
  }

  static void forwardSelectedBoundaryAccessUnit(
    OutputStream output,
    TicketEncoderStartupPrimer startupPrimer,
    TicketCaptureCadenceScheduler cadenceScheduler
  ) throws Exception {
    if (startupPrimer == null || !startupPrimer.boundaryDrainActive()) {
      return;
    }
    TicketH264FrameRecord selected = startupPrimer.completeBoundaryDrain();
    if (selected == null) {
      return;
    }
    writeFrameRecord(output, selected, cadenceScheduler);
    startupPrimer.noteBoundaryAccessUnitForwarded();
  }

  static void writeFrameRecord(
    OutputStream output,
    TicketH264FrameRecord frame,
    TicketCaptureCadenceScheduler cadenceScheduler
  ) throws Exception {
    long pacingWaitMillis = output instanceof FrameOutput ? ((FrameOutput) output).awaitNextPicture() : 0L;
    // A demand triggered by these bytes belongs to the next picture, not this one.
    long emissionUs = monotonicTimeUs();
    cadenceScheduler.notePictureEmitted(
      emissionUs / 1_000L, (frame.captureStartUs + 999L) / 1_000L, pacingWaitMillis);
    TicketH264FrameRecord.write(output, frame.withRecordEmissionUs(emissionUs));
    output.flush();
    if (output instanceof FrameOutput) ((FrameOutput) output).lastEmissionUs = emissionUs;
  }

  /** Pace only media writes, including recovery bursts; capture never waits here. */
  private static final class FrameOutput extends BufferedOutputStream {
    long lastEmissionUs;
    FrameOutput() { super(System.out, 256 * 1024); }
    long awaitNextPicture() throws InterruptedException {
      long wait = TicketCaptureCadenceScheduler.intervalWaitMillis(lastEmissionUs, monotonicTimeUs(),
        TicketCaptureCadenceScheduler.INTERVAL_MILLIS);
      if (wait > 0L) Thread.sleep(wait);
      return wait;
    }
  }

  private static long monotonicTimeUs() {
    return SystemClock.elapsedRealtimeNanos() / 1_000L;
  }

  private static int intArg(String[] args, String name, int fallback) {
    for (int i = 0; i + 1 < args.length; i++) {
      if (name.equals(args[i])) {
        return Integer.parseInt(args[i + 1]);
      }
    }
    return fallback;
  }

  private static long longArg(String[] args, String name, long fallback) {
    for (int i = 0; i + 1 < args.length; i++) {
      if (name.equals(args[i])) {
        return parseLong(args[i + 1], fallback);
      }
    }
    return fallback;
  }

  private static long parseLong(String value, long fallback) {
    try {
      return Long.parseLong(value);
    } catch (NumberFormatException ignored) {
      return fallback;
    }
  }

  private static boolean hasFlag(String[] args, String name) {
    for (String arg : args) {
      if (name.equals(arg)) {
        return true;
      }
    }
    return false;
  }

  private static void runQuietly(ThrowingRunnable block) {
    try {
      block.run();
    } catch (Throwable ignored) {
      // Cleanup path only.
    }
  }

  private interface ThrowingRunnable {
    void run() throws Exception;
  }

  private interface SurfaceCapture {
    CapturedFrame capture() throws Exception;
  }

  private static long boundedWorkUs(long micros) { return Math.min(60_000_000L, Math.max(0L, micros)); }

  /** Android-only work accounting; normalization and statistics queries are outside its intervals. */
  private static final class RecognitionWork {
    private long wallNanos, cpuNanos, wallStart, cpuStart;
    private Long gcCount = 0L, gcMillis = 0L, gcCountStart, gcMillisStart;
    private boolean running;

    RecognitionWork() { resume(); }

    void resume() {
      gcCountStart = runtimeStat("art.gc.gc-count");
      gcMillisStart = runtimeStat("art.gc.gc-time");
      cpuStart = Debug.threadCpuTimeNanos();
      wallStart = System.nanoTime();
      running = true;
    }

    void pause() {
      if (!running) return;
      wallNanos += System.nanoTime() - wallStart;
      cpuNanos += Debug.threadCpuTimeNanos() - cpuStart;
      running = false;
      gcCount = addDelta(gcCount, gcCountStart, runtimeStat("art.gc.gc-count"), 1_000_000L);
      gcMillis = addDelta(gcMillis, gcMillisStart, runtimeStat("art.gc.gc-time"), 60_000L);
    }

    String wire() {
      return " recognizer_us=" + boundedWorkUs(wallNanos / 1_000L) +
        " recognizer_cpu_us=" + boundedWorkUs(cpuNanos / 1_000L) +
        (gcCount == null ? "" : " recognizer_gc_count=" + gcCount) +
        (gcMillis == null ? "" : " recognizer_gc_ms=" + gcMillis);
    }

    private static Long runtimeStat(String key) {
      try {
        String value = Debug.getRuntimeStat(key);
        if (value == null) return null;
        long parsed = Long.parseLong(value);
        return parsed < 0L ? null : parsed;
      } catch (RuntimeException ignored) { return null; }
    }

    private static Long addDelta(Long total, Long start, Long end, long limit) {
      if (total == null || start == null || end == null || end < start || end - start > limit - total) return null;
      return total + (end - start);
    }
  }

  private static CapturedFrame captureMeasured(SurfaceCapture capture) throws Exception {
    if (captureRequestMarked.compareAndSet(false, true)) {
      System.err.println(REQUEST_MARKER + " pid=" + android.os.Process.myPid());
    }
    long wall = System.nanoTime(), cpu = Debug.threadCpuTimeNanos();
    CapturedFrame frame = capture.capture();
    if (frame != null) {
      frame.captureUs = (System.nanoTime() - wall) / 1_000L;
      frame.captureCpuUs = (Debug.threadCpuTimeNanos() - cpu) / 1_000L;
    }
    return frame;
  }

  private static final class CapturedFrame implements AutoCloseable {
    private final Bitmap bitmap;
    private final Object result;
    private final HardwareBuffer hardwareBuffer;
    private Bitmap readable;
    private long captureUs, captureCpuUs, readbackUs, readbackCpuUs;
    private final TicketSharedFrameLifetime lifetime = new TicketSharedFrameLifetime(this::releaseResources);

    CapturedFrame(Bitmap bitmap, Object result, HardwareBuffer hardwareBuffer) {
      this.bitmap = bitmap;
      this.result = result;
      this.hardwareBuffer = hardwareBuffer;
    }

    TicketFrameSamples samples(Rect crop, TicketGpuFrameReadback gpu, TicketFrameSamples.Probe probe, boolean visibility) {
      return new TicketFrameSamples(hardwareBitmap(), this::readableBitmap, crop, gpu, probe, visibility);
    }

    void retain() { lifetime.retain(); }

    /** The GPU-backed capture, without forcing the software copy. */
    synchronized Bitmap hardwareBitmap() {
      if (bitmap == null || bitmap.isRecycled()) throw new IllegalStateException("capture bitmap unavailable");
      return bitmap;
    }

    synchronized Bitmap readableBitmap() {
      if (bitmap == null || bitmap.isRecycled()) throw new IllegalStateException("capture bitmap unavailable");
      if (bitmap.getConfig() != Bitmap.Config.HARDWARE) return bitmap;
      if (readable == null) {
        long wall = System.nanoTime(), cpu = Debug.threadCpuTimeNanos();
        readable = bitmap.copy(Bitmap.Config.ARGB_8888, false);
        readbackUs += (System.nanoTime() - wall) / 1_000L;
        readbackCpuUs += (Debug.threadCpuTimeNanos() - cpu) / 1_000L;
        if (readable == null) throw new IllegalStateException("capture readback unavailable");
      }
      return readable;
    }

    synchronized String workDiagnostic() {
      return " capture_us=" + boundedWorkUs(captureUs) + " capture_cpu_us=" + boundedWorkUs(captureCpuUs) +
        " readback_us=" + boundedWorkUs(readbackUs) + " readback_cpu_us=" + boundedWorkUs(readbackCpuUs);
    }

    // Recognition releases software pixels before the encoder releases its hardware reference.
    synchronized void releaseReadableBitmap() {
      Bitmap released = readable;
      readable = null;
      if (released != null) runQuietly(released::recycle);
    }

    @Override public void close() { lifetime.close(); }

    private void releaseResources() {
      releaseReadableBitmap();
      releaseCapturedResources(bitmap, result, hardwareBuffer);
    }
  }

  @TargetApi(31)
  private static final class SecureScreenCapture implements SurfaceCapture {
    private final Method capture;
    private final Method getHardwareBuffer;
    private final Method getColorSpace;
    private final Object args;
    private final Executor directExecutor = Runnable::run;

    SecureScreenCapture(int width, int height) throws Exception {
      Class<?> screenCapture = Class.forName("android.window.ScreenCapture");
      Class<?> paramsClass = Class.forName("android.window.ScreenCapture$ScreenCaptureParams");
      Class<?> builderClass = Class.forName("android.window.ScreenCapture$ScreenCaptureParams$Builder");
      Constructor<?> constructor = builderClass.getDeclaredConstructor(int.class);
      Object builder = constructor.newInstance(0);
      invokeIfPresent(builder, "setIncludeSystemOverlays", new Class<?>[] { boolean.class }, true);
      invokeIfPresent(builder, "setPixelFormat", new Class<?>[] { int.class }, PixelFormat.RGBA_8888);
      if (screenCaptureOptimizationEnabled(screenCapture)) {
        invokeIfPresent(builder, "setCaptureMode", new Class<?>[] { int.class }, SCREEN_CAPTURE_MODE_REQUIRE_OPTIMIZED);
      }
      invokeIfPresent(builder, "setPreserveDisplayColors", new Class<?>[] { boolean.class }, false);
      // ScreenCapture defaults both secure and protected content policies to CAPTURE.
      invokeIfPresent(builder, "setUseDisplayInstallationOrientation", new Class<?>[] { boolean.class }, false);
      args = builderClass.getDeclaredMethod("build").invoke(builder);
      capture = screenCapture.getDeclaredMethod(
        "capture",
        paramsClass,
        Executor.class,
        OutcomeReceiver.class
      );
      Class<?> resultClass = Class.forName("android.window.ScreenCapture$ScreenCaptureResult");
      getHardwareBuffer = resultClass.getDeclaredMethod("getHardwareBuffer");
      getColorSpace = resultClass.getDeclaredMethod("getColorSpace");
    }

    @Override
    public CapturedFrame capture() throws Exception {
      try (TicketCaptureResult<Object> result = new TicketCaptureResult<>(this::releaseUnclaimedResult)) {
        OutcomeReceiver<Object, Throwable> receiver = new OutcomeReceiver<Object, Throwable>() {
          @Override public void onResult(Object value) { result.succeed(value); }
          @Override public void onError(Throwable error) { result.fail(error); }
        };
        capture.invoke(null, args, directExecutor, receiver);
        return result.awaitAndWrap(350, TimeUnit.MILLISECONDS, value -> {
          if (value == null) return null;
          HardwareBuffer buffer = (HardwareBuffer) getHardwareBuffer.invoke(value);
          if (buffer == null) return null;
          ColorSpace colorSpace = (ColorSpace) getColorSpace.invoke(value);
          Bitmap bitmap = Bitmap.wrapHardwareBuffer(buffer, colorSpace);
          if (bitmap == null) return null;
          try {
            return new CapturedFrame(bitmap, value, buffer);
          } catch (Throwable failure) {
            runQuietly(bitmap::recycle);
            throw failure;
          }
        });
      }
    }

    private void releaseUnclaimedResult(Object value) {
      HardwareBuffer buffer = null;
      try { buffer = (HardwareBuffer) getHardwareBuffer.invoke(value); }
      catch (Throwable ignored) { /* Still attempt result cleanup. */ }
      releaseCapturedResources(null, value, buffer);
    }
  }

  private static void releaseCapturedResources(Bitmap bitmap, Object result, HardwareBuffer buffer) {
    if (bitmap != null) runQuietly(bitmap::recycle);
    closeScreenCaptureResult(result);
    if (buffer != null) runQuietly(() -> { if (!buffer.isClosed()) buffer.close(); });
  }

  private static boolean screenCaptureOptimizationEnabled(Class<?> screenCapture) {
    try {
      Method method = screenCapture.getDeclaredMethod("isScreenCaptureOptimizationEnabled");
      Object value = method.invoke(null);
      return value instanceof Boolean && (Boolean) value;
    } catch (Throwable ignored) {
      return false;
    }
  }

  private static void invokeIfPresent(Object target, String name, Class<?>[] types, Object... args) {
    try {
      Method method = target.getClass().getDeclaredMethod(name, types);
      method.invoke(target, args);
    } catch (NoSuchMethodException ignored) {
      // Android release dependent.
    } catch (Throwable error) {
      throw new IllegalStateException("Failed invoking " + name, error);
    }
  }

  private static void closeScreenCaptureResult(Object value) {
    if (value == null) {
      return;
    }
    try {
      Method close = value.getClass().getDeclaredMethod("close");
      close.invoke(value);
    } catch (Throwable ignored) {
      // ScreenCaptureResult is not closeable on every Android release.
    }
  }
}
