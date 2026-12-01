package lv.jolkins.pixelorchestrator.app.ticket

import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import android.view.WindowManager
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import lv.jolkins.pixelorchestrator.app.AndroidAssetProvider
import lv.jolkins.pixelorchestrator.app.OrchestratorReleaseProvenance
import lv.jolkins.pixelorchestrator.app.SupervisorService
import lv.jolkins.pixelorchestrator.app.phoneautomation.SharedPhysicalTouchMonitor
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationPreferencesStore
import lv.jolkins.pixelorchestrator.app.phoneautomation.ViviTicketPublicCapabilities
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationServiceBridge
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationTicketInputFence
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationViviAuthSurface
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationViviLoginField
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationViviLogoutClickTarget
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhoneAutomationViviLogoutSurface
import lv.jolkins.pixelorchestrator.app.phoneautomation.TicketSliderGestureDispatchResult
import lv.jolkins.pixelorchestrator.app.phoneautomation.PhonePortraitLock
import lv.jolkins.pixelorchestrator.app.phoneautomation.ScreenBrightnessControl
import lv.jolkins.pixelorchestrator.app.phoneautomation.ScreenBrightnessState
import lv.jolkins.pixelorchestrator.app.phoneautomation.TouchBrightnessRuntimeState
import lv.jolkins.pixelorchestrator.deviceexec.DeviceResult
import lv.jolkins.pixelorchestrator.deviceexec.DeviceShellExecutor
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.time.Instant
import java.util.Collections
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

private data class TicketCachedKeyFrame(
  val epoch: Long,
  val sequence: Long,
  val envelope: ByteArray,
  val cachedAtMillis: Long,
  val captureStartUs: Long,
  val sliderMark: TicketSliderFrameMark?
)

private data class TicketSessionStartSafetyPreflight(
  val portrait: PhonePortraitLock.EnsureResult,
  val armHandle: TicketHardwareH264ArmHandle? = null
)

private data class TicketVideoConfigSnapshot(
  val epoch: Long,
  val width: Int,
  val height: Int,
  val message: () -> String
)

class TicketStreamService : Service() {
  private data class ControlCodeBrowserCaptureAck(
    val requestId: String,
    val ok: Boolean,
    val reason: String,
    val frameEpoch: Long,
    val frameSequence: Long,
    val receivedAtMillis: Long
  )

  private class ControlCodeCaptureWait(val requestId: String) {
    val handoff = TicketControlCodeHandoff(requestId)
    val acknowledgement = CompletableDeferred<ControlCodeBrowserCaptureAck>()
  }

  private data class FastControlCodePopupTransaction(
    val input: TicketViviPageAction,
    val submit: TicketViviPageAction
  )

  private data class FastControlCodeDelivery(
    val ok: Boolean,
    val reason: String,
    val streamEpoch: Long = 0L,
    val minFrameSequence: Long = 0L,
    val resultProof: String = "",
    val resultProofAtMillis: Long = 0L
  )


  private data class TicketActivationDispatchPreparation(
    val observation: TicketVisualActionObservation,
    val validityProof: TicketVisualActionObservation,
    val gestureBounds: TicketViviGraphicBounds,
    val inputFence: PhoneAutomationTicketInputFence,
    val captureStreamEpoch: Long,
    val captureRestartCount: Long,
    val actionMutationGeneration: Long,
    val liveEvidence: TicketRegistrationVisualEvidence? = null,
    val retainedCandidate: TicketRegistrationCandidate? = null
  )

  private data class TicketActivationPreparationResult(
    val prepared: TicketActivationDispatchPreparation? = null,
    val reason: String = "ticket_action_visual_unproved"
  )

  private val serviceJob = SupervisorJob()
  private val serviceScope = CoroutineScope(serviceJob + Dispatchers.IO)
  @Volatile private var serviceLifecycleStopping: Boolean = false
  private val streamStartAdmission = TicketStreamStartAdmission()
  private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
  private val deviceExecutor = TicketDeviceShellWorker()
  private val inputDeviceExecutor = TicketDeviceShellWorker()
  private val controlSurfaceCloseDeviceExecutor = DeviceShellExecutor()
  private val recoveryInputDeviceExecutor = DeviceShellExecutor()
  private val wakeDeviceExecutor = TicketDeviceShellWorker()
  private val foregroundDeviceExecutor = TicketDeviceShellWorker()
  private var ticketSpacetimeWorker: TicketSpacetimeWorker? = null
  internal val ticketSpacetimeResultNotifications = Channel<Unit>(Channel.CONFLATED)
  private val ticketSpacetimePhoneOutbox = TicketSpacetimePhoneOutbox(
    criticalTtlMillis = TICKET_SPACETIME_CRITICAL_MESSAGE_TTL_MILLIS,
    nowMillis = SystemClock::elapsedRealtime
  )
  private val ticketActivationCheckpointStore by lazy(LazyThreadSafetyMode.SYNCHRONIZED) {
    TicketActivationCheckpointStore(applicationContext)
  }
  private val videoConnectionOwner = TicketVideoConnectionOwner()
  private val serverMutex = Mutex()
  private val videoClients = Collections.synchronizedSet(mutableSetOf<TicketWebSocket>())
  private val captureDemandSessions = Collections.synchronizedMap(
    mutableMapOf<TicketWebSocket, TicketCaptureDemandSession>()
  )
  private val videoSendStates = Collections.synchronizedMap(mutableMapOf<TicketWebSocket, TicketVideoDeliveryWriter>())
  private val encoderLock = Any()
  private val sessionMutex = Mutex()

  private val controlCodePhoneMutationLane = ControlCodePhoneMutationLane { wakeViewerMaintenance() }
  private val registrationPreparations by lazy { TicketRegistrationPreparationOwner(serviceScope, SystemClock::elapsedRealtime) }
  private val viewerMaintenanceWake = Channel<Unit>(Channel.CONFLATED)
  private var viewerMaintenanceJob: Job? = null
  private var observedViewerPreparation: Deferred<TicketRegistrationCandidate?>? = null
  private val selfRecoveryScheduled = AtomicBoolean(false)
  @Volatile private var selfRecoveryExecuting = false
  @Volatile private var monitoringRecoveryActive = false
  @Volatile private var monitoringRecoveryCompletion: CompletableDeferred<Unit>? = null
  @Volatile private var selfRecoveryState: TicketSelfRecoveryState? = null
  private val selfRecoveryObservationGate = TicketSelfRecoveryObservationGate()
  @Volatile private var selfRecoveryPriorObservation: TicketVisualActionObservation? = null
  private val monitoringFullObservation: TicketVisualActionObservation? get() = phoneControlState.latestDatedObservation()
  private val publicRenewalSelection by lazy { TicketPublicRenewalSelectionStore(this) }
  private val idleRefreshFailureLatch by lazy {
    TicketIdleRefreshFailureLatch(File(filesDir, "ticket_idle_refresh_failure_v1.json"), serviceScope,
      installedRelease = { OrchestratorReleaseProvenance.current(AndroidAssetProvider(assets)).releaseId },
      onWriteFailure = { recordTicketEvent("ticket_idle_refresh_failure_latch_failed") })
  }
  @Volatile private var viewingValidityBaseline: TicketVisualActionObservation? = null
  private var lastTicketProbeDiagnostics: Pair<Long, Map<String, String>>? = null
  @Volatile private var selfRecoveryRemembered: TicketSelfRecoveryIdentity? = null
  @Volatile private var currentTicketAdoptionReceipt = TicketCurrentAdoptionReceipt()
  @Volatile private var activeCurrentTicketAdoptionRunId = ""
  @Volatile private var currentTicketAdoptionSaveUnproved = false
  @Volatile private var ticketVisualActionJobOwnershipActive: Boolean = false
  @Volatile private var ticketVisualActionCaptureLeaseActive: Boolean = false
  @Volatile private var viviReauthCaptureLeaseActive: Boolean = false
  @Volatile private var ticketColdRestartBlocked: Boolean = false
  @Volatile private var activeInput: TicketActionTouchGuard? = null
  private var terminalControlBarrier: Pair<TicketActionFinalizationEnvelope, Long>? = null
  private var terminalReadinessRefreshActionId: String? = null
  private var freshOpenLatestPictureOwner: String? = null
  private val viviReauthState by lazy(LazyThreadSafetyMode.SYNCHRONIZED) {
    TicketViviReauthState(
      SharedPreferencesTicketViviReauthJournalStore(applicationContext),
      SystemClock::elapsedRealtime,
      ::requestTicketSpacetimeResultPublication
    )
  }
  private val controlCodeBrowserCaptureLock = Object()
  private val running = AtomicBoolean(false)
  internal val phoneControlState = TicketPhoneControlState(pictureNowUs = { SystemClock.elapsedRealtimeNanos() / 1_000L })
  private val pendingRootHardwareH264KeyFrame = TicketPendingKeyFrameRequest()
  private val userDisplayCaptureEngine = TicketUserDisplayCaptureEngine(
    scope = serviceScope,
    deviceExecutor = deviceExecutor,
    onFrame = ::handleRootHardwareH264CaptureFrame,
    onCaptureUnavailable = phoneControlState::invalidateCapture,
    onObservation = { observation ->
      ticketActionTiming?.observeProbe(observation)
      if (observation.detailValidityDay != null) {
        phoneControlState.recordFullObservation(observation, registrationEvidenceFence())
      }
      val inputFence = registrationEvidenceFence()
      val otherWork = phoneControlOtherWork()
      val preparingInitialInput = ticketVisualActionJobOwnershipActive && ticketActionMayPrepareLiveEvidence(
        ticketActionV3Snapshot, activeInput?.mutationMayHaveDispatched == true)
      val mayPrepare = !otherWork &&
        ((!ticketVisualActionJobOwnershipActive && activeInput == null) || preparingInitialInput)
      val priorContext = phoneControlState.updates.value.contextRevision
      synchronized(ticketActionV3Lock) {
        val recovery = loadTicketSelfRecovery()
        val journal = loadTicketVisualActionJournal()
        val pictureOwner = freshOpenLatestPictureOwner?.takeIf {
          ticketVisualActionJobOwnershipActive && ticketActionV3Snapshot.actionId == it && !serviceLifecycleStopping
        }
        phoneControlState.observe(
          observation,
          phoneControlBusy(journal, otherWork),
          inputFence.takeIf { mayPrepare },
          inputAvailable = PhoneAutomationServiceBridge.isAccessibilityServiceConnected(),
          recoveryPending = ticketExternalPhoneInputUncertain(recovery, journal),
          streamEpoch = streamEpoch,
          pictureRecoveryPending = ticketSliderPictureRecoveryPending(recovery, journal, pictureOwner),
          inputFence = inputFence, validSliderGeometry = observation.sliderBounds?.let(::registrationGestureBounds) != null
        )
      }
      if (phoneControlState.updates.value.contextRevision != priorContext) {
        registrationPreparations.cancelBackground()
        wakeViewerMaintenance()
      }
      scheduleTicketSelfRecovery(observation)
    },
    pendingKeyFrameRequest = pendingRootHardwareH264KeyFrame
  )

  private var serverJob: Job? = null
  private var serverSocket: ServerSocket? = null
  private var streamSize: TicketStreamSize? = null
  private var ticketBrightnessState: ScreenBrightnessState? = null
  private var brightnessGuardJob: Job? = null
  @Volatile private var ticketBrightnessGuardActive: Boolean = false
  @Volatile private var ticketBrightnessGuardLastReason: String? = null
  @Volatile private var ticketBrightnessGuardLastMessage: String = "Ticket brightness guard is inactive"
  @Volatile private var ticketBrightnessGuardLastEnforcedAtMillis: Long = 0L
  @Volatile private var ticketBrightnessGuardFailures: Long = 0L
  @Volatile private var ticketBrightnessGuardCurrentDisplayPercent: Float? = null
  @Volatile private var ticketBrightnessGuardCurrentPanelBrightness: Int? = null
  @Volatile private var ticketBrightnessGuardCurrentPanelMaxBrightness: Int? = null
  private var inactivityJob: Job? = null
  private var foregroundGuardJob: Job? = null
  private var clientDisconnectStopJob: Job? = null
  private val rootHardwareH264CapturePreparationLock = Any()
  private var rootHardwareH264CapturePreparationJob: Job? = null
  private val rootHardwareH264StartupReadinessLock = Any()
  private var rootHardwareH264StartupReadinessJob: Job? = null
  @Volatile private var activeControlCodeKeyboardClamp: RequestScopedKeyboardClampLease? = null
  @Volatile private var activeControlCodeRawDetailAnchor: String = ""
  @Volatile private var activeControlCodeRawDetailState: TicketVisualPhoneState = TicketVisualPhoneState.UNKNOWN
  @Volatile private var activeControlCodeVisualResultMode: TicketControlCodeVisualResultMode =
    TicketControlCodeVisualResultMode.NONE
  @Volatile private var activeControlCodeVisualSignatureExpiresAtMillis: Long = 0L
  @Volatile private var controlCodeSignatureCleanupRequired: Boolean = false
  private var rootH264BlankProbeJob: Job? = null
  private var ticketScreenWakeLock: PowerManager.WakeLock? = null
  private var ticketScreenWakeLockUsesTouchBrightnessOwner: Boolean? = null
  private val viviStateMemory = TicketViviStateMemory()
  private var streamWatchdogJob: Job? = null
  @Volatile private var viviForegroundGraceUntilMillis: Long = 0L
  @Volatile private var cachedForegroundViolationReason: String? = null
  @Volatile private var cachedForegroundCheckedAtMillis: Long = 0L
  @Volatile private var startupDisconnectGraceUntilMillis: Long = 0L
  @Volatile private var ticketSessionState: String = TICKET_SESSION_IDLE
  @Volatile private var ticketSessionStateChangedAtMillis: Long = SystemClock.elapsedRealtime()
  @Volatile private var ticketSessionStateReason: String = "init"
  @Volatile private var streamActive: Boolean = false
  @Volatile private var ticketSessionGeneration: Long = 0L
  @Volatile private var hardwareCaptureVerified: Boolean = false
  @Volatile private var hardwareFrameBroadcastAllowed: Boolean = false
  @Volatile private var activeCaptureMode: String = CAPTURE_MODE_IDLE
  @Volatile private var fallbackReason: String? = null
  @Volatile private var lastRootH264BlankProbeAtMillis: Long = 0L
  @Volatile private var lastRootH264VisibleProbePassedAtMillis: Long = 0L
  @Volatile private var lastDisplayCaptureProbeResult: String = "not_run"
  @Volatile private var streamWatchdogStage: String = "idle"
  @Volatile private var controlCodeResultEncoderRefreshActive: Boolean = false
  @Volatile private var lastStreamWatchdogAction: String = "none"
  @Volatile private var lastStreamWatchdogReason: String? = null
  @Volatile private var lastStreamRecoveryResult: String = "none"
  @Volatile private var lastStreamRecoveryFailureReason: String? = null
  @Volatile private var lastStreamRecoveryAtMillis: Long = 0L
  @Volatile private var inputGateReason: String = "no_active_control"
  @Volatile private var controlCodeModeActive: Boolean = false
  @Volatile private var controlCodeTransitionGraceUntilMillis: Long = 0L
  private val inactivityStateLock = Any()
  @Volatile private var viewerInputGeneration: Long = 0L
  @Volatile private var lastViewerInputAtMillis: Long = SystemClock.elapsedRealtime()
  @Volatile private var lastSessionStopReason: String? = null
  @Volatile private var lastTicketScreenWakeAtMillis: Long = 0L
  @Volatile private var lastMessage: String = "Ticket server is starting"
  @Volatile private var lastEncoderStartAtMillis: Long = 0L
  @Volatile private var lastConfigSentAtMillis: Long = 0L
  @Volatile private var lastFrameSentAtMillis: Long = 0L
  @Volatile private var encodedFrames: Long = 0L
  @Volatile private var sentFrames: Long = 0L
  private val sliderFrameExactJoinWaits = AtomicLong(0L)
  private val sliderFrameExactJoinTimeouts = AtomicLong(0L)
  @Volatile private var droppedVideoFrames: Long = 0L
  private val clientGenerationCounter = AtomicLong(0L)
  @Volatile private var streamEpoch: Long = 0L
  @Volatile private var frameSequence: Long = 0L
  @Volatile private var latestKeyFrame: TicketCachedKeyFrame? = null
  @Volatile private var lastControlCodeRequestId: String? = null
  @Volatile private var lastControlCodeRequestStatus: String = "idle"
  @Volatile private var lastControlCodeRequestReason: String? = null
  @Volatile private var lastControlCodeRequestDurationMillis: Long? = null
  @Volatile private var lastControlCodeRequestCompletedAtMillis: Long = 0L
  private val ticketActionV3Lock = Any()
  @Volatile private var ticketActionV3Snapshot = TicketVisualActionSnapshot()
  @Volatile private var ticketActionV3Generation: Long = 0L
  /** Advances before every mutating V3 action so read-only visual proofs cannot cross a mutation. */
  @Volatile private var ticketActionV3MutationGeneration: Long = 0L
  @Volatile private var ticketActionTiming: TicketActionTiming? = null
  @Volatile private var controlCodeCaptureWait: ControlCodeCaptureWait? = null
  @Volatile private var lastControlCodeBrowserCaptureReason: String? = null
  @Volatile private var lastControlCodeBrowserCaptureCompletedAtMillis: Long = 0L
  @Volatile private var duplicateControlCodeResultCount: Long = 0L
  @Volatile private var lastDuplicateControlCodeRequestId: String? = null
  @Volatile private var lastDuplicateControlCodeResultAtMillis: Long = 0L

  /**
   * Resolve the rooted H.264 helper once as the service comes up. A cold
   * control-code request can then wait for this same job instead of racing the
   * helper install/classpath probe or starting an encoder that cannot produce
   * frames yet.
   */
  private fun startDisplayCaptureStartupReadiness() {
    synchronized(rootHardwareH264StartupReadinessLock) {
      val existing = rootHardwareH264StartupReadinessJob
      if (existing != null && !existing.isCompleted) {
        return
      }
      rootHardwareH264StartupReadinessJob = serviceScope.launch(Dispatchers.IO) {
        userDisplayCaptureEngine.cleanupStaleProcesses()
        userDisplayCaptureEngine.probe()
      }
    }
  }

  private suspend fun awaitRootHardwareH264StartupReadiness(): TicketHardwareH264Health {
    val existingJob = synchronized(rootHardwareH264StartupReadinessLock) {
      rootHardwareH264StartupReadinessJob
    }
    if (existingJob == null) {
      startDisplayCaptureStartupReadiness()
    }
    val waitJob = synchronized(rootHardwareH264StartupReadinessLock) {
      rootHardwareH264StartupReadinessJob
    }
    waitJob?.join()
    var health = userDisplayCaptureEngine.snapshot()
    if (!health.available) {
      // A failed service-start probe is not a readiness result. Retry through the
      // same serialized job so a viewer arriving during the first probe cannot
      // launch a competing cleanup/probe pair, while a later start can recover
      // from a transient root/APK failure.
      startDisplayCaptureStartupReadiness()
      val retryJob = synchronized(rootHardwareH264StartupReadinessLock) {
        rootHardwareH264StartupReadinessJob
      }
      if (retryJob !== waitJob) {
        retryJob?.join()
      }
      health = userDisplayCaptureEngine.snapshot()
    }
    return health
  }

  override fun onCreate() {
    super.onCreate()
    runningService = this
    serviceScope.launch {
      PhoneAutomationServiceBridge.accessibilityAvailability.collect { connected ->
        phoneControlState.invalidate(
          if (connected) "input_service_connected" else "ticket_action_accessibility_unavailable",
          capturedThroughUs = SystemClock.elapsedRealtime() * 1_000L
        )
      }
    }
    serviceScope.launch {
      PhoneAutomationServiceBridge.focusedInputStates.collect { input ->
        phoneControlState.invalidate(
          "input_window_changed", busy = input.window == null,
          capturedThroughUs = input.changedAtMillis * 1_000L
        )
      }
    }
    serviceScope.launch {
      var touchBeginCount = -1L
      var available = false
      SharedPhysicalTouchMonitor.device.events.collect {
        val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
        if (touch.touchBeginCount != touchBeginCount || (available && !touch.available)) {
          phoneControlState.invalidate("physical_touch_state_changed", busy = touch.active || !touch.available,
            capturedThroughUs = SystemClock.elapsedRealtime() * 1_000L)
        }
        touchBeginCount = touch.touchBeginCount
        available = touch.available
      }
    }
    controlCodeSignatureCleanupRequired = applicationContext.getSharedPreferences(
      CONTROL_CODE_VISUAL_CHECKPOINT_PREFERENCES,
      Context.MODE_PRIVATE
    ).getBoolean(CONTROL_CODE_VISUAL_CHECKPOINT_PENDING_KEY, false)
    serviceScope.launch(Dispatchers.IO) {
      currentCoroutineContext().ensureActive()
      if (serviceLifecycleStopping) return@launch
      startDisplayCaptureStartupReadiness()
      ticketSpacetimeWorker = TicketSpacetimeWorker(
        scope = serviceScope,
        deviceExecutor = inputDeviceExecutor,
        service = this@TicketStreamService
      ).also { worker ->
        worker.start()
      }
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      TicketScreenConfig.ACTION_STOP_SERVER -> {
        serviceLifecycleStopping = true
        streamActive = false
        hardwareCaptureVerified = false
        hardwareFrameBroadcastAllowed = false
        activeCaptureMode = CAPTURE_MODE_IDLE
        stopLocalServer()
        stopSelf()
        return START_NOT_STICKY
      }
      else -> startServer()
    }
    return START_STICKY
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onDestroy() {
    if (runningService === this) runningService = null
    serviceLifecycleStopping = true
    registrationPreparations.close()
    viewerMaintenanceJob?.cancel()
    // Fence all stream/session admission before cancelling children.
    streamActive = false
    hardwareCaptureVerified = false
    hardwareFrameBroadcastAllowed = false
    activeCaptureMode = CAPTURE_MODE_IDLE
    val serviceEnabled = runCatching { TicketServicePreferencesStore(this).load().enabled }.getOrDefault(false)
    brightnessGuardJob?.cancel()
    brightnessGuardJob = null
    ticketBrightnessGuardActive = false
    clientDisconnectStopJob?.cancel()
    clientDisconnectStopJob = null
    ticketSpacetimeWorker?.stop()
    ticketSpacetimeWorker = null
    rootH264BlankProbeJob?.cancel()
    rootH264BlankProbeJob = null
    synchronized(rootHardwareH264StartupReadinessLock) {
      rootHardwareH264StartupReadinessJob?.cancel()
      rootHardwareH264StartupReadinessJob = null
    }
    cancelRootHardwareH264CapturePreparation("service_destroyed")
    cancelInactivityTimer()
    cancelForegroundGuard()

    serviceJob.cancel()
    val serviceChildrenQuiesced = runCatching {
      runBlocking {
        withContext(NonCancellable) {
          withTimeoutOrNull(SERVICE_DESTROY_JOIN_TIMEOUT_MILLIS) {
            registrationPreparations.closeAndJoin()
            serviceJob.join()
            true
          } ?: false
        }
      }
    }.getOrDefault(false)
    if (!serviceChildrenQuiesced) {
      recordTicketEvent("ticket_service_destroy_join_timeout", "capture_admission_fenced=true")
    }
    activeControlCodeKeyboardClamp?.let { clamp ->
      val keyboardClampReleased = runCatching {
        runBlocking {
          withContext(NonCancellable) {
            clamp.release("service_destroyed")
          }
        }
      }.getOrDefault(false)
      if (keyboardClampReleased) {
        activeControlCodeKeyboardClamp = null
      } else {
        preserveControlCodeCleanupCheckpoint("service_destroy_keyboard_restore_unproved")
        recordTicketEvent(
          "keyboard_clamp_restore_failed",
          "reason=service_destroyed durable_cleanup_checkpoint_retained=true"
        )
      }
    }
    activeInput?.finish()
    activeInput = null
    if (serviceEnabled && !touchBrightnessOwnsTicketBrightness()) {
      runCatching { runBlocking { enforceTicketSafeBrightness("service_destroyed_service_enabled") } }
    } else if (serviceEnabled) {
      ticketBrightnessGuardLastMessage = "Ticket brightness guard parked because touch brightness owns panel brightness"
    } else {
      runCatching { runBlocking { restoreTicketBrightness("service_destroyed_service_off") } }
      PhoneAutomationServiceBridge.setRemoteScreenBrightnessState(null)
    }
    PhoneAutomationServiceBridge.setBlackoutOverlaySuppressed(false)
    runCatching { runBlocking { userDisplayCaptureEngine.stopAndJoin("service_destroyed") } }
    closeAllClients("service_destroyed")
    releaseTicketScreenAwake()
    stopLocalServer()
    inputDeviceExecutor.close()
    wakeDeviceExecutor.close()
    foregroundDeviceExecutor.close()
    deviceExecutor.close()
    super.onDestroy()
  }

  private fun startServer() {
    if (!running.compareAndSet(false, true)) {
      return
    }
    serverJob = serviceScope.launch {
      serverMutex.withLock {
        try {
          val socket = ServerSocket().apply {
            reuseAddress = true
            bind(
              InetSocketAddress(
                InetAddress.getByName("127.0.0.1"),
                TicketScreenConfig.SERVICE_PORT
              ),
              SERVER_BACKLOG
            )
          }
          serverSocket = socket
          lastMessage = "Ticket server is listening on 127.0.0.1:${TicketScreenConfig.SERVICE_PORT}"
          while (running.get()) {
            val client = try {
              socket.accept()
            } catch (cancelled: CancellationException) {
              throw cancelled
            } catch (_: Throwable) {
              break
            }
            serviceScope.launch {
              handleHttpClient(client)
            }
          }
        } catch (cancelled: CancellationException) {
          throw cancelled
        } catch (error: Throwable) {
          running.set(false)
          lastMessage = "Ticket server failed to start: ${error.message ?: error::class.java.simpleName}"
          recordTicketEvent("ticket_server_start_failed", safeErrorDetail(error))
        } finally {
          runCatching { serverSocket?.close() }
          serverSocket = null
        }
      }
    }
  }

  private fun stopLocalServer() {
    running.set(false)
    serverJob?.cancel()
    serverJob = null
    runCatching { serverSocket?.close() }
    serverSocket = null
    lastMessage = "Ticket server is stopped"
  }

  private suspend fun handleHttpClient(socket: Socket) {
    socket.soTimeout = SOCKET_TIMEOUT_MILLIS
    val input = BufferedInputStream(socket.getInputStream())
    val output = BufferedOutputStream(socket.getOutputStream())
    runCatching {
      val requestLine = input.readAsciiLine()
      if (requestLine.isBlank()) {
        return@runCatching
      }
      val parts = requestLine.split(" ")
      val method = parts.getOrNull(0).orEmpty()
      val target = parts.getOrNull(1).orEmpty()
      val path = target.substringBefore("?")
      val headers = mutableMapOf<String, String>()
      while (true) {
        val line = input.readAsciiLine()
        if (line.isBlank()) break
        val separator = line.indexOf(':')
        if (separator > 0) {
          headers[line.substring(0, separator).trim().lowercase()] = line.substring(separator + 1).trim()
        }
      }
      if (headers["upgrade"]?.equals("websocket", ignoreCase = true) == true &&
        path == "/api/v1/stream"
      ) {
        acceptWebSocket(socket, input, output, headers)
        return@runCatching
      }
      when {
        method == "GET" && (path == "/" || path == "/api/v1/bootstrap" || path == "/api/v1/cache-cleanup") ->
          sendText(output, 410, "Pixel-local viewer retired; use the public Ticket service")
        method == "GET" && target == "/api/v1/health?ticketRefresh=1" && socket.inetAddress.isLoopbackAddress -> {
          val fence = if (ticketVisualActionJobOwnershipActive || ticketSpacetimeControlCodeRequestActive() ||
            viviReauthCaptureLeaseActive || controlCodeSignatureCleanupRequired) null
          else PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE)
          val capabilities = fence?.let { PhoneAutomationServiceBridge.ticketPublicCapabilities(it) }
            ?: ViviTicketPublicCapabilities()
          sendJsonPayload(output, json.encodeToString(capabilities))
        }
        method == "GET" && path == "/api/v1/health" -> sendJson(output, health())
        else -> sendText(output, 404, "not found")
      }
    }.onFailure { error ->
      recordTicketEvent("http_request_failed", safeErrorDetail(error))
      runCatching {
        if (!socket.isClosed) {
          sendText(output, 500, "internal error: ${safeErrorDetail(error)}")
        }
      }
    }
    if (!socket.isClosed) {
      runCatching { socket.close() }
    }
  }

  private suspend fun acceptWebSocket(
    socket: Socket,
    input: BufferedInputStream,
    output: BufferedOutputStream,
    headers: Map<String, String>
  ) {
    val key = headers["sec-websocket-key"].orEmpty()
    if (key.isBlank()) {
      sendText(output, 400, "missing websocket key")
      return
    }
    output.write(
      buildString {
        append("HTTP/1.1 101 Switching Protocols\r\n")
        append("Upgrade: websocket\r\n")
        append("Connection: Upgrade\r\n")
        append("Sec-WebSocket-Accept: ${TicketWebSocket.acceptKey(key)}\r\n")
        append("\r\n")
      }.toByteArray(Charsets.ISO_8859_1)
    )
    output.flush()
    socket.soTimeout = 0
    lateinit var client: TicketWebSocket
    val clientLifecycleLock = Any()
    val videoClientRegistered = AtomicBoolean(false)
    val generation = nextClientGeneration()
    client = TicketWebSocket(
      socket = socket,
      input = input,
      output = output,
      onText = { message ->
        handleVideoClientCommand(client, message, mediaCommandsAllowed = videoClientRegistered.get())
      },
      onClose = {
        synchronized(clientLifecycleLock) {
            if (videoClientRegistered.getAndSet(false)) {
              videoClients.remove(client)
              captureDemandSessions.remove(client)?.clear()
              videoConnectionOwner.release(generation)
            }
        }
        videoSendStates.remove(client)?.close()
        wakeViewerMaintenance()
        serviceScope.launch {
          sessionMutex.withLock {
            if (totalClientCount() == 0) {
              scheduleClientDisconnectGraceLocked()
            }
          }
        }
      },
      binaryFramesInitiallyAllowed = false
    )
    // Start transport-control handling immediately after the upgrade, including while another
    // socket still owns serialized phone preflight. This lets every replacement answer Ping and
    // clock probes without starting media work or weakening the relay's short dead-path timeout.
    extendStartupDisconnectGrace()
    val videoReadStarted = CompletableDeferred<Unit>()
    val videoReadJob = serviceScope.async {
      videoReadStarted.complete(Unit)
      client.readLoop()
    }
    videoReadStarted.await()
    var acceptedClientGeneration = true
    sessionMutex.withLock {
      synchronized(clientLifecycleLock) {
          if (!client.isOpen()) {
            acceptedClientGeneration = false
          } else {
            acceptedClientGeneration = videoConnectionOwner.bind(generation)
            if (acceptedClientGeneration) {
              closeDuplicateViewerClients()
              clientDisconnectStopJob?.cancel()
              clientDisconnectStopJob = null
              videoSendStates[client] = newVideoDeliveryWriter(client)
              captureDemandSessions[client] = TicketCaptureDemandSession()
              videoClients.add(client)
              videoClientRegistered.set(true)
              markViewerInput("client_connected")
            }
          }
        }
    }
    if (!acceptedClientGeneration) {
      client.close()
      videoReadJob.await()
      return
    }
    if (!startTicketSessionForVideoClientOpen(generation)) {
      client.close()
      videoReadJob.await()
      return
    }
    val currentAfterStart = sessionMutex.withLock {
      synchronized(clientLifecycleLock) {
        if (
          !videoClientRegistered.get() ||
          !client.isOpen() ||
          !videoClients.contains(client) ||
          !videoConnectionOwner.isCurrent(generation)
        ) {
          false
        } else {
          if (ticketSessionOpen()) {
            updateTicketSessionState(TICKET_SESSION_LIVE, "client_connected")
          }
          streamSize?.let { size -> sendConfigAndWarmStart(client, size) }
          ensureEncoderIfPossible()
          scheduleStreamWatchdog()
          true
        }
      }
    }
    if (!currentAfterStart) {
      client.close()
    }
    videoReadJob.await()
  }

  private suspend fun startTicketSessionForVideoClientOpen(generation: Long): Boolean {
    return startTicketSession(lockedStartDecision = {
      when {
        !videoConnectionOwner.isCurrent(generation) -> TicketSessionResponse(
          ok = false, state = ticketSessionState, message = "Video socket was superseded before startup"
        )
        streamActive -> TicketSessionResponse(ok = true, state = ticketSessionState, message = lastMessage)
        controlCodeRequestActive() -> TicketSessionResponse(
          ok = true, state = ticketSessionState, message = "Control-code work owns the phone"
        )
        else -> null
      }
    }).ok
  }

  private fun handleVideoClientCommand(
    client: TicketWebSocket,
    message: String,
    mediaCommandsAllowed: Boolean = true
  ) {
    val phoneReceiveUptimeMicros = SystemClock.elapsedRealtimeNanos() / 1_000L
    val receivedAtUptimeMillis = phoneReceiveUptimeMicros / 1_000L
    val element = runCatching { json.parseToJsonElement(message).jsonObject }.getOrNull() ?: return
    when (element["type"]?.jsonPrimitive?.contentOrNull) {
      "control_code_handoff" -> {
        if (!mediaCommandsAllowed || element["version"]?.jsonPrimitive?.longOrNull != 1L) return
        val rawEpoch = element["streamEpoch"]?.jsonPrimitive?.takeIf { it.isString }?.contentOrNull ?: return
        val epoch = rawEpoch.toLongOrNull()?.takeIf { it in 1..9_007_199_254_740_991L && it.toString() == rawEpoch } ?: return
        videoSendStates[client]?.negotiate(epoch)
      }
      "keyframe" -> if (mediaCommandsAllowed) {
        sendCachedKeyFrameOrRequest(client, element["reason"]?.jsonPrimitive?.contentOrNull ?: "video_client_request")
      }
      "capture_demand" -> {
        if (!mediaCommandsAllowed) return
        val request = TicketCaptureDemandProtocol.parseRequest(element) ?: return
        val session = captureDemandSessions[client] ?: return
        val currentEpoch = synchronized(encoderLock) {
          streamEpoch.takeIf {
            streamActive &&
              activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264 &&
              videoClients.contains(client)
          } ?: 0L
        }
        val admitted = session.admit(
          request = request,
          currentStreamEpoch = currentEpoch,
          receivedAtUptimeMillis = receivedAtUptimeMillis,
          nowUptimeMillis = SystemClock.elapsedRealtime()
        ) { validUntilUptimeMillis ->
          synchronized(encoderLock) {
            if (
              !streamActive ||
              activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 ||
              streamEpoch != request.streamEpoch ||
              !videoClients.contains(client) ||
              SystemClock.elapsedRealtime() > validUntilUptimeMillis
            ) {
              false
            } else {
              userDisplayCaptureEngine.requestOrdinaryCaptureDemand(validUntilUptimeMillis)
            }
          }
        }
        if (admitted == TicketCaptureDemandAdmissionResult.ACCEPTED) {
          wakeViewerMaintenance()
        }
      }
      "clock_probe" -> {
        val request = TicketClockProbeProtocol.parseRequest(element) ?: return
        client.sendTextAtWrite {
          val phoneSendUptimeMicros = SystemClock.elapsedRealtimeNanos() / 1_000L
          TicketClockProbeProtocol.encodeResult(
            request,
            phoneReceiveUptimeMicros,
            phoneSendUptimeMicros
          )
        }
      }
    }
  }

  internal suspend fun handleTicketSpacetimeCommand(
    command: TicketSpacetimeCommand,
    beginIdleRefresh: suspend () -> Boolean = { false }
  ): TicketSpacetimeCommandResult {
    val payload = runCatching { json.parseToJsonElement(command.payloadJson).jsonObject }.getOrNull()
    val reason = payload?.stringValue("reason")
      ?: payload?.stringValue("acceptedReason")
      ?: command.reason.ifBlank { command.commandType }
    return try {
      when (command.commandType) {
        "cold_stop" -> sessionMutex.withLock {
          ticketColdRestartBlocked = true
          if (controlCodeRequestActive() || ticketVisualActionCaptureLeaseActive ||
            viviReauthCaptureLeaseActive || ticketVisualActionJobOwnershipActive) {
            TicketSpacetimeCommandResult(false, "phone_work_in_progress", ticketSpacetimeStreamState())
          } else {
            val stopped = stopTicketSessionLocked("owner_cold_restart")
            val health = userDisplayCaptureEngine.snapshot()
            val proved = stopped.ok && !streamActive && !health.active &&
              health.encoderProcessCount == 0 && health.staleCaptureProcessCount == 0
            TicketSpacetimeCommandResult(proved,
              if (proved) "cold_capture_released" else "cold_shutdown_unproved", ticketSpacetimeStreamState())
          }
        }
        "start" -> {
          if (controlCodeRequestActive()) {
            TicketSpacetimeCommandResult(
              ok = true,
              reason = "control_code_request_owns_start",
              streamState = ticketSpacetimeStreamState()
            )
          } else if (ticketSpacetimeBackgroundStreamAlreadyHealthy()) {
            TicketSpacetimeCommandResult(ok = true, reason = "stream_already_healthy", streamState = ticketSpacetimeStreamState())
          } else {
            startTicketSession().toTicketSpacetimeCommandResult(reason)
          }
        }
        "ticket_action_v3" -> {
          val request = payload?.let(::parseTicketVisualActionRequest)?.copy(
            commandId = command.id,
            commandRevision = command.revision
          )
            ?: return TicketSpacetimeCommandResult(
              ok = false,
              reason = "ticket_action_v3_payload_invalid",
              streamState = ticketSpacetimeStreamState()
            )
          if (request.flow == TICKET_ACTIVATION_REFRESH) {
            if (command.revision != request.actionId || command.id != "${command.ticketId}:${command.backendId}:ticket_action_v3:${request.actionId}") {
              return TicketSpacetimeCommandResult(false, "ticket_action_v3_payload_invalid", ticketSpacetimeStreamState())
            }
            handleRegistrationPreparation(request, command, beginIdleRefresh)
          } else handleTicketVisualActionV3(command, request, beginIdleRefresh)
        }
        "generate_control_code" -> {
          serviceScope.launch(start = CoroutineStart.UNDISPATCHED) {
            handleGenerateControlCode(
              requestId = payload?.stringValue("requestId").orEmpty(),
              digits = payload?.stringValue("digits").orEmpty(),
              fastRevision = payload?.stringValue("fastRevision").orEmpty()
            )
          }
          TicketSpacetimeCommandResult(ok = true, reason = "generate_control_code_started", streamState = ticketSpacetimeStreamState())
        }
        "control_code_browser_capture" -> {
          handleControlCodeBrowserCapture(
            requestId = payload?.stringValue("requestId").orEmpty(),
            ok = payload?.booleanValue("ok") == true || payload?.booleanValue("accepted") == true,
            reason = reason.ifBlank { "browser_capture_confirmed" },
            frameEpoch = payload?.longValue("candidateFrameEpoch") ?: 0L,
            frameSequence = payload?.longValue("candidateFrameSequence") ?: 0L
          )
          TicketSpacetimeCommandResult(ok = true, reason = "browser_capture_recorded", streamState = ticketSpacetimeStreamState())
        }
        else -> {
          TicketSpacetimeCommandResult(ok = false, reason = "unsupported_command", streamState = ticketSpacetimeStreamState())
        }
      }
    } catch (cancelled: CancellationException) {
      throw cancelled
    } catch (error: Throwable) {
      recordTicketEvent("spacetime_command_failed", "${command.commandType}:${safeErrorDetail(error)}")
      val publicReason = if (command.commandType == "ticket_action_v3") {
        "ticket_action_v3_internal_failure"
      } else {
        safeErrorDetail(error).ifBlank { "command_failed" }
      }
      TicketSpacetimeCommandResult(ok = false, reason = publicReason, streamState = ticketSpacetimeStreamState())
    }
  }

  internal suspend fun handleTicketSpacetimeViviReauthCommand(
    command: TicketSpacetimeCommand,
    credentials: TicketSpacetimeViviCredentials?
  ): TicketSpacetimeCommandResult {
    val request = ticketViviReauthRequest(command)
      ?: return viviReauthCommandResult(
        TicketViviReauthSnapshot(
          status = "failed",
          phase = "complete",
          reason = "internal_failure",
          terminal = true
        )
      )
    reconcileTicketSpacetimeViviReauthCommand(command)?.let { return it }
    if (credentials == null || !credentials.valid) {
      return terminalViviReauth(request, "failed", "credential_missing")
    }
    if (credentials.revision != request.credentialRevision) {
      return terminalViviReauth(request, "failed", "credential_revision_stale")
    }
    val prior = viviReauthState.journal
    if (prior.requestId.isNotBlank() && !prior.terminal) {
      val status = if (prior.mutationMayHaveDispatched) "needs_attention" else "failed"
      return terminalViviReauth(request, status, "visual_proof_failed")
    }
    return controlCodePhoneMutationLane.withOwnership(ControlCodePhoneMutationLane.Owner.REAUTH) {
      runViviReauth(request, credentials)
    }.let(::viviReauthCommandResult)
  }

  /**
   * Reconciles only durable phone-side evidence for this exact request. The
   * worker calls this before the database claim so a restart can publish a
   * retained terminal result or deterministic uncertainty without fetching a
   * credential or repeating any physical work.
   */
  internal fun reconcileTicketSpacetimeViviReauthCommand(
    command: TicketSpacetimeCommand
  ): TicketSpacetimeCommandResult? {
    val request = ticketViviReauthRequest(command) ?: return null
    return viviReauthState.reconcile(request)?.let(::viviReauthCommandResult)
  }

  private suspend fun runViviReauth(
    request: TicketViviReauthRequest,
    credentials: TicketSpacetimeViviCredentials
  ): TicketViviReauthSnapshot {
    val originalRecovery = loadTicketSelfRecovery()
    if (ticketExternalPhoneInputUncertain(originalRecovery, loadTicketVisualActionJournal())) {
      return viviReauthState.persistTerminal(ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed"))
    }
    phoneControlState.beginPictureOperation()
    val inputGuard = newTouchGuard()
    activeInput = inputGuard
    var commandStartedProofSessionGeneration: Long? = null
    var provisional = ticketViviReauthSnapshot(request, "failed", "complete", "internal_failure")
    var touchClear = false
    sessionMutex.withLock {
      viviReauthCaptureLeaseActive = true
    }
    try {
      provisional = if (!inputGuard.allowsInput()) {
        ticketViviReauthSnapshot(request, "failed", "complete", "visual_proof_failed")
      } else {
        executeViviReauthAttempt(
          request,
          credentials,
          inputGuard,
          onNewSessionAdmitted = { generation ->
            commandStartedProofSessionGeneration = generation
          }
        )
      }
    } finally {
      withContext(NonCancellable) {
        touchClear = inputGuard.finish()
        if (activeInput === inputGuard) activeInput = null
        PhoneAutomationServiceBridge.clearNonTouchInputTailForBrowserCriticalAction()
        sessionMutex.withLock {
          viviReauthCaptureLeaseActive = false
          commandStartedProofSessionGeneration?.let { generation ->
            scheduleCommandStartedProofStreamCleanupLocked(
              expectedSessionGeneration = generation,
              reason = "vivi_reauth_proof_stream_idle"
            )
          }
        }
        wakeViewerMaintenance()
      }
    }
    val safe = touchClear
    val terminal = if (provisional.ok && !safe) {
      ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    } else {
      provisional
    }
    if (terminal.replacedActivatedSelection(originalRecovery)) {
      // The operator explicitly selected the latest unused fallback. Let its next full observation establish the new baseline.
      if (loadTicketSelfRecovery() != originalRecovery || !persistTicketSelfRecovery(TicketSelfRecoveryState(completed = true))) {
        return viviReauthState.persistTerminal(ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed"))
      }
      selfRecoveryRemembered = null
      selfRecoveryObservationGate.invalidate()
      publicRenewalSelection.clearSelection()
    }
    return viviReauthState.persistTerminal(terminal)
  }

  private suspend fun executeViviReauthAttempt(
    request: TicketViviReauthRequest,
    credentials: TicketSpacetimeViviCredentials,
    inputGuard: TicketActionTouchGuard,
    onNewSessionAdmitted: (Long) -> Unit
  ): TicketViviReauthSnapshot {
    viviReauthState.updatePhase(request, "running", "opening_vivi", "running")
    if (!viviReauthState.persistPhase(request, "opening_vivi") || !inputGuard.allowsInput()) {
      return ticketViviReauthSnapshot(request, "failed", "complete", "visual_proof_failed")
    }
    inputGuard.markMutationMayHaveDispatched()
    val preparedViviDuringSessionStart = !streamActive ||
      activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 ||
      !hardwareCaptureVerified ||
      !hardwareFrameBroadcastAllowed
    if (preparedViviDuringSessionStart) {
      val started = startTicketSession(
        prepareCaptureWithCurrentPhoneMutationOwnership = true,
        onNewSessionAdmitted = onNewSessionAdmitted
      )
      if (!started.ok || !streamActive ||
        activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 ||
        !hardwareCaptureVerified ||
        !hardwareFrameBroadcastAllowed
      ) {
        return ticketViviReauthSnapshot(request, "failed", "complete", "visual_proof_failed")
      }
    }
    if (request.resetAppData) {
      viviReauthState.updatePhase(request, "running", "resetting_vivi", "running")
      if (!viviReauthState.persistPhase(request, "clear_dispatching") ||
        !inputGuard.allowsInput()
      ) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
      inputGuard.markMutationMayHaveDispatched()
      val cleared = inputDeviceExecutor.runScript(
        "pm clear --user 0 ${TicketScreenConfig.VIVI_PACKAGE}",
        VIVI_REAUTH_CLEAR_TIMEOUT_MILLIS.milliseconds
      )
      recordTicketEvent(
        "vivi_reauth_package_clear",
        "ok=${cleared.ok} duration_ms=${cleared.durationMs} exit_code=${cleared.exitCode}"
      )
      if (!cleared.ok || !cleared.stdout.lineSequence().any { it.trim() == "Success" }) {
        return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
      }
      viviReauthState.updatePhase(request, "running", "opening_vivi", "running")
      if (!viviReauthState.persistPhase(request, "opening_vivi") ||
        !inputGuard.allowsInput()
      ) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
      inputGuard.markMutationMayHaveDispatched()
      launchVivi()
    } else if (!preparedViviDuringSessionStart) {
      launchVivi()
    }
    ensureDisplayCaptureIfPossible()
    userDisplayCaptureEngine.requestImmediateRefresh("vivi_reauth_open")

    viviReauthState.updatePhase(request, "running", "detecting_login", "running")
    val login = awaitStableTicketVisualActionObservation(
      reason = "vivi_reauth_login",
      timeoutMillis = VIVI_REAUTH_LOGIN_PROOF_TIMEOUT_MILLIS,
      // v3 alone admits two agreeing UNKNOWN primary states so its independent, exact four-tab
      // side channel can prove an otherwise unrecognized Tickets body. The route policy below
      // still rejects UNKNOWN without a tab and every explicit login or blocker state.
      allowUnknown = request.logoutInApp
    )
    if (!PhoneAutomationServiceBridge.awaitAccessibilityConnection(
        VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
      )
    ) {
      return ticketViviReauthSnapshot(request, "needs_attention", "complete", "login_fields_not_detected")
    }
    val loginSurface = PhoneAutomationServiceBridge.classifyViviAuthSurface(
      TicketScreenConfig.VIVI_PACKAGE
    )
    var logoutReturnTarget: TicketViviReauthReturnTarget? = null
    val signedOutByV3Logout = if (request.logoutInApp &&
      ticketViviLogoutLoginStartObservation(login)
    ) {
      logoutReturnTarget = ticketViviReauthReturnTarget(login)
        ?: return ticketViviReauthSnapshot(request, "failed", "complete", "visual_proof_failed")
      val logoutFailure = performViviInAppLogout(request, login!!, inputGuard)
      if (logoutFailure != null) {
        return ticketViviReauthSnapshot(request, "needs_attention", "complete", logoutFailure)
      }
      true
    } else {
      false
    }
    if (!signedOutByV3Logout) {
      if (login?.state != TicketVisualPhoneState.LOGIN_REQUIRED) {
        return reauthAuthSurfaceResult(request, loginSurface, "login_screen_not_detected")
      }
      if (loginSurface != PhoneAutomationViviAuthSurface.LOGIN) {
        return reauthAuthSurfaceResult(request, loginSurface, "login_fields_not_detected")
      }
    }

    viviReauthState.updatePhase(request, "running", "entering_credentials", "running")
    if (!viviReauthState.persistPhase(request, "email_dispatching") ||
      !inputGuard.allowsInput()
    ) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    inputGuard.markMutationMayHaveDispatched()
    val emailSet = PhoneAutomationServiceBridge.setViviLoginFieldText(
      TicketScreenConfig.VIVI_PACKAGE,
      PhoneAutomationViviLoginField.EMAIL,
      credentials.email,
      VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
    )
    if (!emailSet) return ticketViviReauthSnapshot(request, "failed", "complete", "login_fields_not_detected")
    delay(VIVI_REAUTH_FIELD_SETTLE_MILLIS)

    if (!viviReauthState.persistPhase(request, "password_dispatching") ||
      !inputGuard.allowsInput()
    ) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    inputGuard.markMutationMayHaveDispatched()
    val passwordSet = PhoneAutomationServiceBridge.setViviLoginFieldText(
      TicketScreenConfig.VIVI_PACKAGE,
      PhoneAutomationViviLoginField.PASSWORD,
      credentials.password,
      VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
    )
    if (!passwordSet) return ticketViviReauthSnapshot(request, "failed", "complete", "login_fields_not_detected")
    delay(VIVI_REAUTH_FIELD_SETTLE_MILLIS)

    viviReauthState.updatePhase(request, "running", "submitting", "running")
    if (!viviReauthState.persistPhase(request, "submit_dispatching") ||
      !inputGuard.allowsInput()
    ) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    inputGuard.markMutationMayHaveDispatched()
    val submitted = PhoneAutomationServiceBridge.submitViviLogin(
      TicketScreenConfig.VIVI_PACKAGE,
      VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
    )
    if (!submitted) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    if (!viviReauthState.persistPhase(request, "verifying_signed_in")) {
      return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    }
    viviReauthState.updatePhase(request, "running", "verifying_signed_in", "running")
    return verifyViviReauthResult(request, inputGuard, logoutReturnTarget)
  }

  /**
   * Performs the v3 non-destructive route exactly once per mutation boundary:
   * proved bottom tab -> exact Profile tab -> exact account surface -> one scroll -> exact Iziet.
   * The destructive account-delete control is part of the Accessibility rejection contract and
   * can never be returned as a click target.
   */
  private suspend fun performViviInAppLogout(
    request: TicketViviReauthRequest,
    initialObservation: TicketVisualActionObservation,
    inputGuard: TicketActionTouchGuard
  ): String? {
    viviReauthState.updatePhase(request, "running", "opening_account_controls", "running")
    var routeObservation = initialObservation
    if (routeObservation.state in setOf(
        TicketVisualPhoneState.ACTIVATED_DETAIL,
        TicketVisualPhoneState.UNACTIVATED_DETAIL
      )
    ) {
      val detailClose = routeObservation.backBounds ?: return "logout_control_not_detected"
      if (!viviReauthState.persistPhase(request, "detail_close_dispatching") ||
        !inputGuard.allowsInput()
      ) return "logout_action_uncertain"
      inputGuard.markMutationMayHaveDispatched()
      routeObservation = ticketViviReauthDispatchOnceThenProve(
        dispatch = {
          tapTicketVisualProbeBounds(detailClose) == true
        },
        observeSuccessor = {
          userDisplayCaptureEngine.requestImmediateRefresh("vivi_reauth_detail_closed")
          awaitStableTicketVisualActionObservation(
            reason = "vivi_reauth_detail_closed",
            timeoutMillis = VIVI_REAUTH_LOGIN_PROOF_TIMEOUT_MILLIS,
            allowUnknown = true
          )
        },
        successorProven = { ticketViviLogoutBottomRouteObservation(it) }
      ) ?: return "logout_action_uncertain"
    }

    val profileSurfaces = setOf(
      PhoneAutomationViviLogoutSurface.PROFILE_LANDING,
      PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_BEFORE_SCROLL,
      PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_AFTER_SCROLL
    )
    var accountSurface: PhoneAutomationViviLogoutSurface
    if (routeObservation.bottomTab != TicketViviBottomTab.PROFILE) {
      if (!viviReauthState.persistPhase(request, "profile_tab_dispatching") ||
        !inputGuard.allowsInput()
      ) return "logout_action_uncertain"
      inputGuard.markMutationMayHaveDispatched()
      accountSurface = ticketViviReauthDispatchOnceThenProve(
        dispatch = {
          PhoneAutomationServiceBridge.clickViviLogoutRouteTarget(
            TicketScreenConfig.VIVI_PACKAGE,
            PhoneAutomationViviLogoutClickTarget.PROFILE_TAB,
            VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
          )
        },
        observeSuccessor = {
          userDisplayCaptureEngine.requestImmediateRefresh("vivi_reauth_profile_open")
          awaitViviLogoutSurface(profileSurfaces)
        },
        successorProven = profileSurfaces::contains
      ) ?: return "logout_action_uncertain"
    } else {
      accountSurface = awaitViviLogoutSurface(profileSurfaces)
    }

    if (accountSurface == PhoneAutomationViviLogoutSurface.PROFILE_LANDING) {
      if (!awaitViviProfileRouteProof("vivi_reauth_profile_landing") ||
        !viviReauthState.persistPhase(request, "account_controls_dispatching") ||
        !inputGuard.allowsInput()
      ) return "logout_action_uncertain"
      inputGuard.markMutationMayHaveDispatched()
      val accountDetailSurfaces = setOf(
        PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_BEFORE_SCROLL,
        PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_AFTER_SCROLL
      )
      accountSurface = ticketViviReauthDispatchOnceThenProve(
        dispatch = {
          PhoneAutomationServiceBridge.clickViviLogoutRouteTarget(
            TicketScreenConfig.VIVI_PACKAGE,
            PhoneAutomationViviLogoutClickTarget.ACCOUNT_CONTROLS,
            VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
          )
        },
        observeSuccessor = { awaitViviLogoutSurface(accountDetailSurfaces) },
        successorProven = accountDetailSurfaces::contains
      ) ?: return "logout_action_uncertain"
    }
    if (accountSurface == PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_BEFORE_SCROLL) {
      if (!awaitViviProfileRouteProof("vivi_reauth_account_before_scroll") ||
        !viviReauthState.persistPhase(request, "account_scroll_dispatching") ||
        !inputGuard.allowsInput()
      ) return "logout_action_uncertain"
      inputGuard.markMutationMayHaveDispatched()
      accountSurface = ticketViviReauthDispatchOnceThenProve(
        dispatch = {
          PhoneAutomationServiceBridge.scrollViviAccountDetailsOnce(
            TicketScreenConfig.VIVI_PACKAGE
          )
        },
        observeSuccessor = {
          awaitViviLogoutSurface(
            setOf(PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_AFTER_SCROLL)
          )
        },
        successorProven = {
          it == PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_AFTER_SCROLL
        }
      ) ?: return "logout_action_uncertain"
    }
    if (accountSurface != PhoneAutomationViviLogoutSurface.ACCOUNT_DETAILS_AFTER_SCROLL) {
      return "logout_control_not_detected"
    }
    if (!awaitViviProfileRouteProof("vivi_reauth_account_after_scroll")) {
      return "logout_control_not_detected"
    }

    viviReauthState.updatePhase(request, "running", "requesting_logout", "running")
    if (!viviReauthState.persistPhase(request, "logout_dispatching") ||
      !inputGuard.allowsInput()
    ) return "logout_action_uncertain"
    inputGuard.markMutationMayHaveDispatched()
    PhoneAutomationServiceBridge.clickViviLogoutRouteTarget(
      TicketScreenConfig.VIVI_PACKAGE,
      PhoneAutomationViviLogoutClickTarget.LOGOUT,
      VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
    )
    if (!viviReauthState.persistPhase(request, "verifying_signed_out")) {
      return "logout_action_uncertain"
    }
    viviReauthState.updatePhase(request, "running", "verifying_signed_out", "running")
    return if (awaitViviSignedOutProof()) null else "logout_transition_not_proven"
  }

  private suspend fun awaitViviProfileRouteProof(reason: String): Boolean {
    val deadline = SystemClock.elapsedRealtime() + VIVI_REAUTH_LOGIN_PROOF_TIMEOUT_MILLIS
    while (SystemClock.elapsedRealtime() < deadline) {
      userDisplayCaptureEngine.requestImmediateRefresh(reason)
      val remaining = (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(1L)
      val observation = awaitStableTicketVisualActionObservation(
        reason = reason,
        timeoutMillis = minOf(VIVI_REAUTH_VERIFY_SLICE_MILLIS, remaining),
        allowUnknown = true
      )
      if (ticketViviLogoutBottomRouteObservation(observation, TicketViviBottomTab.PROFILE)) {
        return true
      }
      delay(VIVI_REAUTH_LOGOUT_POLL_MILLIS)
    }
    return false
  }

  private suspend fun awaitViviLogoutSurface(
    accepted: Set<PhoneAutomationViviLogoutSurface>
  ): PhoneAutomationViviLogoutSurface {
    val deadline = SystemClock.elapsedRealtime() + VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS
    while (SystemClock.elapsedRealtime() < deadline) {
      val current = PhoneAutomationServiceBridge.classifyViviLogoutSurface(
        TicketScreenConfig.VIVI_PACKAGE
      )
      if (current in accepted) return current
      delay(VIVI_REAUTH_LOGOUT_POLL_MILLIS)
    }
    return PhoneAutomationViviLogoutSurface.UNKNOWN
  }

  private suspend fun awaitViviSignedOutProof(): Boolean {
    val deadline = SystemClock.elapsedRealtime() + VIVI_REAUTH_LOGIN_PROOF_TIMEOUT_MILLIS
    while (SystemClock.elapsedRealtime() < deadline) {
      userDisplayCaptureEngine.requestImmediateRefresh("vivi_reauth_signed_out_verify")
      val remaining = (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(1L)
      val visual = awaitStableTicketVisualActionObservation(
        reason = "vivi_reauth_signed_out_verify",
        timeoutMillis = minOf(VIVI_REAUTH_VERIFY_SLICE_MILLIS, remaining),
        allowUnknown = true
      )
      if (visual?.state == TicketVisualPhoneState.LOGIN_REQUIRED &&
        PhoneAutomationServiceBridge.classifyViviAuthSurface(
          TicketScreenConfig.VIVI_PACKAGE
        ) == PhoneAutomationViviAuthSurface.LOGIN
      ) return true
      delay(VIVI_REAUTH_LOGOUT_POLL_MILLIS)
    }
    return false
  }

  private suspend fun provenSignedInViviReauthSnapshot(
    request: TicketViviReauthRequest,
    requiredReturnTarget: TicketViviReauthReturnTarget? = null,
    terminalObservation: TicketVisualActionObservation? = null
  ): TicketViviReauthSnapshot {
    if (requiredReturnTarget != null &&
      !ticketViviReauthRestoredTarget(requiredReturnTarget, terminalObservation)
    ) {
      return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    }
    val observation = terminalObservation ?: awaitStableTicketVisualActionObservation(
      "vivi_reauth_signed_in_proof", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS, currentOnly = true
    )
    if (observation == null || observation.state in setOf(
        TicketVisualPhoneState.UNKNOWN, TicketVisualPhoneState.LOGIN_REQUIRED,
        TicketVisualPhoneState.BLOCKED, TicketVisualPhoneState.VIVI_NOTICE
      ) || !ticketVisualObservationIsFreshForDispatch(
        observation, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS
      )) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    return ticketViviReauthSnapshot(
      request,
      "succeeded",
      "complete",
      if (request.logoutInApp) "saved_credentials_sign_in_proven" else "signed_in_proven",
      proofSource = "phone_visual",
      ok = true
    )
  }

  private suspend fun verifyViviReauthResult(
    request: TicketViviReauthRequest,
    inputGuard: TicketActionTouchGuard,
    requiredReturnTarget: TicketViviReauthReturnTarget?
  ): TicketViviReauthSnapshot {
    val deadline = SystemClock.elapsedRealtime() + VIVI_REAUTH_VERIFY_TIMEOUT_MILLIS
    var lastState = TicketVisualPhoneState.UNKNOWN
    while (SystemClock.elapsedRealtime() < deadline) {
      userDisplayCaptureEngine.requestImmediateRefresh("vivi_reauth_verify")
      val remaining = (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(1L)
      val observed = awaitStableTicketVisualActionObservation(
        reason = "vivi_reauth_verify",
        timeoutMillis = minOf(VIVI_REAUTH_VERIFY_SLICE_MILLIS, remaining),
        allowUnknown = true
      )
      if (observed != null) lastState = observed.state
      if (ticketViviReauthPostSubmitSignedInObservation(observed)) {
        if (request.redetectAfterLogin) {
          return restoreOrRedetectViviTicketAfterReauth(
            request,
            requiredReturnTarget,
            observed ?: continue,
            inputGuard
          )
        }
        if (requiredReturnTarget == null) return provenSignedInViviReauthSnapshot(request)
        val signedInObservation = observed ?: continue
        if (ticketViviReauthRestoredTarget(requiredReturnTarget, signedInObservation) ||
          ticketViviNavigationTarget(TicketViviNavigationMode.EXACT, requiredReturnTarget, signedInObservation) != null
        ) {
          val terminalObservation = restoreViviTicketAfterReauth(
            request,
            requiredReturnTarget,
            signedInObservation,
            inputGuard
          )
            ?: return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
          return provenSignedInViviReauthSnapshot(
            request,
            requiredReturnTarget,
            terminalObservation
          )
        }
      }
      when (PhoneAutomationServiceBridge.classifyViviAuthSurface(TicketScreenConfig.VIVI_PACKAGE)) {
        PhoneAutomationViviAuthSurface.ADDITIONAL_VERIFICATION ->
          return ticketViviReauthSnapshot(request, "needs_attention", "complete", "additional_verification_required")
        PhoneAutomationViviAuthSurface.DEVICE_LINK ->
          return ticketViviReauthSnapshot(request, "needs_attention", "complete", "device_link_required")
        PhoneAutomationViviAuthSurface.PROFILE_SELECTION ->
          return ticketViviReauthSnapshot(request, "needs_attention", "complete", "profile_selection_required")
        PhoneAutomationViviAuthSurface.CAPTCHA ->
          return ticketViviReauthSnapshot(request, "needs_attention", "complete", "captcha_required")
        PhoneAutomationViviAuthSurface.ONBOARDING ->
          return ticketViviReauthSnapshot(request, "needs_attention", "complete", "onboarding_required")
        else -> Unit
      }
      delay(VIVI_REAUTH_VERIFY_POLL_MILLIS)
    }
    return if (lastState == TicketVisualPhoneState.LOGIN_REQUIRED) {
      ticketViviReauthSnapshot(request, "failed", "complete", "credentials_rejected")
    } else {
      reauthAttentionOrFailure(request, "visual_proof_failed")
    }
  }

  private enum class TicketViviNavigationDisposition {
    RESTORED, REDETECTED, NO_TICKET_PROVEN, FALLBACK_SAFE, UNCERTAIN
  }

  private data class TicketViviNavigationResult(
    val disposition: TicketViviNavigationDisposition,
    val observation: TicketVisualActionObservation
  )

  private suspend fun restoreOrRedetectViviTicketAfterReauth(
    request: TicketViviReauthRequest,
    originalTarget: TicketViviReauthReturnTarget?,
    initialObservation: TicketVisualActionObservation,
    inputGuard: TicketActionTouchGuard
  ): TicketViviReauthSnapshot {
    viviReauthState.updatePhase(request, "running", "redetecting_latest_ticket", "running")
    val original = originalTarget?.let {
      navigateViviAfterReauth(request, TicketViviNavigationMode.ORIGINAL, it, initialObservation, inputGuard)
    }
    val result = if (original == null || original.disposition == TicketViviNavigationDisposition.FALLBACK_SAFE) {
      navigateViviAfterReauth(request, TicketViviNavigationMode.LATEST, null,
        original?.observation ?: initialObservation, inputGuard)
    } else original
    return when (result.disposition) {
      TicketViviNavigationDisposition.RESTORED -> provenViviReauthV4TicketSnapshot(
        request, "saved_credentials_original_ticket_restored", result.observation,
        originalTarget!!.detailAnchor, originalTarget.state
      )
      TicketViviNavigationDisposition.REDETECTED -> provenViviReauthV4TicketSnapshot(
        request, "saved_credentials_latest_ticket_redetected", result.observation,
        result.observation.currentAnchor, TicketVisualPhoneState.UNACTIVATED_DETAIL
      )
      TicketViviNavigationDisposition.NO_TICKET_PROVEN -> provenViviReauthV4NoTicketSnapshot(
        request, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY, result.observation
      )
      else -> ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    }
  }

  private suspend fun navigateViviAfterReauth(
    request: TicketViviReauthRequest,
    mode: TicketViviNavigationMode,
    original: TicketViviReauthReturnTarget?,
    initialObservation: TicketVisualActionObservation,
    inputGuard: TicketActionTouchGuard
  ): TicketViviNavigationResult {
    var observation = initialObservation
    fun result(disposition: TicketViviNavigationDisposition) = TicketViviNavigationResult(disposition, observation)
    val selected = loadTicketSelfRecovery().original?.takeIf { it.activatedEarlier && mode != TicketViviNavigationMode.LATEST }
    val dispatchedKinds = mutableSetOf<TicketViviNavigationKind>()
    val mutationLimit = if (mode == TicketViviNavigationMode.LATEST) {
      VIVI_REAUTH_TICKET_REDETECT_MAX_MUTATIONS
    } else VIVI_REAUTH_TICKET_RESTORE_MAX_MUTATIONS
    repeat(mutationLimit) { mutationIndex ->
      if (original != null && ticketViviReauthRestoredTarget(original, observation)) {
        if (selected != null && !selected.provesOpenSelection(observation))
          return result(TicketViviNavigationDisposition.UNCERTAIN)
        return result(TicketViviNavigationDisposition.RESTORED)
      }
      if (mode == TicketViviNavigationMode.ORIGINAL && observation.state in setOf(
          TicketVisualPhoneState.ACTIVATED_DETAIL, TicketVisualPhoneState.UNACTIVATED_DETAIL
        )) return result(TicketViviNavigationDisposition.FALLBACK_SAFE)
      val target = ticketViviNavigationTarget(mode, original, observation)
        ?: return result(if (mode == TicketViviNavigationMode.ORIGINAL && original != null &&
            ticketViviReauthOriginalTargetVisuallyAbsent(original, observation)) {
          TicketViviNavigationDisposition.FALLBACK_SAFE
        } else TicketViviNavigationDisposition.UNCERTAIN)
      if (selected != null && target.kind in setOf(TicketViviNavigationKind.UNUSED_DETAIL, TicketViviNavigationKind.ACTIVATED_DETAIL)) {
        return result(if (mode == TicketViviNavigationMode.ORIGINAL && selected.pastCalendarEnd(observation))
          TicketViviNavigationDisposition.FALLBACK_SAFE else TicketViviNavigationDisposition.UNCERTAIN)
      }
      val phase = if (mode == TicketViviNavigationMode.LATEST) target.kind.latestPhase
        else target.kind.restorePhase
      if (!dispatchedKinds.add(target.kind) || !viviReauthState.persistPhase(request, phase) ||
        !inputGuard.allowsInput()
      ) return result(TicketViviNavigationDisposition.UNCERTAIN)
      val before = observation
      inputGuard.markMutationMayHaveDispatched()
      // The shell acknowledgement cannot prove non-dispatch. Only observe this
      // target's successor, and never send the same target kind twice in a route.
      tapTicketVisualProbeBounds(target.bounds)
      observation = awaitViviReauthTransition("vivi_reauth_navigation_${mutationIndex + 1}") {
        ticketViviNavigationTransition(mode, original, target, before, it)
      } ?: return result(TicketViviNavigationDisposition.UNCERTAIN)
      if (mode == TicketViviNavigationMode.LATEST && target.kind == TicketViviNavigationKind.UNUSED_DETAIL) {
        observation = ticketVisualObservationAfterCardSelection(observation, target.selectedAnchor)
        return result(TicketViviNavigationDisposition.REDETECTED)
      }
      if (mode != TicketViviNavigationMode.EXACT && target.kind == TicketViviNavigationKind.TIME_TAB &&
        before.state == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY &&
        observation.state == TicketVisualPhoneState.TICKETS_TIME_EMPTY
      ) return result(TicketViviNavigationDisposition.NO_TICKET_PROVEN)
    }
    return result(if (original != null && ticketViviReauthRestoredTarget(original, observation)) {
      TicketViviNavigationDisposition.RESTORED
    } else TicketViviNavigationDisposition.UNCERTAIN)
  }

  private suspend fun provenViviReauthV4TicketSnapshot(
    request: TicketViviReauthRequest,
    reason: String,
    observation: TicketVisualActionObservation,
    expectedAnchor: String,
    expectedState: TicketVisualPhoneState
  ): TicketViviReauthSnapshot {
    val exactTarget = expectedAnchor.isNotBlank() && observation.state == expectedState &&
      observation.currentAnchor == expectedAnchor &&
      if (expectedState == TicketVisualPhoneState.UNACTIVATED_DETAIL) {
        observation.sliderBounds != null && observation.backBounds != null
      } else {
        expectedState == TicketVisualPhoneState.ACTIVATED_DETAIL &&
          observation.sliderBounds == null && observation.backBounds != null
      }
    if (!exactTarget || !ticketVisualObservationIsFreshForDispatch(
        observation, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS
      )) {
      return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    }
    return ticketViviReauthSnapshot(
      request,
      "succeeded",
      "complete",
      reason,
      proofSource = "phone_visual",
      ok = true
    )
  }

  private suspend fun provenViviReauthV4NoTicketSnapshot(
    request: TicketViviReauthRequest,
    navigationFromState: TicketVisualPhoneState,
    observation: TicketVisualActionObservation
  ): TicketViviReauthSnapshot {
    if (!ticketVisualRedetectLatestNotDetectedObservation(
        TicketVisualActionTarget.REDETECT_LATEST,
        navigationFromState,
        observation
      ) || !ticketVisualObservationIsFreshForDispatch(
        observation, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS
      )
    ) return ticketViviReauthSnapshot(request, "needs_attention", "complete", "visual_proof_failed")
    return ticketViviReauthSnapshot(
      request,
      "succeeded",
      "complete",
      "saved_credentials_no_ticket_proven",
      proofSource = "phone_visual",
      ok = true
    )
  }

  private suspend fun restoreViviTicketAfterReauth(
    request: TicketViviReauthRequest,
    returnTarget: TicketViviReauthReturnTarget,
    initialObservation: TicketVisualActionObservation,
    inputGuard: TicketActionTouchGuard
  ): TicketVisualActionObservation? =
    navigateViviAfterReauth(request, TicketViviNavigationMode.EXACT, returnTarget, initialObservation, inputGuard)
      .takeIf { it.disposition == TicketViviNavigationDisposition.RESTORED }?.observation

  private suspend fun awaitViviReauthTransition(
    reason: String,
    classify: (TicketVisualActionObservation?) -> TicketViviReauthRestoreTransitionStatus
  ): TicketVisualActionObservation? {
    val deadline = SystemClock.elapsedRealtime() + VIVI_REAUTH_LOGIN_PROOF_TIMEOUT_MILLIS
    while (SystemClock.elapsedRealtime() < deadline) {
      userDisplayCaptureEngine.requestImmediateRefresh(reason)
      val remaining = (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(1L)
      val observed = awaitStableTicketVisualActionObservation(
        reason = reason,
        timeoutMillis = minOf(VIVI_REAUTH_VERIFY_SLICE_MILLIS, remaining),
        allowUnknown = true
      )
      when (classify(observed)) {
        TicketViviReauthRestoreTransitionStatus.PROVED -> return observed
        TicketViviReauthRestoreTransitionStatus.REJECTED -> return null
        TicketViviReauthRestoreTransitionStatus.WAITING -> delay(VIVI_REAUTH_VERIFY_POLL_MILLIS)
      }
    }
    return null
  }

  private suspend fun reauthAttentionOrFailure(
    request: TicketViviReauthRequest,
    fallbackReason: String
  ): TicketViviReauthSnapshot = reauthAuthSurfaceResult(
    request,
    PhoneAutomationServiceBridge.classifyViviAuthSurface(TicketScreenConfig.VIVI_PACKAGE),
    fallbackReason
  )

  private fun reauthAuthSurfaceResult(
    request: TicketViviReauthRequest,
    surface: PhoneAutomationViviAuthSurface,
    fallbackReason: String
  ): TicketViviReauthSnapshot = when (surface) {
    PhoneAutomationViviAuthSurface.ADDITIONAL_VERIFICATION ->
      ticketViviReauthSnapshot(request, "needs_attention", "complete", "additional_verification_required")
    PhoneAutomationViviAuthSurface.DEVICE_LINK ->
      ticketViviReauthSnapshot(request, "needs_attention", "complete", "device_link_required")
    PhoneAutomationViviAuthSurface.PROFILE_SELECTION ->
      ticketViviReauthSnapshot(request, "needs_attention", "complete", "profile_selection_required")
    PhoneAutomationViviAuthSurface.CAPTCHA ->
      ticketViviReauthSnapshot(request, "needs_attention", "complete", "captcha_required")
    PhoneAutomationViviAuthSurface.ONBOARDING ->
      ticketViviReauthSnapshot(request, "needs_attention", "complete", "onboarding_required")
    else -> ticketViviReauthSnapshot(request, "needs_attention", "complete", fallbackReason)
  }

  private fun terminalViviReauth(
    request: TicketViviReauthRequest,
    status: String,
    reason: String
  ): TicketSpacetimeCommandResult = viviReauthCommandResult(
    viviReauthState.persistTerminal(ticketViviReauthSnapshot(request, status, "complete", reason))
  )

  private fun viviReauthCommandResult(snapshot: TicketViviReauthSnapshot) =
    TicketSpacetimeCommandResult(
      ok = snapshot.ok,
      reason = snapshot.reason.ifBlank { "internal_failure" },
      streamState = ticketSpacetimeStreamState(),
      terminal = snapshot.terminal,
      viviReauth = snapshot
    )

  private fun TicketVisualActionSnapshot.commandResult() = TicketSpacetimeCommandResult(
    ok = ok, reason = reason, streamState = ticketSpacetimeStreamState(),
    terminal = terminal, ticketActionV3 = this
  )

  private suspend fun handleRegistrationPreparation(
    request: TicketVisualActionRequest,
    command: TicketSpacetimeCommand,
    claim: suspend () -> Boolean
  ): TicketSpacetimeCommandResult {
    fun finish(snapshot: TicketVisualActionSnapshot): TicketVisualActionSnapshot = synchronized(ticketActionV3Lock) {
      val journal = loadTicketVisualActionJournal()
      if (ticketVisualActionJobOwnershipActive || journal.blocksRedelivery(request, command.ticketId, command.backendId)) return@synchronized request.waitingForPreparationFinalization()
      retainedTicketVisualTerminalSnapshot(journal, request, 0L, 0L)?.let { return@synchronized it }
      val recorded = recordTicketVisualActionOutcome(request, snapshot)
      if (recorded.reason == "ticket_action_terminal_journal_unproved") request.waitingForPreparationFinalization() else recorded.also { ticketActionV3Snapshot = it }
    }
    fun uncertain() = request.terminal("ticket_action_navigation_dispatch_uncertain", status = "needs_attention")
    fun unresolved() = loadTicketVisualActionJournal().let {
      it.actionId == request.actionId && it.flow == TICKET_ACTIVATION_REFRESH && it.navigationDispatchUncertain
    }
    val retained = loadTicketVisualActionJournal()
    val deferred = request.terminal("activation_refresh_deferred")
    var renewalInput: TicketActionTouchGuard? = null
    suspend fun execute(): TicketVisualActionSnapshot {
      if (ticketVisualActionJobOwnershipActive || phoneControlOtherWork() || ticketActivationCheckpointStore.load() != null ||
        activeInput != null || ticketExternalPhoneInputUncertain(loadTicketSelfRecovery(), retained)) return deferred
      val fence = PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE) ?: return deferred
      val touch = ticketActivationPhysicalTouchFence(PhoneAutomationServiceBridge.currentPhysicalTouchState()) ?: return deferred
      val focus = PhoneAutomationServiceBridge.currentFocusedInputState()
      val origin = publicRenewalSelection.loadVisualOrigin()
      fun owns(): Boolean {
        val window = focus.window
        return PhoneAutomationServiceBridge.currentFocusedInputState() == focus && !phoneControlOtherWork() && !ticketVisualActionJobOwnershipActive &&
          (activeInput == null || activeInput === renewalInput) &&
          ticketActivationCheckpointStore.load() == null && !ticketSelfRecoveryInputUncertain(loadTicketSelfRecovery()) &&
          !loadTicketSelfRecovery().attention && origin == publicRenewalSelection.loadVisualOrigin() &&
          window?.windowId == fence.windowId && window.packageName == fence.packageName &&
          PhoneAutomationServiceBridge.ticketInputFenceGenerationsAreCurrent(fence.packageName, fence.accessibilityGeneration,
            fence.touchGeneration) && ticketActivationPhysicalTouchFenceIsCurrent(touch, PhoneAutomationServiceBridge.currentPhysicalTouchState())
      }
      val empty = TicketVisualActionJournalState()
      if (loadTicketVisualActionJournal() != empty || !owns()) return deferred
      if (publicRenewalSelection.selectionEnded(request.refreshActivationAttemptId, request.refreshActivationRevision))
        return request.terminal("activation_refresh_selection_ended")
      val capabilities = runCatching { PhoneAutomationServiceBridge.ticketPublicCapabilities(fence) }
        .getOrDefault(ViviTicketPublicCapabilities())
      if (capabilities.ticketRefreshSurface != "absent") return deferred
      if (origin?.visual == null || origin.attempt != request.refreshActivationAttemptId || origin.revision != request.refreshActivationRevision)
        return request.terminal("ticket_action_selected_anchor_unproved")
      if (!owns()) return deferred
      val encoderActive = userDisplayCaptureEngine.snapshot().active
      var outcome: TicketVisualActionSnapshot? = null
      try {
        renewalInput = newTouchGuard().also { activeInput = it }
        val lease = requireNotNull(renewalInput)
        if (!lease.allowsInput() || physicalViewerPresent()) {
          outcome = deferred
          return outcome
        }
        outcome = prepareBoundRegistration(request, command, fence, touch, origin.visual, origin.prepared, encoderActive, ::owns, claim)
      } finally {
        withContext(NonCancellable) {
          renewalInput?.let { lease ->
            val touchClear = lease.finish()
            if (activeInput === lease) activeInput = null
            renewalInput = null
            if (!touchClear && outcome?.ok == true) {
              outcome = request.terminal("ticket_action_navigation_dispatch_uncertain", status = "needs_attention")
            }
          }
        }
      }
      val result = outcome ?: return deferred
      if (!result.ok) return result
      val observation = result.proofObservation ?: return uncertain()
      val saved = loadTicketSelfRecovery()
      val baseline = ticketSelfRecoveryActionBaseline(saved, request.target, observation) ?: return uncertain()
      if (!owns() || !persistTicketSelfRecovery(baseline) || !publicRenewalSelection.markPrepared(origin)) return uncertain()
      val identity = requireNotNull(baseline.original)
      selfRecoveryRemembered = identity
      selfRecoveryObservationGate.settled(selfRecoveryGateKey(identity.state, identity.detailAnchor, identity.cardAnchor,
        observation.detailValidityCurrent, observation.detailValidityDay))
      viviStateMemory.record(observation.toRecoveryState(), null, "display_visual_recovery", result.reason)
      updateTicketSessionState(TICKET_SESSION_LIVE, result.reason)
      return result
    }
    return runOrReplayTicketPreparation(request, retained, command.ticketId, command.backendId, ticketVisualActionJobOwnershipActive) {
      if (unresolved()) return@runOrReplayTicketPreparation finish(uncertain())
      var settled: TicketVisualActionSnapshot? = null
      // All observation stages, journal operations and taps share one deadline.
      withTimeoutOrNull(45_000L) {
        controlCodePhoneMutationLane.withOwnership(ControlCodePhoneMutationLane.Owner.ACTION) {
          try {
            finish(execute())
          } catch (cancelled: CancellationException) {
            settled = finish(if (unresolved()) uncertain() else deferred)
            throw cancelled
          } catch (_: Exception) {
            finish(if (unresolved()) uncertain() else deferred)
          }
        }
      } ?: settled ?: finish(deferred)
    }.commandResult()
  }

  /** Drives the pure visual renewal runner with this service's observation, claim,
   * journaled-tap and journal-reconciliation effects. At most two device invocations
   * are possible; every reservation is journaled before input and settled after.
   * The observation reader follows actual encoder ownership: a running encoder serves
   * private navigation probe pairs; a stopped one is served by the renewal's own
   * capture-only admission (ticketActionOnce under the current touch and focus guards,
   * one episode salt and generation, monotonic watermarks, a cross-batch consensus
   * with the one-second pair floor and the per-stage cutoff). */
  private suspend fun prepareBoundRegistration(
    request: TicketVisualActionRequest,
    command: TicketSpacetimeCommand,
    fence: PhoneAutomationTicketInputFence,
    touch: TicketActivationPhysicalTouchFence,
    binding: TicketVisualRenewalBinding,
    previouslyPrepared: Boolean,
    encoderActive: Boolean,
    owns: () -> Boolean,
    claim: suspend () -> Boolean
  ): TicketVisualActionSnapshot {
    suspend fun observeLive(minimumCaptureStartUs: Long, accept: (TicketVisualActionObservation) -> Boolean): TicketVisualRenewalPair? {
      var pair: TicketVisualRenewalPair? = null
      val observation = awaitStableTicketVisualActionObservation(
        "ticket_renewal_visual", TICKET_ACTION_V3_RENEWAL_VISUAL_TIMEOUT_MILLIS,
        navigationProof = true, minimumPairSpanMillis = 1_000L, acceptStable = accept,
        onAcceptedPair = { first, last -> pair = TicketVisualRenewalPair(first, last) }
      ) ?: return null
      return pair?.takeIf { it.last.probeId == observation.probeId && it.first.captureStartUs > minimumCaptureStartUs }
    }
    // The idle admission: one episode, one salt, one generation; watermarks stay
    // monotonic across the stage calls of this observer instance.
    val detailSalt = ByteArray(32).also { java.security.SecureRandom().nextBytes(it) }
      .joinToString("") { "%02x".format(it.toInt() and 0xff) }
    val episodeGeneration = SystemClock.elapsedRealtimeNanos()
    val source = currentDisplaySize()
    val observer = TicketCaptureOnlyObservation(episodeGeneration, SystemClock::elapsedRealtime, {
      owns() && ticketScreenInteractive() && currentDisplaySize() == source &&
        !userDisplayCaptureEngine.snapshot().active
    }) {
      userDisplayCaptureEngine.ticketActionOnce(source.first, source.second, episodeGeneration, detailSalt)
    }
    suspend fun observeIdle(minimumCaptureStartUs: Long, accept: (TicketVisualActionObservation) -> Boolean): TicketVisualRenewalPair? =
      observer.stablePair(TICKET_ACTION_V3_RENEWAL_VISUAL_TIMEOUT_MILLIS, minimumCaptureStartUs, 1_000_000L, accept)
        ?.let { TicketVisualRenewalPair(it.first, it.second) }
        ?.also {
          recordAcceptedTicketVisualProof(it.last, it.first.captureStartUs, it.last.captureOnlyDiagnostics,
            "capture_only_renewal", observer.acceptedDetail())
        }
    suspend fun observePair(minimumCaptureStartUs: Long, accept: (TicketVisualActionObservation) -> Boolean): TicketVisualRenewalPair? =
      if (encoderActive) observeLive(minimumCaptureStartUs, accept) else observeIdle(minimumCaptureStartUs, accept)
    var expectedJournal = TicketVisualActionJournalState()
    suspend fun tap(pair: TicketVisualRenewalPair, kind: TicketVisualRenewalTap): Boolean? {
      val day = ticketVisualRenewalDay()
      val bounds = when (kind) {
        TicketVisualRenewalTap.CLOSE_DETAIL -> pair.last.backBounds ?: return null
        TicketVisualRenewalTap.OPEN_REGISTRATION ->
          ticketVisualRegistrationEntry(pair, binding, day) ?: return null
      }
      val journal = loadTicketVisualActionJournal()
      if (journal != expectedJournal || !ticketPreparationMayReserve(journal, request, kind, binding.datedCardKey) || !owns() ||
        activeInput?.allowsInput() != true) return null
      val toState = kind.destination.wireName
      val reservation = TicketVisualActionJournalState(
        commandId = command.id, commandRevision = command.revision, flow = request.flow,
        refreshActivationAttemptId = request.refreshActivationAttemptId,
        refreshActivationRevision = request.refreshActivationRevision,
        actionId = request.actionId, target = request.target.wireName,
        phase = "navigation_dispatched",
        intendedAnchor = binding.datedCardKey,
        navigationFromState = pair.last.state.wireName,
        navigationToState = toState,
        navigationAnchor = if (kind == TicketVisualRenewalTap.CLOSE_DETAIL) "" else binding.datedCardKey
      )
      if (!persistTicketVisualActionJournal(reservation) ||
        loadTicketVisualActionJournal() != reservation) return null
      val dispatched = tapTicketVisualProbeBounds(bounds, beforeDispatch = {
        owns() && loadTicketVisualActionJournal() == reservation &&
          currentDisplaySize() == source && (if (encoderActive) userDisplayCaptureEngine.currentCaptureGeneration == pair.last.captureGeneration
            else !userDisplayCaptureEngine.snapshot().active) &&
          ticketVisualObservationIsFreshForDispatch(pair.first, SystemClock.elapsedRealtime(), 3_000L) &&
          ticketVisualObservationIsFreshForDispatch(pair.last, SystemClock.elapsedRealtime(), 3_000L) &&
          PhoneAutomationServiceBridge.ticketInputFenceGenerationsAreCurrent(fence.packageName, fence.accessibilityGeneration, fence.touchGeneration) &&
          ticketActivationPhysicalTouchFenceIsCurrent(touch, PhoneAutomationServiceBridge.currentPhysicalTouchState()) &&
          !ticketSpacetimeCommandExpired(command.expiresAt, Instant.now())
      })
      if (dispatched == null && (loadTicketVisualActionJournal() != reservation ||
          !persistTicketVisualActionJournal(journal))) return false
      return dispatched
    }
    suspend fun reconcileTap(pair: TicketVisualRenewalPair, kind: TicketVisualRenewalTap): Boolean {
      val journal = loadTicketVisualActionJournal()
      val toState = kind.destination.wireName
      val expectedAnchor = if (kind == TicketVisualRenewalTap.CLOSE_DETAIL) "" else binding.datedCardKey
      if (journal.phase != "navigation_dispatched" || journal.actionId != request.actionId ||
        journal.commandId != command.id || journal.navigationToState != toState ||
        journal.navigationAnchor != expectedAnchor || pair.last.state.wireName != toState) return false
      expectedJournal = journal.copy(phase = "navigation_reconciled")
      return persistTicketVisualActionJournal(expectedJournal)
    }
    return prepareRegistrationView(
      request = request, binding = binding, previouslyPrepared = previouslyPrepared,
      observe = ::observePair, claim = claim, sliderUsable = { registrationGestureBounds(it) != null },
      tapOnce = ::tap, reconcile = ::reconcileTap,
      stillOwner = { owns() }
    )
  }

  private suspend fun handleTicketVisualActionV3(
    command: TicketSpacetimeCommand,
    request: TicketVisualActionRequest,
    beginIdleRefresh: suspend () -> Boolean
  ): TicketSpacetimeCommandResult {
    val timing = TicketActionTiming(SystemClock::elapsedRealtime)
    var receivedRegistrationIdentity: TicketRegistrationProof? = null
    var receivedRegistrationAdmission: TicketRegistrationAdmission? = null
    var receivedNavigationEvidence: TicketRegistrationVisualEvidence? = null
    var receivedMutationGeneration = 0L
    val generation = sessionMutex.withLock {
      synchronized(ticketActionV3Lock) {
        val retained = loadTicketVisualActionJournal()
        if (retained.blocksRedelivery(request, command.ticketId, command.backendId)) {
          return TicketVisualActionSnapshot(
            actionId = request.actionId, target = request.target.wireName,
            status = "pending", phase = "waiting_for_terminal_finalization",
            reason = "ticket_action_v3_terminal_finalization_pending"
          ).commandResult()
        }
        retainedTicketVisualTerminalSnapshot(retained, request, streamEpoch, frameSequence)?.let { return it.commandResult() }
        if (ticketActionV3Snapshot.actionId == request.actionId) return ticketActionV3Snapshot.commandResult()
        ticketActivationCheckpointStore.load()?.savedOutcome(request, Instant.now().toString())?.let {
          return recordTicketVisualActionOutcome(request, it).commandResult()
        }
        // The ride timer carries no product-expiry proof. Only current-ticket recovery may replace it automatically.
        ticketRideExpiryRefusal(request, retained)?.let { reason ->
          return recordTicketVisualActionOutcome(request, request.terminal(reason,
            status = if (retained.navigationDispatchUncertain) "needs_attention" else "failed")).commandResult()
        }
        if (!request.target.executable) {
          return TicketVisualActionSnapshot(
            actionId = request.actionId, target = request.target.wireName,
            status = if (retained.actionId.isBlank()) "failed" else "needs_attention",
            phase = if (retained.actionId.isBlank()) "not_dispatched" else "needs_attention",
            reason = "ticket_action_target_retired", terminal = retained.actionId.isBlank()
          ).commandResult()
        }
        if (serviceLifecycleStopping) {
          return recordTicketVisualActionOutcome(request, request.terminal(
            "ticket_action_v3_service_stopping",
            status = if (request.target.activatesTicket) "needs_attention" else "failed",
            terminalPhase = if (request.target.activatesTicket) "not_dispatched" else "failed"
          )).commandResult()
        }
        // The subscribed worker is the only executor. Retain the original control
        // identity before publishing busy state; fresh input proof is acquired later.
        val recovery = loadTicketSelfRecovery()
        val warmBinding = currentRegistrationCandidateBinding()
        timing.preAdmissionWarmth(activeViewerDemandUntilMillis() != null, viewerPreparationEligible(),
          warmBinding?.let(registrationPreparations::cachedReady) == true,
          ticketSelfRecoveryExternalOwnersClear(recovery) && recovery.pending == null &&
            recovery.interruptedNavigation == null && !recovery.attention && !ticketExternalPhoneInputUncertain(recovery, retained))
        if (request.target == TicketVisualActionTarget.REGISTER_CURRENT && retained.actionId.isBlank()) {
          val recoveryPending = ticketExternalPhoneInputUncertain(recovery, retained)
          val busy = phoneControlBusy(retained)
          val admission = captureRegistrationAdmission(request.expectedInteractionRevision, busy, recoveryPending)
            ?: return recordTicketVisualActionOutcome(request, request.terminal(
              when {
                recoveryPending -> TICKET_PENDING_RECOVERY_REASON
                busy -> "ticket_action_v3_phone_lane_busy"
                else -> "ticket_action_interaction_revision_unproved"
              }, status = "needs_attention", terminalPhase = "not_dispatched")).commandResult()
          receivedRegistrationAdmission = admission
          receivedRegistrationIdentity = ticketPhoneControlRegistrationIdentity(admission.revision, admission.observation)
        }
        receivedNavigationEvidence = phoneControlState.prepareVisualAction(request.target,
          ticketSelfRecoveryAvailable() && userDisplayCaptureEngine.snapshot().active &&
            recovery.pending == null && recovery.interruptedNavigation == null && !recovery.attention &&
            (recovery.completed || recovery == TicketSelfRecoveryState()),
          registrationEvidenceFence(), SystemClock.elapsedRealtime())
        ticketActionV3Generation += 1L
        ticketActionV3MutationGeneration += 1L
        receivedMutationGeneration = ticketActionV3MutationGeneration
        ticketActionV3Snapshot = TicketVisualActionSnapshot(
          actionId = request.actionId, target = request.target.wireName,
          status = "running", phase = "awaiting_visual_proof", reason = "ticket_action_v3_admitted"
        )
        phoneControlState.beginPictureOperation()
        freshOpenLatestPictureOwner = request.actionId.takeIf {
          request.target == TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED &&
            retained == TicketVisualActionJournalState() && !controlCodeSignatureCleanupRequired &&
            !ticketSelfRecoveryInputUncertain(recovery)
        }
        ticketVisualActionJobOwnershipActive = true
        ticketActionV3Generation
      }
    }
    requestTicketSpacetimeResultPublication()
    timing.mark(TicketActionTiming.Phase.ADMITTED)
    ticketActionTiming = timing
    val earlyRegistrationCandidate = receivedRegistrationAdmission?.let { admission ->
      val bounds = admission.observation.sliderBounds ?: return@let null
      val binding = TicketRegistrationCandidateBinding(admission.revision, admission.observation.currentAnchor,
        bounds, admission.fence, admission.touch, admission.captureRestartCount)
      timing.mark(TicketActionTiming.Phase.PREPARATION_STARTED)
      registrationPreparations.start(binding, foreground = true) { buildRegistrationCandidate(binding) }
    }
    @OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
    fun markEarlyPreparationReady() {
      if (earlyRegistrationCandidate?.getCompleted() != null) timing.mark(TicketActionTiming.Phase.PREPARATION_READY)
    }
    earlyRegistrationCandidate?.invokeOnCompletion { failure -> if (failure == null) markEarlyPreparationReady() }
    timing.laneHolder(controlCodePhoneMutationLane.owner)
    timing.mark(TicketActionTiming.Phase.LANE_REQUESTED)
    try {
      val terminal = try {
        if (earlyRegistrationCandidate == null) registrationPreparations.closeAndJoin()
        controlCodePhoneMutationLane.withOwnership(ControlCodePhoneMutationLane.Owner.ACTION) {
          timing.mark(TicketActionTiming.Phase.LANE_READY)
          runTicketVisualActionV3(command, request, generation, receivedRegistrationIdentity,
            receivedRegistrationAdmission, receivedNavigationEvidence, earlyRegistrationCandidate, receivedMutationGeneration, beginIdleRefresh)
        }
      } catch (error: Throwable) {
        val revision = if (request.target == TicketVisualActionTarget.REGISTER_CURRENT) {
          request.expectedInteractionRevision
        } else command.revision
        val checkpoint = if (request.target.activatesTicket) {
          ticketActivationCheckpoint(command.id, revision, request.attemptId)
        } else null
        recordTicketVisualActionOutcome(request, request.terminal(
          "ticket_action_v3_internal_failure",
          status = if (request.target.activatesTicket) "needs_attention" else "failed",
          terminalPhase = ticketActivationFailureTerminalPhase(checkpoint)
            .takeIf { request.target.activatesTicket }
        ))
      }
      synchronized(ticketActionV3Lock) { ticketActionV3Snapshot = terminal }
      val recovery = loadTicketSelfRecovery()
      if (!terminal.ok && recovery.ownerId == request.actionId && !recovery.completed) {
        persistTicketSelfRecovery(recovery.copy(attention = true, reason = "ticket_action_recovery_owner_failed"))
      }
      return terminal.commandResult()
    } finally {
      timing.mark(TicketActionTiming.Phase.TERMINAL)
      val outcome = ticketActionV3Snapshot.takeIf { it.actionId == request.actionId }
      if (outcome?.ok == true) timing.clearRegistrationFailure()
      val terminalFields = outcome?.let { mapOf("terminal_status" to it.status,
        "terminal_stage" to it.phase.takeIf { phase -> phase in setOf("not_dispatched", "retry_not_dispatched",
          "outcome_unknown", "complete") }.orEmpty().ifBlank { "other" }, "ok" to it.ok.toString()) }.orEmpty()
      enqueueTicketSpacetimeTraceEvent(
        "ticket_action_timing", TicketTracePrivacy.allowlistedFields(timing.detail()) + terminalFields, command.id
      )
      timing.preparationMetrics(registrationPreparations.metrics())
      enqueueTicketSpacetimeTraceEvent("ticket_action_preparation_timing",
        TicketTracePrivacy.allowlistedFields(timing.preparationDetail()) + terminalFields, command.id)
      val proofFields = TicketTracePrivacy.allowlistedFields(timing.proofDetail())
      if (proofFields.isNotEmpty()) enqueueTicketSpacetimeTraceEvent("ticket_action_proof_timing", proofFields, command.id)
      if (ticketActionTiming === timing) ticketActionTiming = null
      registrationPreparations.releaseCommand()
      val adoptedBinding = currentRegistrationCandidateBinding()?.takeIf { activeViewerDemandUntilMillis() != null }
      if (adoptedBinding == null || !registrationPreparations.hasBinding(adoptedBinding))
        withContext(NonCancellable) { registrationPreparations.closeAndJoin() }
      withContext(NonCancellable) {
        sessionMutex.withLock {
          synchronized(ticketActionV3Lock) {
            ticketVisualActionJobOwnershipActive = false
            freshOpenLatestPictureOwner = null
            requestTerminalReadinessRefreshIfIdleLocked()
          }
        }
        wakeViewerMaintenance()
      }
    }
  }

  private suspend fun runTicketVisualActionV3(
    command: TicketSpacetimeCommand,
    request: TicketVisualActionRequest,
    generation: Long,
    receivedRegistrationIdentity: TicketRegistrationProof?,
    receivedRegistrationAdmission: TicketRegistrationAdmission?,
    receivedNavigationEvidence: TicketRegistrationVisualEvidence?,
    earlyRegistrationCandidate: Deferred<TicketRegistrationCandidate?>?,
    receivedMutationGeneration: Long,
    beginIdleRefresh: suspend () -> Boolean
  ): TicketVisualActionSnapshot {
    val idleRefresh = request.target == TicketVisualActionTarget.REFRESH_CURRENT_TICKET
    val privateProofCadence = request.target.usesNavigationProofCadence || idleRefresh
    val recoveringControlCodeCheckpointAtStart = controlCodeSignatureCleanupRequired
    sessionMutex.withLock {
      ticketVisualActionCaptureLeaseActive = true
    }
    val inputGuard = newTouchGuard()
    activeInput = inputGuard
    var inputAdmitted = false
    var commandStartedProofSessionGeneration: Long? = null
    var provisional = TicketVisualActionSnapshot(
      actionId = request.actionId,
      target = request.target.wireName,
      status = "failed",
      phase = "failed",
      reason = "ticket_action_failed",
      terminal = true,
      ok = false
    )
    var touchClear = false
    try {
      coroutineScope {
        val preparationEpoch = streamEpoch
        val preparationRestart = userDisplayCaptureEngine.snapshot().restartCount
        val preparationMutation = ticketActionV3MutationGeneration
        val preparationTouch = ticketActivationPhysicalTouchFence(
          PhoneAutomationServiceBridge.currentPhysicalTouchState()
        )
        var reusedNavigationEvidence: TicketRegistrationVisualEvidence? = null
        fun liveNavigationEvidenceCurrent(evidence: TicketRegistrationVisualEvidence): Boolean =
          ticketActionV3Generation == generation && ticketActionV3MutationGeneration == preparationMutation &&
            streamEpoch == preparationEpoch && userDisplayCaptureEngine.snapshot().restartCount == preparationRestart &&
            preparationTouch != null && ticketActivationPhysicalTouchFenceIsCurrent(
              preparationTouch, PhoneAutomationServiceBridge.currentPhysicalTouchState()) &&
            phoneControlState.registrationEvidenceIsCurrent(evidence, registrationEvidenceFence(), SystemClock.elapsedRealtime()) &&
            phoneControlState.updates.value.observation?.let { ticketVisualObservationsAgree(evidence.second, it) } == true
        // Prepare the next observation while the action checks ownership and focus.
        val warmObservation = if (!request.target.activatesTicket &&
          !recoveringControlCodeCheckpointAtStart && preparationTouch != null &&
          streamActive && preparationEpoch > 0L &&
          userDisplayCaptureEngine.snapshot().active &&
          receivedNavigationEvidence?.let(::liveNavigationEvidenceCurrent) != true
        ) async {
          awaitStableTicketVisualActionObservation(
            "ticket_action_v3_initial", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
            navigationProof = privateProofCadence,
            proofStage = TicketActionTiming.ProofStage.INITIAL.takeIf { privateProofCadence },
            minimumPairSpanMillis = if (idleRefresh) TICKET_IDLE_REFRESH_PAIR_SPAN_MILLIS else 0L
          )
        } else null
        // Evidence preparation is read-only.
        // A retained checkpoint or uncertain navigation never receives this preparation.
        val registrationPreparation = if (
          request.target == TicketVisualActionTarget.REGISTER_CURRENT &&
          receivedRegistrationIdentity != null && !recoveringControlCodeCheckpointAtStart &&
          streamActive && userDisplayCaptureEngine.snapshot().active &&
          PhoneAutomationServiceBridge.currentFocusedInputState().window?.packageName == TicketScreenConfig.VIVI_PACKAGE &&
          !loadTicketVisualActionJournal().navigationDispatchUncertain &&
          ticketActivationCheckpoint(command.id, request.expectedInteractionRevision, request.attemptId) == null
        ) async {
          val candidate = earlyRegistrationCandidate?.await()
          val prepared = candidate?.let { registrationCandidatePreparation(it, receivedRegistrationAdmission, generation, receivedMutationGeneration) }
          ticketActionTiming?.candidateUsed(prepared != null, candidate != null && prepared == null)
          prepared?.let { TicketActivationPreparationResult(it, "") } ?: prepareExactTicketActivationDispatch(
            request, receivedRegistrationIdentity.detailAnchor, generation, inputGuard,
            resumeVivi = false, useLiveEvidence = true, admission = receivedRegistrationAdmission
          ).also { if (it.prepared != null) ticketActionTiming?.mark(TicketActionTiming.Phase.PREPARATION_READY) }
        } else null
        try {
          inputAdmitted = inputGuard.allowsInput()
          provisional = if (!inputAdmitted) {
            request.terminal("ticket_action_current_physical_touch_active")
          } else {
            val result = runTicketVisualActionV3WithCaptureLease(
              command,
              request,
              generation,
              inputGuard,
              receivedRegistrationIdentity,
              receivedRegistrationAdmission,
              beginIdleRefresh,
              registrationPreparation = registrationPreparation,
              initialObservation = { mayUse ->
                if (!mayUse) {
                  reusedNavigationEvidence = null
                  if (receivedNavigationEvidence != null) phoneControlState.clearRegistrationEvidence()
                  warmObservation?.cancelAndJoin()
                  ticketActionTiming?.discardProof(TicketActionTiming.ProofStage.INITIAL)
                  null
                } else receivedNavigationEvidence?.let {
                  phoneControlState.refreshNavigationEvidence(it, registrationEvidenceFence(), SystemClock.elapsedRealtime())
                }?.takeIf(::liveNavigationEvidenceCurrent)?.also {
                  warmObservation?.cancelAndJoin()
                  ticketActionTiming?.discardProof(TicketActionTiming.ProofStage.INITIAL)
                  reusedNavigationEvidence = it
                }?.second ?: warmObservation?.await()?.takeIf {
                  streamEpoch == preparationEpoch &&
                    userDisplayCaptureEngine.snapshot().restartCount == preparationRestart &&
                    ticketActionV3Generation == generation &&
                    ticketActionV3MutationGeneration == preparationMutation &&
                    preparationTouch != null && ticketActivationPhysicalTouchFenceIsCurrent(
                      preparationTouch, PhoneAutomationServiceBridge.currentPhysicalTouchState()
                    ) && ticketVisualObservationIsFreshForDispatch(
                      it, SystemClock.elapsedRealtime(), ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
                    )
                }.also { accepted ->
                  if (accepted == null) ticketActionTiming?.discardProof(TicketActionTiming.ProofStage.INITIAL)
                }
              }, initialObservationIsCurrent = {
                reusedNavigationEvidence?.let(::liveNavigationEvidenceCurrent) ?: true
              },
              onNewSessionAdmitted = { sessionGeneration ->
                commandStartedProofSessionGeneration = sessionGeneration
              }
            )
            if (result.ok) ticketActionTiming?.mark(TicketActionTiming.Phase.RESULT_PROVEN)
            result
          }
        } finally {
          warmObservation?.cancel()
          registrationPreparation?.cancel()
        }
      }
    } finally {
      withContext(NonCancellable) {
        ticketActionTiming?.mark(TicketActionTiming.Phase.CLEANUP_STARTED)
        touchClear = inputGuard.finish()
        if (activeInput === inputGuard) {
          activeInput = null
        }
        PhoneAutomationServiceBridge.clearNonTouchInputTailForBrowserCriticalAction()
        sessionMutex.withLock {
          ticketVisualActionCaptureLeaseActive = false
          commandStartedProofSessionGeneration?.let { sessionGeneration ->
            scheduleCommandStartedProofStreamCleanupLocked(
              expectedSessionGeneration = sessionGeneration,
              reason = "ticket_action_v3_proof_stream_idle"
            )
          }
        }
        ticketActionTiming?.mark(TicketActionTiming.Phase.CLEANUP_COMPLETE)
      }
    }
    val provisionalExpectedNegativeProof =
      ticketVisualLatestNotDetectedTerminalHasBoundProof(provisional)
    val provisionalHasBoundVisualProof = provisional.ok || provisionalExpectedNegativeProof
    // Completion is a durable fact about this action. Encoder progress or restart
    // after visual proof cannot turn a proved physical outcome into uncertainty.
    val successfulProofCurrent = !provisionalHasBoundVisualProof ||
      (provisional.semanticProof && provisional.actionId == request.actionId &&
        generation == ticketActionV3Generation)
    val recoveredControlCodeSurface = recoveringControlCodeCheckpointAtStart && provisional.ok &&
      request.target == TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED &&
      provisional.currentView == TicketVisualActionView.LATEST_UNACTIVATED
    val recoveredControlCodeCleanupCommitted = if (!recoveredControlCodeSurface) {
      true
    } else if (successfulProofCurrent && touchClear) {
      commitControlCodeCleanStateAfterCleanup("ticket_action_visual_reopen")
    } else {
      false
    }
    if (recoveredControlCodeSurface && !recoveredControlCodeCleanupCommitted) {
      preserveControlCodeCleanupCheckpoint("ticket_action_visual_reopen_finalization_unproved")
    }
    val rawTerminal = when {
      inputAdmitted && !touchClear -> {
        provisional.copy(
          status = if (inputGuard.mutationMayHaveDispatched) "needs_attention" else "failed",
          phase = if (inputGuard.mutationMayHaveDispatched) "needs_attention" else "failed",
          reason = when {
            !inputGuard.mutationMayHaveDispatched -> "ticket_action_physical_touch_preempted_before_dispatch"
            request.target.activatesTicket -> "ticket_action_activation_dispatch_uncertain"
            else -> "ticket_action_navigation_dispatch_uncertain"
          },
          completedAt = Instant.now().toString(),
          terminal = true,
          ok = false
        )
      }
      provisionalHasBoundVisualProof && !successfulProofCurrent -> {
        val currentWatermark = synchronized(encoderLock) { streamEpoch to frameSequence }
        provisional.copy(
          status = "needs_attention",
          phase = "needs_attention",
          currentView = TicketVisualActionView.UNKNOWN,
          streamEpoch = currentWatermark.first,
          frameSequence = currentWatermark.second,
          reason = if (provisionalExpectedNegativeProof) {
            "ticket_action_frame_watermark_unproved"
          } else {
            "ticket_action_visual_unproved"
          },
          completedAt = Instant.now().toString(),
          terminal = true,
          ok = false
        )
      }
      provisional.ok && !recoveredControlCodeCleanupCommitted -> {
        val currentWatermark = synchronized(encoderLock) { streamEpoch to frameSequence }
        provisional.copy(
          status = "needs_attention",
          phase = "needs_attention",
          currentView = TicketVisualActionView.UNKNOWN,
          streamEpoch = currentWatermark.first,
          frameSequence = currentWatermark.second,
          reason = "ticket_action_visual_unproved",
          completedAt = Instant.now().toString(),
          terminal = true,
          ok = false
        )
      }
      else -> provisional
    }
    val terminal = if (request.target.activatesTicket && !rawTerminal.ok) {
      val checkpointRevision = if (request.target == TicketVisualActionTarget.REGISTER_CURRENT) {
        request.expectedInteractionRevision
      } else {
        command.revision
      }
      val stablePhase = ticketActivationFailureTerminalPhase(
        ticketActivationCheckpoint(command.id, checkpointRevision, request.attemptId),
        provisional.phase
      )
      rawTerminal.copy(
        status = "needs_attention",
        phase = stablePhase,
        currentView = if (stablePhase == "outcome_unknown") {
          TicketVisualActionView.UNKNOWN
        } else {
          rawTerminal.currentView
        },
        activationRevision = "",
        activationAttemptId = request.attemptId,
        ok = false
      )
    } else {
      rawTerminal
    }
    val terminalExpectedNegativeProof =
      ticketVisualLatestNotDetectedTerminalHasBoundProof(terminal)
    val terminalObservation = terminal.proofObservation.takeIf {
      (terminal.ok || terminalExpectedNegativeProof) && successfulProofCurrent
    }
    val recorded = synchronized(ticketActionV3Lock) {
      val result = recordTicketVisualActionOutcome(request, terminal.copy(proofObservation = terminalObservation))
      val handoff = if (result.ok && terminalObservation != null && touchClear &&
        freshOpenLatestPictureOwner == request.actionId && !recoveringControlCodeCheckpointAtStart &&
        generation == ticketActionV3Generation && terminalObservation.captureGeneration == userDisplayCaptureEngine.currentCaptureGeneration &&
        !ticketSelfRecoveryInputUncertain(loadTicketSelfRecovery())) {
        phoneControlState.retainOpenLatestPicture(request.actionId, terminalObservation, streamEpoch, SystemClock.elapsedRealtime())
      } else if (terminalObservation == null) "no_raw_proof" else "terminal_ineligible"
      if (request.target == TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED) ticketActionTiming?.pictureHandoff = handoff
      result
    }
    val raw = terminalObservation?.let(::ticketActionRawDetailProof)
    if (recorded.ok && touchClear && raw != null) {
      // finish() already read back this terminal. Its publisher may retire it while we remember the selection.
      fun stillCurrent() = generation == ticketActionV3Generation &&
        raw.captureGeneration == userDisplayCaptureEngine.currentCaptureGeneration &&
        ticketVisualObservationIsFreshForDispatch(raw, SystemClock.elapsedRealtime(), ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS) &&
        ticketSelfRecoveryAvailable(request.actionId) { checkpoint ->
          ticketActivationCheckpointSafeToClearAfterTerminalFinalization(checkpoint, command.id, recorded)
        }
      val saved = loadTicketSelfRecovery()
      if (stillCurrent()) {
        ticketSelfRecoveryActionBaseline(saved, request.target, raw)?.let { baseline ->
          if (loadTicketSelfRecovery() == saved && persistTicketSelfRecovery(baseline) && stillCurrent()) {
            val identity = requireNotNull(baseline.original)
            selfRecoveryRemembered = identity
            selfRecoveryObservationGate.settled(selfRecoveryGateKey(raw.state, raw.currentAnchor, raw.detailCardAnchor,
              raw.detailValidityCurrent, raw.detailValidityDay))
            updateTicketSessionState(TICKET_SESSION_LIVE, recorded.reason)
          }
        }
      }
    }
    if (recorded.ok && recoveredControlCodeSurface && recoveredControlCodeCleanupCommitted) {
      val codeRequestId = lastControlCodeRequestId.orEmpty()
      publishControlCodeReadyAfterCleanup(codeRequestId, publishReady = false)
      sendControlCodeCleanup(codeRequestId, true, "return_to_raw_complete", 0L)
    }
    if (recorded.ok && request.source in setOf("browser_button", "browser_smart_switch", "ticket_remote_admin") &&
      request.target in setOf(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED, TicketVisualActionTarget.REDETECT_LATEST,
        TicketVisualActionTarget.SHOW_RECENT_ACTIVATED, TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED)) {
      publicRenewalSelection.clearSelection()
    }
    return recorded
  }

  private suspend fun runTicketVisualActionV3WithCaptureLease(
    command: TicketSpacetimeCommand,
    request: TicketVisualActionRequest,
    generation: Long,
    inputGuard: TicketActionTouchGuard,
    receivedRegistrationIdentity: TicketRegistrationProof?,
    receivedRegistrationAdmission: TicketRegistrationAdmission?,
    beginIdleRefresh: suspend () -> Boolean,
    initialObservation: suspend (Boolean) -> TicketVisualActionObservation? = { null },
    initialObservationIsCurrent: () -> Boolean = { true },
    registrationPreparation: Deferred<TicketActivationPreparationResult>? = null,
    onNewSessionAdmitted: (Long) -> Unit
  ): TicketVisualActionSnapshot {
    val recoveringControlCodeCheckpoint = controlCodeSignatureCleanupRequired
    if (recoveringControlCodeCheckpoint &&
      request.target != TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED
    ) {
      return request.terminal("control_code_cleanup_pending_requires_visual_reopen", status = "needs_attention")
    }
    val retainedJournal = loadTicketVisualActionJournal()
    val recovery = loadTicketSelfRecovery()
    // A retained dispatch belongs to this command and must reach its original reconciliation.
    val blocked = if (retainedJournal.navigationDispatchUncertain) ticketSelfRecoveryInputUncertain(recovery)
      else ticketExternalPhoneInputUncertain(recovery, retainedJournal)
    if (blocked) {
      return request.terminal(if (retainedJournal.navigationDispatchUncertain) "ticket_action_navigation_dispatch_uncertain"
        else "ticket_action_recovery_pending", status = "needs_attention")
    }
    if (ticketActionV3Generation != generation) {
      return request.terminal("ticket_action_v3_superseded")
    }
    val idleRefresh = request.target == TicketVisualActionTarget.REFRESH_CURRENT_TICKET
    if (idleRefresh && (
        retainedJournal.actionId.isNotBlank() || ticketActivationCheckpointStore.load() != null ||
          ticketSpacetimeControlCodeRequestActive() || viviReauthCaptureLeaseActive ||
          ticketColdRestartBlocked || activeControlCodeKeyboardClamp != null ||
          !viviFocusedForFastPublicOpen("idle_refresh_initial")
      )) {
      return request.terminal("ticket_action_idle_refresh_unavailable")
    }
    if (request.target.activatesTicket) {
      val checkpointRevision = if (request.target == TicketVisualActionTarget.REGISTER_CURRENT) {
        request.expectedInteractionRevision
      } else {
        command.revision
      }
      val unresolvedCheckpoint = ticketActivationCheckpointStore.load()
      if (unresolvedCheckpoint != null &&
        (unresolvedCheckpoint !is TicketActivationCheckpoint || unresolvedCheckpoint.commandId != command.id ||
          unresolvedCheckpoint.interactionRevision != checkpointRevision ||
          unresolvedCheckpoint.activationAttemptId != request.attemptId)
      ) {
        return request.terminal(
          "ticket_action_activation_checkpoint_unproved",
          status = "needs_attention",
          terminalPhase = if (unresolvedCheckpoint is TicketActivationCheckpoint) "not_dispatched" else "outcome_unknown"
        )
      }
    }
    updateTicketVisualActionPhase(request, "starting_visual_stream")
    if (!inputGuard.allowsInput()) {
      return request.terminal("ticket_action_failed")
    }
    if (!streamActive) {
      val startResponse = startTicketSession(
        observeOnly = idleRefresh,
        onNewSessionAdmitted = onNewSessionAdmitted
      )
      if (!startResponse.ok || !streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264) {
        return request.terminal("ticket_action_visual_stream_unavailable")
      }
    }
    val viviAlreadyFocused = if (request.target.activatesTicket) {
      PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE) != null
    } else viviFocusedForFastPublicOpen("ticket_action_v3_prelaunch")
    val mayUseWarmObservation = viviAlreadyFocused &&
      !request.target.activatesTicket && !retainedJournal.navigationDispatchUncertain
    if (!mayUseWarmObservation) initialObservation(false)
    if (!viviAlreadyFocused) {
      if (idleRefresh) return request.terminal("ticket_action_idle_refresh_unavailable")
      registrationPreparation?.cancelAndJoin()
      registrationPreparations.closeAndJoin()
      // The focus lookup can suspend while the physical-touch monitor remains live. Re-check at
      // the exact resume boundary so a touch that arrived during it can never be followed by input.
      if (!inputGuard.allowsInput()) {
        return request.terminal("ticket_action_failed")
      }
      // This is a no-touch Android activity resume. It never creates physical replay authority;
      // the durable dispatch checkpoint is still written only after the exact input fence passes.
      launchViviForWake("ticket_action_v3:${request.target.wireName}")
    }
    ensureDisplayCaptureIfPossible()
    if (request.target.activatesTicket) updateTicketVisualActionPhase(request, "preparing_registration_input")
    val captureRecoveryBudget = TicketVisualCaptureRecoveryBudget()
    // A normal register-current command already names the private ticket identity. Prepare its
    // exact input fence and two current visual samples once, then use that same preparation for the
    // initial reconciliation and first stroke. Recovery still observes the retained journal
    // before considering any new preparation; it never acquires fresh replay authority.
    val initialPreparation = if (request.target == TicketVisualActionTarget.REGISTER_CURRENT &&
      !retainedJournal.navigationDispatchUncertain &&
      ticketActivationCheckpoint(command.id, request.expectedInteractionRevision, request.attemptId) == null
    ) {
      val identity = receivedRegistrationIdentity?.takeIf {
        ticketRegistrationProofRevisionForRegisterCurrent(
          it.interactionRevision, request.expectedInteractionRevision
        ) != null && it.detailAnchor.isNotBlank()
      } ?: return request.terminal(
        "ticket_action_interaction_revision_unproved",
        status = "needs_attention",
        terminalPhase = "not_dispatched"
      )
      var preparation = if (viviAlreadyFocused && registrationPreparation != null) {
        registrationPreparation.await()
      } else {
        registrationPreparations.closeAndJoin()
        prepareExactTicketActivationDispatch(
        request, identity.detailAnchor, generation, inputGuard, resumeVivi = false,
        useLiveEvidence = viviAlreadyFocused, admission = receivedRegistrationAdmission
        )
      }
      if (preparation.prepared == null) {
        val interrupted = awaitStableTicketVisualActionObservation(
          "ticket_action_notice_check", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS
        )
        if (interrupted?.state == TicketVisualPhoneState.VIVI_NOTICE) {
          registrationPreparation?.cancelAndJoin()
          registrationPreparations.closeAndJoin()
          clearTicketActionNotices(interrupted, request.actionId, inputGuard)
            ?: return request.terminal("ticket_action_visual_unproved", status = "needs_attention", terminalPhase = "not_dispatched")
          preparation = prepareExactTicketActivationDispatch(
            request, identity.detailAnchor, generation, inputGuard, resumeVivi = false, useLiveEvidence = false
          )
        }
      }
      val prepared = preparation.prepared ?: return request.terminal(
        preparation.reason, status = "needs_attention", terminalPhase = "not_dispatched"
      )
      // Protection can outlast the first pair. Use newer agreeing pictures in the same
      // context, retaining the original input fence and the actual capture timestamps.
      val latest = prepared.liveEvidence?.let {
        phoneControlState.registrationEvidence(
          request.expectedInteractionRevision, registrationEvidenceFence(), SystemClock.elapsedRealtime()
        )
      }
      val currentPreparation = if (latest != null) prepared.copy(observation = latest.second,
        liveEvidence = latest.copy(admissionBinding = prepared.liveEvidence?.admissionBinding)) else prepared
      val evidence = currentPreparation.liveEvidence
      if (evidence == null) currentPreparation else {
        var refreshFailureRecorded = false
        val reportRefreshFailure: (TicketRegistrationEvidenceFailure) -> Unit = {
          if (!refreshFailureRecorded) {
            ticketActionTiming?.registrationFailure(TicketActionTiming.RegistrationFailureStage.PRE_CHECKPOINT, it)
            refreshFailureRecorded = true
          }
        }
        val refreshed = phoneControlState.refreshStaleRegistrationDateEvidence(
          currentPreparation.validityProof, evidence, receivedRegistrationAdmission,
          ::registrationEvidenceFence, SystemClock::elapsedRealtime, TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
          bindingIsCurrent = {
            receivedRegistrationAdmission != null && registrationAdmissionStillCurrent(receivedRegistrationAdmission) &&
             loadTicketVisualActionJournal() == TicketVisualActionJournalState() &&
              ticketActivationCheckpointStore.load() == null && !controlCodeSignatureCleanupRequired &&
              !ticketSelfRecoveryInputUncertain(loadTicketSelfRecovery()) &&
              ticketActivationInputFenceStillCurrent(generation, currentPreparation.actionMutationGeneration,
                currentPreparation.captureStreamEpoch, currentPreparation.captureRestartCount,
                currentPreparation.inputFence, inputGuard, reportRefreshFailure) &&
                registrationAdmissionStillCurrent(receivedRegistrationAdmission)
          },
          requestDatedProof = {
            awaitStableTicketVisualActionObservation("ticket_action_v3_validity_refresh",
              TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS, currentOnly = false,
              useLiveRegistrationEvidence = false, navigationProof = true)
          },
          requestCurrentCapture = { userDisplayCaptureEngine.requestTicketCurrentVisualProbe("ticket_action_v3_validity_live_pair") },
          onFailure = reportRefreshFailure
        ) ?: return request.terminal("ticket_action_exact_input_fence_changed", currentPreparation.observation,
          status = "needs_attention", terminalPhase = "not_dispatched")
        val dateRefreshed = refreshed.validityProof.captureStartUs > currentPreparation.validityProof.captureStartUs
        if (dateRefreshed) {
          ticketActionTiming?.registrationDateRefreshUsed(true)
          ticketActionTiming?.retainedPairUsed(false)
        }
        currentPreparation.copy(observation = refreshed.liveEvidence.second,
          validityProof = refreshed.validityProof, liveEvidence = refreshed.liveEvidence,
          retainedCandidate = currentPreparation.retainedCandidate.takeUnless { dateRefreshed })
      }
    } else null
    val warmObservation = if (mayUseWarmObservation) initialObservation(true) else null
    // Initial and transition idle proofs retain the public tick's one-second span on the private grid.
    val privateProofCadence = request.target.usesNavigationProofCadence || idleRefresh
    var observation = initialPreparation?.observation ?: warmObservation ?: awaitStableTicketVisualActionObservation(
      "ticket_action_v3_initial",
      TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
      navigationProof = privateProofCadence && !retainedJournal.navigationDispatchUncertain,
      proofStage = TicketActionTiming.ProofStage.INITIAL.takeIf { privateProofCadence },
      minimumPairSpanMillis = if (idleRefresh) TICKET_IDLE_REFRESH_PAIR_SPAN_MILLIS else 0L,
      captureRecoveryBudget = captureRecoveryBudget.takeIf {
        retainedJournal.navigationDispatchUncertain &&
          retainedJournal.actionId == request.actionId &&
          retainedJournal.target == request.target.wireName
      }
    ) ?: return request.terminal("ticket_action_visual_unproved")
    if (idleRefresh) {
      ticketIdleRefreshSelectionRefusal(recovery, observation)?.let { reason ->
        if (!initialObservationIsCurrent() || observation.captureGeneration != userDisplayCaptureEngine.currentCaptureGeneration ||
          !ticketVisualObservationIsFreshForDispatch(observation, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS)) {
          return request.terminal("ticket_action_visual_unproved")
        }
        // There is no wire view for a previously activated unused detail that may not be the latest.
        return request.terminal(reason, observation.takeIf { reason == "ticket_action_current_activated" })
      }
      var preparedInputFence: PhoneAutomationTicketInputFence? = null
      fun preparedInputIsCurrent(before: TicketVisualActionObservation): Boolean {
        val fence = preparedInputFence ?: return false
        val focused = PhoneAutomationServiceBridge.currentFocusedInputState().window
        return focused?.packageName == fence.packageName && focused.windowId == fence.windowId &&
          PhoneAutomationServiceBridge.ticketInputFenceGenerationsAreCurrent(
            fence.packageName, fence.accessibilityGeneration, fence.touchGeneration
          ) && generation == ticketActionV3Generation &&
          before.captureGeneration == userDisplayCaptureEngine.currentCaptureGeneration &&
          ticketVisualObservationIsFreshForDispatch(
            before, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS
          )
      }
      suspend fun idleRefreshInputReady(before: TicketVisualActionObservation, keepClaimFence: Boolean = false): Boolean {
        val inputFence = if (keepClaimFence) preparedInputFence
          else PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE)
        val allowed = generation == ticketActionV3Generation &&
          before.captureGeneration == userDisplayCaptureEngine.currentCaptureGeneration &&
          inputFence != null &&
          ticketVisualObservationIsFreshForDispatch(
            before, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS
          ) && inputGuard.allowsInput() &&
          PhoneAutomationServiceBridge.ticketInputFenceIsCurrent(inputFence)
        if (!allowed || !inputGuard.allowsInput()) return false
        preparedInputFence = inputFence
        return true
      }
      suspend fun prepareIdleRefreshInput(
        before: TicketVisualActionObservation,
        cardAnchor: String,
        search: TicketSelfRecoveryState? = loadTicketVisualActionJournal().idleRefreshSearch
      ): Boolean {
        // The pre-claim window and touch generation must survive the server round trip.
        if (!idleRefreshInputReady(before, keepClaimFence = before === observation) || !preparedInputIsCurrent(before)) return false
        currentCoroutineContext().ensureActive()
        return persistTicketVisualActionJournal(TicketVisualActionJournalState(
          commandId = command.id, commandRevision = command.revision,
          flow = request.flow, actionId = request.actionId, target = request.target.wireName,
          phase = "navigation_dispatched", intendedAnchor = observation.currentAnchor,
          navigationFromState = before.state.wireName,
          navigationToState = if (cardAnchor.isBlank()) "" else observation.state.wireName,
          navigationAnchor = cardAnchor,
          idleRefreshSearch = search
        ))
      }
      val result = refreshCurrentTicket(
        initial = observation,
        retainedDispatch = false,
        remembered = recovery.original,
        readyToBegin = { idleRefreshInputReady(observation) },
        begin = beginIdleRefresh,
        restart = {
          val stopped = runTicketInputCommand {
            if (!preparedInputIsCurrent(observation) ||
              packageManager.getLaunchIntentForPackage(TicketScreenConfig.VIVI_PACKAGE) == null
            ) DeviceResult(1, "", "", "idle_refresh_blocked", 0L)
            else {
              inputGuard.markMutationMayHaveDispatched()
              ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_REQUESTED)
              val timeout = 10_000L.milliseconds
              inputDeviceExecutor.runScript(boundedNonTouchCommand(
                "am force-stop ${TicketScreenConfig.VIVI_PACKAGE} && ! pidof ${TicketScreenConfig.VIVI_PACKAGE} >/dev/null",
                timeout
              ), timeout)
            }
          }
          if (!stopped.ok) false else runTicketInputCommand {
            if (generation != ticketActionV3Generation ||
              observation.captureGeneration != userDisplayCaptureEngine.currentCaptureGeneration
            ) DeviceResult(1, "", "", "idle_refresh_blocked", 0L)
            else {
              launchVivi()
              ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_RETURNED)
              DeviceResult(0, "", "", "idle_refresh_launch", 0L)
            }
          }.ok
        },
        prepare = { before, _, cardAnchor -> prepareIdleRefreshInput(before, cardAnchor) },
        dispatch = { before, bounds, _ ->
          if (!preparedInputIsCurrent(before)) false else {
            ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_REQUESTED)
            val dispatched = tapTicketVisualProbeBounds(bounds) == true
            ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_RETURNED)
            dispatched
          }
        },
        scroll = swipe@{ before, count ->
          val original = ticketSelfRecoveryIdentity(observation)?.retainActivation(recovery.original)
            ?: return@swipe false
          val pending = TicketSelfRecoveryPending(TicketSelfRecoveryStep.NAVIGATION, before,
            ticketListScrollBounds, listScroll = true)
          val search = TicketSelfRecoveryState(ownerId = request.actionId, original = original, pending = pending,
            listScrollCount = count, restartUsed = true, exactRestoreOnly = true,
            reason = "ticket_action_self_recovery_dispatching")
          if (!prepareIdleRefreshInput(before, "", search) || !preparedInputIsCurrent(before)) return@swipe false
          val journal = loadTicketVisualActionJournal()
          if (journal.idleRefreshSearch != search) return@swipe false
          if (scrollTicketVisualList(ticketListScrollBounds) { preparedInputIsCurrent(before) } != true) return@swipe false
          loadTicketVisualActionJournal() == journal && persistTicketVisualActionJournal(journal.copy(
            idleRefreshSearch = search.copy(pending = pending.copy(listSwipeCompleted = true))))
        },
        nowMillis = SystemClock::elapsedRealtime,
        observe = { remaining ->
          val timeout = remaining.coerceAtMost(TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS)
          var next = awaitStableTicketVisualActionObservation(
            "ticket_idle_refresh_transition", timeout,
            convergenceExtensionMillis = (remaining - timeout).coerceAtMost(TICKET_ACTION_V3_FINAL_CONVERGENCE_MILLIS),
            navigationProof = true,
            minimumPairSpanMillis = TICKET_IDLE_REFRESH_PAIR_SPAN_MILLIS,
            captureRecoveryBudget = captureRecoveryBudget
          )
          if (next?.state == TicketVisualPhoneState.VIVI_NOTICE &&
            loadTicketVisualActionJournal().idleRefreshSearch?.pending == null) {
            next = clearTicketActionNotices(next, request.actionId, inputGuard)
          }
          next.also { if (it != null) ticketActionTiming?.mark(TicketActionTiming.Phase.VISUAL_READY) }
        },
        reconcile = { current, parkReason ->
          fun proofCurrent() = generation == ticketActionV3Generation &&
            current.captureGeneration == userDisplayCaptureEngine.currentCaptureGeneration &&
            ticketVisualObservationIsFreshForDispatch(current, SystemClock.elapsedRealtime(),
              TICKET_CONTROL_OBSERVATION_TTL_MILLIS)
          val journal = loadTicketVisualActionJournal()
          if (!proofCurrent() || !inputGuard.allowsInput() || !proofCurrent() ||
            journal.actionId != request.actionId || journal.target != request.target.wireName ||
            journal.commandId != command.id || journal.commandRevision != command.revision ||
            !journal.navigationDispatchUncertain) false
          else {
            val search = journal.idleRefreshSearch
            val settled = if (search == null || search.pending == null) search else search.copy(
              pending = null, parkedListViewport = current.takeIf { parkReason != null },
              ownerId = if (parkReason != null) "" else search.ownerId,
              reason = parkReason ?: search.reason)
            persistTicketVisualActionJournal(journal.copy(phase = "navigation_reconciled", idleRefreshSearch = settled))
          }
        }
      )
      return if (result.ok) ticketVisualActionSuccess(request, result.reason, requireNotNull(result.observation))
        else request.terminal(result.reason,
          status = if (inputGuard.mutationMayHaveDispatched) "needs_attention" else "failed")
    }
    if (observation.state == TicketVisualPhoneState.VIVI_NOTICE) {
      observation = clearTicketActionNotices(observation, request.actionId, inputGuard)
        ?: return request.terminal("ticket_action_visual_unproved", status = "needs_attention")
    }
    var mutations = 0
    var controlCodeRecoveryListProved = observation.state == TicketVisualPhoneState.TICKET_LIST
    var selectedDetailAnchor = ""
    var selectedAnchor = retainedJournal.intendedAnchor.takeIf {
      retainedJournal.actionId == request.actionId && retainedJournal.target == request.target.wireName
    }.orEmpty()
    var pendingNavigation = retainedJournal.takeIf { it.navigationDispatchUncertain }
    var redetectRecenterUsed = retainedJournal.actionId == request.actionId &&
      retainedJournal.target == request.target.wireName && retainedJournal.redetectRecenterUsed
    var redetectReturnedToTime = retainedJournal.actionId == request.actionId &&
      (retainedJournal.navigationToState == TICKET_ACTION_LIST_TO_TIME ||
        retainedJournal.navigationFromState == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY.wireName &&
        retainedJournal.navigationToState == TicketVisualPhoneState.TICKET_LIST.wireName)
    val desiredState = TicketVisualPhoneState.UNACTIVATED_DETAIL
    fun requiredAnchor(): String = when (request.target) {
      TicketVisualActionTarget.REGISTER_CURRENT -> ""
      else -> selectedAnchor
    }
    while (true) {
      // A newly dispatched tap and a retained uncertain tap share one reconciliation path.
      // Neither is followed by another mutation until its typed successor and journal agree.
      pendingNavigation?.let { journal ->
        if (!ticketVisualJournalReconciled(journal, request, observation)) {
          return request.terminal(
            "ticket_action_navigation_dispatch_uncertain",
            observation,
            status = "needs_attention"
          )
        }
        if (observation.state == TicketVisualPhoneState.TICKET_LIST) controlCodeRecoveryListProved = true
        if (journal.navigationToState == TICKET_ACTION_LIST_TO_DISCOVERY_DETAIL) {
          selectedAnchor = ticketVisualDiscoveryDetailAnchor(observation)
            ?: return request.terminal("ticket_action_detail_identity_unproved", observation, status = "needs_attention")
          selectedDetailAnchor = observation.currentAnchor
          observation = ticketVisualObservationAfterCardSelection(observation, selectedAnchor)
        }
        if (observation.state in setOf(
            TicketVisualPhoneState.UNACTIVATED_DETAIL, TicketVisualPhoneState.ACTIVATED_DETAIL
          ) && journal.navigationAnchor.isNotBlank()
        ) {
          selectedDetailAnchor = observation.currentAnchor
          observation = ticketVisualObservationAfterCardSelection(observation, journal.navigationAnchor)
        }
        // Provisional discovery retains its replay fence until the final detail outcome is saved.
        if (!persistTicketVisualActionJournal(journal.copy(phase = if (
            journal.navigationToState == TICKET_ACTION_LIST_TO_DISCOVERY_DETAIL
          ) "navigation_dispatched" else "navigation_reconciled"))) {
          return request.terminal(
            if (mutations == 0) "ticket_action_navigation_journal_unproved"
            else "ticket_action_navigation_journal_unproved_after_dispatch",
            observation,
            status = "needs_attention"
          )
        }
        ticketVisualActionLatestNotDetectedAfterTimeTab(
          request, TicketVisualPhoneState.fromWireName(journal.navigationFromState), observation
        )?.let { return it }
        pendingNavigation = null
      }
      if (mutations >= TICKET_ACTION_V3_MAX_NAVIGATION_MUTATIONS) break
      if (ticketActionV3Generation != generation) {
        return request.terminal("ticket_action_v3_superseded")
      }
      val requiredAnchor = requiredAnchor()
      val targetProved = observation.state == desiredState &&
        (!recoveringControlCodeCheckpoint || mutations > 0 && controlCodeRecoveryListProved) &&
        when (request.target) {
        TicketVisualActionTarget.REGISTER_CURRENT -> true
        else -> requiredAnchor.isNotBlank() && observation.currentAnchor == requiredAnchor
      }
      if (targetProved) break
      if (request.target == TicketVisualActionTarget.REGISTER_CURRENT &&
        observation.state in setOf(
          TicketVisualPhoneState.VIVI_HOME,
          TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
          TicketVisualPhoneState.TICKETS_TIME_EMPTY
        )
      ) {
        return request.terminal("ticket_action_register_current_requires_unactivated_detail")
      }
      if (observation.state == TicketVisualPhoneState.LOGIN_REQUIRED ||
        observation.state == TicketVisualPhoneState.BLOCKED ||
        observation.state == TicketVisualPhoneState.VIVI_NOTICE ||
        observation.state == TicketVisualPhoneState.UNKNOWN
      ) {
        return request.terminal("ticket_action_visual_state_${observation.state.wireName}")
      }
      var selectedAnchorForTransition = ""
      var listTabDestination = ""
      var discoveryNavigation = false
      val recenterEdge = observation.redetectRecenterEdge(request.target, redetectRecenterUsed)
      val recenterDestination = recenterEdge?.navigationDestination
      val recenterTab = observation.ticketListSelection().takeIf { recenterDestination != null }
      val uninspectedClippedOpener = request.target == TicketVisualActionTarget.REDETECT_LATEST &&
        observation.listOpenerClip != null
      val navigationBounds = (if (recenterTab != null) ticketListRecenterBounds else if (uninspectedClippedOpener) null
      else when (observation.state) {
        TicketVisualPhoneState.TICKET_LIST -> {
          val selectedCard = when (request.target) {
            TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
            TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER ->
              observation.latestRegistrationCard()
            TicketVisualActionTarget.REDETECT_LATEST -> observation.latestRegistrationCard()
            TicketVisualActionTarget.REGISTER_CURRENT,
            TicketVisualActionTarget.SHOW_RECENT_ACTIVATED,
            TicketVisualActionTarget.RETURN_TO_LATEST_UNACTIVATED,
            TicketVisualActionTarget.PREPARE_REGISTRATION, TicketVisualActionTarget.REFRESH_CURRENT_TICKET -> null
          }
          selectedAnchor = selectedCard?.anchor.orEmpty()
          selectedAnchorForTransition = selectedAnchor
          val discovery = if (selectedCard != null) null else if (request.target == TicketVisualActionTarget.REDETECT_LATEST)
            observation.redetectDiscoveryBounds() else observation.unusedDiscoveryBoundsFor(request.target)
          discoveryNavigation = discovery != null
          val listTab = if (request.target == TicketVisualActionTarget.REDETECT_LATEST &&
            selectedCard == null && discovery == null
          ) ticketVisualRedetectListTabTarget(observation, redetectReturnedToTime) else null
          listTabDestination = listTab?.second.orEmpty()
          // Current ViVi cards keep the most recently activated journey behind a compact proved
          // registered-status target and expose a separate registration control for the next
          // journey. No action taps the generic card body, and redetection also converges on the
          // unactivated Aztec/slider detail instead of publishing the list as a terminal state.
          discovery ?: listTab?.first ?: selectedCard?.navigationBoundsFor(request.target)
        }
        TicketVisualPhoneState.VIVI_HOME -> observation.ticketsTabBounds
        TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY ->
          observation.timeTicketsNavigationBoundsFor(request.target)
        TicketVisualPhoneState.TICKETS_TIME_EMPTY ->
          observation.singleUseTicketsNavigationBoundsFor(request.target)
        else -> observation.backBounds
      }) ?: run {
        enqueueTicketSpacetimeTraceEvent("ticket_card_selection_unproved",
          TicketTracePrivacy.cardSelectionFields(observation, request.target) +
            lastTicketProbeDiagnostics?.takeIf { it.first == observation.captureStartUs }?.second.orEmpty(), request.actionId)
        return request.terminal("ticket_action_visual_target_ambiguous", observation,
          status = if (request.target == TicketVisualActionTarget.REDETECT_LATEST &&
            (redetectReturnedToTime || redetectRecenterUsed || observation.listOpenerClip != null)) "needs_attention" else "failed")
      }
      val recenterFence = if (recenterTab == null) null else
        PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE)
          ?: return request.terminal("ticket_action_visual_unproved", observation, status = "needs_attention")
      updateTicketVisualActionPhase(request, "applying_visual_navigation")
      val navigationJournal = TicketVisualActionJournalState(
        commandId = command.id, commandRevision = command.revision, flow = request.flow,
        refreshActivationAttemptId = request.refreshActivationAttemptId, refreshActivationRevision = request.refreshActivationRevision,
        actionId = request.actionId,
        target = request.target.wireName,
        phase = "navigation_dispatched",
        intendedAnchor = selectedAnchor.ifBlank { requiredAnchor },
        navigationFromState = observation.state.wireName,
        navigationToState = if (recenterTab != null && recenterDestination != null) {
          recenterDestination
        } else if (listTabDestination.isNotBlank()) {
          listTabDestination
        } else if (discoveryNavigation) {
          TICKET_ACTION_LIST_TO_DISCOVERY_DETAIL
        } else if (observation.state == TicketVisualPhoneState.TICKET_LIST) {
          desiredState.wireName
        } else {
          TicketVisualPhoneState.TICKET_LIST.wireName
        },
        navigationAnchor = recenterTab?.let(observation::redetectRecenterJournalAnchor) ?: if (observation.state == TicketVisualPhoneState.TICKET_LIST &&
          listTabDestination.isBlank()
        ) {
          selectedAnchorForTransition
        } else {
          ""
        },
        redetectRecenterUsed = redetectRecenterUsed || recenterTab != null
      )
      if (!inputGuard.allowsInput()) {
        return request.terminal(
          "ticket_action_current_physical_touch_active",
          observation,
          status = if (inputGuard.mutationMayHaveDispatched) "needs_attention" else "failed"
        )
      }
      if (!persistTicketVisualActionJournal(navigationJournal)) {
        return request.terminal("ticket_action_navigation_journal_unproved", observation)
      }
      if (listTabDestination == TICKET_ACTION_LIST_TO_TIME ||
        observation.state == TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY &&
        request.target == TicketVisualActionTarget.REDETECT_LATEST
      ) redetectReturnedToTime = true
      // A failed root result can arrive after Android accepted the input. In either case this is
      // now one dispatched physical attempt: observe its typed result and never resend it.
      var initialProofRejected = false
      val beforeDispatch = {
        val recenterProofCurrent = recenterFence == null || PhoneAutomationServiceBridge.currentFocusedInputState().window.let {
          it?.packageName == recenterFence.packageName && it.windowId == recenterFence.windowId &&
            PhoneAutomationServiceBridge.ticketInputFenceGenerationsAreCurrent(
              recenterFence.packageName, recenterFence.accessibilityGeneration, recenterFence.touchGeneration
            ) && generation == ticketActionV3Generation &&
            observation.captureGeneration == userDisplayCaptureEngine.currentCaptureGeneration &&
            ticketVisualObservationIsFreshForDispatch(observation, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS)
        }
        if (mutations == 0 && !initialObservationIsCurrent() || !recenterProofCurrent) {
          initialProofRejected = true
          false
        } else {
          phoneControlState.clearRegistrationEvidence()
          ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_REQUESTED)
          true
        }
      }
      val dispatched = if (recenterTab != null) scrollTicketVisualList(navigationBounds, towardTop = recenterEdge == TicketListClippedEdge.TOP,
        beforeDispatch = beforeDispatch)
      else tapTicketVisualProbeBounds(navigationBounds, beforeDispatch = beforeDispatch)
      if (dispatched == null) {
        // Device input was never invoked. Settle only this exact write-ahead marker, then
        // obtain requested pictures; no physical action is being retried.
        if (loadTicketVisualActionJournal() != navigationJournal ||
          !persistTicketVisualActionJournal(navigationJournal.copy(phase = "navigation_reconciled",
            redetectRecenterUsed = redetectRecenterUsed))) {
          return request.terminal("ticket_action_navigation_dispatch_uncertain", observation, status = "needs_attention")
        }
        if (!inputGuard.allowsInput()) return request.terminal("ticket_action_current_physical_touch_active", observation)
        if (!initialProofRejected || recenterTab != null) return request.terminal("ticket_action_visual_unproved", observation, status = "needs_attention")
        initialObservation(false)
        observation = awaitStableTicketVisualActionObservation(
          "ticket_action_v3_initial_expired", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
          navigationProof = request.target.usesNavigationProofCadence,
          proofStage = TicketActionTiming.ProofStage.INITIAL.takeIf { request.target.usesNavigationProofCadence }
        ) ?: return request.terminal("ticket_action_visual_unproved")
        continue
      }
      if (recenterTab != null) redetectRecenterUsed = true
      ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_RETURNED)
      mutations += 1
      observation = awaitStableTicketVisualActionObservation(
        "ticket_action_v3_after_navigation_$mutations",
        TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
        navigationProof = request.target.usesNavigationProofCadence,
        acceptStable = { ticketVisualJournalReconciled(navigationJournal, request, it) ||
          recenterTab == null && (!request.target.usesNavigationProofCadence || it.state in setOf(
            TicketVisualPhoneState.VIVI_NOTICE, TicketVisualPhoneState.LOGIN_REQUIRED, TicketVisualPhoneState.BLOCKED)) },
        convergenceExtensionMillis = TICKET_ACTION_V3_FINAL_CONVERGENCE_MILLIS,
        captureRecoveryBudget = captureRecoveryBudget
      ) ?: return request.terminal("ticket_action_visual_transition_unproved", status = "needs_attention")
      if (observation.state == TicketVisualPhoneState.VIVI_NOTICE) {
        observation = clearTicketActionNotices(observation, request.actionId, inputGuard)
          ?: return request.terminal("ticket_action_visual_transition_unproved", status = "needs_attention")
      }
      pendingNavigation = navigationJournal
    }

    if (observation.state != desiredState) {
      return request.terminal("ticket_action_target_not_reached", observation)
    }
    val exactRegistrationProof = if (request.target == TicketVisualActionTarget.REGISTER_CURRENT) {
      val registrationProofGate = ticketRegistrationProofForCurrentVisualAction(
        proof = receivedRegistrationIdentity,
        request = request,
        observation = observation
      )
      registrationProofGate.proof ?: return request.terminal(
        registrationProofGate.failureReason ?: "ticket_action_interaction_revision_unproved",
        observation
      )
    } else {
      null
    }
    val expectedAnchor = exactRegistrationProof?.ticketAnchor ?: requiredAnchor()
    if (expectedAnchor.isBlank()) {
      return request.terminal("ticket_action_selected_anchor_missing", observation)
    }
    if (observation.currentAnchor.isBlank() && exactRegistrationProof == null) {
      return request.terminal("ticket_action_transition_anchor_missing", observation)
    }
    if (exactRegistrationProof == null && observation.currentAnchor != expectedAnchor) {
      return request.terminal("ticket_action_selected_anchor_conflict", observation)
    }
    if (request.target == TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED ||
      request.target == TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER ||
      request.target == TicketVisualActionTarget.REDETECT_LATEST
    ) {
      if (selectedDetailAnchor.isBlank()) {
        return request.terminal("ticket_action_detail_identity_unproved", observation)
      }
      // The combined action proves slider usability inside its bounded registration
      // settle wait: a detail recognized mid-settle can carry an indistinct or
      // misshapen slider, and terminating here would leave an unused ticket open
      // without ever sending the swipe. The two view targets keep the slider as
      // part of their terminal proof of the opened ticket.
      if (request.target != TicketVisualActionTarget.OPEN_LATEST_AND_REGISTER) {
        val slider = observation.sliderBounds
          ?: return request.terminal("ticket_action_slider_unproved", observation)
        val deviceBounds = ticketVisualProbeBoundsToDevice(slider)
        if (command.revision.isBlank() || deviceBounds.width < 220 || deviceBounds.height < 20) {
          return request.terminal("ticket_action_interaction_proof_invalid", observation)
        }
      }
    }
    if (!request.target.activatesTicket) {
      if (recoveringControlCodeCheckpoint) {
        val recovered = controlCodeCleanupHasInputOwner()
        if (!recovered) {
          return request.terminal("ticket_action_visual_unproved", observation, status = "needs_attention")
        }
      }
      return ticketVisualActionSuccess(
        request,
        if (request.target == TicketVisualActionTarget.REDETECT_LATEST) {
          "ticket_action_latest_redetected"
        } else {
          "ticket_action_target_visible"
        },
        observation
      )
    }
    return activateTicketFromVisualAction(
      command,
      request,
      observation,
      exactRegistrationProof,
      selectedDetailAnchor,
      inputGuard,
      generation,
      initialPreparation
    )
  }

  private suspend fun activateTicketFromVisualAction(
    command: TicketSpacetimeCommand,
    request: TicketVisualActionRequest,
    observation: TicketVisualActionObservation,
    exactRegistrationProof: TicketRegistrationProof?,
    selectedDetailAnchor: String,
    inputGuard: TicketActionTouchGuard,
    generation: Long,
    initialPreparation: TicketActivationDispatchPreparation? = null
  ): TicketVisualActionSnapshot {
    // The caller has already bound the request and observation. Every stroke
    // still obtains its fresh exact-ticket, input-window and touch proof below.
    val provenObservation = exactRegistrationProof?.let { proof ->
      observation.copy(currentAnchor = proof.ticketAnchor)
    } ?: observation
    val provenDetailAnchor = exactRegistrationProof?.detailAnchor.orEmpty()
      .ifBlank { selectedDetailAnchor }
      .ifBlank { observation.currentAnchor }
    val revision = exactRegistrationProof?.interactionRevision ?: command.revision
    if (provenDetailAnchor.isBlank()) {
      return request.terminal(
        "ticket_action_detail_identity_unproved",
        observation,
        status = "needs_attention",
        terminalPhase = "not_dispatched"
      )
    }
    // Retained stages are reconciled once before navigation. Creating the first
    // fresh checkpoint below still refuses any occupied slot immediately before input.
    var checkpoint: TicketActivationCheckpoint? = null
    for (ordinal in 1..2) {
      updateTicketVisualActionPhase(
        request,
        if (ordinal == 1) "preparing_registration_input" else "preparing_registration_retry"
      )
      val preparation = if (ordinal == 1 && initialPreparation != null) {
        TicketActivationPreparationResult(prepared = initialPreparation, reason = "")
      } else prepareExactTicketActivationDispatch(
        request = request,
        expectedDetailAnchor = provenDetailAnchor,
        generation = generation,
        inputGuard = inputGuard,
        // The first stroke follows a navigation that just proved ViVi's foreground detail;
        // relaunching the activity here would only churn the focused-input fence. The allowed
        // second stroke still prepares anew and may need the wake.
        resumeVivi = ordinal > 1
      )
      val prepared = preparation.prepared
      if (prepared == null) {
        // No new dispatch was admitted. Preserve FRESH_TICKET_PROVEN (first stroke) or
        // NO_TRANSITION_PROVEN (retry) so exact server settlement can retire that certainty.
        return request.terminal(
          if (ordinal == 1) preparation.reason else "ticket_action_retry_not_dispatched",
          observation,
          status = "needs_attention",
          terminalPhase = if (ordinal == 1) "not_dispatched" else "retry_not_dispatched"
        )
      }
      // Register Current's light slider picture omits dates. The full proof already verified
      // against this dispatch supplies the cross-session identity for both registration routes.
      val selected = TicketVisualRenewalBinding.fromDetail(prepared.validityProof, TicketVisualPhoneState.UNACTIVATED_DETAIL)
        ?: return request.terminal("ticket_action_detail_identity_unproved", prepared.observation,
          status = "needs_attention", terminalPhase = if (ordinal == 1) "not_dispatched" else "retry_not_dispatched")
      if (!ticketActivationPreparationStillCurrent(prepared, generation, inputGuard) {
          ticketActionTiming?.registrationFailure(TicketActionTiming.RegistrationFailureStage.PRE_CHECKPOINT, it)
        }) {
        // The durable stage still proves that no stroke for this ordinal was admitted.
        return request.terminal(
          "ticket_action_exact_input_fence_changed",
          prepared.observation,
          status = "needs_attention",
          terminalPhase = if (ordinal == 1) "not_dispatched" else "retry_not_dispatched"
        )
      }
      if (checkpoint == null) {
        checkpoint = recordTicketActivationFreshProof(command.id, revision, request.attemptId)
          ?: return request.terminal(
            "ticket_action_activation_checkpoint_unproved",
            prepared.observation,
            status = "needs_attention",
            terminalPhase = "not_dispatched"
          )
      }
      val physicalTouchFence = ticketActivationPhysicalTouchFence(
        PhoneAutomationServiceBridge.currentPhysicalTouchState()
      ) ?: return request.terminal(
        "ticket_action_current_physical_touch_active",
        prepared.observation,
        status = "needs_attention",
        terminalPhase = if (ordinal == 1) "not_dispatched" else "retry_not_dispatched"
      )
      updateTicketVisualActionPhase(
        request,
        if (ordinal == 1) "dispatching_registration_gesture" else "dispatching_registration_retry"
      )
      val dispatching = recordTicketActivationDispatching(requireNotNull(checkpoint), ordinal)
        ?: return request.terminal(
          "ticket_action_activation_dispatch_checkpoint_unproved",
          prepared.observation,
          status = "needs_attention",
          terminalPhase = if (ordinal == 1) "not_dispatched" else "retry_not_dispatched"
        )
      checkpoint = dispatching
      val preparationCurrent = ticketActivationPreparationStillCurrent(prepared, generation, inputGuard) {
        ticketActionTiming?.registrationFailure(TicketActionTiming.RegistrationFailureStage.PRE_INPUT, it)
      }
      if (!preparationCurrent || !ticketActivationPhysicalTouchFenceIsCurrent(
          physicalTouchFence, PhoneAutomationServiceBridge.currentPhysicalTouchState()
        )) {
        if (preparationCurrent) ticketActionTiming?.registrationFailure(TicketActionTiming.RegistrationFailureStage.PRE_INPUT,
          TicketRegistrationEvidenceFailure.PHYSICAL_TOUCH_CHANGED)
        // The gesture function has not been called. Persist that certainty before settlement;
        // a failed write/readback keeps the admitted ordinal as an uncertain replay fence.
        val cancelled = ticketActivationCheckpointStore.recordDispatchCancelledBeforeInput(dispatching)
        return request.terminal(
          if (ordinal == 2 && cancelled != null) "ticket_action_retry_not_dispatched"
          else "ticket_action_exact_input_fence_changed",
          prepared.observation,
          status = "needs_attention",
          terminalPhase = if (cancelled == null) "outcome_unknown"
          else if (ordinal == 1) "not_dispatched" else "retry_not_dispatched"
        )
      }
      val contract = ticketSliderGestureContract(prepared.gestureBounds)
      val y = (prepared.gestureBounds.top + prepared.gestureBounds.bottom) / 2
      ticketActionTiming?.mark(TicketActionTiming.Phase.FINAL_CHECKS)
      phoneControlState.clearRegistrationEvidence()
      inputGuard.markMutationMayHaveDispatched()
      ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_REQUESTED)
      val gestureResult = PhoneAutomationServiceBridge.performTicketSliderFullStroke(
        expectedPackageName = TicketScreenConfig.VIVI_PACKAGE,
        startX = contract.startX,
        startY = y,
        endX = contract.endX,
        endY = y,
        durationMillis = contract.durationMillis,
        timeoutMillis = TICKET_SLIDER_GESTURE_TIMEOUT_MILLIS,
        expectedInputFence = prepared.inputFence
      )
      ticketActionTiming?.mark(TicketActionTiming.Phase.INPUT_RETURNED)
      if (gestureResult != TicketSliderGestureDispatchResult.COMPLETED) {
        val phase = ticketActivationCheckpointStore.recordUncompletedStroke(dispatching, gestureResult)
        return request.terminal(
          when (phase) {
            "not_dispatched" -> "ticket_action_gesture_rejected"
            "retry_not_dispatched" -> "ticket_action_retry_not_dispatched"
            else -> "ticket_action_gesture_completion_uncertain"
          },
          prepared.observation,
          status = "needs_attention",
          terminalPhase = phase
        )
      }
      if (!inputGuard.allowsInput()) {
        ticketActivationCheckpointStore.recordNeedsAttention(dispatching)
        return request.terminal(
          "ticket_action_activation_outcome_unknown",
          prepared.observation,
          status = "needs_attention",
          terminalPhase = "outcome_unknown"
        )
      }
      val postLiftFence = ticketActivationPhysicalTouchFence(
        PhoneAutomationServiceBridge.currentPhysicalTouchState()
      )
      val postGestureObservation = if (postLiftFence != null) {
        awaitStableTicketVisualActionObservation(
          "ticket_action_v3_activation_result_$ordinal",
          TICKET_ACTION_V3_ACTIVATION_PROOF_TIMEOUT_MILLIS,
          navigationProof = true,
          minimumUnactivatedPairSpanMillis = 1_000L,
          acceptStable = { it.state != TicketVisualPhoneState.ACTIVATED_DETAIL || it.detailCardAnchor.isNotBlank() }
        )
      } else null
      val postProofLeaseReady = inputGuard.allowsInput()
      val postProofPhysicalTouchCurrent = postLiftFence != null &&
        ticketActivationPhysicalTouchFenceIsCurrent(
          postLiftFence, PhoneAutomationServiceBridge.currentPhysicalTouchState()
        )
      if (!postProofLeaseReady || !postProofPhysicalTouchCurrent) {
        ticketActivationCheckpointStore.recordNeedsAttention(dispatching)
        return request.terminal(
          "ticket_action_activation_outcome_unknown",
          postGestureObservation,
          status = "needs_attention",
          terminalPhase = "outcome_unknown"
        )
      }
      val resultGenerationCurrent = ticketActionV3Generation == generation &&
        userDisplayCaptureEngine.snapshot().restartCount == prepared.captureRestartCount
      val resultObservation = ticketVisualActivationObservationAfterCompletedGesture(
        postGestureObservation.takeIf { resultGenerationCurrent },
        provenObservation.currentAnchor,
        dispatchEpoch = prepared.captureStreamEpoch,
        currentEpoch = streamEpoch,
        dispatchCaptureGeneration = prepared.observation.captureGeneration,
        currentCaptureGeneration = userDisplayCaptureEngine.currentCaptureGeneration
      )
      val activated = resultObservation?.takeIf { it.state == TicketVisualPhoneState.ACTIVATED_DETAIL }
      if (activated != null) {
        if (TicketVisualRenewalBinding.fromDetail(activated, TicketVisualPhoneState.ACTIVATED_DETAIL) != selected) {
          ticketActivationCheckpointStore.recordNeedsAttention(dispatching)
          return request.terminal("ticket_action_detail_identity_conflict", activated, status = "needs_attention",
            terminalPhase = "outcome_unknown")
        }
        val activationRevision = ticketActivationRevision(command.id, revision, request.attemptId)
        val terminal = request.terminal("ticket_action_registered", activated, status = "succeeded", ok = true)
        if (ticketActivationCheckpointStore.recordActivationProven(dispatching, activationRevision, terminal.completedAt, selected) == null) {
          return request.terminal(
            "ticket_action_activation_proven_checkpoint_unproved",
            activated,
            status = "needs_attention",
            terminalPhase = "outcome_unknown"
          )
        }
        return terminal.copy(interactionRevision = revision, activationRevision = if (terminal.ok) activationRevision else "",
          publicVisualBinding = selected)
      }
      // A tap may allow fresh proof of success, but cannot authorize another physical stroke.
      val exactNoTransition = ticketActivationPhysicalTouchFenceIsCurrent(
          physicalTouchFence, PhoneAutomationServiceBridge.currentPhysicalTouchState()
        ) &&
        resultObservation?.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
        resultObservation.currentAnchor == provenDetailAnchor
      if (!exactNoTransition) {
        ticketActivationCheckpointStore.recordNeedsAttention(dispatching)
        return request.terminal(
          "ticket_action_post_gesture_visual_unproved",
          postGestureObservation,
          status = "needs_attention",
          terminalPhase = "outcome_unknown"
        )
      }
      val noTransition = ticketActivationCheckpointStore.recordNoTransitionProven(dispatching)
        ?: return request.terminal(
          "ticket_action_no_transition_checkpoint_unproved",
          postGestureObservation,
          status = "needs_attention",
          terminalPhase = "outcome_unknown"
        )
      checkpoint = noTransition
      if (ordinal == 2) {
        return request.terminal(
          "ticket_action_gesture_completed_no_transition",
          postGestureObservation,
          status = "needs_attention",
          terminalPhase = "no_transition"
        )
      }
      delay(1_000L)
    }
    error("ticket activation attempt loop exhausted")
  }

  private suspend fun prepareExactTicketActivationDispatch(
    request: TicketVisualActionRequest,
    expectedDetailAnchor: String,
    generation: Long,
    inputGuard: TicketActionTouchGuard,
    resumeVivi: Boolean,
    useLiveEvidence: Boolean = false,
    admission: TicketRegistrationAdmission? = null
  ): TicketActivationPreparationResult {
    ticketActionTiming?.clearRegistrationFailure()
    ticketActionTiming?.registrationReproofUsed(false)
    ticketActionTiming?.registrationDateRefreshUsed(false)
    ticketActionTiming?.retainedPairUsed(false)
    if (resumeVivi) {
      if (!inputGuard.allowsInput()) {
        return TicketActivationPreparationResult(reason = "ticket_action_current_physical_touch_active")
      }
      launchViviForWake("ticket_action_v3_retry:${request.target.wireName}")
      ensureDisplayCaptureIfPossible()
    }
    if (!PhoneAutomationServiceBridge.awaitAccessibilityConnection(
        TICKET_SLIDER_ACCESSIBILITY_RECONNECT_TIMEOUT_MILLIS
      )
    ) {
      return TicketActivationPreparationResult(reason = "ticket_action_accessibility_unavailable")
    }
    val inputFence = PhoneAutomationServiceBridge.awaitStableTicketInputFence(
      expectedPackageName = TicketScreenConfig.VIVI_PACKAGE,
      timeoutMillis = TICKET_SLIDER_ACCESSIBILITY_RECONNECT_TIMEOUT_MILLIS
    ) ?: return TicketActivationPreparationResult(reason = "ticket_action_input_window_unproved")
    val actionMutationGeneration = ticketActionV3MutationGeneration
    val captureStreamEpoch = streamEpoch
    if (captureStreamEpoch <= 0L) {
      return TicketActivationPreparationResult(reason = "ticket_action_visual_unproved")
    }
    val captureRestartCount = userDisplayCaptureEngine.snapshot().restartCount
    // The navigation just proved this foreground detail, but a screen still settling after the
    // list-to-detail transition can briefly carry no slider geometry and no readable validity.
    // Keep requesting fresh probes until this exact unactivated detail is registration-ready,
    // within one bounded settle budget, instead of failing a single-shot proof and leaving
    // the ticket open with no swipe.
    var identityConflict = false
    val freshObservation = monitoringFullObservation?.takeIf {
      ticketRegistrationDateProofIsCurrent(it, expectedDetailAnchor, registrationEvidenceFence(), SystemClock.elapsedRealtime()) &&
        // A cached dated observation with an unusable slider falls through to the
        // bounded settle wait instead of terminating without a swipe.
        it.sliderBounds?.let(::registrationGestureBounds) != null
    } ?: awaitStableTicketVisualActionObservation(
      "ticket_action_v3_validity_proof", TICKET_ACTION_V3_REGISTRATION_SETTLE_TIMEOUT_MILLIS,
      currentOnly = false, useLiveRegistrationEvidence = false, navigationProof = true,
      acceptStable = { observation ->
        if (observation.state != TicketVisualPhoneState.UNACTIVATED_DETAIL ||
          observation.currentAnchor != expectedDetailAnchor) {
          identityConflict = true
          false
        } else ticketRegistrationSettleAccepts(
          observation, expectedDetailAnchor, registrationEvidenceFence(), SystemClock.elapsedRealtime()) &&
          // Full usable-slider proof inside the bounded wait: a slider recognized
          // mid-settle can be present but misshapen; only dispatch-grade geometry
          // may end the wait and authorize the stroke.
          observation.sliderBounds?.let(::registrationGestureBounds) != null
      }
    ) ?: return TicketActivationPreparationResult(
      reason = if (identityConflict) "ticket_action_detail_identity_conflict" else "ticket_action_visual_unproved"
    )
    if (freshObservation.state != TicketVisualPhoneState.UNACTIVATED_DETAIL ||
      freshObservation.currentAnchor != expectedDetailAnchor
    ) return TicketActivationPreparationResult(reason = "ticket_action_detail_identity_conflict")
    if (!ticketRegistrationDateProofIsCurrent(freshObservation, expectedDetailAnchor,
        registrationEvidenceFence(), SystemClock.elapsedRealtime())) {
      return TicketActivationPreparationResult(reason = "ticket_action_visual_unproved")
    }
    // Date recognition can outlast the earlier live pair. Acquire input evidence afterward.
    val liveEvidence = if (useLiveEvidence) phoneControlState.awaitRegistrationEvidence(
      request.expectedInteractionRevision, ::registrationEvidenceFence, SystemClock::elapsedRealtime,
      TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
      onFailure = { ticketActionTiming?.registrationFailure(TicketActionTiming.RegistrationFailureStage.LIVE_PAIR, it) },
      admission = admission,
      admissionIsCurrent = { admission != null && registrationAdmissionStillCurrent(admission) }
    ) { userDisplayCaptureEngine.requestTicketCurrentVisualProbe("ticket_action_v3_live_pair") }
      ?: run {
        return TicketActivationPreparationResult(reason = "ticket_action_exact_input_fence_changed")
      }
    else null
    if (liveEvidence?.admissionBinding != null) ticketActionTiming?.registrationReproofUsed(true)
    val slider = freshObservation.sliderBounds ?: return TicketActivationPreparationResult(reason = "ticket_action_slider_unproved")
    val gestureBounds = registrationGestureBounds(slider) ?: return TicketActivationPreparationResult(reason = "ticket_action_slider_geometry_invalid")
    if (liveEvidence == null && !ticketVisualObservationIsFreshForDispatch(
        freshObservation,
        SystemClock.elapsedRealtime(),
        ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
      )
    ) {
      return TicketActivationPreparationResult(reason = "ticket_action_visual_unproved")
    }
    val prepared = TicketActivationDispatchPreparation(
      observation = freshObservation,
      validityProof = freshObservation,
      gestureBounds = gestureBounds,
      inputFence = inputFence,
      captureStreamEpoch = captureStreamEpoch,
      captureRestartCount = captureRestartCount,
      actionMutationGeneration = actionMutationGeneration,
      liveEvidence = liveEvidence
    )
    if (ticketActionV3Generation != generation || ticketActionV3MutationGeneration != actionMutationGeneration ||
      streamEpoch != captureStreamEpoch || userDisplayCaptureEngine.snapshot().restartCount != captureRestartCount) {
      ticketActionTiming?.registrationFailure(TicketActionTiming.RegistrationFailureStage.GENERATION,
        TicketRegistrationEvidenceFailure.GENERATION_CHANGED)
      return TicketActivationPreparationResult(reason = "ticket_action_exact_input_fence_changed")
    }
    ticketActionTiming?.clearRegistrationFailure()
    ticketActionTiming?.mark(TicketActionTiming.Phase.VISUAL_READY)
    return TicketActivationPreparationResult(prepared = prepared, reason = "")
  }

  private suspend fun registrationCandidatePreparation(candidate: TicketRegistrationCandidate,
    admission: TicketRegistrationAdmission?, generation: Long, mutationGeneration: Long): TicketActivationDispatchPreparation? {
    val timing = ticketActionTiming
    fun reject(reason: TicketActionTiming.CandidateDiscard): TicketActivationDispatchPreparation? {
      timing?.candidateDiscard(reason)
      return null
    }
    if (admission == null || candidate.binding.revision != admission.revision ||
      candidate.binding.fence != admission.fence || candidate.binding.touch != admission.touch ||
      candidate.binding.captureRestartCount != admission.captureRestartCount) return reject(TicketActionTiming.CandidateDiscard.RECEIPT)
    if (!registrationAdmissionStillCurrent(admission)) return reject(TicketActionTiming.CandidateDiscard.ADMISSION)
    if (ticketActionV3Generation != generation || ticketActionV3MutationGeneration != mutationGeneration)
      return reject(TicketActionTiming.CandidateDiscard.GENERATION)
    if (!PhoneAutomationServiceBridge.ticketInputFenceIsCurrent(candidate.inputFence)) return reject(TicketActionTiming.CandidateDiscard.INPUT_FENCE)
    if (!registrationAdmissionStillCurrent(admission)) return reject(TicketActionTiming.CandidateDiscard.ADMISSION)
    if (ticketActionV3Generation != generation || ticketActionV3MutationGeneration != mutationGeneration)
      return reject(TicketActionTiming.CandidateDiscard.GENERATION)
    val snapshotAtMillis = SystemClock.elapsedRealtime()
    val snapshot = phoneControlState.registrationCandidateSnapshot(candidate, registrationEvidenceFence(), snapshotAtMillis) { failure ->
      timing?.candidateSnapshotRejected(failure, snapshotAtMillis - candidate.validityProof.captureStartUs / 1_000L,
        snapshotAtMillis - candidate.liveEvidence.first.captureStartUs / 1_000L)
    }
      ?: return reject(TicketActionTiming.CandidateDiscard.DATE_PAIR_SNAPSHOT)
    val bounds = snapshot.validityProof.sliderBounds?.let(::registrationGestureBounds) ?: return reject(TicketActionTiming.CandidateDiscard.GEOMETRY)
    ticketActionTiming?.proofAges(SystemClock.elapsedRealtime() - snapshot.validityProof.captureStartUs / 1_000L,
      SystemClock.elapsedRealtime() - snapshot.liveEvidence.first.captureStartUs / 1_000L)
    timing?.retainedPairUsed(snapshot.retainedCandidate != null)
    ticketActionTiming?.mark(TicketActionTiming.Phase.VISUAL_READY)
    return TicketActivationDispatchPreparation(snapshot.liveEvidence.second, snapshot.validityProof, bounds,
      candidate.inputFence, admission.fence.streamEpoch, admission.captureRestartCount,
      mutationGeneration, snapshot.liveEvidence.copy(admissionBinding = admission), snapshot.retainedCandidate)
  }

  private fun phoneControlOtherWork(): Boolean {
    val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    return serviceLifecycleStopping || ticketColdRestartBlocked ||
      viviReauthCaptureLeaseActive ||
      ticketSpacetimeControlCodeRequestActive() || controlCodeSignatureCleanupRequired ||
      activeControlCodeKeyboardClamp != null || touch.active || !touch.available
  }

  private fun phoneControlBusy(journal: TicketVisualActionJournalState, otherWork: Boolean = phoneControlOtherWork()): Boolean =
    otherWork || ticketVisualActionJobOwnershipActive || activeInput != null ||
      controlCodePhoneMutationLane.blocksRegistration || journal.actionId.isNotBlank() || ticketActivationCheckpointStore.load() != null

  private fun captureRegistrationAdmission(revision: String, busy: Boolean, recoveryPending: Boolean): TicketRegistrationAdmission? {
    if (!PhoneAutomationServiceBridge.isAccessibilityServiceConnected()) return null
    val restartCount = userDisplayCaptureEngine.snapshot().restartCount
    val touch = ticketActivationPhysicalTouchFence(PhoneAutomationServiceBridge.currentPhysicalTouchState()) ?: return null
    val fence = registrationEvidenceFence() ?: return null
    val admission = phoneControlState.registrationAdmission(revision, fence, touch,
      restartCount, SystemClock.elapsedRealtime(), busy, recoveryPending) ?: return null
    return admission.takeIf { it.observation.sliderBounds?.let(::registrationGestureBounds) != null && registrationAdmissionStillCurrent(it) }
  }

  private fun registrationAdmissionStillCurrent(admission: TicketRegistrationAdmission): Boolean =
    phoneControlState.registrationAdmissionIsCurrent(admission, registrationEvidenceFence(),
      ticketActivationPhysicalTouchFence(PhoneAutomationServiceBridge.currentPhysicalTouchState()),
      userDisplayCaptureEngine.snapshot().restartCount, SystemClock.elapsedRealtime())

  private fun registrationEvidenceFence(): TicketRegistrationEvidenceFence? {
    val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    val input = PhoneAutomationServiceBridge.currentFocusedInputState()
    val window = input.window ?: return null
    if (!touch.available || touch.active || touch.observedAtUptimeMillis <= 0L ||
      window.packageName != TicketScreenConfig.VIVI_PACKAGE || streamEpoch <= 0L) return null
    return TicketRegistrationEvidenceFence(
      streamEpoch, userDisplayCaptureEngine.currentCaptureGeneration,
      input.generation, window.windowId, touch.touchBeginCount,
      maxOf(input.changedAtMillis, touch.changedAtElapsedMillis)
    )
  }

  private fun registrationVisualPreparationIsCurrent(prepared: TicketActivationDispatchPreparation,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit): Boolean {
    if (prepared.liveEvidence?.admissionBinding?.let(::registrationAdmissionStillCurrent) == false) {
      onFailure(TicketRegistrationEvidenceFailure.ADMISSION_CHANGED)
      return false
    }
    if (!ticketRegistrationDateProofIsCurrent(prepared.validityProof, prepared.observation.currentAnchor,
        registrationEvidenceFence(), SystemClock.elapsedRealtime(), onFailure)) {
      return false
    }
    return prepared.liveEvidence?.let {
      phoneControlState.registrationEvidenceIsCurrent(it, registrationEvidenceFence(), SystemClock.elapsedRealtime(), onFailure) &&
        (prepared.retainedCandidate?.let { retained ->
          phoneControlState.retainedCandidateMetadataIsCurrent(retained, registrationEvidenceFence(), SystemClock.elapsedRealtime(), onFailure)
        } != false)
    } ?: ticketVisualObservationIsFreshForDispatch(
      prepared.observation, SystemClock.elapsedRealtime(), ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
    ).also { if (!it) onFailure(TicketRegistrationEvidenceFailure.OBSERVATION_STALE) }
  }

  private suspend fun ticketActivationPreparationStillCurrent(
    prepared: TicketActivationDispatchPreparation,
    generation: Long,
    inputGuard: TicketActionTouchGuard,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit
  ): Boolean {
    if (!registrationVisualPreparationIsCurrent(prepared, onFailure)) return false
    if (!ticketActivationInputFenceStillCurrent(
        generation = generation,
        actionMutationGeneration = prepared.actionMutationGeneration,
        captureStreamEpoch = prepared.captureStreamEpoch,
        captureRestartCount = prepared.captureRestartCount,
        inputFence = prepared.inputFence,
        inputGuard = inputGuard,
        onFailure = onFailure
      )
    ) return false
    val failure = when {
      ticketActionV3Generation != generation -> TicketRegistrationEvidenceFailure.ACTION_GENERATION_CHANGED
      ticketActionV3MutationGeneration != prepared.actionMutationGeneration -> TicketRegistrationEvidenceFailure.MUTATION_GENERATION_CHANGED
      streamEpoch != prepared.captureStreamEpoch -> TicketRegistrationEvidenceFailure.STREAM_EPOCH_CHANGED
      userDisplayCaptureEngine.snapshot().restartCount != prepared.captureRestartCount -> TicketRegistrationEvidenceFailure.CAPTURE_SOURCE_CHANGED
      else -> null
    }
    if (failure != null) { onFailure(failure); return false }
    return registrationVisualPreparationIsCurrent(prepared, onFailure)
  }

  private suspend fun ticketActivationInputFenceStillCurrent(
    generation: Long,
    actionMutationGeneration: Long,
    captureStreamEpoch: Long,
    captureRestartCount: Long,
    inputFence: PhoneAutomationTicketInputFence,
    inputGuard: TicketActionTouchGuard,
    onFailure: (TicketRegistrationEvidenceFailure) -> Unit
  ): Boolean {
    fun cheapFenceCurrent(): Boolean {
      val failure = when {
        ticketActionV3Generation != generation -> TicketRegistrationEvidenceFailure.ACTION_GENERATION_CHANGED
        ticketActionV3MutationGeneration != actionMutationGeneration -> TicketRegistrationEvidenceFailure.MUTATION_GENERATION_CHANGED
        captureStreamEpoch <= 0L || streamEpoch != captureStreamEpoch -> TicketRegistrationEvidenceFailure.STREAM_EPOCH_CHANGED
        userDisplayCaptureEngine.snapshot().restartCount != captureRestartCount -> TicketRegistrationEvidenceFailure.CAPTURE_SOURCE_CHANGED
        else -> null
      }
      failure?.let(onFailure)
      return failure == null
    }
    if (!cheapFenceCurrent()) return false
    if (!inputGuard.allowsInput()) {
      onFailure(TicketRegistrationEvidenceFailure.PANEL_LEASE_CHANGED)
      return false
    }
    if (!PhoneAutomationServiceBridge.ticketInputFenceIsCurrent(inputFence)) {
      onFailure(TicketRegistrationEvidenceFailure.FOCUSED_INPUT_CHANGED)
      return false
    }
    return cheapFenceCurrent()
  }

  private suspend fun awaitStableTicketVisualActionObservation(
    reason: String,
    timeoutMillis: Long,
    convergenceExtensionMillis: Long = 0L,
    allowUnknown: Boolean = false,
    currentOnly: Boolean = false,
    useLiveRegistrationEvidence: Boolean = false,
    captureRecoveryBudget: TicketVisualCaptureRecoveryBudget? = null,
    navigationProof: Boolean = false,
    proofStage: TicketActionTiming.ProofStage? = null,
    minimumUnactivatedPairSpanMillis: Long = 0L,
    minimumPairSpanMillis: Long = 0L,
    publishDiagnostics: Boolean = true,
    actionTiming: TicketActionTiming? = ticketActionTiming,
    onFullCaptureRequested: (Int) -> Unit = {},
    onAcceptedPair: ((TicketVisualActionObservation, TicketVisualActionObservation) -> Unit)? = null,
    acceptStable: (TicketVisualActionObservation) -> Boolean = { true }
  ): TicketVisualActionObservation? {
    val startedAtMillis = SystemClock.elapsedRealtime()
    if (publishDiagnostics) lastTicketProbeDiagnostics = null
    var latestProbeDiagnostics = emptyMap<String, String>()
    val baselineStreamEpoch = streamEpoch
    val baselineRestartCount = userDisplayCaptureEngine.snapshot().restartCount
    val boundedConvergenceExtensionMillis = convergenceExtensionMillis.coerceAtLeast(0L)
    val deadline = TicketVisualObservationDeadline(startedAtMillis, timeoutMillis,
      boundedConvergenceExtensionMillis, TICKET_ACTION_V3_CAPTURE_RECOVERY_TIMEOUT_MILLIS)
    var completedProbeSeen = false
    var requestedProbes = 0
    var receivedProbes = 0
    var typedProbes = 0
    var unknownProbes = 0
    var sourceChanged = false
    fun failedObservation(): TicketVisualActionObservation? {
      val category = when {
        sourceChanged -> "source_changed"
        requestedProbes == 0 -> "probe_not_dispatched"
        receivedProbes == 0 -> "probe_reply_missing"
        typedProbes == 0 -> "probe_invalid"
        typedProbes == unknownProbes -> "screen_unknown"
        else -> "capture_disagreed"
      }
      if (publishDiagnostics) recordTicketEvent("recovery_visual_$category", "proof_failure=$category requested_probes=$requestedProbes " +
        "received_probes=$receivedProbes typed_probes=$typedProbes unknown_probes=$unknownProbes " +
        "elapsed_ms=${SystemClock.elapsedRealtime() - startedAtMillis} " +
        latestProbeDiagnostics.entries.joinToString(" ") { "${it.key}=${it.value}" })
      return null
    }
    val consensus = TicketVisualObservationConsensus()
    val probes = TicketVisualProbeSequence(SystemClock::elapsedRealtime, baselineStreamEpoch to baselineRestartCount) {
      streamEpoch to userDisplayCaptureEngine.snapshot().restartCount
    }
    var firstObserved: TicketVisualActionObservation? = null
    while (true) {
      val nowMillis = SystemClock.elapsedRealtime()
      if (nowMillis >= deadline.until) {
        val health = userDisplayCaptureEngine.snapshot()
        var recovering = false
        val extended = deadline.extend {
          (captureRecoveryBudget?.consumeIfCaptureWasInterrupted(
            baselineStreamEpoch, streamEpoch, baselineRestartCount, health.restartCount, completedProbeSeen
          ) == true).also { recovering = it }
        }
        if (!extended || deadline.until <= nowMillis) return failedObservation()
        if (probes.resetIfSourceChanged()) {
          sourceChanged = true
          consensus.reset()
        }
        if (recovering) {
          // Restore only the proof source; the journaled physical mutation is never repeated.
          ensureDisplayCaptureIfPossible()
          userDisplayCaptureEngine.requestImmediateRefresh("ticket_action_v3_capture_recovery")
        }
        continue
      }
      if (probes.resetIfSourceChanged()) {
        sourceChanged = true
        consensus.reset()
      }
      if (useLiveRegistrationEvidence && currentOnly) {
        // Startup may already have published the first current ticket picture. Reuse the
        // same guarded pair as registration instead of keeping its mutation lane for two
        // additional captures. Other screen states retain the requested-probe path.
        phoneControlState.registrationEvidence(
          phoneControlState.updates.value.contextRevision,
          registrationEvidenceFence(), SystemClock.elapsedRealtime()
        )?.let { return it.second }
      }
      val request = if (navigationProof && !currentOnly) probes.next(
        single = { userDisplayCaptureEngine.requestTicketNavigationVisualProbe(reason)?.also { onFullCaptureRequested(1) } },
        pair = { userDisplayCaptureEngine.requestTicketNavigationVisualProbePair(reason)?.also { onFullCaptureRequested(2) } }
      ) else SystemClock.elapsedRealtime().let { started ->
        (if (currentOnly) userDisplayCaptureEngine.requestTicketCurrentVisualProbe(reason)
          else userDisplayCaptureEngine.requestTicketActionVisualProbe(reason))?.let { it to started }
      }
      val probeId = request?.first
      val started = request?.second ?: SystemClock.elapsedRealtime()
      if (probeId == null) {
        delay(TICKET_ACTION_V3_PROBE_GAP_MILLIS)
        continue
      }
      requestedProbes++
      val remainingMillis = (deadline.until - SystemClock.elapsedRealtime()).coerceAtLeast(1L)
      val probe = userDisplayCaptureEngine.awaitControlCodeVisualProbeAfter(
        started,
        probeId,
        minOf(TICKET_ACTION_V3_PROBE_WAIT_MILLIS, remainingMillis)
      )
      if (!probes.isCurrent()) {
        sourceChanged = true
        // Never combine evidence across a restarted capture source, even when both pictures look
        // alike. The next two probes must agree inside the replacement source generation.
        consensus.reset()
        probes.resetIfSourceChanged()
        delay(TICKET_ACTION_V3_PROBE_GAP_MILLIS)
        continue
      }
      if (probe != null) {
        completedProbeSeen = true
        receivedProbes++
        latestProbeDiagnostics = probe.probeDiagnostics
      }
      // The exact probe id guarantees that this capture starts after the request. Use that request
      // boundary to reject an older capture; actual picture age uses the helper's capture start.
      val current = probe?.ticketActionObservation?.copy(atMillis = started)
      if (current != null && current.probeId == probeId) {
        if (firstObserved == null) firstObserved = current
        typedProbes++
        if (current.state == TicketVisualPhoneState.UNKNOWN) unknownProbes++
        consensus.offer(current, allowUnknown, acceptStable,
          minimumPairSpanMillis = maxOf(minimumPairSpanMillis,
            minimumUnactivatedPairSpanMillis.takeIf {
              current.state == TicketVisualPhoneState.UNACTIVATED_DETAIL
            } ?: 0L))?.let {
          if (publishDiagnostics) lastTicketProbeDiagnostics = it.captureStartUs to latestProbeDiagnostics
          if (publishDiagnostics) recordAcceptedTicketVisualProof(it, consensus.acceptedPairStartUs ?: 0L, latestProbeDiagnostics,
            "requested", "requested_probes=$requestedProbes")
          onAcceptedPair?.let { callback -> consensus.acceptedPair(it)?.let { (first, second) -> callback(first, second) } }
          val stage = proofStage ?: if (navigationProof) when (it.state) {
            TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
            TicketVisualPhoneState.TICKETS_TIME_EMPTY -> TicketActionTiming.ProofStage.LIST
            TicketVisualPhoneState.UNACTIVATED_DETAIL, TicketVisualPhoneState.ACTIVATED_DETAIL -> TicketActionTiming.ProofStage.DETAIL
            else -> null
          } else null
          if (stage != null) consensus.acceptedPairStartUs?.let { firstCapture ->
            actionTiming?.proof(stage, startedAtMillis, firstCapture, it.captureStartUs, it.captureCompleteUs,
              requestedProbes, firstObserved, it, probes.pendingProbeId)
          }
          if (it.detailValidityDay != null) {
            phoneControlState.recordFullObservation(it, registrationEvidenceFence())
            viewingValidityBaseline = it
          }
          return it
        }
        val now = SystemClock.elapsedRealtime()
        if (current.state != TicketVisualPhoneState.UNKNOWN && current.captureGeneration > 0L &&
          ticketVisualObservationIsFreshForDispatch(current, now, ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS)) {
          if (probes.pendingProbeId == null) delay(minOf(consensus.nextCaptureDelayMillis(now), (deadline.until - now).coerceAtLeast(0L)))
          continue
        }
      }
      delay(TICKET_ACTION_V3_PROBE_GAP_MILLIS)
    }
  }


  private suspend fun clearTicketActionNotices(
    observation: TicketVisualActionObservation,
    actionId: String,
    lease: TicketActionTouchGuard
  ): TicketVisualActionObservation? {
    if (!ticketSelfRecoveryAvailable(actionId)) return null
    val saved = loadTicketSelfRecovery()
    if (saved.attention || saved.pending != null ||
      (!saved.completed && saved.ownerId.isNotBlank() && saved.ownerId != actionId)) return null
    val episode = if (saved.completed) TicketSelfRecoveryState(ownerId = actionId, original = saved.original)
      else saved.copy(ownerId = actionId)
    val result = runTicketSelfRecovery(observation, episode, lease, actionId, dismissOnly = true)
    return result?.observation?.takeIf { result.ok }
  }

  private fun loadTicketSelfRecovery(): TicketSelfRecoveryState {
    selfRecoveryState?.let { return it }
    val saved = getSharedPreferences("ticket_self_recovery", Context.MODE_PRIVATE).getString("episode", null)
    return (if (saved == null) TicketSelfRecoveryState() else runCatching {
      json.decodeFromString<TicketSelfRecoveryState>(saved)
    }.getOrElse {
      TicketSelfRecoveryState(attention = true, reason = "ticket_action_recovery_journal_unproved")
    }).also { selfRecoveryState = it }
  }

  private fun persistTicketSelfRecovery(proposed: TicketSelfRecoveryState): Boolean {
    if (currentTicketAdoptionSaveUnproved) return false
    val preferences = getSharedPreferences("ticket_self_recovery", Context.MODE_PRIVATE)
    val prior = loadTicketSelfRecovery()
    val value = ticketSelfRecoveryStateForWrite(prior, proposed)
    val encoded = json.encodeToString(value)
    if (prior.pending?.step == TicketSelfRecoveryStep.NAVIGATION &&
      value.copy(attention = prior.attention, reason = prior.reason) == prior) return true
    val superseded = if (value.completed && value.reason == "ticket_action_current_adopted" &&
      prior.pending?.step == TicketSelfRecoveryStep.NAVIGATION) {
      TicketSupersededRecovery("valid-current-${java.util.UUID.randomUUID()}", episode = prior)
    } else null
    val archiveKey = superseded?.let { "superseded_episode:${it.runId}" }
    val archive = superseded?.let {
      val old = runCatching {
        val raw = requireNotNull(preferences.getString("episode", null))
        require(json.decodeFromString<TicketSelfRecoveryState>(raw) == prior)
        json.parseToJsonElement(raw)
      }.getOrNull()
      if (old == null) {
        currentTicketAdoptionSaveUnproved = true
        return false
      }
      val fields = json.parseToJsonElement(json.encodeToString(it)).jsonObject
      json.encodeToString(JsonObject(fields + ("episode" to old)))
    }
    val editor = preferences.edit().putString("episode", encoded)
    if (archiveKey != null) editor.putString(archiveKey, archive)
    if (!editor.commit() || preferences.getString("episode", null) != encoded ||
      archiveKey != null && preferences.getString(archiveKey, null) != archive) {
      if (archiveKey != null) currentTicketAdoptionSaveUnproved = true
      return false
    }
    selfRecoveryState = value
    return true
  }

  private fun requestCurrentTicketAdoption(runId: String) {
    if (!runId.matches(Regex("[A-Za-z0-9._:-]{1,96}"))) return
    serviceScope.launch {
      if (currentTicketAdoptionSaveUnproved) return@launch
      // SharedPreferences exposes an in-memory commit before disk completion. Duplicates
      // observe this owner's published receipt, never that in-progress map.
      if (activeCurrentTicketAdoptionRunId == runId) return@launch
      val preferences = getSharedPreferences("ticket_self_recovery", Context.MODE_PRIVATE)
      val receiptKey = "adoption_receipt:$runId"
      fun existingReceipt(): TicketCurrentAdoptionReceipt? = preferences.getString(receiptKey, null)?.let {
        val receipt = runCatching { json.decodeFromString<TicketCurrentAdoptionReceipt>(it) }.getOrNull()
        when {
          receipt == null || receipt.runId != runId || receipt.status !in setOf("running", "succeeded", "failed") ->
            TicketCurrentAdoptionReceipt(runId, "unproved", "ticket_adoption_receipt_unproved")
          receipt.status == "running" && activeCurrentTicketAdoptionRunId != runId ->
            TicketCurrentAdoptionReceipt(runId, "unproved", "ticket_adoption_interrupted")
          else -> receipt
        }
      }
      fun saveReceipt(receipt: TicketCurrentAdoptionReceipt): Boolean {
        val encoded = json.encodeToString(receipt)
        currentTicketAdoptionReceipt = receipt
        return preferences.edit().putString(receiptKey, encoded)
          .putString("adoption_latest_receipt", encoded).commit() && preferences.getString(receiptKey, null) == encoded
      }
      val handled = controlCodePhoneMutationLane.tryWithOwnership(ControlCodePhoneMutationLane.Owner.ADOPTION) {
        if (currentTicketAdoptionSaveUnproved) return@tryWithOwnership true
        existingReceipt()?.let { currentTicketAdoptionReceipt = it; return@tryWithOwnership true }
        activeCurrentTicketAdoptionRunId = runId
        if (!saveReceipt(TicketCurrentAdoptionReceipt(runId, "running", "ticket_adoption_started"))) {
          currentTicketAdoptionReceipt = TicketCurrentAdoptionReceipt(runId, "failed", "ticket_adoption_save_failed")
          activeCurrentTicketAdoptionRunId = ""
          return@tryWithOwnership true
        }
        val saved = loadTicketSelfRecovery()
        if (!ticketCurrentAdoptionEligible(saved) || !ticketSelfRecoveryAvailable()) {
          saveReceipt(TicketCurrentAdoptionReceipt(runId, "failed", "ticket_adoption_ineligible"))
          activeCurrentTicketAdoptionRunId = ""
          return@tryWithOwnership true
        }
        val epoch = streamEpoch
        val generation = userDisplayCaptureEngine.currentCaptureGeneration
        var inputFence: PhoneAutomationTicketInputFence? = null
        val guard = newTouchGuard()
        fun sourceCurrent(observation: TicketVisualActionObservation): Boolean =
          ticketSelfRecoveryAvailable("ticket_adopt_current") && !ticketVisualActionJobOwnershipActive &&
            loadTicketVisualActionJournal().actionId.isBlank() && loadTicketSelfRecovery() == saved &&
            epoch > 0L && generation > 0L && streamEpoch == epoch && observation.captureGeneration == generation &&
            userDisplayCaptureEngine.currentCaptureGeneration == generation &&
            ticketVisualObservationIsFreshForDispatch(observation, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS) &&
            guard.allowsInput()
        suspend fun current(observation: TicketVisualActionObservation): Boolean =
          sourceCurrent(observation) && inputFence?.let { PhoneAutomationServiceBridge.ticketInputFenceIsCurrent(it) } == true &&
            sourceCurrent(observation)
        ticketVisualActionCaptureLeaseActive = true
        activeInput = guard
        var committed = false
        var atomicSaveAttempted = false
        var failure = "ticket_adoption_timeout"
        try {
          withTimeoutOrNull(30_000L) {
            failure = "ticket_adoption_authority_changed"
            if (!guard.allowsInput()) return@withTimeoutOrNull
            inputFence = PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE)
            failure = "ticket_adoption_observation_missing"
            val first = awaitStableTicketVisualActionObservation("ticket_adopt_current_first", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS)
              ?: return@withTimeoutOrNull
            failure = "ticket_adoption_authority_changed"
            if (!current(first)) return@withTimeoutOrNull
            failure = "ticket_adoption_pair_unproved"
            val next = awaitStableTicketVisualActionObservation("ticket_adopt_current_next", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS)
              ?: return@withTimeoutOrNull
            val transition = ticketCurrentAdoptionTransition(runId, saved, first, next) ?: return@withTimeoutOrNull
            val baseline = json.encodeToString(transition.baseline)
            val superseded = json.encodeToString(transition.superseded)
            val receipt = json.encodeToString(transition.receipt)
            val supersededKey = "superseded_episode:$runId"
            failure = "ticket_adoption_authority_changed"
            if (!current(first) || !current(next) || !sourceCurrent(first) || !sourceCurrent(next)) return@withTimeoutOrNull
            failure = "ticket_adoption_save_unproved"
            atomicSaveAttempted = true
            if (!preferences.edit().putString("episode", baseline)
                .putString(supersededKey, superseded).putString(receiptKey, receipt)
                .putString("adoption_latest_receipt", receipt).commit() ||
              preferences.getString("episode", null) != baseline ||
              preferences.getString(supersededKey, null) != superseded ||
              preferences.getString(receiptKey, null) != receipt ||
              preferences.getString("adoption_latest_receipt", null) != receipt) return@withTimeoutOrNull
            selfRecoveryState = transition.baseline
            selfRecoveryRemembered = transition.baseline.original
            selfRecoveryObservationGate.settled(selfRecoveryGateKey(next.state, next.currentAnchor, next.detailCardAnchor, next.detailValidityCurrent, next.detailValidityDay))
            currentTicketAdoptionReceipt = transition.receipt
            committed = true
            viviStateMemory.record(next.toRecoveryState(), null, "operator_current_adoption", "ticket_current_adopted")
            updateTicketSessionState(TICKET_SESSION_LIVE, "ticket_action_current_adopted")
          }
        } catch (cancelled: CancellationException) {
          failure = "ticket_adoption_interrupted"
          throw cancelled
        } catch (_: Throwable) {
          failure = "ticket_adoption_failed"
        } finally {
          withContext(NonCancellable) {
            guard.finish()
            activeInput = null
            ticketVisualActionCaptureLeaseActive = false
            activeCurrentTicketAdoptionRunId = ""
            if (!committed) {
              // commit() can update SharedPreferences memory before a disk failure. A second
              // receipt-only write could flush an unproved new baseline; retain the old cache.
              if (atomicSaveAttempted) {
                currentTicketAdoptionSaveUnproved = true
                currentTicketAdoptionReceipt = TicketCurrentAdoptionReceipt(runId, "unproved", "ticket_adoption_save_unproved")
                failure = "ticket_adoption_save_unproved"
              } else saveReceipt(TicketCurrentAdoptionReceipt(runId, "failed", failure))
              updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, failure)
            }
          }
        }
        if (committed) publicRenewalSelection.clearSelection()
        true
      }
      if (handled == null && activeCurrentTicketAdoptionRunId != runId && !currentTicketAdoptionSaveUnproved)
        currentTicketAdoptionReceipt = TicketCurrentAdoptionReceipt(runId, "failed", "ticket_adoption_busy")
    }
  }

  private fun ticketSelfRecoveryAvailable(actionId: String = "", background: Boolean = false,
    permitsCheckpoint: (StoredTicketActivationCheckpoint) -> Boolean = { false }): Boolean {
    if (currentTicketAdoptionSaveUnproved || (if (background) streamActive else !streamActive) || serviceLifecycleStopping || ticketColdRestartBlocked ||
      viviReauthCaptureLeaseActive || viviReauthState.snapshot.status == "running" ||
      ticketSpacetimeControlCodeRequestActive() || controlCodeRequestActive() || controlCodeModeActive ||
      SystemClock.elapsedRealtime() < controlCodeTransitionGraceUntilMillis || ticketSessionState == TICKET_SESSION_CONTROL_EXIT ||
      controlCodeSignatureCleanupRequired || activeControlCodeKeyboardClamp != null ||
      ticketActivationCheckpointStore.load()?.let(permitsCheckpoint) == false) return false
    if (actionId.isBlank() && (ticketVisualActionJobOwnershipActive || ticketVisualActionCaptureLeaseActive ||
        activeInput != null || loadTicketVisualActionJournal().actionId.isNotBlank())) return false
    val reauth = viviReauthState.journal
    if (reauth.requestId.isNotBlank() && reauth.phase != "terminal") return false
    val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    return touch.available && !touch.active
  }

  private fun ticketSelfRecoveryExternalOwnersClear(saved: TicketSelfRecoveryState): Boolean =
    loadTicketSelfRecovery() == saved && !ticketVisualActionJobOwnershipActive &&
      loadTicketVisualActionJournal().actionId.isBlank() && ticketActivationCheckpointStore.load() == null &&
      !ticketSpacetimeControlCodeRequestActive() && !controlCodeRequestActive() && !controlCodeModeActive &&
      !controlCodeSignatureCleanupRequired && activeControlCodeKeyboardClamp == null &&
      !viviReauthCaptureLeaseActive && viviReauthState.snapshot.status != "running" &&
      viviReauthState.journal.let { it.requestId.isBlank() || it.phase == "terminal" }

  private fun scheduleTicketSelfRecovery(observation: TicketVisualActionObservation) {
    // Passive captures only wake this owner; requested, agreeing probes authorize input.
    if (!streamActive || serviceLifecycleStopping ||
      ticketVisualActionJobOwnershipActive || viviReauthCaptureLeaseActive ||
      activeInput != null || ticketSpacetimeControlCodeRequestActive() ||
      controlCodeSignatureCleanupRequired || selfRecoveryScheduled.get()) return
    val now = SystemClock.elapsedRealtime()
    val captured = observation.captureStartUs / 1_000L
    val prior = selfRecoveryPriorObservation
    selfRecoveryPriorObservation = observation
    if (captured <= 0L || now - captured !in 0L until TICKET_CONTROL_OBSERVATION_TTL_MILLIS ||
      prior == null || observation.captureStartUs <= prior.captureStartUs ||
      now - prior.captureStartUs / 1_000L !in 0L until TICKET_CONTROL_OBSERVATION_TTL_MILLIS ||
      observation.captureGeneration != prior.captureGeneration || !ticketVisualObservationsAgree(prior, observation)) return
    ticketSelfRecoveryIdentity(observation)?.let { identity ->
      val remembered = selfRecoveryRemembered
      selfRecoveryRemembered = if (remembered?.activatedEarlier == true || remembered?.detailAnchor == identity.detailAnchor &&
        remembered.state == identity.state && identity.cardAnchor.isBlank()) remembered else identity
    }
    val key = selfRecoveryGateKey(observation.state, observation.currentAnchor,
      observation.detailCardAnchor, observation.detailValidityCurrent, observation.detailValidityDay)
    if (!selfRecoveryScheduled.compareAndSet(false, true)) return
    serviceScope.launch {
      try {
        val cachedRecovery = loadTicketSelfRecovery()
        val cachedFence = registrationEvidenceFence()
        val cachedTouch = ticketActivationPhysicalTouchFence(PhoneAutomationServiceBridge.currentPhysicalTouchState())
        val cachedRestart = userDisplayCaptureEngine.snapshot().restartCount
        val unusedBinding = if (observation.state == TicketVisualPhoneState.UNACTIVATED_DETAIL &&
          ticketSessionState != TICKET_SESSION_NEEDS_ATTENTION && viewerPreparationEligible() &&
          phoneControlState.healthyRecoverySnapshot(cachedFence, SystemClock.elapsedRealtime(), cachedRecovery) == null)
          currentRegistrationCandidateBinding(forViewerVerification = true) else null
        val unusedPreparation = unusedBinding?.let { binding ->
          registrationPreparations.joinHealthyUnused(cachedRecovery, binding, TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
            eligible = { viewerPreparationEligible() && ticketSelfRecoveryAvailable() &&
              ticketSelfRecoveryExternalOwnersClear(cachedRecovery) && registrationCandidateBindingIsCurrent(binding) },
            provenUnhealthy = { phoneControlState.unhealthyUnusedRecoverySnapshot(binding, SystemClock.elapsedRealtime()) != null }
          ) { buildRegistrationCandidate(binding) }
        }
        if (unusedPreparation == TicketHealthyUnusedPreparation.DEFER) return@launch
        if (ticketSessionState != TICKET_SESSION_NEEDS_ATTENTION && cachedTouch != null &&
          phoneControlState.healthyRecoverySnapshot(cachedFence, SystemClock.elapsedRealtime(), cachedRecovery) != null) {
          val healthy = sessionMutex.withLock {
            synchronized(ticketActionV3Lock) {
              val fresh = phoneControlState.healthyRecoverySnapshot(cachedFence, SystemClock.elapsedRealtime(), cachedRecovery)
              val identity = fresh?.let(::ticketSelfRecoveryIdentity)
              if (identity == null || !ticketSelfRecoveryAvailable() || loadTicketSelfRecovery() != cachedRecovery ||
                registrationEvidenceFence() != cachedFence || userDisplayCaptureEngine.snapshot().restartCount != cachedRestart ||
                !ticketActivationPhysicalTouchFenceIsCurrent(cachedTouch, PhoneAutomationServiceBridge.currentPhysicalTouchState())) false
              else {
                val selected = cachedRecovery.original?.takeIf { it.activatedEarlier } ?: identity
                val saved = persistTicketSelfRecovery(TicketSelfRecoveryState(original = selected, completed = true))
                if (saved && registrationEvidenceFence() == cachedFence &&
                  userDisplayCaptureEngine.snapshot().restartCount == cachedRestart &&
                  ticketActivationPhysicalTouchFenceIsCurrent(cachedTouch, PhoneAutomationServiceBridge.currentPhysicalTouchState())) {
                  selfRecoveryRemembered = selected
                  selfRecoveryObservationGate.settled(key)
                  true
                } else false
              }
            }
          }
          if (healthy) return@launch
        }
        if (unusedPreparation == TicketHealthyUnusedPreparation.READY) return@launch
        controlCodePhoneMutationLane.tryWithOwnership(ControlCodePhoneMutationLane.Owner.RECOVERY) {
          if (!ticketSelfRecoveryAvailable()) return@tryWithOwnership
          if (!selfRecoveryObservationGate.admit(key, SystemClock.elapsedRealtime(),
              reconcileSettled = ticketSessionState == TICKET_SESSION_NEEDS_ATTENTION)) return@tryWithOwnership
          val fresh = awaitStableTicketVisualActionObservation(
            "ticket_self_recovery_observe", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS, allowUnknown = true
          ) ?: run {
            updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, "ticket_action_visual_unproved")
            return@tryWithOwnership
          }
          if (!ticketSelfRecoveryAvailable()) {
            selfRecoveryObservationGate.invalidate()
            return@tryWithOwnership
          }
          viviStateMemory.record(fresh.toRecoveryState(), null, "display_visual_recovery", "fresh_observation")
          val saved = loadTicketSelfRecovery()
          if (!ticketSelfRecoveryMayLeaveParkedList(saved, fresh)) return@tryWithOwnership
          val identity = ticketSelfRecoveryIdentity(fresh)
          if (!ticketSelfRecoveryCurrentReady(fresh) && !saved.completed && saved.ownerId.isNotBlank() &&
            saved.pending == null && saved.parkedListViewport == null && !ticketSelfRecoveryCanRearm(saved)) {
            val failed = if (saved.attention) saved else saved.copy(attention = true, reason = "ticket_action_recovery_owner_failed")
            persistTicketSelfRecovery(failed)
            updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, failed.reason)
            return@tryWithOwnership
          }
          if (ticketSessionState != TICKET_SESSION_NEEDS_ATTENTION &&
            ticketSelfRecoveryCurrentReady(fresh) && identity != null && saved.permitsPassiveDetail(fresh) &&
            !ticketSelfRecoveryInputUncertain(saved) && !saved.attention &&
            (saved.completed || saved == TicketSelfRecoveryState())) {
            val selected = saved.original?.takeIf { it.activatedEarlier } ?: identity
            if (persistTicketSelfRecovery(TicketSelfRecoveryState(original = selected, completed = true))) {
              selfRecoveryRemembered = selected
              selfRecoveryObservationGate.settled(key, selfRecoveryGateKey(fresh.state, fresh.currentAnchor, fresh.detailCardAnchor, fresh.detailValidityCurrent, fresh.detailValidityDay))
            }
            return@tryWithOwnership
          }
          if (!ticketSelfRecoveryCurrentReady(fresh) && saved.attention && saved.pending == null &&
            saved.parkedListViewport == null && !ticketSelfRecoveryCanRearm(saved)) {
            updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, saved.reason)
            return@tryWithOwnership
          }
          val admitted = sessionMutex.withLock {
            if (!ticketSelfRecoveryAvailable()) false else {
              ticketVisualActionCaptureLeaseActive = true
              true
            }
          }
          if (!admitted) return@tryWithOwnership
          val lease = newTouchGuard()
          activeInput = lease
          var result: TicketSelfRecoveryResult? = null
          try {
            if (lease.allowsInput()) {
              val episode = prepareTicketSelfRecoveryEpisode(saved, selfRecoveryRemembered,
                canRearm = { ticketSelfRecoveryExternalOwnersClear(saved) && lease.allowsInput() }) ?: return@tryWithOwnership
              val prepared = awaitStableTicketVisualActionObservation(
                "ticket_self_recovery_prepared", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS, allowUnknown = true
              )?.takeIf { it.captureGeneration == fresh.captureGeneration }
              result = if (prepared != null) runTicketSelfRecovery(prepared, episode, lease) else {
                val failed = episode.copy(attention = true, reason = "ticket_action_visual_unproved")
                persistTicketSelfRecovery(failed)
                TicketSelfRecoveryResult(failed.reason, fresh, failed, false)
              }
            }
          } finally {
            withContext(NonCancellable) {
              val touchClear = lease.finish()
              activeInput = null
              sessionMutex.withLock { ticketVisualActionCaptureLeaseActive = false }
              releaseTicketSelfRecoveryControl(touchClear)
              if (!touchClear) {
                val failed = loadTicketSelfRecovery().copy(attention = true, completed = false,
                  reason = "ticket_action_recovery_finalization_unproved")
                persistTicketSelfRecovery(failed)
                updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, failed.reason)
                result = null
              }
            }
          }
          result?.let {
            if (it.state.original == null && it.state.activatedPreferenceReleased) selfRecoveryRemembered = null
            if (it.ok) {
              val restored = it.observation
              selfRecoveryRemembered = it.state.original
              if (!persistTicketSelfRecovery(TicketSelfRecoveryState(original = selfRecoveryRemembered, completed = true))) {
                updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, "ticket_action_recovery_journal_unproved")
                return@let
              }
              // A successful episode navigated: the restored detail is a genuinely new
              // screen, so only it parks. The original trigger key describes the screen
              // the phone left (e.g. ViVi Home) and a later real return to it must
              // re-admit recovery.
              selfRecoveryObservationGate.settled(selfRecoveryGateKey(restored.state, restored.currentAnchor, restored.detailCardAnchor, restored.detailValidityCurrent, restored.detailValidityDay))
              viviStateMemory.record(restored.toRecoveryState(), null, "display_visual_recovery", "ticket_restored")
              requestKeyFrame("ticket_self_recovered")
            }
            if (it.state.completed && it.reason == "ticket_action_selected_anchor_unproved" && !it.ok) {
              // Safely finalized, effect-free mismatch: park it for unchanged evidence
              // instead of re-admitting the same observation in a loop. Both the
              // passive/current-only trigger key and the full-proof key park together,
              // because passive and full observations populate different fields.
              // Materially changed evidence re-admits on its own; pending input,
              // failed finalization and attention keep their paths.
              selfRecoveryObservationGate.settled(key, selfRecoveryGateKey(it.observation.state, it.observation.currentAnchor,
                it.observation.detailCardAnchor, it.observation.detailValidityCurrent, it.observation.detailValidityDay))
            }
            updateTicketSessionState(if (it.ok || it.state.completed && it.reason == "ticket_action_selected_anchor_unproved" ||
                it.state.parkedListViewport != null && !it.state.attention &&
                !ticketSelfRecoveryInputUncertain(it.state))
              TICKET_SESSION_LIVE else TICKET_SESSION_NEEDS_ATTENTION, it.reason)
            recordTicketEvent("recovery_${it.reason}")
          }
        }
      } catch (cancelled: CancellationException) {
        throw cancelled
      } catch (_: Throwable) {
        val failed = loadTicketSelfRecovery().copy(attention = true, completed = false,
          reason = "ticket_action_recovery_failed")
        persistTicketSelfRecovery(failed)
        updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, failed.reason)
      } finally {
        selfRecoveryScheduled.set(false)
      }
    }
  }

  private fun releaseTicketSelfRecoveryControl(cleanupSafe: Boolean) {
    val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    phoneControlState.releaseRecoveryOwner(cleanupSafe,
      otherOwnerBusy = serviceLifecycleStopping ||
        ticketProofStreamAutomationOwnershipActive() || activeInput != null ||
        controlCodeSignatureCleanupRequired || activeControlCodeKeyboardClamp != null ||
        touch.active || !touch.available,
      recoveryPending = ticketExternalPhoneInputUncertain(loadTicketSelfRecovery(), loadTicketVisualActionJournal()),
      capturedThroughUs = SystemClock.elapsedRealtime() * 1_000L)
    if (cleanupSafe && streamActive) userDisplayCaptureEngine.requestImmediateRefresh("ticket_recovery_owner_released")
  }

  private suspend fun runTicketSelfRecovery(
    initial: TicketVisualActionObservation,
    episode: TicketSelfRecoveryState,
    lease: TicketActionTouchGuard,
    actionId: String = "",
    dismissOnly: Boolean = false
  ): TicketSelfRecoveryResult? {
    val epoch = streamEpoch
    val generation = userDisplayCaptureEngine.currentCaptureGeneration
    val physicalTouch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    var inputFence: PhoneAutomationTicketInputFence? = null
    suspend fun currentAuthority(before: TicketVisualActionObservation): Boolean {
      val fence = inputFence ?: return false
      val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
      return ticketSelfRecoveryAvailable(actionId.ifBlank { "ticket_self_recovery" }) &&
        touch.touchBeginCount == physicalTouch.touchBeginCount &&
        (actionId.isNotBlank() || !ticketVisualActionJobOwnershipActive) &&
        streamEpoch == epoch && before.captureGeneration == generation &&
        userDisplayCaptureEngine.currentCaptureGeneration == generation &&
        PhoneAutomationServiceBridge.ticketInputFenceIsCurrent(fence)
    }
    suspend fun current(before: TicketVisualActionObservation): Boolean =
      currentAuthority(before) && ticketVisualObservationIsFreshForDispatch(before, SystemClock.elapsedRealtime(),
        TICKET_CONTROL_OBSERVATION_TTL_MILLIS)
    phoneControlState.beginPictureOperation()
    updateTicketSessionState(TICKET_SESSION_SOFT_RECOVERY, "ticket_self_recovery")
    selfRecoveryExecuting = true
    val result = try { withTimeoutOrNull(60_000L) {
      recoverTicket(initial, episode,
        persist = { persistTicketSelfRecovery(it) },
        allowed = { before ->
          inputFence = PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE)
          // This lease is ours, so use the active-owner admission branch for viewing too.
          ticketSelfRecoveryAvailable(actionId.ifBlank { "ticket_self_recovery" }) &&
            (actionId.isNotBlank() || !ticketVisualActionJobOwnershipActive) &&
            current(before) && lease.allowsInput()
        },
        dispatch = { before, bounds ->
          if (!current(before) || !lease.allowsInput()) null else tapTicketVisualProbeBounds(bounds)
        },
        scroll = { before, bounds ->
          if (!current(before) || !lease.allowsInput()) null else scrollTicketVisualList(bounds)
        },
        restart = { before ->
          if (actionId.isNotBlank() || !current(before) || !lease.allowsInput() ||
            loadTicketVisualActionJournal().actionId.isNotBlank() ||
            packageManager.getLaunchIntentForPackage(TicketScreenConfig.VIVI_PACKAGE) == null) null else ticketResultAfterDispatch { started ->
            val stopped = runTicketInputCommand {
              started()
              inputDeviceExecutor.runScript(boundedNonTouchCommand(
                "am force-stop ${TicketScreenConfig.VIVI_PACKAGE} && ! pidof ${TicketScreenConfig.VIVI_PACKAGE} >/dev/null",
                10_000L.milliseconds), 10_000L.milliseconds)
            }
            if (!stopped.ok || !lease.allowsInput() || streamEpoch != epoch ||
              !ticketSelfRecoveryAvailable("ticket_self_recovery") || ticketVisualActionJobOwnershipActive ||
              userDisplayCaptureEngine.currentCaptureGeneration != generation) false
            else { launchVivi(); true }
          }
        },
        observe = {
          val recovery = loadTicketSelfRecovery()
          awaitTicketSelfRecoveryTransition(recovery,
            TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS + TICKET_ACTION_V3_FINAL_CONVERGENCE_MILLIS,
            SystemClock::elapsedRealtime,
            allowed = { ticketSelfRecoveryAvailable(actionId.ifBlank { "ticket_self_recovery" }) }) { remaining ->
            awaitStableTicketVisualActionObservation("ticket_self_recovery_transition",
              remaining.coerceAtMost(TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS), allowUnknown = true,
              navigationProof = recovery.pending?.listScroll == true)
          }
        },
        reconciliationAllowed = { first, next ->
          ticketSelfRecoveryReconciliationAllowed(first, next, 2001:db8::1urrentAuthority, 2001:db8::1urrent, lease::allowsInput)
        },
        dismissOnly = dismissOnly,
        finalize = { before ->
          if (actionId.isNotBlank()) before else finalizeTicketSelfRecoveryObservation(before,
            inputCurrent = lease::allowsInput,
            observeStable = { awaitStableTicketVisualActionObservation(
              "ticket_self_recovery_final_proof", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS) },
            current = 2001:db8::1urrent)
        }
      )
    } } finally { selfRecoveryExecuting = false }
    if (result == null) {
      val failed = loadTicketSelfRecovery().copy(attention = true, completed = false,
        reason = "ticket_action_recovery_timeout")
      persistTicketSelfRecovery(failed)
      updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, failed.reason)
    }
    return result
  }

  private fun TicketVisualActionObservation.toRecoveryState(): TicketViviRecoveryState = when (state) {
    TicketVisualPhoneState.ACTIVATED_DETAIL,
    TicketVisualPhoneState.UNACTIVATED_DETAIL -> TicketViviRecoveryState.TICKET_DETAIL
    TicketVisualPhoneState.TICKET_LIST -> TicketViviRecoveryState.TICKET_LIST_WITH_CARD
    TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
    TicketVisualPhoneState.TICKETS_TIME_EMPTY -> TicketViviRecoveryState.TICKET_LIST_EMPTY
    TicketVisualPhoneState.VIVI_HOME,
    TicketVisualPhoneState.VIVI_PROFILE,
    TicketVisualPhoneState.VIVI_OTHER_TAB -> TicketViviRecoveryState.OTHER_VIVI_TAB
    TicketVisualPhoneState.LOGIN_REQUIRED -> TicketViviRecoveryState.LOGIN_REQUIRED
    TicketVisualPhoneState.VIVI_NOTICE -> TicketViviRecoveryState.DISMISSIBLE_BLOCKER
    TicketVisualPhoneState.BLOCKED -> TicketViviRecoveryState.DISMISSIBLE_BLOCKER
    TicketVisualPhoneState.UNKNOWN -> TicketViviRecoveryState.UNKNOWN_VIVI
  }

  private suspend fun tapTicketVisualProbeBounds(bounds: TicketVisualProbeBounds,
    beforeDispatch: () -> Boolean = { true }): Boolean? {
    val mapped = ticketVisualProbeBoundsToDevice(bounds)
    if (mapped.width <= 0 || mapped.height <= 0) return null
    val tapX = (mapped.left + mapped.right) / 2
    val tapY = (mapped.top + mapped.bottom) / 2
    val result = runFastRecoveryInput("exec cmd input tap $tapX $tapY", beforeDispatch) ?: return null
    recordTicketEvent("recovery_navigation_input_result",
      "ok=${result.ok} exit_code=${result.exitCode} duration_ms=${result.durationMs} tap_x=$tapX tap_y=$tapY")
    return result.ok
  }

  private suspend fun scrollTicketVisualList(bounds: TicketVisualProbeBounds, towardTop: Boolean = false,
    beforeDispatch: () -> Boolean = { true }): Boolean? {
    val mapped = ticketVisualProbeBoundsToDevice(bounds)
    if (mapped.width <= 0 || mapped.height <= 0) return null
    val x = (mapped.left + mapped.right) / 2
    val startY = if (towardTop) mapped.top else mapped.bottom
    val endY = if (towardTop) mapped.bottom else mapped.top
    return runFastRecoveryInput("exec cmd input swipe $x $startY $x $endY 340", beforeDispatch)?.ok
  }

  private fun registrationGestureBounds(bounds: TicketVisualProbeBounds): TicketViviGraphicBounds? {
    val size = currentDisplaySize()
    return ticketVisualSliderGestureBounds(ticketVisualProbeBoundsToDevice(bounds, size), size.first, size.second)
  }

  /**
   * Recovery observation gate key. Card/validity evidence is part of the identity: an
   * unchanged observation stays parked, while newly readable card evidence produces a
   * different key and re-admits recovery instead of being suppressed by an earlier park.
   */
  private fun selfRecoveryGateKey(
    state: TicketVisualPhoneState, anchor: String, cardAnchor: String,
    validityCurrent: Boolean?, validityDay: Long?
  ): String = "${state.wireName}:$anchor:$cardAnchor:$validityCurrent:$validityDay:" +
    java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga"))

  private fun ticketVisualProbeBoundsToDevice(bounds: TicketVisualProbeBounds, size: Pair<Int, Int> = currentDisplaySize()): TicketViviGraphicBounds {
    val (displayWidth, displayHeight) = size
    return TicketCaptureGeometry.mapProbeBoundsToDevice(
      bounds = bounds,
      probeWidth = TICKET_ACTION_V3_SAMPLE_WIDTH,
      probeHeight = TICKET_ACTION_V3_SAMPLE_HEIGHT,
      sourceWidth = displayWidth,
      sourceHeight = displayHeight
    )
  }

  private fun updateTicketVisualActionPhase(request: TicketVisualActionRequest, phase: String) {
    synchronized(ticketActionV3Lock) {
      if (ticketActionV3Snapshot.actionId == request.actionId) {
        ticketActionV3Snapshot = ticketActionV3Snapshot.copy(phase = phase, reason = phase)
        requestTicketSpacetimeResultPublication()
      }
    }
  }

  private suspend fun ticketVisualActionLatestNotDetectedAfterTimeTab(
    request: TicketVisualActionRequest,
    navigationFromState: TicketVisualPhoneState,
    observation: TicketVisualActionObservation
  ): TicketVisualActionSnapshot? {
    if (!ticketVisualRedetectLatestNotDetectedObservation(
        request.target,
        navigationFromState,
        observation
      )
    ) return null
    return request.terminal("ticket_action_latest_not_detected", observation, expectedNegativeProof = true)
  }

  private fun ticketVisualActionSuccess(
    request: TicketVisualActionRequest,
    reason: String,
    observation: TicketVisualActionObservation
  ): TicketVisualActionSnapshot {
    // Slider eligibility is published only by the current phone observation owner.
    return request.terminal(reason, observation, status = "succeeded", ok = true)
  }

  private fun TicketVisualActionRequest.terminal(
    reason: String,
    observation: TicketVisualActionObservation? = null,
    status: String = "failed",
    ok: Boolean = false,
    expectedNegativeProof: Boolean = false,
    terminalPhase: String? = null
  ): TicketVisualActionSnapshot {
    val request = this
    val observationProved = observation != null && ticketVisualObservationIsFreshForDispatch(
      observation, SystemClock.elapsedRealtime(), TICKET_CONTROL_OBSERVATION_TTL_MILLIS
    )
    val resultView = observation?.let {
      ticketVisualResultView(request.target, it.state)
    } ?: TicketVisualActionView.UNKNOWN
    val successfulViewCurrent = !ok || ticketVisualTerminalViewCompatible(request.target, resultView)
    val terminalOk = ok && observationProved && successfulViewCurrent
    val expectedNegativeProofCurrent = expectedNegativeProof && !ok &&
      request.target == TicketVisualActionTarget.REDETECT_LATEST &&
      status == "failed" && reason == "ticket_action_latest_not_detected" &&
      observation?.state == TicketVisualPhoneState.TICKETS_TIME_EMPTY && observationProved
    val candidateStatus = when {
      expectedNegativeProof && !expectedNegativeProofCurrent -> "needs_attention"
      ok && !terminalOk -> "needs_attention"
      else -> status
    }
    val terminalStatus = if (request.target.activatesTicket && !terminalOk) {
      "needs_attention"
    } else {
      candidateStatus
    }
    val terminalReason = when {
      expectedNegativeProof && !expectedNegativeProofCurrent ->
        "ticket_action_visual_unproved"
      ok && !observationProved -> "ticket_action_visual_unproved"
      ok && !successfulViewCurrent -> "ticket_action_terminal_view_unproved"
      else -> reason
    }
    return TicketVisualActionSnapshot(
      actionId = request.actionId,
      target = request.target.wireName,
      status = terminalStatus,
      phase = terminalPhase ?: when {
        terminalOk && request.target.activatesTicket -> "activation_proven"
        terminalOk -> "complete"
        request.target.activatesTicket -> "not_dispatched"
        else -> terminalStatus
      },
      currentView = resultView,
      reason = terminalReason,
      completedAt = Instant.now().toString(),
      activationAttemptId = request.attemptId.takeIf {
        request.target.activatesTicket
      }.orEmpty(),
      semanticProof = observationProved,
      terminal = true,
      ok = terminalOk,
      proofObservation = observation
    )
  }

  private fun recordTicketVisualActionOutcome(
    request: TicketVisualActionRequest,
    snapshot: TicketVisualActionSnapshot
  ): TicketVisualActionSnapshot {
    val publicSnapshot = snapshot.copy(proofObservation = null, publicVisualBinding = null)
    if (request.flow != TICKET_ACTIVATION_REFRESH)
      idleRefreshFailureLatch.record(request.target.wireName, publicSnapshot.reason, System.currentTimeMillis())
    val persisted = ticketJournal.finish(request, snapshot) { prior ->
      retainTicketSelfRecoveryBeforeExternalTerminal(loadTicketSelfRecovery(), prior, publicSnapshot, ::persistTicketSelfRecovery)
    }
    if (persisted) {
      return publicSnapshot
    }
    recordTicketEvent("ticket_action_terminal_journal_unproved", "action=${request.actionId.takeLast(24)}")
    return publicSnapshot.copy(
      status = "needs_attention", phase = "needs_attention",
      reason = "ticket_action_terminal_journal_unproved",
      ok = false
    )
  }

  private val ticketJournal by lazy {
    TicketVisualActionJournalStore(getSharedPreferences(TICKET_ACTION_V3_JOURNAL_PREFERENCES, Context.MODE_PRIVATE),
      json, publicRenewalSelection, ::requestTicketSpacetimeResultPublication)
  }

  private fun loadTicketVisualActionJournal() = ticketJournal.load()
  private fun persistTicketVisualActionJournal(value: TicketVisualActionJournalState) = ticketJournal.persist(value)

  internal fun pendingTicketVisualActionFinalization(): TicketActionFinalizationEnvelope? =
    ticketActionFinalizationEnvelope(loadTicketVisualActionJournal())

  internal fun ticketVisualActionControlBarrier(envelope: TicketActionFinalizationEnvelope): Long? =
    synchronized(ticketActionV3Lock) {
      val journal = loadTicketVisualActionJournal()
      if (!ticketFinalizationMayRetireNavigationUncertainty(journal, envelope, loadTicketSelfRecovery())) return@synchronized null
      terminalControlBarrier?.takeIf { it.first == envelope }?.let { return@synchronized it.second }
      // Conclusive terminal proof retires this action's old uncertainty, not readiness. A higher
      // acknowledged sequence fences any older in-flight publication before exposing success.
      phoneControlState.invalidateForActionTerminal(envelope.action.actionId, busy = ticketVisualActionJobOwnershipActive)
      phoneControlState.updates.value.sequence.also { terminalControlBarrier = envelope to it }
    }

  internal fun completeTicketVisualActionFinalization(
    envelope: TicketActionFinalizationEnvelope
  ): Boolean {
    val journal = loadTicketVisualActionJournal()
    if (!journal.hasRetainedTerminal) return journal.actionId.isBlank()
    if (ticketActionFinalizationEnvelope(journal) != envelope) return false
    val activationCheckpointReady = if (envelope.action.activationAttemptId.isBlank()) {
      true
    } else {
      val checkpoint = ticketActivationCheckpointStore.load()
      // A record we cannot decode stays in place when this terminal delivery is acknowledged.
      checkpoint !is TicketActivationCheckpoint || if (
        checkpoint.commandId == envelope.commandId &&
        checkpoint.activationAttemptId == envelope.action.activationAttemptId
      ) {
        if (ticketActivationCheckpointSafeToClearAfterTerminalFinalization(
            checkpoint,
            envelope.commandId,
            envelope.action
          )
        ) {
          ticketActivationCheckpointStore.clearIfMatches(
            envelope.commandId,
            envelope.action.activationAttemptId
          )
        } else {
          // The server owns the terminal action now, but this local stage still records a
          // possibly dispatched or otherwise uncertain physical outcome. Preserve that fence.
          true
        }
      } else {
        // This terminal action never owned the older checkpoint. Preserve that safety fence while
        // allowing this already-finalized zero-effect envelope to leave the worker queue.
        true
      }
    }
    if (!activationCheckpointReady) return false
    val cleared = ticketJournal.clear(envelope.action.actionId)
    if (cleared && envelope.action.ok && !serviceLifecycleStopping) {
      // The neutral publication barrier deliberately clears readiness. With no viewer,
      // ordinary capture is idle: obtain real new pictures instead of leaving that
      // neutral/busy snapshot stranded or pretending the terminal result is input proof.
      synchronized(ticketActionV3Lock) {
        terminalReadinessRefreshActionId = envelope.action.actionId
        requestTerminalReadinessRefreshIfIdleLocked()
      }
    }
    return cleared
  }

  /** Called under ticketActionV3Lock: never supersede a newer action's requested proof. */
  private fun requestTerminalReadinessRefreshIfIdleLocked() {
    val owner = terminalReadinessRefreshActionId ?: return
    if (serviceLifecycleStopping || ticketActionV3Snapshot.actionId != owner) {
      terminalReadinessRefreshActionId = null
      return
    }
    if (ticketVisualActionJobOwnershipActive || !ticketActionV3Snapshot.terminal) return
    terminalReadinessRefreshActionId = null
    val current = phoneControlState.updates.value
    if (current.reason == "ticket_recovery_observation_needed" || phoneControlState.hasOpenLatestPictureHandoff(owner)) {
      phoneControlState.invalidateForActionTerminal(owner, busy = false, settled = true)
    } else if (current.observation?.state != TicketVisualPhoneState.UNACTIVATED_DETAIL ||
      current.reason !in setOf("", "phone_busy") ||
      phoneControlState.exactContext(current.contextRevision, SystemClock.elapsedRealtime()) != null) return
    userDisplayCaptureEngine.requestTicketReadinessVisualProbePair("ticket_action_v3_terminal_readiness")
  }

  internal fun ticketActivationCheckpoint(
    commandId: String,
    interactionRevision: String,
    activationAttemptId: String
  ): TicketActivationCheckpoint? {
    return ticketActivationCheckpointStore.loadFor(commandId, interactionRevision, activationAttemptId)
  }

  internal fun recordTicketActivationFreshProof(
    commandId: String,
    interactionRevision: String,
    activationAttemptId: String
  ): TicketActivationCheckpoint? {
    return ticketActivationCheckpointStore.recordFreshTicketProven(
      commandId = commandId,
      interactionRevision = interactionRevision,
      activationAttemptId = activationAttemptId
    )
  }

  internal fun recordTicketActivationDispatching(
    checkpoint: TicketActivationCheckpoint,
    ordinal: Int
  ): TicketActivationCheckpoint? {
    return ticketActivationCheckpointStore.recordActivationDispatching(checkpoint, ordinal)
  }

  internal suspend fun handleTicketSpacetimeDesiredActive(reason: String): TicketSpacetimeCommandResult {
    val cleanReason = reason.ifBlank { "spacetime_desired_active" }
    if (controlCodeRequestActive()) {
      return TicketSpacetimeCommandResult(
        ok = true,
        reason = "control_code_request_owns_start",
        streamState = ticketSpacetimeStreamState()
      )
    }
    if (streamActive && ticketSessionState in setOf(TICKET_SESSION_STARTING, TICKET_SESSION_LIVE, TICKET_SESSION_CONTROL_ACTIVE, TICKET_SESSION_CONTROL_TRANSITION)) {
      ensureEncoderIfPossible()
      return TicketSpacetimeCommandResult(ok = true, reason = "already_active", streamState = ticketSpacetimeStreamState())
    }
    return startTicketSession(lockedStartDecision = {
      if (TicketSessionStopPolicy.browserAutoStartAllowedAfterStop(lastSessionStopReason)) null
      else TicketSessionResponse(false, "reconnect_required", "Reconnect to start Ticket again")
    }).toTicketSpacetimeCommandResult(cleanReason)
  }

  internal fun ticketSpacetimeStreamActive(): Boolean = streamActive

  private fun ticketSpacetimeBackgroundStreamAlreadyHealthy(nowMillis: Long = SystemClock.elapsedRealtime()): Boolean {
    if (
      !streamActive ||
      ticketSessionState != TICKET_SESSION_LIVE ||
      activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 ||
      !hardwareCaptureVerified ||
      lastDisplayCaptureProbeResult == "display_capture_blocked"
    ) {
      return false
    }
    val frameAgeMillis = ageMillis(lastFrameSentAtMillis, nowMillis) ?: return false
    return frameAgeMillis <= LIVE_FRAME_MAX_AGE_MILLIS
  }

  internal fun ticketSpacetimeStreamState(): String = when {
    streamActive && ticketSessionState == TICKET_SESSION_LIVE -> "streaming"
    streamActive && ticketSessionState == TICKET_SESSION_STARTING -> "starting"
    streamActive -> ticketSessionState
    else -> ticketSessionState
  }

  internal fun ticketSpacetimeCompactHealthJson(): String {
    val nowMillis = SystemClock.elapsedRealtime()
    val h264 = userDisplayCaptureEngine.snapshot(nowMillis)
    return buildJsonObject {
      put("streamActive", streamActive)
      put("sessionState", ticketSessionState)
      put("streamState", ticketSpacetimeStreamState())
      put("captureMode", activeCaptureMode)
      put("videoClients", videoClients.size)
      put("hardwareH264State", h264.state)
      put("hardwareH264Active", h264.active)
      put("hardwareH264Available", h264.available)
      put("hardwareH264FrameDependencyMode", h264.frameDependencyMode)
      put("hardwareH264UnexpectedDeltaFrames", h264.unexpectedDeltaFrames)
      put("hardwareH264HelperState", h264.captureHelperState)
      put("hardwareH264Visibility", h264.lastVisibilityCheckResult)
      put("hardwareH264Fps", h264.fps ?: -1)
      put("hardwareH264FrameIntervalMillis", h264.currentIntervalMillis ?: -1L)
      put("lastStreamRecoveryResult", lastStreamRecoveryResult)
      put("streamWatchdogStage", streamWatchdogStage)
      put("lastStreamWatchdogAction", lastStreamWatchdogAction)
      put("controlCodeStatus", lastControlCodeRequestStatus)
    }.toString()
  }

  internal fun peekTicketCodePublication(): TicketCodePublication? = ticketSpacetimePhoneOutbox.peek()

  internal fun acknowledgeTicketCodePublication(publication: TicketCodePublication) {
    ticketSpacetimePhoneOutbox.acknowledge(publication)
  }

  private fun enqueueTicketCodePublication(publication: TicketCodePublication) {
    ticketSpacetimePhoneOutbox.enqueue(publication)
    requestTicketSpacetimeResultPublication()
  }

  internal fun ticketSpacetimeViviReauthState(): TicketViviReauthSnapshot? =
    viviReauthState.snapshot.takeIf { it.requestId.isNotBlank() && it.status != "idle" }

  internal fun ticketSpacetimeActionProgress(): TicketVisualActionSnapshot? =
    ticketActionV3Snapshot.takeIf { it.actionId.isNotBlank() && !it.terminal && it.status == "running" }

  internal fun requestTicketSpacetimeResultPublication() {
    ticketSpacetimeResultNotifications.trySend(Unit)
  }

  private fun TicketSessionResponse.toTicketSpacetimeCommandResult(reason: String): TicketSpacetimeCommandResult {
    return TicketSpacetimeCommandResult(
      ok = ok,
      reason = if (ok) state else reason.ifBlank { state }.ifBlank { message },
      streamState = ticketSpacetimeStreamState()
    )
  }

  private fun JsonObject.stringValue(key: String): String = this[key]?.jsonPrimitive?.contentOrNull.orEmpty()

  private fun JsonObject.booleanValue(key: String): Boolean? = this[key]?.jsonPrimitive?.booleanOrNull

  private fun JsonObject.longValue(key: String): Long? = this[key]?.jsonPrimitive?.longOrNull

  internal fun setTicketColdRestartBlocked(blocked: Boolean) {
    ticketColdRestartBlocked = blocked
  }

  internal fun recordTicketMonitoringPublicationFailure() {
    if (serviceLifecycleStopping)
      recordTicketEvent("display_capture_monitoring_startup_failed")
  }

  internal fun ticketMonitoringInterruption(): TicketMonitoringObservation? {
    val now = SystemClock.elapsedRealtime()
    if (serviceLifecycleStopping) return ticketMonitoringObservation(null, false, now)
    val viewerOpening = !hardwareCaptureVerified && now < startupDisconnectGraceUntilMillis
    val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    if (viewerOpening || ticketProofStreamAutomationOwnershipActive() || activeInput != null ||
      controlCodeSignatureCleanupRequired || activeControlCodeKeyboardClamp != null || touch.active || !touch.available) {
      return ticketMonitoringObservation(null, true, now)
    }
    return null
  }

  internal fun currentTicketMonitoringObservation(capturedAfter: Long): TicketMonitoringObservation? {
    ticketMonitoringInterruption()?.let { return it }
    val state = phoneControlState.updates.value
    var source = state.observation ?: return null
    if (source.detailValidityDay != null &&
      source.detailValidityDay != java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay()) return null
    if (source.state in setOf(TicketVisualPhoneState.UNACTIVATED_DETAIL, TicketVisualPhoneState.ACTIVATED_DETAIL) &&
      source.detailValidityDay == null) {
      source = monitoringFullObservation?.takeIf { proof ->
        proof.detailValidityDay == java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay() &&
          proof.state == source.state && proof.currentAnchor == source.currentAnchor &&
          proof.captureGeneration == source.captureGeneration
      } ?: return null
    }
    return ticketMonitoringObservation(source.state, state.busy, source.captureStartUs / 1_000L,
      ticketSelfRecoveryCurrentReady(source)).takeIf {
      it.fresh(SystemClock.elapsedRealtime()) && it.capturedAtMillis >= capturedAfter
    }
  }

  internal suspend fun observeTicketMonitoring(capturedAfter: Long,
    mayRecover: () -> Boolean): TicketMonitoringObservation? {
    fun unavailable() = ticketMonitoringObservation(null, false, SystemClock.elapsedRealtime())
    fun busy() = ticketMonitoringObservation(null, true, SystemClock.elapsedRealtime())
    var acquired = false
    val observation = controlCodePhoneMutationLane.tryWithOwnership(ControlCodePhoneMutationLane.Owner.MONITORING) {
      acquired = true
      val observed = sessionMutex.withLock {
        if (streamActive) {
          currentTicketMonitoringObservation(capturedAfter)?.let { return@withLock it }
          val probeId = userDisplayCaptureEngine.requestTicketActionVisualProbe("monitoring")
          if (probeId == null) recordTicketEvent("display_capture_monitoring_probe_dispatch_failed")
          return@withLock ticketMonitoringProbeDispatch(probeId, SystemClock.elapsedRealtime())
        }
        // Cold teardown and stream admission use this same lock. A monitor capture never wakes,
        // navigates, starts a session, or publishes three-second control readiness.
        ticketMonitoringInterruption()?.let { return@withLock it }
        var failureStage: String? = null
        val observation = ticketMonitoringInterruption() ?: run {
          val (width, height) = currentDisplaySize()
          userDisplayCaptureEngine.monitorOnce(width, height, onAttempt = { context ->
            val workers = mapOf("device_worker" to deviceExecutor,
              "input_worker" to inputDeviceExecutor, "wake_worker" to wakeDeviceExecutor,
              "foreground_worker" to foregroundDeviceExecutor)
            recordTicketEvent("display_capture_monitoring_attempt",
              (context + workers.mapValues { it.value.diagnosticState() }).entries
                .joinToString(" ") { "${it.key}=${it.value}" })
          }) { stage, fields ->
            failureStage = stage
            recordTicketEvent("display_capture_monitoring_${stage}_failed",
              fields.entries.joinToString(" ") { "${it.key}=${it.value}" })
          }
        }
        ticketMonitoringInterruption() ?: run {
          observation ?: when {
            failureStage == "engine_busy" -> busy()
            else -> unavailable()
          }
        }
      }
      if (observed != null && !streamActive && mayRecover()) recoverTicketForMonitoring(observed, mayRecover)
      else observed
    }
    return if (acquired) observation else busy()
  }

  private suspend fun recoverTicketForMonitoring(initial: TicketMonitoringObservation,
    mayRecover: () -> Boolean): TicketMonitoringObservation {
    val retained = loadTicketSelfRecovery()
    if (!ticketMonitoringMayProveRecovery(initial, retained)) return initial
    val source = currentDisplaySize()
    val epoch = streamEpoch
    val viewerGeneration = viewerInputGeneration
    val generation = SystemClock.elapsedRealtimeNanos()
    val physicalTouch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    fun available(): Boolean {
      val brightness = touchBrightnessSnapshot()
      return mayRecover() && ticketSelfRecoveryAvailable("ticket_monitor_recovery", background = true) &&
        !ticketProofStreamAutomationOwnershipActive() && streamStartAdmission.claimCount() == 0L &&
        totalClientCount() == 0 && viewerInputGeneration == viewerGeneration &&
        loadTicketVisualActionJournal().actionId.isBlank() &&
        brightness?.touchBrightnessEnabled == true &&
        brightness.touchBrightnessState == TouchBrightnessRuntimeState.PANEL_SLEEP &&
        PhoneAutomationServiceBridge.currentPhysicalVisibleWindow().deadlineUptimeMillis <= SystemClock.uptimeMillis() &&
        ticketScreenInteractive() && currentDisplaySize() == source && streamEpoch == epoch &&
        !userDisplayCaptureEngine.snapshot().active
    }
    val admitted = sessionMutex.withLock {
      if (monitoringRecoveryActive || !available()) false else {
        phoneControlState.beginPictureOperation()
        monitoringRecoveryCompletion = CompletableDeferred()
        monitoringRecoveryActive = true
        true
      }
    }
    if (!admitted) return initial
    var inputGuard: TicketActionTouchGuard? = null
    var finalized: Boolean? = null
    suspend fun finish(): Boolean {
      finalized?.let { return it }
      return withContext(NonCancellable) {
        val touchClear = inputGuard?.finish() ?: true
        activeInput = null
        touchClear.also { finalized = it }
      }
    }
    val detailSalt = ByteArray(32).also { java.security.SecureRandom().nextBytes(it) }
      .joinToString("") { "%02x".format(it.toInt() and 0xff) }
    var captureOnlyProbeDiagnostics = emptyMap<String, String>()
    var captureOnlyPairStartUs = 0L
    val observer = TicketCaptureOnlyObservation(generation, SystemClock::elapsedRealtime, 2001:db8::1vailable) {
      userDisplayCaptureEngine.ticketActionOnce(source.first, source.second, generation, detailSalt) {
        captureOnlyProbeDiagnostics = it
      }.also { captureOnlyPairStartUs = it?.first?.captureStartUs ?: 0L }
    }
    suspend fun observeStable(): TicketVisualActionObservation? =
      observer.stable(TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS)?.also {
        recordAcceptedTicketVisualProof(it, captureOnlyPairStartUs, it.captureOnlyDiagnostics,
          "capture_only", observer.acceptedDetail())
      }
    var result: TicketSelfRecoveryResult? = null
    var failure = "capture_unproved"
    var episodeStarted = false
    try {
      withTimeoutOrNull(60_000L) {
        if (!available()) return@withTimeoutOrNull
        val lease = newTouchGuard()
        inputGuard = lease
        activeInput = lease
        failure = "physical_input_unavailable"
        if (!lease.allowsInput() || physicalViewerPresent()) return@withTimeoutOrNull
        var first = observeStable() ?: run {
          failure = observer.failure
          return@withTimeoutOrNull
        }
        failure = observer.failure.ifBlank { "screen_protected" }
        if (!ticketSelfRecoveryRecognized(first)) return@withTimeoutOrNull
        val saved = loadTicketSelfRecovery()
        if (!ticketSelfRecoveryMayLeaveParkedList(saved, first)) {
          result = TicketSelfRecoveryResult(saved.reason, first, saved, false)
          return@withTimeoutOrNull
        }
        if (!ticketSelfRecoveryCurrentReady(first) && saved.pending == null && saved.parkedListViewport == null &&
          (saved.attention || !saved.completed && saved.ownerId.isNotBlank()) && !ticketSelfRecoveryCanRearm(saved)) {
          return@withTimeoutOrNull
        }
        val episode = prepareTicketSelfRecoveryEpisode(saved, selfRecoveryRemembered,
          canRearm = { available() && ticketSelfRecoveryExternalOwnersClear(saved) && lease.allowsInput() }
        )?.let {
          if (it.ownerId.isBlank()) it.copy(ownerId = "ticket_monitor_recovery") else it
        } ?: return@withTimeoutOrNull
        if (ticketSelfRecoveryCanRearm(saved)) {
          first = observeStable() ?: return@withTimeoutOrNull
        }
        var fence: PhoneAutomationTicketInputFence? = null
        suspend fun currentAuthority(before: TicketVisualActionObservation): Boolean {
          val capturedFence = fence ?: return false
          val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
          return available() && before.captureGeneration == generation &&
            touch.touchBeginCount == physicalTouch.touchBeginCount &&
            PhoneAutomationServiceBridge.ticketInputFenceIsCurrent(capturedFence) && available() &&
            PhoneAutomationServiceBridge.currentPhysicalTouchState().touchBeginCount == physicalTouch.touchBeginCount
        }
        suspend fun current(before: TicketVisualActionObservation): Boolean =
          currentAuthority(before) && ticketVisualObservationIsFreshForDispatch(before, SystemClock.elapsedRealtime(),
            TICKET_CONTROL_OBSERVATION_TTL_MILLIS)
        selfRecoveryExecuting = true
        episodeStarted = true
        failure = "timeout"
        result = recoverTicket(first, episode,
          persist = ::persistTicketSelfRecovery,
          allowed = { before ->
            fence = PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE)
            current(before) && lease.allowsInput()
          },
          dispatch = { before, bounds ->
            if (!current(before) || !lease.allowsInput()) null else tapTicketVisualProbeBounds(bounds)
          },
          scroll = { before, bounds ->
            if (!current(before) || !lease.allowsInput()) null else scrollTicketVisualList(bounds)
          },
          restart = { before ->
            if (!current(before) || !lease.allowsInput() ||
              packageManager.getLaunchIntentForPackage(TicketScreenConfig.VIVI_PACKAGE) == null) null else ticketResultAfterDispatch { started ->
              val stopped = runTicketInputCommand {
                started()
                inputDeviceExecutor.runScript(boundedNonTouchCommand(
                  "am force-stop ${TicketScreenConfig.VIVI_PACKAGE} && ! pidof ${TicketScreenConfig.VIVI_PACKAGE} >/dev/null",
                  10_000L.milliseconds), 10_000L.milliseconds)
              }
              if (!stopped.ok || !available() || !lease.allowsInput()) false
              else { launchVivi(); true }
            }
          },
          observe = {
            awaitTicketSelfRecoveryTransition(loadTicketSelfRecovery(),
              TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS + TICKET_ACTION_V3_FINAL_CONVERGENCE_MILLIS,
              SystemClock::elapsedRealtime, 2001:db8::1vailable, observer::stable)
          },
          reconciliationAllowed = { firstProof, next ->
            ticketSelfRecoveryReconciliationAllowed(firstProof, next, 2001:db8::1urrentAuthority, 2001:db8::1urrent, lease::allowsInput)
          },
          finalize = { before -> finalizeTicketSelfRecoveryObservation(before,
            inputCurrent = lease::allowsInput,
            observeStable = { observeStable() },
            current = 2001:db8::1urrent,
            releaseCapture = 2001:db8::1inish,
            authorityAfterCleanup = 2001:db8::1urrentAuthority) })
      }
    } catch (cancelled: CancellationException) {
      failure = "interrupted"
      throw cancelled
    } catch (_: Exception) {
      failure = "failed"
    } finally {
      withContext(NonCancellable) {
        try {
          finish()
          if (episodeStarted && (result == null || finalized != true)) {
            val retainedFailure = loadTicketSelfRecovery()
            if (!retainedFailure.completed) {
              val reason = if (finalized != true) "ticket_action_recovery_finalization_unproved"
                else "ticket_action_recovery_$failure"
              persistTicketSelfRecovery(retainedFailure.copy(attention = true, reason = reason))
              recordTicketEvent("recovery_background_$reason")
            }
          }
          if (finalized == true && result?.ok == true) selfRecoveryRemembered = result?.state?.original
        } finally {
          selfRecoveryExecuting = false
          monitoringRecoveryActive = false
          releaseTicketSelfRecoveryControl(finalized == true)
          monitoringRecoveryCompletion?.complete(Unit)
          monitoringRecoveryCompletion = null
        }
      }
    }
    val diagnostic = "prior_screen=${initial.reason} repair_ok=${result?.ok == true} repair_cleaned=${finalized == true} " +
      captureOnlyProbeDiagnostics.entries.joinToString(" ") { "${it.key}=${it.value}" } +
      (result?.observation?.let { " observed_screen=${it.state.wireName} " +
        "observed_age_ms=${(SystemClock.elapsedRealtime() - it.captureStartUs / 1_000L).coerceAtLeast(0L)}" } ?: "")
    if (finalized != true) {
      recordTicketEvent("recovery_background_finalization_unproved", diagnostic)
    } else if (result == null) {
      recordTicketEvent("recovery_background_$failure", "$diagnostic ${observer.failureDetail()}")
    } else recordTicketEvent("recovery_background_${result?.reason}", diagnostic)
    return ticketMonitoringAfterRecovery(initial, result, finalized == true, SystemClock.elapsedRealtime())
  }

  private suspend fun startTicketSession(
    prepareCaptureWithCurrentPhoneMutationOwnership: Boolean = false,
    observeOnly: Boolean = false,
    timeoutMillis: Long = SESSION_START_TIMEOUT_MILLIS,
    lockedStartDecision: (() -> TicketSessionResponse?)? = null,
    onNewSessionAdmitted: ((Long) -> Unit)? = null
  ): TicketSessionResponse {
    val response = withTimeoutOrNull(timeoutMillis.coerceAtLeast(1L)) {
      if (serviceLifecycleStopping) {
        return@withTimeoutOrNull TicketSessionResponse(
          ok = false,
          state = "service_stopping",
          message = "Ticket service is stopping"
        )
      }
      while (true) {
        var background: CompletableDeferred<Unit>? = null
        val started = sessionMutex.withLock {
          // Admission and joining share this lock; no competing capture lease may slip between them.
          background = monitoringRecoveryCompletion
          if (background != null) {
            markViewerInput("background_recovery_preempted_by_start")
            return@withLock null
          }
          if (ticketColdRestartBlocked) {
            return@withLock TicketSessionResponse(false, "cold_restart", "Ticket is entering cold mode")
          }
          lockedStartDecision?.invoke() ?: startTicketSessionLocked(
            scheduleCaptureStart = !prepareCaptureWithCurrentPhoneMutationOwnership && !observeOnly,
            controlCodeOwnsStart = prepareCaptureWithCurrentPhoneMutationOwnership,
            onNewSessionAdmitted = onNewSessionAdmitted
          )
        }
        if (started != null) return@withTimeoutOrNull started
        background?.await()
      }
      @Suppress("UNREACHABLE_CODE") null
    } ?: return run {
      cleanupInactiveClientsIfNeeded("session_start_timeout")
      recordTicketEvent("session_start_timeout", "timeout_ms=$timeoutMillis state=$ticketSessionState clients=${totalClientCount()}")
      TicketSessionResponse(
        ok = false,
        state = "start_timeout",
        message = "Ticket session start timed out; stale clients were cleared and the next request can retry"
      )
    }

    if (
      !prepareCaptureWithCurrentPhoneMutationOwnership ||
      !response.ok ||
      !streamActive ||
      activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 ||
      (hardwareCaptureVerified && hardwareFrameBroadcastAllowed)
    ) {
      return response
    }

    val prepared = prepareRootHardwareH264CaptureWithPhoneMutationOwnership(
      reason = "control_code_request_owned_session_start",
      suppressBlackout = false
    )
    return TicketSessionResponse(
      ok = prepared,
      state = ticketSessionState,
      message = lastMessage
    )
  }

  private suspend fun startTicketSessionLocked(
    scheduleCaptureStart: Boolean,
    controlCodeOwnsStart: Boolean,
    onNewSessionAdmitted: ((Long) -> Unit)?
  ): TicketSessionResponse {
    tryReuseActiveHardwareStreamBeforePreflight()?.let { return it }
    if (
      shouldCoalescePreparingTicketStreamBeforePreflight(
        streamActive = streamActive,
        displayCaptureMode = activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264,
        hardwareCaptureVerified = hardwareCaptureVerified
      )
    ) {
      lastSessionStopReason = null
      markViewerInput("session_start_already_preparing")
      lastMessage = "Preparing ViVi for display H.264 capture"
      scheduleTicketBrightnessGuard("session_start_already_preparing")
      startForegroundGuard()
      // An idle refresh observes without preparing viewer delivery. A returning viewer must
      // start that existing preparation; the scheduler joins any preparation already in flight.
      if (scheduleCaptureStart) {
        scheduleDisplayCaptureStart("session_start_existing_observation", suppressBlackout = false)
      }
      return TicketSessionResponse(ok = true, state = "starting", message = lastMessage)
    }
    if (!TicketPackageSupport.isInstalled(this, TicketScreenConfig.VIVI_PACKAGE)) {
      return TicketSessionResponse(
        ok = false,
        state = "vivi_missing",
        message = "ViVi is not installed from a local Pixel app store yet"
      )
    }
    recordTicketEvent("startup_phase_entry", "")
    val preflightStarted = SystemClock.elapsedRealtime()
    val safetyPreflight = runSessionStartSafetyPreflight()
    recordTicketEvent(
      "startup_phase_preflight",
      "duration_ms=${SystemClock.elapsedRealtime() - preflightStarted} portrait_ms=${safetyPreflight.portrait.durationMillis}"
    )
    var preflightArm = safetyPreflight.armHandle
    suspend fun cancelPreflightArm(reason: String) {
      preflightArm?.let { userDisplayCaptureEngine.cancelArmedAndJoin(it, reason) }
      preflightArm = null
    }
    return try {
      if (!safetyPreflight.portrait.verified) {
        cancelPreflightArm("portrait_unverified")
        recordTicketEvent("phone_portrait_lock_unverified", "session_start")
        return TicketSessionResponse(
          ok = false,
          state = "portrait_lock_failed",
          message = "Phone portrait lock could not be verified"
        )
      }
      if (streamActive) {
        cancelPreflightArm("stream_became_active")
        if (canReuseActiveHardwareStreamWithoutRootRevalidation()) {
          return reuseActiveHardwareStream("session_start_already_active")
        }
        if (!validateActiveTicketSessionBeforeReuse("session_start_already_active")) {
          lastMessage = "The current ViVi view could not be proved; no navigation was attempted"
          updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, "active_stream_visual_unproved")
          return TicketSessionResponse(
            ok = false,
            state = "visual_unproved",
            message = lastMessage
          )
        }
        return reuseActiveHardwareStream("session_start_already_active")
      }
      var hardwareCapture = userDisplayCaptureEngine.snapshot()
      if (!hardwareCapture.available) {
        // The service-start probe is the one owner of helper/classpath
        // readiness. Every cold viewer, not only control-code work, must join
        // that job before deciding that capture is unavailable; otherwise a
        // normal viewer can launch a competing probe while startup is still
        // cleaning up and leave an active-but-empty stream behind.
        hardwareCapture = awaitRootHardwareH264StartupReadiness()
      }
      val hardwareUnavailableReason = when {
        !hardwareCapture.available -> "hardware_h264_unavailable:${hardwareCapture.state}"
        else -> null
      }
      val effectiveHardwareUnavailableReason = hardwareUnavailableReason
      updateTicketSessionState(TICKET_SESSION_STARTING, "session_start_requested")
      lastSessionStopReason = null
      if (effectiveHardwareUnavailableReason != null) {
        cancelPreflightArm("hardware_unavailable")
        fallbackReason = effectiveHardwareUnavailableReason
        cancelInactivityTimer()

        scheduleTicketBrightnessGuard("capture_unavailable")
        releaseBlackoutOverlaySuppression()
        lastMessage = "Hardware H.264 ticket stream is unavailable; stream was not started"
        activeCaptureMode = CAPTURE_MODE_IDLE
        hardwareCaptureVerified = false
        hardwareFrameBroadcastAllowed = false
        updateTicketSessionState(TICKET_SESSION_UNAVAILABLE, "hardware_h264_unavailable")
        recordTicketEvent("session_unavailable", fallbackReason.orEmpty())
        return TicketSessionResponse(
          ok = false,
          state = "hardware_h264_unavailable",
          message = lastMessage
        )
      }
      val admitted = streamStartAdmission.admit(
        controlCodeOwnsStart = controlCodeOwnsStart,
        additionalControlOwnershipActive = ::ticketSpacetimeControlCodeRequestActive,
        blocked = { false },
        admitted = {
          fallbackReason = null
          ticketSessionGeneration += 1L
          streamActive = true
          onNewSessionAdmitted?.invoke(ticketSessionGeneration)
          hardwareCaptureVerified = false
          hardwareFrameBroadcastAllowed = false
          activeCaptureMode = CAPTURE_MODE_USER_DISPLAY_H264
          preflightArm?.let { handle ->
            val source = currentDisplaySize()
            val size = TicketStreamSizing.rootHardwareH264(source.first, source.second)
            val activated = userDisplayCaptureEngine.activateArmed(
              handle,
              source.first,
              source.second,
              size.width,
              size.height,
              TicketScreenConfig.USER_DISPLAY_BITRATE
            )
            if (activated) preflightArm = null
          }
          val modeLabel = CAPTURE_MODE_USER_DISPLAY_H264
          updateTicketSessionState(TICKET_SESSION_STARTING, "session_start_${modeLabel}_prepare")
          markViewerInput("session_start_${modeLabel}_prepare")
          lastMessage = "Preparing ViVi for display H.264 capture"
          recordTicketEvent("session_started", "mode=$activeCaptureMode")
          recordTicketEvent("startup_phase_admitted", "")
          startForegroundGuard()
          true
        }
      )
      // The admitted capture owner proves fresh pictures and owns recovery; old encoder exits
      // must not send a later opening through a separate capture probe.
      cancelPreflightArm("session_start_unused_arm")
      if (!admitted) {
        return TicketSessionResponse(
          ok = true, state = ticketSessionState, message = "Control-code work owns the phone"
        )
      }
      if (scheduleCaptureStart) {
        scheduleDisplayCaptureStart("session_start_display_hardware_h264_capture", suppressBlackout = false)
      }
      TicketSessionResponse(ok = true, state = "starting", message = lastMessage)
    } finally {
      if (preflightArm != null) withContext(NonCancellable) {
        cancelPreflightArm("session_start_interrupted")
      }
    }
  }

  private suspend fun runSessionStartSafetyPreflight(): TicketSessionStartSafetyPreflight {
    val armedHandle = if (userDisplayCaptureEngine.snapshot().available) {
      // Codec setup can overlap the portrait check. Admission still checks the exact geometry.
      val source = currentDisplaySize()
      val size = TicketStreamSizing.rootHardwareH264(source.first, source.second)
      userDisplayCaptureEngine.arm(
        source.first, source.second, size.width, size.height, TicketScreenConfig.USER_DISPLAY_BITRATE
      )
    } else null
    val result = runTicketSessionStartPreflight(
      portrait = { PhonePortraitLock.ensureVerifiedResult(this@TicketStreamService, inputDeviceExecutor) },
      onCancelled = {
        armedHandle?.let { handle ->
          userDisplayCaptureEngine.cancelArmedAndJoin(handle, "session_start_preflight_cancelled")
        }
      }
    )
    return TicketSessionStartSafetyPreflight(
      portrait = result.getOrElse { PhonePortraitLock.EnsureResult(false, "exception", 0L) },
      armHandle = armedHandle
    )
  }

  private fun tryReuseActiveHardwareStreamBeforePreflight(): TicketSessionResponse? {
    if (!canReuseActiveHardwareStreamWithoutRootRevalidation()) {
      return null
    }
    return reuseActiveHardwareStream("session_start_active_preflight")
  }

  private fun reuseActiveHardwareStream(reason: String): TicketSessionResponse {
    updateTicketSessionState(TICKET_SESSION_LIVE, reason)
    lastSessionStopReason = null
    markViewerInput(reason)
    lastMessage = activeCaptureModeMessage()
    scheduleTicketBrightnessGuard(reason)
    startForegroundGuard()
    ensureEncoderIfPossible()
    return TicketSessionResponse(ok = true, state = "active", message = lastMessage)
  }

  private fun canReuseActiveHardwareStreamWithoutRootRevalidation(): Boolean {
    if (!streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 || !hardwareCaptureVerified) return false
    if (ticketSessionState == TICKET_SESSION_NEEDS_ATTENTION || lastDisplayCaptureProbeResult == "display_capture_blocked") return false
    if (ticketVisualActionCaptureLeaseActive || viviReauthCaptureLeaseActive || ticketVisualActionJobOwnershipActive) return false
    val now = SystemClock.elapsedRealtime()
    val health = userDisplayCaptureEngine.snapshot(now)
    // A parked, admitted encoder is reusable even after its last picture expires.
    // Presentation still waits for a newly demanded, current picture.
    if (health.active && health.ordinaryCaptureDemandGated &&
      (!health.captureFrameExpected || health.captureFrameExpectedAgoMillis?.let {
        it < STREAM_WATCHDOG_NO_FRAME_RESTART_MILLIS
      } == true)) return true
    val frameAge = ageMillis(lastFrameSentAtMillis, now) ?: return false
    viviStateMemory.recentTicketDetailWithin(ACTIVE_STREAM_REUSE_TICKET_DETAIL_MAX_AGE_MILLIS)
      ?: return false
    return frameAge <= LIVE_FRAME_MAX_AGE_MILLIS
  }

  // This admits picture delivery only; ticketState separately requires the current valid detail.
  private suspend fun validateActiveTicketSessionBeforeReuse(reason: String): Boolean =
    observeViviState("active_session:$reason") != TicketViviRecoveryState.UNKNOWN_VIVI

  private fun activeCaptureModeMessage(): String {
    return when (activeCaptureMode) {
      CAPTURE_MODE_USER_DISPLAY_H264 -> "Ticket session is active through hardware H.264 capture"
      else -> lastMessage
    }
  }

  private fun activeHardwareStreamStartingForRecovery(nowMillis: Long): Boolean {
    if (!streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264) {
      return false
    }
    if (ticketSessionState == TICKET_SESSION_NEEDS_ATTENTION || lastDisplayCaptureProbeResult == "display_capture_blocked") {
      return false
    }
    val health = userDisplayCaptureEngine.snapshot(nowMillis)
    return TicketStreamStartupRecoveryPolicy.canContinueCurrentEncoder(
      encoderActive = health.active,
      encoderState = health.state,
      ordinaryCaptureDemandGated = health.ordinaryCaptureDemandGated,
      captureFrameExpected = health.captureFrameExpected,
      captureFrameExpectedAgoMillis = health.captureFrameExpectedAgoMillis,
      firstUsefulFramePending = hardwareStartupFirstUsefulFramePending(health),
      frameAgeMillis = ageMillis(lastFrameSentAtMillis, nowMillis),
      encoderStartAgeMillis = ageMillis(lastEncoderStartAtMillis, nowMillis),
      liveFrameMaxAgeMillis = LIVE_FRAME_MAX_AGE_MILLIS,
      startupWaitMillis = STREAM_WATCHDOG_NO_FRAME_RESTART_MILLIS
    )
  }

  private suspend fun noteClientDetachedLocked(reason: String): TicketSessionResponse {
    if (ticketSessionOpen() || ticketSessionState in setOf(TICKET_SESSION_STARTING, TICKET_SESSION_LIVE, TICKET_SESSION_NEEDS_ATTENTION)) {
      updateTicketSessionState(TICKET_SESSION_CLIENT_DISCONNECTED, reason)
      lastMessage = "Browser disconnected; ticket session is waiting to reconnect"
      streamActive = false
      hardwareCaptureVerified = false
      hardwareFrameBroadcastAllowed = false
      activeCaptureMode = CAPTURE_MODE_IDLE
      rootH264BlankProbeJob?.cancel()
      rootH264BlankProbeJob = null
      streamWatchdogJob?.cancel()
      streamWatchdogJob = null
      streamWatchdogStage = "idle"
      resetFrameEpoch("client_detached_$reason", active = false)
      cancelInactivityTimer()
      cancelForegroundGuard()
      userDisplayCaptureEngine.stopAndJoin(reason)

      scheduleTicketBrightnessGuard("client_detached:$reason")
      releaseTicketScreenAwake()
      releaseBlackoutOverlaySuppression()
      hideBlackoutOverlay()
      return TicketSessionResponse(
        ok = true,
        state = "client_disconnected",
        message = lastMessage
      )
    }
    return TicketSessionResponse(ok = true, state = "inactive", message = lastMessage)
  }

  private suspend fun stopTicketSessionIfStillInactive(
    expectedViewerInputGeneration: Long,
    expectedLastInputAtMillis: Long
  ): Boolean {
    val reason = "viewer_inactivity_timeout"
    val response = sessionMutex.withLock {
      val authorized = synchronized(inactivityStateLock) {
        val nowMillis = SystemClock.elapsedRealtime()
        val stillInactive = viewerInputGeneration == expectedViewerInputGeneration &&
          lastViewerInputAtMillis == expectedLastInputAtMillis &&
          ticketSessionOpen() &&
          !ticketProofStreamAutomationOwnershipActive() &&
          TicketInactivityPolicy.shouldStop(
            lastInputAtMillis = lastViewerInputAtMillis,
            nowMillis = nowMillis,
            activeViewerDemand = videoClients.isNotEmpty()
          )
        if (stillInactive) {
          streamActive = false
        }
        stillInactive
      }
      if (!authorized) {
        null
      } else {
        stopTicketSessionLocked(reason)
      }
    } ?: return false
    response
    return true
  }

  private suspend fun stopTicketSessionLocked(reason: String): TicketSessionResponse {
    clientDisconnectStopJob?.cancel()
    clientDisconnectStopJob = null
    startupDisconnectGraceUntilMillis = 0L
    streamActive = false
    hardwareCaptureVerified = false
    hardwareFrameBroadcastAllowed = false
    activeCaptureMode = CAPTURE_MODE_IDLE
    if (reason == "owner_cold_restart") cancelAndJoinRootHardwareH264CapturePreparation(reason)
    registrationPreparations.closeAndJoin()
    rootH264BlankProbeJob?.cancel()
    rootH264BlankProbeJob = null
    streamWatchdogJob?.cancel()
    streamWatchdogJob = null
    streamWatchdogStage = "idle"
    updateTicketSessionState(TICKET_SESSION_STOPPED, "session_stop_$reason")
    resetFrameEpoch("session_stop_$reason", active = false)
    cancelInactivityTimer()
    cancelForegroundGuard()
    userDisplayCaptureEngine.stopAndJoin(reason)

    controlCodeModeActive = false
    lastMessage = "Ticket session stopped: $reason"
    lastSessionStopReason = reason
    recordTicketEvent("session_stopped", reason)
    videoConnectionOwner.clear()
    scheduleTicketBrightnessGuard("session_stopped:$reason")
    releaseBlackoutOverlaySuppression()
    hideBlackoutOverlay()
    releaseTicketScreenAwake()
    closeAllClients("session_stop_$reason")
    return TicketSessionResponse(
      ok = true,
      state = "stopped",
      message = lastMessage
    )
  }

  private fun ticketSessionOpen(): Boolean {
    return streamActive
  }

  private fun updateTicketSessionState(next: String, reason: String) {
    val now = SystemClock.elapsedRealtime()
    val previous = ticketSessionState
    if (previous != next) {
      ticketSessionState = next
      ticketSessionStateChangedAtMillis = now
    }
    ticketSessionStateReason = reason
  }

  private fun isBudgetedTicketState(state: String): Boolean {
    return state == TICKET_SESSION_STARTING ||
      state == TICKET_SESSION_CONTROL_TRANSITION ||
      state == TICKET_SESSION_CONTROL_EXIT ||
      state == TICKET_SESSION_SOFT_RECOVERY
  }

  private fun extendStartupDisconnectGrace() {
    val untilMillis = SystemClock.elapsedRealtime() + STARTUP_CLIENT_DISCONNECT_GRACE_MILLIS
    if (untilMillis > startupDisconnectGraceUntilMillis) {
      startupDisconnectGraceUntilMillis = untilMillis
    }
  }

  private fun clearStartupDisconnectGrace() {
    startupDisconnectGraceUntilMillis = 0L
  }

  private fun scheduleCommandStartedProofStreamCleanupLocked(
    expectedSessionGeneration: Long,
    reason: String
  ) {
    if (!streamActive ||
      ticketSessionGeneration != expectedSessionGeneration ||
      totalClientCount() != 0
    ) {
      return
    }
    // Invalidate an inactivity timeout token captured before the command's final convergence.
    // The stricter generation-fenced cleanup below still parks this stream after 90 seconds.
    markViewerInput("command_proof_terminal_cleanup")
    scheduleClientDisconnectGraceLocked(
      expectedSessionGeneration = expectedSessionGeneration,
      stopReason = reason
    )
  }

  private fun ticketProofStreamAutomationOwnershipActive(): Boolean {
    return streamStartAdmission.claimCount() > 0L ||
      ticketSpacetimeControlCodeRequestActive() ||
      ticketVisualActionJobOwnershipActive ||
      ticketVisualActionCaptureLeaseActive ||
      viviReauthCaptureLeaseActive
  }

  private fun scheduleClientDisconnectGraceLocked(
    expectedSessionGeneration: Long? = null,
    stopReason: String = "browser_left_ticket_screen"
  ) {
    val startupGraceMillis = (startupDisconnectGraceUntilMillis - SystemClock.elapsedRealtime()).coerceAtLeast(0L)
    val delayMillis = startupGraceMillis.coerceAtLeast(CLIENT_DISCONNECT_IDLE_GRACE_MILLIS)
    clientDisconnectStopJob?.cancel()
    val disconnectJob = serviceScope.launch(start = CoroutineStart.LAZY) {
      if (delayMillis > 0L) {
        delay(delayMillis)
      }
      val runningJob = coroutineContext[Job]
      sessionMutex.withLock {
        if (clientDisconnectStopJob !== runningJob) {
          return@withLock
        }
        try {
          val decision = ticketProofStreamCleanupDecision(
            expectedSessionGeneration = expectedSessionGeneration,
            currentSessionGeneration = ticketSessionGeneration,
            streamActive = ticketSessionOpen(),
            clientCount = totalClientCount(),
            startOwnershipActive = streamStartAdmission.claimCount() > 0L,
            controlOwnershipActive = ticketSpacetimeControlCodeRequestActive(),
            actionOwnershipActive = ticketVisualActionJobOwnershipActive ||
              ticketVisualActionCaptureLeaseActive,
            reauthOwnershipActive = viviReauthCaptureLeaseActive
          )
          when (decision) {
            TicketProofStreamCleanupDecision.STOP -> noteClientDetachedLocked(stopReason)
            TicketProofStreamCleanupDecision.RETRY -> scheduleClientDisconnectGraceLocked(
              expectedSessionGeneration = expectedSessionGeneration,
              stopReason = stopReason
            )
            TicketProofStreamCleanupDecision.DROP -> Unit
          }
        } finally {
          if (clientDisconnectStopJob === runningJob) {
            clientDisconnectStopJob = null
          }
        }
      }
    }
    clientDisconnectStopJob = disconnectJob
    disconnectJob.start()
  }

  private fun markViewerInput(reason: String) {
    val sessionWasOpen = synchronized(inactivityStateLock) {
      lastViewerInputAtMillis = SystemClock.elapsedRealtime()
      viewerInputGeneration += 1L
      ticketSessionOpen()
    }
    if (sessionWasOpen) {
      holdTicketScreenAwake("viewer_input_$reason")
      ensureInactivityTimer()
    }
  }

  private fun activeViewerDemandUntilMillis(): Long? {
    val epoch = streamEpoch
    if (!streamActive || epoch <= 0L || serviceLifecycleStopping) return null
    val sessions = synchronized(captureDemandSessions) { captureDemandSessions.values.toList() }
    return sessions.mapNotNull { it.activeUntilMillis(epoch, SystemClock.elapsedRealtime()) }.maxOrNull()
  }

  private fun ticketActionAdmitted(): Boolean =
    ticketVisualActionJobOwnershipActive || controlCodeRequestActive() || viviReauthCaptureLeaseActive

  private fun viewerPreparationEnvironmentEligible(): Boolean {
    val touch = PhoneAutomationServiceBridge.currentPhysicalTouchState()
    return activeViewerDemandUntilMillis() != null && !serviceLifecycleStopping &&
      !ticketColdRestartBlocked && !ticketActionAdmitted() && !ticketVisualActionCaptureLeaseActive &&
      !selfRecoveryExecuting && !monitoringRecoveryActive &&
      activeInput == null && !ticketSpacetimeControlCodeRequestActive() &&
      !controlCodeModeActive && !controlCodeSignatureCleanupRequired &&
      activeControlCodeKeyboardClamp == null && loadTicketVisualActionJournal().actionId.isBlank() &&
      ticketActivationCheckpointStore.load() == null &&
      !ticketSelfRecoveryInputUncertain(loadTicketSelfRecovery()) && touch.available && !touch.active &&
      PhoneAutomationServiceBridge.currentFocusedInputState().window?.packageName == TicketScreenConfig.VIVI_PACKAGE
  }

  private fun viewerPreparationEligible(): Boolean {
    val observation = phoneControlState.updates.value.observation ?: return false
    return viewerPreparationEnvironmentEligible() &&
      observation.state in setOf(TicketVisualPhoneState.UNACTIVATED_DETAIL, TicketVisualPhoneState.ACTIVATED_DETAIL) &&
      SystemClock.elapsedRealtime() - observation.captureStartUs / 1_000L in 0 until TICKET_CONTROL_OBSERVATION_TTL_MILLIS
  }

  private fun currentRegistrationCandidateBinding(forViewerVerification: Boolean = false): TicketRegistrationCandidateBinding? {
    val restart = userDisplayCaptureEngine.snapshot().restartCount
    val touch = ticketActivationPhysicalTouchFence(PhoneAutomationServiceBridge.currentPhysicalTouchState()) ?: return null
    val fence = registrationEvidenceFence() ?: return null
    return phoneControlState.registrationCandidateBinding(fence, touch, restart, SystemClock.elapsedRealtime(), forViewerVerification)
      ?.takeIf(::registrationCandidateBindingIsCurrent)
  }

  private fun registrationCandidateBindingIsCurrent(binding: TicketRegistrationCandidateBinding): Boolean =
    streamActive && !serviceLifecycleStopping && !ticketColdRestartBlocked &&
      !viviReauthCaptureLeaseActive && !controlCodeSignatureCleanupRequired &&
      (!ticketVisualActionJobOwnershipActive || ticketActionV3Snapshot.target == TicketVisualActionTarget.REGISTER_CURRENT.wireName &&
        ticketActionMayPrepareLiveEvidence(ticketActionV3Snapshot,
          activeInput?.mutationMayHaveDispatched == true)) &&
      phoneControlState.registrationCandidateBinding(registrationEvidenceFence(),
        ticketActivationPhysicalTouchFence(PhoneAutomationServiceBridge.currentPhysicalTouchState()),
        userDisplayCaptureEngine.snapshot().restartCount, SystemClock.elapsedRealtime()) == binding

  private suspend fun buildRegistrationCandidate(binding: TicketRegistrationCandidateBinding): TicketRegistrationCandidate? = coroutineScope {
    if (!registrationCandidateBindingIsCurrent(binding)) return@coroutineScope null
    val dated = async {
      phoneControlState.registrationPreparationSnapshot(binding, SystemClock.elapsedRealtime())?.validityProof?.takeIf {
        SystemClock.elapsedRealtime() - it.captureStartUs / 1_000L in 0 until 2_000L
      } ?: run {
        awaitStableTicketVisualActionObservation("ticket_registration_candidate", TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS,
          navigationProof = true, publishDiagnostics = false, actionTiming = null,
          onFullCaptureRequested = registrationPreparations::fullProofRequested)
      }
    }
    val input = async {
      PhoneAutomationServiceBridge.awaitStableTicketInputFence(TicketScreenConfig.VIVI_PACKAGE,
        timeoutMillis = TICKET_SLIDER_ACCESSIBILITY_RECONNECT_TIMEOUT_MILLIS)
    }
    val proof = dated.await() ?: return@coroutineScope null
    val inputFence = input.await() ?: return@coroutineScope null
    if (!registrationCandidateBindingIsCurrent(binding) ||
      !PhoneAutomationServiceBridge.ticketInputFenceIsCurrent(inputFence) ||
      !registrationCandidateBindingIsCurrent(binding) ||
      !phoneControlState.recordRegistrationDateProof(binding, proof, SystemClock.elapsedRealtime())) return@coroutineScope null
    phoneControlState.awaitRegistrationEvidence(binding.revision, ::registrationEvidenceFence, SystemClock::elapsedRealtime,
      TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS) {
      userDisplayCaptureEngine.requestTicketCurrentVisualProbe("ticket_registration_candidate_pair")
    } ?: return@coroutineScope null
    if (!registrationCandidateBindingIsCurrent(binding)) return@coroutineScope null
    val snapshot = phoneControlState.registrationPreparationSnapshot(binding, SystemClock.elapsedRealtime()) ?: return@coroutineScope null
    TicketRegistrationCandidate(binding, snapshot.validityProof, snapshot.liveEvidence, inputFence)
  }

  private fun wakeViewerMaintenance() {
    if (serviceLifecycleStopping) return
    viewerMaintenanceWake.trySend(Unit)
    synchronized(viewerMaintenanceWake) {
      if (viewerMaintenanceJob?.isActive == true) return
      viewerMaintenanceJob = serviceScope.launch {
        runTicketViewerMaintenanceLoop(
          stopping = { serviceLifecycleStopping },
          activeDemandUntilMillis = 2001:db8::1tiveViewerDemandUntilMillis,
          maintain = { until ->
            if (until == null) registrationPreparations.cancelBackground()
            if (!ticketActionAdmitted() && controlCodePhoneMutationLane.owner == null && viewerPreparationEligible()) {
              currentRegistrationCandidateBinding(forViewerVerification = true)?.let { binding ->
                registrationPreparations.start(binding) { buildRegistrationCandidate(binding) }.let { producer ->
                  if (producer.isActive && observedViewerPreparation !== producer) {
                    observedViewerPreparation = producer
                    producer.invokeOnCompletion { viewerMaintenanceWake.trySend(Unit) }
                  }
                }
              }
            }
          },
          nowMillis = SystemClock::elapsedRealtime,
          nextWakeMillis = { deadline, _ ->
            val retryDue = currentRegistrationCandidateBinding(forViewerVerification = true)
              ?.let { registrationPreparations.backgroundRetryAtMillis(it) }
            minOf(deadline, retryDue ?: deadline)
          },
          wake = viewerMaintenanceWake
        )
      }
    }
  }

  private fun cancelInactivityTimer() {
    synchronized(inactivityStateLock) {
      inactivityJob?.cancel()
      inactivityJob = null
    }
  }

  private fun startForegroundGuard() {
    viviForegroundGraceUntilMillis = SystemClock.elapsedRealtime() + VIVI_FOREGROUND_GRACE_MILLIS
    cachedForegroundViolationReason = null
    cachedForegroundCheckedAtMillis = 0L
    if (foregroundGuardJob?.isActive == true) {
      return
    }
    foregroundGuardJob = serviceScope.launch {
      delay(VIVI_FOREGROUND_INITIAL_DELAY_MILLIS)
      while (streamActive) {
        controlCodePhoneMutationLane.tryWithOwnership(ControlCodePhoneMutationLane.Owner.FOREGROUND) {
          val violation = foregroundViolationReason()
          cacheForegroundViolation(violation)
          if (!controlSensitiveWindowActive() && !isBudgetedTicketState(ticketSessionState) && violation != null) {
            updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, violation)
          }
        }
        delay(VIVI_STABLE_FOREGROUND_CHECK_MILLIS)
      }
      foregroundGuardJob = null
    }
  }

  private fun cancelForegroundGuard() {
    foregroundGuardJob?.cancel()
    foregroundGuardJob = null
    viviForegroundGraceUntilMillis = 0L

    cachedForegroundViolationReason = null
    cachedForegroundCheckedAtMillis = 0L
    controlCodeTransitionGraceUntilMillis = 0L
    controlCodeModeActive = false
  }

  private fun holdTicketScreenAwake(reason: String) {
    val manager = getSystemService(PowerManager::class.java) ?: return
    val touchBrightnessOwner = touchBrightnessOwnsTicketBrightness()
    val existingLock = ticketScreenWakeLock
    val lock = if (existingLock != null && ticketScreenWakeLockUsesTouchBrightnessOwner == touchBrightnessOwner) {
      existingLock
    } else {
      existingLock?.let { oldLock ->
        runCatching {
          if (oldLock.isHeld) {
            oldLock.release()
          }
        }.onFailure { error -> recordTicketEvent("ticket_screen_wake_recreate_release_failed", safeErrorDetail(error)) }
      }
      val flags = if (touchBrightnessOwner) {
        PowerManager.PARTIAL_WAKE_LOCK
      } else {
        PowerManager.SCREEN_BRIGHT_WAKE_LOCK or PowerManager.ACQUIRE_CAUSES_WAKEUP
      }
      manager.newWakeLock(flags, "$packageName:TicketStream").apply {
        setReferenceCounted(false)
        ticketScreenWakeLock = this
        ticketScreenWakeLockUsesTouchBrightnessOwner = touchBrightnessOwner
      }
    }
    runCatching { lock.acquire(TICKET_SCREEN_WAKE_HOLD_MILLIS) }
      .onFailure { error -> recordTicketEvent("ticket_screen_wake_hold_failed", "reason=$reason error=${safeErrorDetail(error)}") }
  }

  private fun releaseTicketScreenAwake() {
    val lock = ticketScreenWakeLock ?: return
    ticketScreenWakeLock = null
    ticketScreenWakeLockUsesTouchBrightnessOwner = null
    runCatching {
      if (lock.isHeld) {
        lock.release()
      }
    }.onFailure { error -> recordTicketEvent("ticket_screen_wake_release_failed", safeErrorDetail(error)) }
  }

  private fun ticketScreenInteractive(): Boolean {
    return getSystemService(PowerManager::class.java)?.isInteractive == true
  }

  private suspend fun wakeTicketScreenForSessionStart(reason: String): Boolean {
    PhoneAutomationServiceBridge.markNonTouchInput("ticket:wake_start:$reason")
    holdTicketScreenAwake(reason)
    val nowMillis = SystemClock.elapsedRealtime()
    val screenAlreadyInteractive = ticketScreenInteractive()
    val shouldSendWakeCommand = !screenAlreadyInteractive
    if (shouldSendWakeCommand) {
      lastTicketScreenWakeAtMillis = nowMillis
      runFastNonTouchWakeScript(
        """
        exec cmd input keyevent KEYCODE_WAKEUP
        """.trimIndent(),
        TICKET_WAKE_COMMAND_TIMEOUT_MILLIS.milliseconds
      )
      PhoneAutomationServiceBridge.markNonTouchInput("ticket:wake_command_complete:$reason")
    }
    val interactive = waitForTicketScreenInteractiveForWake()
    if (interactive) {
      PhoneAutomationServiceBridge.markNonTouchInput("ticket:wake_interactive:$reason")
    } else {
      recordTicketEvent("wake_screen_interactive_timeout", "reason=$reason timeout_ms=$TICKET_WAKE_INTERACTIVE_TIMEOUT_MILLIS")
    }
    return interactive
  }

  private suspend fun waitForTicketScreenInteractiveForWake(): Boolean {
    val deadlineMillis = SystemClock.elapsedRealtime() + TICKET_WAKE_INTERACTIVE_TIMEOUT_MILLIS
    while (SystemClock.elapsedRealtime() <= deadlineMillis) {
      if (ticketScreenInteractive()) {
        return true
      }
      delay(TICKET_WAKE_FAST_POLL_MILLIS)
    }
    return ticketScreenInteractive()
  }

  private fun requestTicketScreenWake(reason: String) {
    PhoneAutomationServiceBridge.markNonTouchInput("ticket:wake_request:$reason")
    holdTicketScreenAwake(reason)
    val now = SystemClock.elapsedRealtime()
    if (now - lastTicketScreenWakeAtMillis < TICKET_SCREEN_WAKE_REQUEST_COOLDOWN_MILLIS) {
      return
    }
    lastTicketScreenWakeAtMillis = now
    serviceScope.launch {
      controlCodePhoneMutationLane.withOwnership(ControlCodePhoneMutationLane.Owner.WAKE) {
        runFastNonTouchInput(
          """
          cmd input keyevent KEYCODE_WAKEUP
          wm dismiss-keyguard >/dev/null 2>&1 || true
          cmd statusbar collapse >/dev/null 2>&1 || true
          """.trimIndent(),
          TICKET_WAKE_COMMAND_TIMEOUT_MILLIS.milliseconds
        )
        PhoneAutomationServiceBridge.markNonTouchInput("ticket:wake_request_complete:$reason")
      }
    }
  }

  private fun cacheForegroundViolation(reason: String?) {
    cachedForegroundViolationReason = reason
    cachedForegroundCheckedAtMillis = SystemClock.elapsedRealtime()
  }

  private suspend fun cachedForegroundViolation(): String? {
    val checkedAt = cachedForegroundCheckedAtMillis
    if (checkedAt <= 0L ||
      SystemClock.elapsedRealtime() - checkedAt > CACHED_FOREGROUND_MAX_AGE_MILLIS
    ) {
      cacheForegroundViolation(foregroundViolationReason(allowStartupSystemUi = false))
    }
    return cachedForegroundViolationReason
  }

  private suspend fun foregroundViolationReason(allowStartupSystemUi: Boolean = true): String? {
    if (!ticketScreenInteractive()) {
      return "screen_not_interactive"
    }
    val output = focusedWindowSnapshot() ?: return "foreground_check_failed"
    val normalized = output.lowercase()
    val now = SystemClock.elapsedRealtime()
    systemEscapeReason(normalized)?.let { reason ->
      if (
        reason == "remote_system_ui_blocked" &&
        allowStartupSystemUi &&
        now < viviForegroundGraceUntilMillis &&
        normalized.contains("systemui")
      ) {
        return null
      }
      return reason
    }
    if (now < viviForegroundGraceUntilMillis) {
      return null
    }
    return if (output.contains(TicketScreenConfig.VIVI_PACKAGE)) null else "left_vivi_app"
  }

  private fun systemEscapeReason(normalizedFocusedWindow: String): String? {
    return when {
      FOCUSED_POWER_TOKENS.any { token -> normalizedFocusedWindow.contains(token) } -> "remote_power_controls_blocked"
      FOCUSED_NETWORK_TOKENS.any { token -> normalizedFocusedWindow.contains(token) } -> "remote_network_controls_blocked"
      FOCUSED_SYSTEM_UI_TOKENS.any { token -> normalizedFocusedWindow.contains(token) } -> "remote_system_ui_blocked"
      else -> null
    }
  }

  private suspend fun focusedWindowSnapshot(): String? {
    val result = foregroundDeviceExecutor.runScript(
      """
      dumpsys window 2>/dev/null | grep -E 'mCurrentFocus|mFocusedApp|topResumedActivity' | head -n 5
      """.trimIndent()
    )
    if (result.ok) {
      return result.stdout
    }
    recordTicketEvent("ticket_foreground_check_failed", safeRootFailure(result))
    return null
  }

  private suspend fun observeViviState(reason: String): TicketViviRecoveryState {
    val visual = awaitStableTicketVisualActionObservation(
      reason = reason, timeoutMillis = TICKET_CURRENT_VIEW_TIMEOUT_MILLIS
    )
    val state = visual?.toRecoveryState() ?: TicketViviRecoveryState.UNKNOWN_VIVI
    viviStateMemory.record(
      state = state, ticketId = null,
      source = if (visual == null) "display_visual_empty" else "display_visual", reason = reason
    )
    return state
  }

  private fun inactivityRemainingMillis(nowMillis: Long = SystemClock.elapsedRealtime()): Long {
    return if (ticketSessionOpen()) {
      TicketInactivityPolicy.remainingMillis(
        lastInputAtMillis = lastViewerInputAtMillis,
        nowMillis = nowMillis
      )
    } else {
      0L
    }
  }

  private fun ensureInactivityTimer() {
    val timerJob = synchronized(inactivityStateLock) {
      if (inactivityJob?.isCompleted == false) {
        null
      } else {
        val job = serviceScope.launch(start = CoroutineStart.LAZY) {
          val runningJob = coroutineContext[Job]
          var capturedTimeoutToken: Pair<Long, Long>? = null
          try {
            while (true) {
              delay(TicketInactivityPolicy.nextTickMillis(inactivityRemainingMillis()))
              if (!ticketSessionOpen()) {
                return@launch
              }
              val timeoutToken = synchronized(inactivityStateLock) {
                val nowMillis = SystemClock.elapsedRealtime()
                val activeViewerDemand = videoClients.isNotEmpty()
                if (
                  inactivityJob === runningJob &&
                  TicketInactivityPolicy.shouldRetain(
                    lastInputAtMillis = lastViewerInputAtMillis,
                    nowMillis = nowMillis,
                    activeViewerDemand = activeViewerDemand
                  )
                ) {
                  lastViewerInputAtMillis = nowMillis
                  viewerInputGeneration += 1L
                  null
                } else if (
                  inactivityJob === runningJob &&
                  TicketInactivityPolicy.shouldStop(
                    lastInputAtMillis = lastViewerInputAtMillis,
                    nowMillis = nowMillis,
                    activeViewerDemand = activeViewerDemand
                  )
                ) {
                  viewerInputGeneration to lastViewerInputAtMillis
                } else {
                  null
                }
              }
              if (timeoutToken != null) {
                recordTicketEvent("ticket_inactivity_timeout")
                capturedTimeoutToken = timeoutToken
                break
              }
            }
          } finally {
            synchronized(inactivityStateLock) {
              if (inactivityJob === runningJob) {
                inactivityJob = null
              }
            }
          }
          capturedTimeoutToken?.let { token ->
            serviceScope.launch {
              val stopped = stopTicketSessionIfStillInactive(
                expectedViewerInputGeneration = token.first,
                expectedLastInputAtMillis = token.second
              )
              if (!stopped && ticketSessionOpen()) {
                ensureInactivityTimer()
              }
            }
          }
        }
        inactivityJob = job
        job
      }
    }
    timerJob?.start()
  }

  private suspend fun suppressBlackoutOverlayForRemote() {
    PhoneAutomationServiceBridge.setBlackoutOverlaySuppressed(true)
    hideBlackoutOverlay()
    refreshPhoneAutomation()
  }

  private fun releaseBlackoutOverlaySuppression() {
    PhoneAutomationServiceBridge.setBlackoutOverlaySuppressed(false)
    refreshPhoneAutomation()
  }

  private suspend fun hideBlackoutOverlay() {
    runCatching {
      PhoneAutomationServiceBridge.setBlackoutOverlayVisible(false)
    }.onFailure { error -> recordTicketEvent("blackout_overlay_hide_failed", safeErrorDetail(error)) }
  }

  private fun ensureEncoderIfPossible() {
    if (ticketColdRestartBlocked) return
    if (!streamActive || (videoClients.isEmpty() && !streamCaptureNeededForControlCodeRequest())) {
      return
    }
    if (activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264 && hardwareCaptureVerified) {
      ensureDisplayCaptureIfPossible()
    }
  }

  private fun prewarmRootHardwareH264CaptureIfPossible(reason: String) {
    if (ticketColdRestartBlocked) return
    if (!streamActive || (videoClients.isEmpty() && !streamCaptureNeededForControlCodeRequest())) {
      return
    }
    if (activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264) {
      ensureDisplayCaptureIfPossible()
    }
  }

  /**
   * A browser request is itself a capture consumer, even before the H.264
   * websocket has attached. Without this demand, a true cold request can
   * start the phone session while the encoder remains idle and then spend the
   * whole preparation budget waiting for visual proof that can never arrive.
   */
  private fun streamCaptureNeededForControlCodeRequest(): Boolean {
    return streamStartAdmission.claimCount() > 0L ||
      ticketVisualActionJobOwnershipActive ||
      ticketVisualActionCaptureLeaseActive ||
      viviReauthCaptureLeaseActive ||
      controlCodeRequestActive()
  }

  private fun ensureDisplayCaptureIfPossible() {
    synchronized(encoderLock) {
      val sourceSize = currentDisplaySize()
      val size = TicketStreamSizing.rootHardwareH264(sourceSize.first, sourceSize.second)
      val previousSize = streamSize
      val previousHealth = userDisplayCaptureEngine.snapshot()
      val streamConfigChanged = streamSizeChanged(previousSize, size)
      val needsNewEpoch = streamEpoch == 0L || streamConfigChanged
      if (needsNewEpoch) {
        resetFrameEpoch("display_hardware_h264_capture_config", active = true)
      }
      streamSize = size
      activeCaptureMode = CAPTURE_MODE_USER_DISPLAY_H264
      lastEncoderStartAtMillis = SystemClock.elapsedRealtime()
      val justSentSameConfig = !needsNewEpoch &&
        lastConfigSentAtMillis > 0L &&
        SystemClock.elapsedRealtime() - lastConfigSentAtMillis <= 1_000L
      if (needsNewEpoch || (!justSentSameConfig && (!previousHealth.active || lastConfigSentAtMillis == 0L))) {
        broadcastConfig(size)
      }
      userDisplayCaptureEngine.start(
        sourceWidth = sourceSize.first,
        sourceHeight = sourceSize.second,
        targetWidth = size.width,
        targetHeight = size.height,
        targetBitrate = TicketScreenConfig.USER_DISPLAY_BITRATE
      )
      scheduleStreamWatchdog()
    }
  }

  private fun streamSizeChanged(previous: TicketStreamSize?, next: TicketStreamSize): Boolean {
    return previous == null ||
      previous.width != next.width ||
      previous.height != next.height ||
      previous.sourceWidth != next.sourceWidth ||
      previous.sourceHeight != next.sourceHeight ||
      previous.sourceLeftCrop != next.sourceLeftCrop ||
      previous.sourceTopCrop != next.sourceTopCrop ||
      previous.sourceRightCrop != next.sourceRightCrop ||
      previous.sourceBottomCrop != next.sourceBottomCrop ||
      previous.sourceVisibleWidth != next.sourceVisibleWidth ||
      previous.sourceVisibleHeight != next.sourceVisibleHeight
  }


  private fun restartActiveStreamEngine(reason: String) {
    TicketStreamStartupRecoveryPolicy.restartIfNeeded(
      lock = encoderLock,
      shouldRestart = {
        // A watchdog and a durable recovery may both observe the old stalled encoder.
        // Recheck after joining its owner: teardown can block before the new start is recorded.
        streamActive && !activeHardwareStreamStartingForRecovery(SystemClock.elapsedRealtime())
      },
      restart = {
        val verifiedBeforeRestart = hardwareCaptureVerified
        lastStreamWatchdogAction = "restart_capture_engine"
        lastStreamWatchdogReason = reason
        lastStreamRecoveryResult = "started"
        lastStreamRecoveryFailureReason = null
        lastStreamRecoveryAtMillis = SystemClock.elapsedRealtime()
        resetFrameEpoch("active_stream_engine_restart_$reason", active = true)
        streamSize?.let(2001:db8::1roadcastConfig)
        when (activeCaptureMode) {
          CAPTURE_MODE_USER_DISPLAY_H264 -> {
            userDisplayCaptureEngine.restart(reason)
            hardwareCaptureVerified = verifiedBeforeRestart
            ensureDisplayCaptureIfPossible()
          }
        }
        scheduleStreamWatchdog()
      }
    )
  }

  private fun scheduleStreamWatchdog() {
    if (
      !streamActive ||
      activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 ||
      (videoClients.isEmpty() && !streamCaptureNeededForControlCodeRequest())
    ) {
      return
    }
    if (streamWatchdogJob?.isActive == true) {
      return
    }
    streamWatchdogStage = "watching"
    streamWatchdogJob = serviceScope.launch {
      while (streamWatchdogShouldRun()) {
        delay(STREAM_WATCHDOG_POLL_MILLIS)
        evaluateStreamWatchdog()
      }
      streamWatchdogStage = "idle"
      streamWatchdogJob = null
    }
  }

  private fun streamWatchdogShouldRun(): Boolean {
    return !ticketColdRestartBlocked && streamActive &&
      activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264 &&
      (videoClients.isNotEmpty() || streamCaptureNeededForControlCodeRequest()) &&
      ticketSessionState != TICKET_SESSION_NEEDS_ATTENTION &&
      lastDisplayCaptureProbeResult != "display_capture_blocked"
  }

  private fun evaluateStreamWatchdog() {
    if (!streamWatchdogShouldRun()) {
      return
    }
    if (controlCodeResultEncoderRefreshActive) {
      streamWatchdogStage = "control_code_result_encoder_refresh"
      return
    }
    if (!hardwareFrameBroadcastAllowed || !hardwareCaptureVerified) {
      streamWatchdogStage = if (hardwareFrameBroadcastAllowed) {
        "waiting_ticket_ready"
      } else {
        "waiting_phone_ready"
      }
      return
    }
    val nowMillis = SystemClock.elapsedRealtime()
    val frameAgeMillis = ageMillis(lastFrameSentAtMillis, nowMillis)
    if (frameAgeMillis != null && frameAgeMillis <= LIVE_FRAME_MAX_AGE_MILLIS) {
      streamWatchdogStage = "healthy"
      if (lastStreamRecoveryResult == "started") {
        lastStreamRecoveryResult = "succeeded"
        lastStreamRecoveryFailureReason = null
      }
      return
    }
    val encoderStartAgeMillis = ageMillis(lastEncoderStartAtMillis, nowMillis)
    if (encoderStartAgeMillis == null || encoderStartAgeMillis < STREAM_WATCHDOG_NO_ENCODER_RESTART_MILLIS) {
      streamWatchdogStage = "waiting_startup"
      return
    }
    val health = userDisplayCaptureEngine.snapshot(nowMillis)
    if (health.active && health.ordinaryCaptureDemandGated && !health.captureFrameExpected) {
      streamWatchdogStage = "demand_idle"
      return
    }
    if (health.active && health.ordinaryCaptureDemandGated &&
      health.captureFrameExpectedAgoMillis?.let { it < STREAM_WATCHDOG_NO_FRAME_RESTART_MILLIS } == true) {
      streamWatchdogStage = "waiting_demanded_frame"
      return
    }
    if (hardwareStartupFirstUsefulFramePending(health)) {
      streamWatchdogStage = "waiting_startup_first_useful_frame"
      return
    }
    val recoveryReason = when {
      !health.active -> "watchdog_no_encoder"
      lastFrameSentAtMillis == 0L && encoderStartAgeMillis >= STREAM_WATCHDOG_NO_FRAME_RESTART_MILLIS -> "watchdog_no_first_frame"
      frameAgeMillis != null && frameAgeMillis >= STREAM_WATCHDOG_STALE_FRAME_RESTART_MILLIS -> "watchdog_stale_visible_frame"
      else -> null
    }
    if (recoveryReason == null) {
      streamWatchdogStage = if (health.active) "waiting_frame" else "waiting_encoder"
      return
    }
    if (lastStreamRecoveryAtMillis > 0L && nowMillis - lastStreamRecoveryAtMillis < STREAM_WATCHDOG_RECOVERY_COOLDOWN_MILLIS) {
      streamWatchdogStage = "cooldown"
      return
    }
    streamWatchdogStage = "recovering"
    restartActiveStreamEngine(recoveryReason)
  }

  private fun configMessage(size: TicketStreamSize, configuredEpoch: Long): () -> String {
    val hardware = userDisplayCaptureEngine.snapshot()
    val codec = TicketScreenConfig.USER_DISPLAY_CODEC_STRING
    val transport = TicketScreenConfig.USER_DISPLAY_TRANSPORT
    val qualityProfile = TicketScreenConfig.USER_DISPLAY_QUALITY_PROFILE
    val captureSource = hardware.captureSource
    val captureMethod = hardware.captureMethod
    val bitrate = TicketScreenConfig.USER_DISPLAY_BITRATE
    val fps = TicketScreenConfig.USER_DISPLAY_FPS
    val feedbackVersion = 1
    val sourceFps = TicketScreenConfig.USER_DISPLAY_FPS
    val keyframeIntervalFrames = 1
    val frameDependencyMode = TicketScreenConfig.USER_DISPLAY_FRAME_DEPENDENCY_MODE
    val keyFrameInterval = TicketScreenConfig.USER_DISPLAY_KEYFRAME_INTERVAL_MILLIS
    val colorCorrection = TicketScreenConfig.USER_DISPLAY_COLOR_CORRECTION
    val colorStandard = TicketScreenConfig.USER_DISPLAY_COLOR_STANDARD
    val captureMode = activeCaptureMode
    return {
      val phoneUptimeMillis = SystemClock.elapsedRealtime()
      """
      {"type":"config","serverVersion":"$SERVER_VERSION","codec":"$codec","transport":"$transport","captureMode":"$captureMode","captureSource":${json.encodeToString(captureSource)},"captureMethod":${json.encodeToString(captureMethod)},"displayCapture":true,"frameEnvelope":"$FRAME_ENVELOPE_VERSION","frameDependencyMode":"$frameDependencyMode","streamEpoch":$configuredEpoch,"phoneUptimeMillis":$phoneUptimeMillis,"controlCodeCandidateVersion":1,"ticketSliderFrameSourceVersion":3,"captureDemandVersion":${TicketCaptureDemandProtocol.VERSION},"captureDemandTtlMillis":${TicketCaptureDemandProtocol.TTL_MILLIS},"qualityProfile":"$qualityProfile","colorCorrection":${json.encodeToString(colorCorrection)},"colorStandard":${json.encodeToString(colorStandard)},"width":${size.width},"height":${size.height},"sourceWidth":${size.sourceWidth},"sourceHeight":${size.sourceHeight},"sourceLeftCrop":${size.sourceLeftCrop},"sourceTopCrop":${size.sourceTopCrop},"sourceRightCrop":${size.sourceRightCrop},"sourceBottomCrop":${size.sourceBottomCrop},"sourceVisibleWidth":${size.sourceVisibleWidth},"sourceVisibleHeight":${size.sourceVisibleHeight},"bitrate":$bitrate,"fps":$fps,"sourceFps":$sourceFps,"keyframeIntervalFrames":$keyframeIntervalFrames,"feedbackVersion":$feedbackVersion,"keyFrameIntervalMillis":$keyFrameInterval}
      """.trimIndent()
    }
  }

  private fun videoConfigSnapshot(size: TicketStreamSize): TicketVideoConfigSnapshot? {
    return synchronized(encoderLock) {
      val epoch = streamEpoch
      if (epoch <= 0L) return@synchronized null
      TicketVideoConfigSnapshot(
        epoch = epoch,
        width = size.width,
        height = size.height,
        message = configMessage(size, epoch)
      )
    }
  }

  private fun broadcastConfig(size: TicketStreamSize) {
    videoClientSnapshot().forEach { sendConfigAndWarmStart(it, size) }
  }

  private fun sendConfigAndWarmStart(client: TicketWebSocket, size: TicketStreamSize) {
    synchronized(encoderLock) {
      val config = videoConfigSnapshot(size) ?: return
      videoSendStates[client]?.configure(config.epoch, config.message)
    }
  }

  private fun newVideoDeliveryWriter(client: TicketWebSocket) = TicketVideoDeliveryWriter(
    scope = serviceScope,
    maxFrameBytes = VIDEO_CLIENT_MAX_FRAME_BYTES,
    timeoutMillis = VIDEO_CLIENT_SLOW_CLOSE_MILLIS,
    nowMillis = SystemClock::elapsedRealtime,
    sendConfig = { message, current -> client.sendConfigAndAllowBinaryIf(message, current) },
    sendFrame = { frame, current ->
      val notice = frame.candidate?.notice() ?: frame.sliderMark?.let { mark ->
        val bounds = mark.bounds
        """{"type":"ticket_slider_frame","version":3,"pictureContext":"${mark.pictureContext}","streamEpoch":${frame.epoch},"frameSequence":${frame.sequence},"contextRevision":${json.encodeToString(mark.contextRevision)},"leftBasisPoints":${bounds.leftBasisPoints},"topBasisPoints":${bounds.topBasisPoints},"rightBasisPoints":${bounds.rightBasisPoints},"bottomBasisPoints":${bounds.bottomBasisPoints}}"""
      }
      if (notice == null) client.sendBinaryIf(frame.bytes, current)
      else client.sendAnnouncedBinaryIf(notice, frame.bytes, current)
    },
    onConfigured = {
      lastConfigSentAtMillis = SystemClock.elapsedRealtime()
      sendCachedKeyFrameOrRequest(client, "video_client_config_ready")
    },
    onFailure = { reason ->
      client.close()
      recordTicketEvent("video_client_delivery_failed", "reason=$reason")
    },
    requestRefresh = { userDisplayCaptureEngine.requestImmediateRefresh("video_client_invalid_frame") },
    sendControl = client::sendTextIf
  )

  private fun sendCachedKeyFrameOrRequest(client: TicketWebSocket, reason: String = "video_client_request"): Boolean {
    if (activeCaptureMode == CAPTURE_MODE_IDLE) {
      requestKeyFrame(reason)
      return false
    }
    val cached = latestKeyFrame
    val sourceTail = synchronized(encoderLock) {
      streamEpoch to frameSequence
    }
    val ageMillis = cached?.let { ageMillis(it.cachedAtMillis, SystemClock.elapsedRealtime()) }
    if (
      cached != null &&
      cached.epoch == sourceTail.first &&
      cached.sequence == sourceTail.second &&
      ageMillis != null &&
      ageMillis <= ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
    ) {
      sentFrames += 1
      lastFrameSentAtMillis = SystemClock.elapsedRealtime()
      sendVideoFrame(
        client = client,
        frame = cached.envelope,
        keyFrame = true,
        epoch = cached.epoch,
        sequence = cached.sequence,
        sliderMark = cached.sliderMark
      )
      return true
    }
    requestKeyFrame(reason)
    return false
  }

  private fun broadcastFrame(
    sourceFrame: TicketDisplayCaptureFrame,
    acceptedGeneration: TicketVideoFrameGeneration
  ): TicketVideoDeliveryFrame? {
    val sentAtMillis = SystemClock.elapsedRealtime()
    val deliveryFrame = synchronized(encoderLock) {
      val currentSize = streamSize
      if (
        !streamActive ||
        activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264 ||
        !userDisplayCaptureEngine.isCurrentCaptureGeneration(sourceFrame) ||
        !acceptedGeneration.matches(
          currentEpoch = streamEpoch,
          currentWidth = currentSize?.width,
          currentHeight = currentSize?.height
        )
      ) {
        return@synchronized null
      }
      val epoch = streamEpoch
      if (epoch <= 0L) return@synchronized null
      frameSequence += 1
      val sequence = frameSequence
      val candidate = synchronized(controlCodeBrowserCaptureLock) {
        controlCodeCaptureWait?.takeIf { !it.acknowledgement.isCompleted }?.handoff
          ?.offer(sourceFrame, epoch, sequence, sentAtMillis)
      }
      if (candidate != null) controlCodeResultEncoderRefreshActive = true
      val sliderMark = if (candidate == null) phoneControlState.sliderFrameMarkFor(sourceFrame, epoch, sentAtMillis, sequence) else null
      val frame = TicketTsf3FrameEnvelope.encode(
        sourceFrame.keyFrame,
        epoch,
        sequence,
        sourceFrame.captureAttemptId,
        sourceFrame.codecGeneration,
        sourceFrame.captureStartUs,
        sourceFrame.captureCompleteUs,
        sourceFrame.codecInputUs,
        sourceFrame.codecOutputUs,
        sourceFrame.recordEmissionUs,
        0L,
        0L,
        sourceFrame.payload
      )
      clearStartupDisconnectGrace()
      lastFrameSentAtMillis = sentAtMillis
      if (sourceFrame.keyFrame) {
        latestKeyFrame = TicketCachedKeyFrame(
          epoch = epoch,
          sequence = sequence,
          envelope = frame,
          cachedAtMillis = sentAtMillis,
          captureStartUs = sourceFrame.captureStartUs,
          sliderMark = sliderMark
        )
      }
      TicketVideoDeliveryFrame(
        bytes = frame,
        keyFrame = sourceFrame.keyFrame,
        epoch = epoch,
        sequence = sequence,
        candidate = candidate,
        sliderMark = sliderMark
      )
    } ?: return null
    sentFrames += 1
    if (deliveryFrame.sequence == 1L) recordTicketEvent("startup_phase_broadcast", "")
    videoClientSnapshot().forEach { client ->
      sendVideoFrame(
        client = client,
        frame = deliveryFrame.bytes,
        keyFrame = deliveryFrame.keyFrame,
        epoch = deliveryFrame.epoch,
        sequence = deliveryFrame.sequence,
        candidate = deliveryFrame.candidate,
        sliderMark = deliveryFrame.sliderMark
      )
    }
    return deliveryFrame
  }

  private fun sendVideoFrame(
    client: TicketWebSocket,
    frame: ByteArray,
    keyFrame: Boolean,
    epoch: Long,
    sequence: Long,
    candidate: TicketControlCodeCandidate? = null,
    sliderMark: TicketSliderFrameMark? = null
  ) {
    videoSendStates[client]?.offer(TicketVideoDeliveryFrame(frame, keyFrame, epoch, sequence, candidate, sliderMark))
  }

  private var lastStartupReceivedCaptureGeneration = 0L

  private suspend fun handleRootHardwareH264CaptureFrame(frame: TicketDisplayCaptureFrame) {
    val acceptedGeneration = synchronized(encoderLock) {
      // The engine's earlier read-side check can precede a wait behind recovery teardown.
      // Revalidate the same source fence before this callback can take the replacement epoch.
      if (!userDisplayCaptureEngine.isCurrentCaptureGeneration(frame)) {
        return@synchronized null
      }
      if (!frame.keyFrame) {
        droppedVideoFrames += 1L
        userDisplayCaptureEngine.requestImmediateRefresh("service_rejected_unexpected_delta")
        return@synchronized null
      }
      if (!streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264) {
        null
      } else {
        val currentSize = streamSize
        val generation = TicketVideoFrameGeneration(streamEpoch, frame.width, frame.height)
        // Configuration owns the epoch. An early armed-capture frame must not
        // create one before the configuration has been queued for the viewers.
        if (!generation.matches(streamEpoch, currentSize?.width, currentSize?.height)) {
          return@synchronized null
        }
        encodedFrames += 1
        if (lastStartupReceivedCaptureGeneration != frame.captureGeneration) {
          lastStartupReceivedCaptureGeneration = frame.captureGeneration
          val now = SystemClock.elapsedRealtime()
          val preparationAge = userDisplayCaptureEngine.snapshot(now).lastStartAgoMillis
          val captureAge = (now - frame.captureStartUs / 1_000L).takeIf { frame.captureStartUs > 0L && it >= 0L }
          recordTicketEvent("startup_phase_received", listOfNotNull(
            preparationAge?.takeIf { it >= 0L }?.let { "elapsed_ms=$it" },
            captureAge?.let { "duration_ms=$it" }
          ).joinToString(" "))
        }
        generation
      }
    }
    if (acceptedGeneration == null) {
      return
    }
    if (!hardwareFrameBroadcastAllowed) {
      return
    }
    val latest = phoneControlState.updates.value
    if (frame.controlProof == null && (latest.observation?.captureStartUs ?: 0L) < frame.captureStartUs &&
      activeViewerDemandUntilMillis() != null) {
      // Give the classifier on this already captured picture a bounded head start.
      sliderFrameExactJoinWaits.incrementAndGet()
      val joined = withTimeoutOrNull(25L) {
        phoneControlState.updates.first { (it.observation?.captureStartUs ?: 0L) >= frame.captureStartUs }
      }
      if (joined == null) sliderFrameExactJoinTimeouts.incrementAndGet()
    }
    val firstVisibleFrame = sentFrames == 0L
    broadcastFrame(
      sourceFrame = frame,
      acceptedGeneration = acceptedGeneration
    ) ?: return
    if (hardwareCaptureVerified || firstVisibleFrame) {
      if (lastStreamRecoveryResult == "started") {
        lastStreamRecoveryResult = "succeeded"
        lastStreamRecoveryFailureReason = null
        lastStreamRecoveryAtMillis = SystemClock.elapsedRealtime()
        streamWatchdogStage = "healthy"
      }
    }
    if ((firstVisibleFrame || ticketSessionState == TICKET_SESSION_STARTING) && hardwareCaptureVerified) {
      updateTicketSessionState(TICKET_SESSION_LIVE, "display_capture_h264_first_visible_frame")
      lastMessage = "Ticket session is active through hardware H.264 capture"
    }
    if (encodedFrames <= SECURE_CAPTURE_PROBE_START_FRAME_COUNT) {
      scheduleDisplayCaptureProbe("display_capture_h264_frame")
    }
  }

  private fun scheduleDisplayCaptureProbe(reason: String) {
    if (!streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264) {
      return
    }
    val nowMillis = SystemClock.elapsedRealtime()
    if (rootH264BlankProbeJob?.isActive == true) {
      return
    }
    val lastProbeAge = ageMillis(lastRootH264BlankProbeAtMillis, nowMillis)
    if (lastProbeAge != null && lastProbeAge < SECURE_CAPTURE_PROBE_MIN_INTERVAL_MILLIS) {
      return
    }
    if (recentVisibleSecureCaptureProbeStillFresh(nowMillis)) {
      return
    }
    rootH264BlankProbeJob = serviceScope.launch {
      delay(SECURE_CAPTURE_PROBE_DELAY_MILLIS)
      if (!streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264) {
        rootH264BlankProbeJob = null
        return@launch
      }
      lastRootH264BlankProbeAtMillis = SystemClock.elapsedRealtime()
      val visible = verifyRootHardwareSecureCapturePixelsVisible(reason)
      if (visible) {
        lastDisplayCaptureProbeResult = "visible"
        lastRootH264VisibleProbePassedAtMillis = SystemClock.elapsedRealtime()
        rootH264BlankProbeJob = null
        return@launch
      }
      lastDisplayCaptureProbeResult = "display_capture_blocked"
      streamWatchdogStage = "blocked"
      lastStreamWatchdogAction = "display_capture_blocked"
      lastStreamWatchdogReason = reason
      lastStreamRecoveryResult = "failed"
      lastStreamRecoveryFailureReason = "display_capture_blocked"
      lastStreamRecoveryAtMillis = SystemClock.elapsedRealtime()
      recordTicketEvent("stream_recovery_failed", "reason=$reason failure=display_capture_blocked clients=${videoClients.size}")
      userDisplayCaptureEngine.stopAndJoin("display_capture_blocked:$reason")
      streamActive = false
      hardwareCaptureVerified = false
      hardwareFrameBroadcastAllowed = false
      activeCaptureMode = CAPTURE_MODE_IDLE
      resetFrameEpoch("display_capture_blocked:$reason", active = false)
      updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, "display_capture_blocked")
      lastMessage = "ViVi is protected from capture; stream was stopped"
      recordTicketEvent("display_capture_blocked", reason)
      rootH264BlankProbeJob = null
    }
  }

  private fun recentVisibleSecureCaptureProbeStillFresh(nowMillis: Long): Boolean {
    if (lastDisplayCaptureProbeResult != "visible") {
      return false
    }
    val visibleAge = ageMillis(lastRootH264VisibleProbePassedAtMillis, nowMillis) ?: return false
    return visibleAge <= SECURE_CAPTURE_VISIBLE_PROBE_REUSE_MILLIS
  }

  private fun requestKeyFrame(reason: String = "browser_request") {
    if (!streamActive || activeCaptureMode == CAPTURE_MODE_IDLE) {
      pendingRootHardwareH264KeyFrame.offer(reason)
      return
    }
    if (reason == "viewport_changed" && activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264) {
      ensureDisplayCaptureIfPossible()
    }
    if (activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264) {
      userDisplayCaptureEngine.requestKeyFrame(reason)
    }
  }

  private fun hardwareStartupFirstUsefulFramePending(health: TicketHardwareH264Health): Boolean {
    return TicketStreamStartupRecoveryPolicy.waitingForFirstUsefulFrame(
      encoderActive = health.active,
      encoderState = health.state,
      encoderStartAgeMillis = health.lastStartAgoMillis,
      lastFrameAgeMillis = health.lastFrameAgoMillis,
      lastFrameSourceToServiceMillis = health.lastFrameSourceToServiceMillis,
      graceMillis = STREAM_WATCHDOG_STARTUP_FIRST_USEFUL_FRAME_GRACE_MILLIS,
      sourceUsefulnessMillis = ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
    )
  }

  private fun nextClientGeneration(): Long {
    return clientGenerationCounter.incrementAndGet()
  }

  private fun closeDuplicateViewerClients() {
    videoClientSnapshot().forEach(TicketWebSocket::close)
  }

  private fun videoClientSnapshot(): List<TicketWebSocket> {
    return synchronized(videoClients) {
      videoClients.toList()
    }
  }

  private fun closeAllClients(reason: String) {
    val clients = videoClientSnapshot()
    if (clients.isEmpty()) {
      return
    }
    clients.forEach { it.close() }
  }

  private fun cleanupInactiveClientsIfNeeded(reason: String) {
    val startupClientGraceActive = startupDisconnectGraceUntilMillis > SystemClock.elapsedRealtime()
    val protectedControlActive = controlCodeRequestActive()
    if (streamActive ||
      ticketSessionState == TICKET_SESSION_STARTING ||
      totalClientCount() == 0 ||
      startupClientGraceActive ||
      protectedControlActive
    ) {
      return
    }
    closeAllClients("inactive_stream_$reason")
  }

  private fun totalClientCount(): Int = videoClients.size

  private val captureDiagnosticWindow = TicketCaptureDiagnosticWindow()
  private fun recordAcceptedTicketVisualProof(observation: TicketVisualActionObservation, firstCaptureUs: Long,
    diagnostics: Map<String, String>, path: String, detail: String) {
    val span = ((observation.captureStartUs - firstCaptureUs) / 1_000L).takeIf {
      firstCaptureUs > 0L && firstCaptureUs < observation.captureStartUs && it in 0L..60_000L
    }
    recordTicketEvent("recovery_visual_proof", "proof_path=$path observed_screen=${observation.state.wireName} " +
      "available=${observation.backBounds != null} " +
      "observed_age_ms=${(SystemClock.elapsedRealtime() - observation.captureStartUs / 1_000L).coerceAtLeast(0L)} " +
      (span?.let { "pair_span_ms=$it " } ?: "") + detail + " " +
      diagnostics.entries.joinToString(" ") { "${it.key}=${it.value}" })
  }

  private fun recordTicketEvent(event: String, detail: String = "") {
    val fields = TicketTracePrivacy.allowlistedFields(detail).toMutableMap()
    if (event.startsWith("display_capture_monitoring_") && event.endsWith("_failed")) {
      val skipped = captureDiagnosticWindow.admit("$event:${fields["exit_code"].orEmpty()}",
        SystemClock.elapsedRealtime()) ?: return
      fields["suppressed_count"] = skipped.toString()
    }
    enqueueTicketSpacetimeTraceEvent(event.take(96), fields, "")
  }

  private fun enqueueTicketSpacetimeTraceEvent(
    event: String,
    detailFields: Map<String, String>,
    traceId: String
  ) {
    ticketSpacetimeWorker?.recordDiagnostic(event, detailFields, traceId)
  }

  private fun safeErrorDetail(error: Throwable): String {
    return (error.message ?: error::class.java.simpleName)
      .split(Regex("\\s+"))
      .joinToString(" ")
      .take(MAX_TICKET_EVENT_DETAIL_BYTES)
  }

  private fun safeRootFailure(result: DeviceResult): String {
    return (result.stderr.ifBlank { result.stdout }.ifBlank { "exit_code=${result.exitCode}" })
      .split(Regex("\\s+"))
      .joinToString(" ")
      .take(MAX_TICKET_EVENT_DETAIL_BYTES)
  }



  private fun ageMillis(timestampMillis: Long, nowMillis: Long): Long? {
    return timestampMillis.takeIf { it > 0L }?.let { (nowMillis - it).coerceAtLeast(0L) }
  }

  private fun resetFrameEpoch(reason: String, active: Boolean) {
    synchronized(encoderLock) {
      phoneControlState.invalidateCapture()
      streamEpoch = if (active) {
        SystemClock.elapsedRealtime().coerceAtLeast(streamEpoch + 1)
      } else {
        0L
      }
      frameSequence = 0L
      latestKeyFrame = null
      lastFrameSentAtMillis = 0L
      invalidateVideoDeliveryStatesForEpoch(streamEpoch)
    }
    registrationPreparations.close()
    synchronized(captureDemandSessions) { captureDemandSessions.values.toList() }.forEach { it.clear() }
    wakeViewerMaintenance()
  }

  private fun invalidateVideoDeliveryStatesForEpoch(expectedEpoch: Long) {
    synchronized(videoSendStates) {
      videoSendStates.values.forEach { it.configure(expectedEpoch) }
    }
  }

  private fun streamPipelineSnapshot(nowMillis: Long): TicketStreamPipeline {
    return TicketStreamPipeline(
      videoClients = videoClients.size,
      captureMode = activeCaptureMode,
      streamEpoch = streamEpoch,
      frameSequence = frameSequence,
      lastKeyFrameSequence = latestKeyFrame?.sequence ?: 0L,
      streamConfigured = streamSize != null,
      sentFrames = sentFrames,
      droppedVideoFrames = droppedVideoFrames,
      lastFrameSentAgoMillis = ageMillis(lastFrameSentAtMillis, nowMillis),
      displayCaptureProbeResult = lastDisplayCaptureProbeResult,
      sliderFrameExactJoinWaits = sliderFrameExactJoinWaits.get(),
      sliderFrameExactJoinTimeouts = sliderFrameExactJoinTimeouts.get(),
      sliderFrameLatestObservationAhead = phoneControlState.sliderFrameLatestObservationAhead,
      lastSliderMarkOmission = phoneControlState.lastSliderMarkOmission
    )
  }

  private fun streamVerdict(hardwareCapture: TicketHardwareH264Health, nowMillis: Long): String {
    if (!streamActive) {
      return when (ticketSessionState) {
        TICKET_SESSION_NEEDS_ATTENTION -> "needs_attention"
        TICKET_SESSION_UNAVAILABLE -> "capture_blocked"
        else -> "idle"
      }
    }
    if (ticketSessionState == TICKET_SESSION_NEEDS_ATTENTION || lastDisplayCaptureProbeResult == "display_capture_blocked") {
      return "capture_blocked"
    }
    if (activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264 && hardwareCapture.frames == 0L && hardwareCapture.restartCount > 0L) {
      return "capture_blocked"
    }
    if (lastFrameSentAtMillis > 0L && ageMillis(lastFrameSentAtMillis, nowMillis)?.let { it <= LIVE_FRAME_MAX_AGE_MILLIS } == true) {
      return "live"
    }
    return when (ticketSessionState) {
      TICKET_SESSION_STARTING -> "preparing_phone"
      TICKET_SESSION_SOFT_RECOVERY -> "stale_recovering"
      else -> "waiting_keyframe"
    }
  }

  private fun health(): TicketStreamHealth {
    cleanupInactiveClientsIfNeeded("health")
    val nowMillis = SystemClock.elapsedRealtime()
    val hardwareCapture = userDisplayCaptureEngine.snapshot(nowMillis)
    val vivi = TicketPackageSupport.isInstalled(this, TicketScreenConfig.VIVI_PACKAGE)
    val ok = running.get() && vivi && hardwareCapture.available
    val recoverySnapshot = TicketRecoveryHealth(
      streamStage = streamWatchdogStage,
      lastWatchdogAction = lastStreamWatchdogAction,
      lastStreamRecoveryResult = lastStreamRecoveryResult,
      lastStreamRecoveryReason = lastStreamWatchdogReason,
      lastStreamRecoveryAgoMillis = ageMillis(lastStreamRecoveryAtMillis, nowMillis),
      lastStreamRecoveryFailureReason = lastStreamRecoveryFailureReason,
    )
    val viviHealth = viviStateMemory.health(nowMillis)
    val goalReady = currentViewingGoalReady()
    val goalObservationPaused = !goalReady && hardwareCapture.ordinaryCaptureDemandGated &&
      !hardwareCapture.captureFrameExpected && ticketViewingValidityMatches(phoneControlState.updates.value.observation,
        viewingValidityBaseline, userDisplayCaptureEngine.currentCaptureGeneration)
    return TicketStreamHealth(
      ok = ok,
      serverVersion = SERVER_VERSION,
      phoneUptimeMillis = nowMillis,
      sessionState = ticketSessionState,
      serverRunning = running.get(),
      viviInstalled = vivi,
      streamActive = streamActive,
      streamVerdict = streamVerdict(hardwareCapture, nowMillis),
      clients = totalClientCount(),
      inactivityActive = ticketSessionOpen(),
      inactivityTimeoutMillis = TicketInactivityPolicy.TIMEOUT_MILLIS,
      inactivityRemainingMillis = inactivityRemainingMillis(nowMillis),
      autoStartAllowed = TicketSessionStopPolicy.browserAutoStartAllowedAfterStop(lastSessionStopReason),
      autoStartBlockedReason = lastSessionStopReason?.takeUnless {
        TicketSessionStopPolicy.browserAutoStartAllowedAfterStop(it)
      },
      controlCodeRequest = TicketControlCodeRequestHealth(
        requestId = lastControlCodeRequestId,
        status = lastControlCodeRequestStatus,
        reason = lastControlCodeRequestReason,
        value = null,
        totalDurationMillis = lastControlCodeRequestDurationMillis,
        browserCaptureReason = lastControlCodeBrowserCaptureReason,
        browserCaptureAgoMillis = ageMillis(lastControlCodeBrowserCaptureCompletedAtMillis, nowMillis),
        completedAgoMillis = ageMillis(lastControlCodeRequestCompletedAtMillis, nowMillis),
        duplicateResults = duplicateControlCodeResultCount,
        lastDuplicateRequestId = lastDuplicateControlCodeRequestId,
        lastDuplicateAgoMillis = ageMillis(lastDuplicateControlCodeResultAtMillis, nowMillis)
      ),
      viviReauth = viviReauthState.snapshot.let { snapshot ->
        TicketViviReauthHealth(
          status = snapshot.status,
          phase = snapshot.phase,
          reason = snapshot.reason,
          credentialRevisionObserved = snapshot.credentialRevision.isNotBlank(),
          completedAgoMillis = ageMillis(viviReauthState.completedAtMillis, nowMillis)
        )
      },
      brightnessGuard = TicketBrightnessGuardHealth(
        active = ticketBrightnessGuardActive,
        targetPercent = TICKET_SAFE_DIM_PERCENT,
        currentDisplayPercent = ticketBrightnessGuardCurrentDisplayPercent,
        currentPanelBrightness = ticketBrightnessGuardCurrentPanelBrightness,
        currentPanelMaxBrightness = ticketBrightnessGuardCurrentPanelMaxBrightness,
        lastEnforcedAgoMillis = ageMillis(ticketBrightnessGuardLastEnforcedAtMillis, nowMillis),
        failures = ticketBrightnessGuardFailures,
        lastReason = ticketBrightnessGuardLastReason,
        message = ticketBrightnessGuardLastMessage
      ),
      ticketInputActive = activeInput != null,
      hardwareH264 = hardwareCapture,
      idleRefreshFailure = idleRefreshFailureLatch.health(),
      recovery = recoverySnapshot,
      currentTicketAdoption = currentTicketAdoptionReceipt.takeIf { it.runId.isNotBlank() }
        ?: getSharedPreferences("ticket_self_recovery", Context.MODE_PRIVATE).getString("adoption_latest_receipt", null)?.let {
          runCatching { json.decodeFromString<TicketCurrentAdoptionReceipt>(it) }.getOrNull()?.let { receipt ->
            if (receipt.status == "running" && activeCurrentTicketAdoptionRunId != receipt.runId)
              receipt.copy(status = "unproved", reason = "ticket_adoption_interrupted") else receipt
          } ?: TicketCurrentAdoptionReceipt(status = "unproved", reason = "ticket_adoption_receipt_unproved")
        } ?: TicketCurrentAdoptionReceipt(),
      ticketState = TicketControlStateHealth(
        state = if (ticketSessionState == TICKET_SESSION_LIVE && !goalReady)
          TICKET_SESSION_NEEDS_ATTENTION else ticketSessionState,
        stateAgeMillis = if (ticketSessionState == TICKET_SESSION_LIVE && !goalReady) null
          else ageMillis(ticketSessionStateChangedAtMillis, nowMillis),
        lastReason = if (ticketSessionState == TICKET_SESSION_LIVE && !goalReady)
          if (goalObservationPaused) "ticket_goal_observation_paused" else "ticket_goal_detail_unproved"
          else ticketSessionStateReason
      ),
      viviState = viviHealth,
      streamPipeline = streamPipelineSnapshot(nowMillis),
      message = when {
        !vivi -> "ViVi is not installed from a local Pixel app store yet"
        streamActive -> lastMessage
        activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264 && !hardwareCapture.available -> hardwareCapture.message
        hardwareCapture.available -> lastMessage
        else -> lastMessage
      }
    )
  }

  private fun markTicketNonTouchAction(reason: String) {
    PhoneAutomationServiceBridge.markNonTouchInput("ticket:$reason")
  }

  private fun launchVivi() {
    val launchIntent = packageManager.getLaunchIntentForPackage(TicketScreenConfig.VIVI_PACKAGE)
    if (launchIntent == null) {
      lastMessage = "ViVi launch intent is unavailable"
      return
    }
    markTicketNonTouchAction("vivi_launch")
    try {
      startActivity(launchIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    } finally {
      markTicketNonTouchAction("vivi_launch:complete")
    }
    scheduleTicketBrightnessGuard("vivi_launch")
  }

  private suspend fun launchViviForWake(reason: String) {
    runTicketInputCommand {
      launchVivi()
      DeviceResult(exitCode = 0, stdout = "", stderr = "", command = "vivi_launch", durationMs = 0L)
    }
  }

  private suspend fun viviFocusedForFastPublicOpen(reason: String): Boolean {
    return ticketViviFocusedForFastPublicOpen(
      interactive = ticketScreenInteractive(),
      nativeFocused = {
        val started = SystemClock.elapsedRealtime()
        var focused = false
        try {
          focused = PhoneAutomationServiceBridge.captureTicketInputFence(TicketScreenConfig.VIVI_PACKAGE) != null
          focused
        } finally {
          recordTicketEvent("fast_public_open_focus_native",
            "duration_ms=${SystemClock.elapsedRealtime() - started} ok=$focused")
        }
      },
      rootFocused = {
        val started = SystemClock.elapsedRealtime()
        val focused = focusedWindowSnapshot()?.contains(TicketScreenConfig.VIVI_PACKAGE) == true
        recordTicketEvent("fast_public_open_focus_root",
          "duration_ms=${SystemClock.elapsedRealtime() - started} ok=$focused")
        focused
      }
    )
  }

  private suspend fun prepareViviForDisplayCaptureFastOpen(
    reason: String,
    wakeStartedAtMillis: Long
  ): Boolean {
    val deadline = wakeStartedAtMillis + TICKET_FAST_PUBLIC_OPEN_BUDGET_MILLIS
    var focused = viviFocusedForFastPublicOpen(reason)
    if (!focused && SystemClock.elapsedRealtime() < deadline) {
      launchViviForWake(reason)
      focused = viviFocusedForFastPublicOpen("post_launch:$reason")
    }
    // Foreground proof permits provisional pictures only. Two fresh typed frames own readiness;
    // later mutations still require their separate exact ticket and physical-input fences.
    if (focused && streamActive && activeCaptureMode == CAPTURE_MODE_USER_DISPLAY_H264) {
      hardwareFrameBroadcastAllowed = true
    }
    val observation = if (focused) {
      awaitStableTicketVisualActionObservation(
        reason = "fast_open_visual:$reason",
        timeoutMillis = (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(0L),
        navigationProof = true
      )
    } else null
    val state = if (!focused) TicketViviRecoveryState.OUTSIDE_VIVI
      else observation?.toRecoveryState() ?: TicketViviRecoveryState.UNKNOWN_VIVI
    val pictureReady = observation != null && observation.state != TicketVisualPhoneState.UNKNOWN
    val goalReady = currentViewingGoalReady()
    viviStateMemory.record(state, null, "ticket_action_v3_current_visual", "fast_public_open:$reason")
    updateTicketSessionState(
      if (pictureReady) TICKET_SESSION_LIVE else TICKET_SESSION_NEEDS_ATTENTION,
      if (goalReady) "display_capture_h264_vivi_ready_fast_$reason"
      else if (pictureReady) "display_capture_h264_picture_ready_fast_$reason"
      else "display_capture_h264_fast_open_${state.name.lowercase()}"
    )
    return pictureReady
  }

  private fun currentViewingGoalReady(): Boolean = phoneControlState.viewingGoalReady(viewingValidityBaseline,
    userDisplayCaptureEngine.currentCaptureGeneration, SystemClock.elapsedRealtime())

  private fun scheduleDisplayCaptureStart(reason: String, suppressBlackout: Boolean) {
    // Starting the root encoder does not mutate ViVi. Begin it before the
    // serialized phone-mutation lane starts its current visual
    // proof so fresh frames can be ready as soon as foreground is confirmed.
    val job = synchronized(rootHardwareH264CapturePreparationLock) {
      val existing = rootHardwareH264CapturePreparationJob
      if (existing != null && !existing.isCompleted) {
        return@synchronized null
      }
      prewarmRootHardwareH264CaptureIfPossible("scheduled:$reason")
      serviceScope.launch(start = CoroutineStart.LAZY) {
        try {
          controlCodePhoneMutationLane.withOwnership(ControlCodePhoneMutationLane.Owner.CAPTURE_START) {
            prepareRootHardwareH264CaptureWithPhoneMutationOwnership(reason, suppressBlackout)
          }
        } finally {
          val completingJob = coroutineContext[Job]
          synchronized(rootHardwareH264CapturePreparationLock) {
            if (rootHardwareH264CapturePreparationJob === completingJob) {
              rootHardwareH264CapturePreparationJob = null
            }
          }
        }
      }.also { rootHardwareH264CapturePreparationJob = it }
    }
    job?.start()
  }

  private fun cancelRootHardwareH264CapturePreparation(reason: String) {
    val job = synchronized(rootHardwareH264CapturePreparationLock) {
      rootHardwareH264CapturePreparationJob.also { rootHardwareH264CapturePreparationJob = null }
    }
    if (job != null && !job.isCompleted) {
      job.cancel()
      recordTicketEvent("display_capture_h264_prepare_cancelled", reason)
    }
  }

  private suspend fun cancelAndJoinRootHardwareH264CapturePreparation(reason: String) {
    val job = synchronized(rootHardwareH264CapturePreparationLock) {
      rootHardwareH264CapturePreparationJob.also { rootHardwareH264CapturePreparationJob = null }
    }
    if (job != null && !job.isCompleted) {
      job.cancel()
      recordTicketEvent("display_capture_h264_prepare_cancelled", reason)
      job.join()
      recordTicketEvent("display_capture_h264_prepare_cancelled_joined", reason)
    }
  }

  private suspend fun prepareRootHardwareH264CaptureWithPhoneMutationOwnership(
    reason: String,
    suppressBlackout: Boolean
  ): Boolean = run {
    val modeName = "display_capture_h264"
    if (!streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264) {
      recordTicketEvent("${modeName}_prepare_ignored", "session_inactive_before_prepare:$reason")
      return@run false
    }
    if (hardwareCaptureVerified && hardwareFrameBroadcastAllowed) {
      recordTicketEvent("${modeName}_prepare_reused", reason)
      return@run true
    }
    if (suppressBlackout) {
      suppressBlackoutOverlayForRemote()
    }
    updateTicketSessionState(TICKET_SESSION_STARTING, "${modeName}_prepare_$reason")
    val wakeStartedAtMillis = SystemClock.elapsedRealtime()
    prewarmRootHardwareH264CaptureIfPossible("session_start_prewarm:$reason")
    wakeTicketScreenForSessionStart(reason)
    val prepareResult = prepareViviForDisplayCaptureFastOpen(reason, wakeStartedAtMillis)
    if (!streamActive || activeCaptureMode != CAPTURE_MODE_USER_DISPLAY_H264) {
      recordTicketEvent("${modeName}_prepare_ignored", "session_inactive:$reason")
      return@run false
    }
    if (!prepareResult) {
      userDisplayCaptureEngine.stopAndJoin("phone_not_ready:$reason")
      streamActive = false
      hardwareCaptureVerified = false
      hardwareFrameBroadcastAllowed = false
      activeCaptureMode = CAPTURE_MODE_IDLE
      resetFrameEpoch("phone_not_ready:$reason", active = false)
      lastMessage = "Phone not ready: root could not confirm the ViVi ticket screen"
      return@run false
    }
    hardwareCaptureVerified = true
    hardwareFrameBroadcastAllowed = true
    ensureEncoderIfPossible()
    requestKeyFrame("vivi_ready_encoder_start:$reason")
    updateTicketSessionState(TICKET_SESSION_STARTING, "${modeName}_waiting_first_visible_frame")
    lastMessage = "Waiting for the first visible hardware H.264 frame"
    true
  }

  private suspend fun verifyRootHardwareSecureCapturePixelsVisible(reason: String): Boolean {
    val snapshot = userDisplayCaptureEngine.snapshot()
    val recentFrame = snapshot.lastFrameAgoMillis?.let { it <= SECURE_CAPTURE_PROBE_TIMEOUT_MILLIS } == true
    val visible = snapshot.lastVisibilityCheckResult == "visible" ||
      (snapshot.active && recentFrame && snapshot.blankFrameFailures == 0L)
    return visible
  }



  private suspend fun readBrightnessState(): ScreenBrightnessState? {
    return runCatching {
      val result = deviceExecutor.runScript(ScreenBrightnessControl.buildReadStateScript())
      if (result.ok) {
        ScreenBrightnessControl.parseState(result.stdout)
      } else {
        recordTicketEvent("ticket_brightness_read_failed", safeRootFailure(result))
        null
      }
    }.getOrElse { error ->
      recordTicketEvent("ticket_brightness_read_failed", safeErrorDetail(error))
      null
    }
  }

  private fun readTouchBrightnessRestoreState(): ScreenBrightnessState? {
    return runCatching {
      val snapshot = PhoneAutomationPreferencesStore(this).load()
      if (snapshot.touchBrightnessRestoreMode == null && snapshot.touchBrightnessRestoreValue == null) {
        null
      } else {
        ScreenBrightnessState(
          mode = snapshot.touchBrightnessRestoreMode,
          value = snapshot.touchBrightnessRestoreValue
        )
      }
    }.getOrNull()
  }

  private fun scheduleTicketBrightnessGuard(reason: String) {
    brightnessGuardJob?.cancel()
    if (touchBrightnessOwnsTicketBrightness()) {
      brightnessGuardJob = null
      ticketBrightnessGuardActive = false
      ticketBrightnessGuardLastReason = reason
      ticketBrightnessGuardLastMessage = "Ticket brightness guard parked because touch brightness owns panel brightness"
      releaseTicketScreenAwake()
      serviceScope.launch {
        hideBlackoutOverlay()
      }
      return
    }
    ticketBrightnessGuardActive = true
    ticketBrightnessGuardLastReason = reason
    ticketBrightnessGuardLastMessage = "Ticket brightness guard is enforcing safe dim brightness"
    brightnessGuardJob = serviceScope.launch {
      var previousDelay = 0L
      for (targetDelay in BRIGHTNESS_GUARD_DELAYS_MILLIS) {
        delay(targetDelay - previousDelay)
        previousDelay = targetDelay
        if (!ticketBrightnessGuardShouldContinue()) {
          ticketBrightnessGuardActive = false
          ticketBrightnessGuardLastMessage = "Ticket brightness guard stopped"
          return@launch
        }
        val activeSession = streamActive
        if (activeSession) {
          holdTicketScreenAwake("brightness_guard_$reason")
          if (!ticketScreenInteractive()) {
            requestTicketScreenWake("brightness_guard_$reason")
          }
          hideBlackoutOverlay()
        } else {
          releaseTicketScreenAwake()
          if (ticketBrightnessGuardPausedForPhysicalUse()) {
            ticketBrightnessGuardActive = false
            ticketBrightnessGuardLastMessage = "Ticket brightness guard paused for physical phone use"
            return@launch
          }
        }
        enforceTicketSafeBrightness(reason)
      }
      while (ticketBrightnessGuardShouldContinue()) {
        delay(BRIGHTNESS_GUARD_REPEAT_MILLIS)
        val activeSession = streamActive
        if (activeSession) {
          holdTicketScreenAwake("brightness_guard_$reason")
          if (!ticketScreenInteractive()) {
            requestTicketScreenWake("brightness_guard_$reason")
          }
          hideBlackoutOverlay()
        } else {
          releaseTicketScreenAwake()
          if (ticketBrightnessGuardPausedForPhysicalUse()) {
            ticketBrightnessGuardActive = false
            ticketBrightnessGuardLastMessage = "Ticket brightness guard paused for physical phone use"
            return@launch
          }
        }
        enforceTicketSafeBrightness(reason)
      }
      ticketBrightnessGuardActive = false
      ticketBrightnessGuardLastMessage = "Ticket brightness guard stopped"
    }
  }

  private fun ticketBrightnessGuardShouldContinue(): Boolean {
    if (touchBrightnessOwnsTicketBrightness()) {
      return false
    }
    if (streamActive) {
      return true
    }
    return runCatching { TicketServicePreferencesStore(this).load().enabled }.getOrDefault(false)
  }

  private fun ticketBrightnessGuardPausedForPhysicalUse(): Boolean {
    val snapshot = touchBrightnessSnapshot() ?: return false
    return snapshot.touchBrightnessEnabled && snapshot.touchBrightnessState == TouchBrightnessRuntimeState.BRIGHT
  }

  private fun touchBrightnessSnapshot() = runCatching {
    PhoneAutomationPreferencesStore(this).load()
  }.getOrNull()

  private fun touchBrightnessOwnsTicketBrightness(): Boolean {
    return touchBrightnessSnapshot()?.touchBrightnessEnabled == true
  }

  private suspend fun enforceTicketSafeBrightness(reason: String) {
    if (touchBrightnessOwnsTicketBrightness()) {
      ticketBrightnessGuardActive = false
      ticketBrightnessGuardLastReason = reason
      ticketBrightnessGuardLastMessage = "Ticket brightness guard parked because touch brightness owns panel brightness"
      releaseTicketScreenAwake()
      hideBlackoutOverlay()
      return
    }
    runCatching {
      val result = deviceExecutor.runScript(ScreenBrightnessControl.buildSetPercentScript(TICKET_SAFE_DIM_PERCENT))
      if (result.ok) {
        val current = readBrightnessState()
        ticketBrightnessGuardCurrentDisplayPercent = current?.displayPercentage
        ticketBrightnessGuardCurrentPanelBrightness = current?.panelActualBrightness ?: current?.panelBrightness
        ticketBrightnessGuardCurrentPanelMaxBrightness = current?.panelMaxBrightness
        ticketBrightnessGuardLastEnforcedAtMillis = SystemClock.elapsedRealtime()
        ticketBrightnessGuardLastReason = reason
        ticketBrightnessGuardLastMessage = "Ticket brightness guard enforced safe dim brightness"
      } else {
        ticketBrightnessGuardFailures += 1
        ticketBrightnessGuardLastReason = reason
        ticketBrightnessGuardLastMessage = "Ticket brightness guard failed: ${result.stderr.ifBlank { result.stdout }.take(96)}"
        recordTicketEvent("ticket_brightness_safe_dim_failed", "reason=$reason ${safeRootFailure(result)}")
      }
    }.onFailure { error ->
      ticketBrightnessGuardFailures += 1
      ticketBrightnessGuardLastReason = reason
      ticketBrightnessGuardLastMessage = "Ticket brightness guard failed: ${error.message ?: error::class.java.simpleName}"
      recordTicketEvent("ticket_brightness_safe_dim_failed", "reason=$reason error=${safeErrorDetail(error)}")
    }
  }

  private fun refreshPhoneAutomation() {
    runCatching {
      startService(
        Intent(this, SupervisorService::class.java)
          .setAction(SupervisorService.ACTION_REFRESH_TOUCH_BRIGHTNESS)
      )
    }.onFailure { error -> recordTicketEvent("ticket_phone_automation_refresh_failed", safeErrorDetail(error)) }
  }

  private suspend fun restoreTicketBrightness(reason: String) {
    if (touchBrightnessOwnsTicketBrightness()) {
      ticketBrightnessGuardActive = false
      ticketBrightnessGuardLastReason = reason
      ticketBrightnessGuardLastMessage = "Ticket brightness guard restore skipped because touch brightness owns panel brightness"
      releaseTicketScreenAwake()
      hideBlackoutOverlay()
      return
    }
    val state = ticketBrightnessState ?: readTouchBrightnessRestoreState() ?: return
    val result = deviceExecutor.runScript(ScreenBrightnessControl.buildRestoreScript(state))
    if (result.ok) {
      val current = readBrightnessState()
      ticketBrightnessGuardCurrentDisplayPercent = current?.displayPercentage
      ticketBrightnessGuardCurrentPanelBrightness = current?.panelActualBrightness ?: current?.panelBrightness
      ticketBrightnessGuardCurrentPanelMaxBrightness = current?.panelMaxBrightness
      ticketBrightnessGuardLastEnforcedAtMillis = SystemClock.elapsedRealtime()
      ticketBrightnessGuardLastReason = reason
      ticketBrightnessGuardLastMessage = "Ticket brightness guard restored saved brightness"
    } else {
      recordTicketEvent("ticket_brightness_restore_failed", "reason=$reason ${safeRootFailure(result)}")
    }
  }

  private suspend fun canForwardRemoteInput(): Boolean {
    if (!streamActive) {
      inputGateReason = "no_active_control"
      return false
    }
    if (ticketSessionState == TICKET_SESSION_CONTROL_EXIT) {
      inputGateReason = "remote_input_canceled_after_control_exit"
      recordTicketEvent("remote_input_canceled_after_control_exit", inputGateReason)
      return false
    }
    val violation = cachedForegroundViolation() ?: return true
    inputGateReason = violation
    return false
  }

  private fun markControlCodeTransition(reason: String) {
    pauseForegroundGuardForControlCode(reason)
    controlCodeTransitionGraceUntilMillis = SystemClock.elapsedRealtime() + CONTROL_CODE_TRANSITION_GRACE_MILLIS
    updateTicketSessionState(TICKET_SESSION_CONTROL_TRANSITION, reason)
  }

  private fun pauseForegroundGuardForControlCode(reason: String) {
    val job = foregroundGuardJob
    if (job?.isActive != true) return
    job.cancel()
    foregroundGuardJob = null
  }

  private fun controlSensitiveWindowActive(): Boolean {
    val now = SystemClock.elapsedRealtime()
    return controlCodeModeActive ||
      controlCodeRequestActive() ||
      ticketVisualActionJobOwnershipActive ||
      viviReauthState.snapshot.status == "running" ||
      now < controlCodeTransitionGraceUntilMillis ||
      ticketSessionState == TICKET_SESSION_CONTROL_EXIT
  }

  private fun controlCodeRequestActive(): Boolean {
    val status = lastControlCodeRequestStatus
    return status == "running" || status == "queued" || streamStartAdmission.claimCount() > 0L
  }

  internal fun ticketSpacetimeControlCodeRequestActive(): Boolean {
    return streamStartAdmission.claimCount() > 0L || ticketControlOwnershipActive(
      requestStatus = lastControlCodeRequestStatus,
      pendingBrowserCapture = controlCodeCaptureWait != null,
      controlModeActive = controlCodeModeActive,
      sessionState = ticketSessionState
    )
  }

  private fun markControlCodeModeEntered(reason: String) {
    if (controlCodeModeActive) {
      return
    }
    if (ticketSessionState == TICKET_SESSION_CONTROL_EXIT || ticketSessionState == TICKET_SESSION_NEEDS_ATTENTION) {
      return
    }
    controlCodeModeActive = true
    updateTicketSessionState(TICKET_SESSION_CONTROL_ACTIVE, reason)
  }

  private fun controlCodeCleanupHasInputOwner(): Boolean {
    // The input owner commits the cleanup checkpoint after proving the surface and finishing its command.
    val owned = activeInput != null
    if (!owned) {
      preserveControlCodeCleanupCheckpoint("cleanup_without_input_owner")
      updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, "control_code_cleanup_input_owner_required")
    }
    return owned
  }

  private fun commitControlCodeCleanStateAfterCleanup(
    reason: String,
    finalViviState: TicketViviRecoveryState = TicketViviRecoveryState.TICKET_DETAIL
  ): Boolean {
    // Prove the durable fence clear before discarding the private in-memory identity. If this write
    // fails, the old pending checkpoint and signatures still fence the next control request.
    if (!persistControlCodeSignatureCleanupRequired(false)) {
      recordTicketEvent(
        "control_code_cleanup_checkpoint_clear_unproved",
        "reason=$reason"
      )
      return false
    }
    controlCodeModeActive = false
    activeControlCodeRawDetailAnchor = ""
    activeControlCodeRawDetailState = TicketVisualPhoneState.UNKNOWN
    activeControlCodeVisualResultMode = TicketControlCodeVisualResultMode.NONE
    activeControlCodeVisualSignatureExpiresAtMillis = 0L
    viviStateMemory.record(
      state = finalViviState,
      ticketId = null,
      source = "root",
      reason = "control_exit_cleanup:$reason"
    )
    inputGateReason = "control_exit_popup_closed"
    return true
  }

  private fun publishControlCodeReadyAfterCleanup(requestId: String, publishReady: Boolean) {
    if (streamActive) {
      updateTicketSessionState(TICKET_SESSION_LIVE, "control_exit_popup_closed")
      startForegroundGuard()
    }
    if (publishReady) {
      enqueueTicketCodePublication(TicketCodePublication(
        requestId, TicketCodePublicationKind.READY,
        cleanupRevision = phoneControlState.updates.value.contextRevision
      ))
    }
  }

  private suspend fun releaseControlCodeAutomationForRequest() {
    withContext(NonCancellable) {
      sessionMutex.withLock {
        val remainingClaims = streamStartAdmission.release()
        if (remainingClaims != 0L) return@withLock
        synchronized(ticketActionV3Lock) {
          if (!serviceLifecycleStopping && !ticketVisualActionJobOwnershipActive &&
            ticketSessionState == TICKET_SESSION_LIVE && !controlCodeSignatureCleanupRequired &&
            activeControlCodeKeyboardClamp == null &&
            !ticketSpacetimeControlCodeRequestActive()) {
            phoneControlState.invalidate("ticket_recovery_observation_needed", busy = false)
            userDisplayCaptureEngine.requestTicketReadinessVisualProbePair("control_code_cleanup_readiness")
          }
        }
        if (
          shouldScheduleDisconnectAfterFinalControlClaim(
            remainingClaims = remainingClaims,
            clientCount = totalClientCount(),
            sessionOpen = ticketSessionOpen()
          )
        ) {
          markViewerInput("control_automation_released")
          scheduleClientDisconnectGraceLocked()
        }
      }
    }
  }

  private fun beginControlCodeBrowserCaptureWait(requestId: String) {
    synchronized(controlCodeBrowserCaptureLock) {
      check(controlCodeCaptureWait == null) { "control_code_capture_wait_already_owned" }
      controlCodeCaptureWait = ControlCodeCaptureWait(requestId)
    }
    lastControlCodeBrowserCaptureReason = "waiting"
    lastControlCodeBrowserCaptureCompletedAtMillis = 0L
  }

  private fun clearControlCodeBrowserCaptureWait(requestId: String) {
    synchronized(controlCodeBrowserCaptureLock) {
      controlCodeCaptureWait?.takeIf { it.requestId == requestId }?.let {
        controlCodeCaptureWait = null
        controlCodeResultEncoderRefreshActive = false
        it.acknowledgement.cancel()
      }
    }
  }

  private fun handleControlCodeBrowserCapture(
    requestId: String,
    ok: Boolean,
    reason: String,
    frameEpoch: Long,
    frameSequence: Long
  ) {
    val cleanRequestId = requestId.trim()
    if (cleanRequestId.isBlank()) return
    val ack = ControlCodeBrowserCaptureAck(
      requestId = cleanRequestId,
      ok = ok,
      reason = reason.trim().ifBlank { if (ok) "browser_capture_confirmed" else "browser_capture_failed" },
      frameEpoch = frameEpoch,
      frameSequence = frameSequence,
      receivedAtMillis = SystemClock.elapsedRealtime()
    )
    val accepted = synchronized(controlCodeBrowserCaptureLock) {
      val pending = controlCodeCaptureWait
      // The database can accept an earlier offered picture before a replacement
      // is published. That exact acknowledgement remains valid when it arrives.
      pending?.requestId == cleanRequestId &&
        (!ok || pending.handoff.accepts(frameEpoch, frameSequence, ack.receivedAtMillis)) &&
        pending.acknowledgement.complete(ack)
    }
    if (accepted) {
      lastControlCodeBrowserCaptureReason = ack.reason
      lastControlCodeBrowserCaptureCompletedAtMillis = ack.receivedAtMillis
    }
    recordTicketEvent(
      if (accepted) "control_code_browser_capture_received" else "control_code_browser_capture_ignored",
      "request=$cleanRequestId ok=$ok reason=${ack.reason} epoch=$frameEpoch sequence=$frameSequence"
    )
  }

  private suspend fun waitForControlCodeBrowserCapture(
    requestId: String,
    delivery: FastControlCodeDelivery
  ): ControlCodeBrowserCaptureAck = coroutineScope {
    val pending = synchronized(controlCodeBrowserCaptureLock) {
      requireNotNull(controlCodeCaptureWait?.takeIf { it.requestId == requestId })
    }
    val deadlineMillis = pending.handoff.deadlineMillis

    // The acknowledgement wakes the request immediately, including while an
    // optional replacement picture is being observed. This child never inputs.
    val refresh = launch {
      repeat(5) {
        delay(3_000L)
        if (SystemClock.elapsedRealtime() + 3_000L >= deadlineMillis) return@launch
        val candidate = awaitControlCodeCandidate("result_delivery_refresh",
          minOf(CONTROL_CODE_GENERATED_CLOSE_PROOF_TIMEOUT_MILLIS,
            deadlineMillis - SystemClock.elapsedRealtime())) ?: return@repeat
        publishGeneratedControlCode(requestId, candidate.epoch, candidate.sequence,
          delivery.resultProof, System.currentTimeMillis())
      }
    }
    try {
      val acknowledged = withTimeoutOrNull((deadlineMillis - SystemClock.elapsedRealtime()).coerceAtLeast(0L)) {
        pending.acknowledgement.await()
      }
      val nowMillis = SystemClock.elapsedRealtime()
      acknowledged ?: ControlCodeBrowserCaptureAck(
        requestId, false, "control_code_browser_capture_ack_timeout", 0L, 0L, nowMillis
      ).also {
        lastControlCodeBrowserCaptureReason = it.reason
        lastControlCodeBrowserCaptureCompletedAtMillis = nowMillis
        recordTicketEvent(it.reason, "request=$requestId")
      }
    } finally {
      refresh.cancel()
      withContext(NonCancellable) { refresh.join() }
      controlCodeResultEncoderRefreshActive = false
    }
  }

  private suspend fun handleGenerateControlCode(
    requestId: String,
    digits: String,
    fastRevision: String = ""
  ) {
    val cleanRequestId = requestId.trim()
    val cleanDigits = digits.trim()
    val cleanFastRevision = fastRevision.trim()
    // The scoped Ticket subscription and generate_control_code command identify this operation.
    // Exact phone context, ViVi foreground and protected input are still proved at execution.
    val rejection = when {
      cleanRequestId.isBlank() -> "missing_request_id"
      !CONTROL_CODE_REQUEST_DIGITS_REGEX.matches(cleanDigits) -> "invalid_code"
      else -> null
    }
    if (rejection != null) {
      sendControlCodeFailure(cleanRequestId, rejection, 0L, cleanupPending = false)
      return
    }
    if (controlCodeRequestDuplicateActiveOrCompleted(cleanRequestId)) return
    val expectedPhoneContext = if (cleanFastRevision.startsWith("pc-")) {
      phoneControlState.exactContext(cleanFastRevision, SystemClock.elapsedRealtime())
    } else null
    if (expectedPhoneContext == null) {
      sendControlCodeFailure(cleanRequestId, "phone_control_context_changed", 0L, cleanupPending = false)
      return
    }
    val pendingCleanup = when {
      controlCodeSignatureCleanupRequired -> "control_code_cleanup_pending"
      activeControlCodeKeyboardClamp != null -> "control_code_keyboard_cleanup_pending"
      else -> null
    }
    if (pendingCleanup != null) {
      sendControlCodeFailure(cleanRequestId, pendingCleanup, 0L, cleanupPending = true)
      return
    }

    // Publish ownership before any session-start command can race this request.
    // The Spacetime desired-start lane will then coalesce onto the same phone
    // preparation instead of starting a second probe or session.
    lastControlCodeRequestId = cleanRequestId
    lastControlCodeRequestStatus = "queued"
    lastControlCodeRequestReason = null
    activeControlCodeRawDetailAnchor = ""
    activeControlCodeRawDetailState = TicketVisualPhoneState.UNKNOWN
    activeControlCodeVisualResultMode = TicketControlCodeVisualResultMode.NONE
    activeControlCodeVisualSignatureExpiresAtMillis = 0L
    persistControlCodeSignatureCleanupRequired(false)
    var refreshRequested = false
    var keyboardClampLease: RequestScopedKeyboardClampLease? = null
    var inputGuard: TicketActionTouchGuard? = null
    var controlClaimOwned = false
    var startedAtMillis = 0L
    try {
      sessionMutex.withLock {
        streamStartAdmission.claim()
        controlClaimOwned = true
        clientDisconnectStopJob?.cancel()
        clientDisconnectStopJob = null
      }
      cancelForegroundGuard()
      cancelAndJoinRootHardwareH264CapturePreparation("control_code_request_admitted")
      startedAtMillis = SystemClock.elapsedRealtime()
      // One independent frame may be requested while this request waits for the phone lane.
      // Input still waits for its own mutation lane and physical-touch check.
      refreshRequested = userDisplayCaptureEngine.requestImmediateRefresh("control_code_browser_dispatch")
      controlCodePhoneMutationLane.withOwnership(ControlCodePhoneMutationLane.Owner.CONTROL_CODE) {
        if (controlCodeRequestDuplicateActiveOrCompleted(cleanRequestId)) return@withOwnership
        if (ticketExternalPhoneInputUncertain(loadTicketSelfRecovery(), loadTicketVisualActionJournal())) {
          sendControlCodeFailure(cleanRequestId, TICKET_PENDING_RECOVERY_REASON, startedAtMillis, cleanupPending = false)
          return@withOwnership
        }
        phoneControlState.beginPictureOperation()

        var inputAdmitted = false
        var resultSent = false
        var generatedResultDelivered = false
        var deferredCleanupOk: Boolean? = null
        var deferredPhoneSurfaceCleaned = false
        var deferredCleanupReason = ""
        var cleanupAttemptReason: String? = null
        var browserCaptureFailure: String? = null
        var reason = "control_code_request_session_unavailable"
        try {

        inputGuard = newTouchGuard().also { activeInput = it }
        inputAdmitted = inputGuard.allowsInput()
        if (!inputAdmitted) {
          val failureReason = "phone_control_context_changed"
          lastControlCodeRequestStatus = "failed"
          lastControlCodeRequestReason = failureReason
          lastControlCodeRequestCompletedAtMillis = SystemClock.elapsedRealtime()
          sendControlCodeFailure(
            cleanRequestId, failureReason, startedAtMillis,
            cleanupPending = false
          )
          return@withOwnership
        }

        keyboardClampLease = RequestScopedKeyboardClampLease(
          requestId = cleanRequestId,
          expectedPackageName = TicketScreenConfig.VIVI_PACKAGE,
          commandTimeoutMillis = CONTROL_CODE_KEYBOARD_CLAMP_COMMAND_TIMEOUT_MILLIS,
          onEvent = ::recordTicketEvent
        ).also { lease ->
          // The requester owns the phone input before suppressing the soft keyboard.
          // The final field-tap gate validates the already-owned hidden mode immediately before entry.
          activeControlCodeKeyboardClamp = lease
        }
        val keyboardClampAcquired = keyboardClampLease?.acquire() == true
        lastControlCodeRequestId = cleanRequestId
        lastControlCodeRequestStatus = "running"
        lastControlCodeRequestReason = null
        lastControlCodeRequestDurationMillis = null
        lastControlCodeRequestCompletedAtMillis = 0L
        sendControlCodeProgress(cleanRequestId, "running", "phone_request_started")
        phoneControlState.invalidate("control_code_request", busy = true)
        try {
          if (!keyboardClampAcquired) {
            reason = "control_code_keyboard_clamp_unavailable"
          } else {
          if (canForwardRemoteInput()) {

            beginControlCodeBrowserCaptureWait(cleanRequestId)

            if (!refreshRequested) {
              refreshRequested = userDisplayCaptureEngine.requestImmediateRefresh("control_code_gate_ready")
            }
            val delivery = runFastControlCodeDeliveryForRequest(
              cleanDigits,
              expectedPhoneContext,
              onFirstInput = {
                recordTicketEvent("control_code_first_input",
                  "phone_to_first_input_ms=${SystemClock.elapsedRealtime() - startedAtMillis}")
              }
            )
            reason = delivery.reason
            cleanupAttemptReason = "control_code_request_failed_return_raw"
            if (delivery.ok) {
              lastControlCodeRequestStatus = "running"
              lastControlCodeRequestReason = "generated_cleanup_pending"
              publishGeneratedControlCode(cleanRequestId, delivery.streamEpoch,
                delivery.minFrameSequence, delivery.resultProof, delivery.resultProofAtMillis)
              resultSent = true
              generatedResultDelivered = true
              val capture = waitForControlCodeBrowserCapture(cleanRequestId, delivery)
              cleanupAttemptReason = if (capture.ok) "browser_capture_confirmed" else capture.reason
              browserCaptureFailure = if (capture.ok) null else "browser_capture_failed_${capture.reason}"
            } else {
              sendControlCodeFailure(
                cleanRequestId, reason, startedAtMillis, cleanupPending = true
              )
              resultSent = true
            }
          } else {
            reason = inputGateReason.ifBlank { reason }
          }
          }
        } catch (cancelled: CancellationException) {
          throw cancelled
        } catch (error: Throwable) {
          reason = "control_code_request_failed"
          recordTicketEvent("ticket_control_code_request_failed", "request=$cleanRequestId error=${safeErrorDetail(error)}")
          if (!resultSent) {
            sendControlCodeFailure(
              cleanRequestId, reason, startedAtMillis, cleanupPending = true
            )
            resultSent = true
          }
          cleanupAttemptReason = "control_code_request_exception_return_raw"
          if (generatedResultDelivered) browserCaptureFailure = reason
        } finally {
          clearControlCodeBrowserCaptureWait(cleanRequestId)
        }
        // Cleanup is outside the delivery catch: an uncertain close never starts another close.
        cleanupAttemptReason?.let { cleanupReason ->
          val cleaned = try {
            returnControlCodeSurfaceToRawTicket(
              cleanupReason, generatedResultObserved = generatedResultDelivered
            )
          } catch (cancelled: CancellationException) {
            throw cancelled
          } catch (error: Throwable) {
            recordTicketEvent("control_code_cleanup_failed", safeErrorDetail(error))
            false
          }

          deferredPhoneSurfaceCleaned = cleaned
          deferredCleanupOk = cleaned
          deferredCleanupReason = when {
            !cleaned -> "control_code_cleanup_attention_needed"
            generatedResultDelivered -> "return_to_raw_complete"
            else -> "ticket_detail"
          }
        }
        lastControlCodeRequestDurationMillis = (SystemClock.elapsedRealtime() - startedAtMillis).coerceAtLeast(0L)
        } finally {
          var keyboardClampReleased = true
          val inputFinished = withContext(NonCancellable) {
            keyboardClampReleased = keyboardClampLease?.release(
              "control_code_request_finally"
            ) ?: true
            if (keyboardClampReleased && activeControlCodeKeyboardClamp === keyboardClampLease) {
              activeControlCodeKeyboardClamp = null
            }
            val touchClear = inputGuard?.finish() == true
            if (activeInput === inputGuard) {
              activeInput = null
            }
            PhoneAutomationServiceBridge.clearNonTouchInputTailForBrowserCriticalAction()
            touchClear
          }
          if (inputAdmitted) {
            val safe = inputFinished && keyboardClampReleased
            val committed = safe && deferredPhoneSurfaceCleaned && commitControlCodeCleanStateAfterCleanup(
                "control_code_request:$deferredCleanupReason"
              )
            val afterDispatch = inputGuard?.mutationMayHaveDispatched == true
            val cleanupPending = (afterDispatch && !committed) || !keyboardClampReleased
            if (cleanupPending || (!safe &&
                (deferredCleanupOk != null || controlCodeSignatureCleanupRequired))) {
              preserveControlCodeCleanupCheckpoint(when {
                !keyboardClampReleased -> "control_code_keyboard_restore_unproved"
                !safe -> "control_code_request_unsafe_finalization"
                else -> "control_code_request_checkpoint_clear_unproved:$deferredCleanupReason"
              })
            }
            val failure = when {
              !keyboardClampReleased -> "control_code_keyboard_restore_failed"
              !safe && afterDispatch -> "control_code_cleanup_attention_needed"
              !safe -> "phone_control_context_changed"
              deferredCleanupOk == null -> null
              deferredPhoneSurfaceCleaned && !committed -> "control_code_cleanup_checkpoint_clear_unproved"
              deferredCleanupOk != true || !committed -> deferredCleanupReason
              else -> null
            }
            if (!resultSent) {
              sendControlCodeFailure(
                cleanRequestId, if (safe) reason else failure!!, startedAtMillis, cleanupPending = cleanupPending
              )
            }
            val publishCleanup = deferredCleanupOk != null ||
              (!safe && (!keyboardClampReleased || afterDispatch))
            if (publishCleanup) {
              if (failure == null) publishControlCodeReadyAfterCleanup(
                cleanRequestId, publishReady = generatedResultDelivered && browserCaptureFailure == null
              )
              sendControlCodeCleanup(
                cleanRequestId, failure == null, failure ?: deferredCleanupReason, startedAtMillis
              )
            }
            if (failure != null || (publishCleanup && generatedResultDelivered)) {
              lastControlCodeRequestStatus = if (failure == null && browserCaptureFailure == null) "succeeded" else "failed"
              lastControlCodeRequestReason = failure ?: browserCaptureFailure ?: "generated"
              lastControlCodeRequestCompletedAtMillis = SystemClock.elapsedRealtime()
            }
            if (failure != null) phoneControlState.invalidate(failure, busy = true)
          }
        }
      }
    } catch (error: Throwable) {
      // The inner owner has already finalized keyboard and input ownership. Cancellation
      // before that owner starts must also retire the queued request and its claim.
      if (lastControlCodeRequestId == cleanRequestId &&
        lastControlCodeRequestStatus in setOf("queued", "running")
      ) {
        val cleanupPending = controlCodeSignatureCleanupRequired ||
          activeControlCodeKeyboardClamp != null ||
          inputGuard?.mutationMayHaveDispatched == true
        if (cleanupPending) preserveControlCodeCleanupCheckpoint("control_code_request_interrupted")
        sendControlCodeFailure(
          cleanRequestId, "control_code_request_failed", startedAtMillis,
          cleanupPending = cleanupPending
        )
      }
      throw error
    } finally {
      userDisplayCaptureEngine.clearTransientControlCodeVisualProbes()
      scheduleControlCodeVisualSignatureExpiry()
      if (controlClaimOwned) releaseControlCodeAutomationForRequest()
    }
  }

  private suspend fun runFastControlCodeDeliveryForRequest(
    cleanDigits: String,
    expectedPhoneContext: TicketVisualActionObservation,
    onFirstInput: () -> Unit
  ): FastControlCodeDelivery {
    val transaction = openControlCodePopupFastForRequest(expectedPhoneContext, onFirstInput)
      ?: return FastControlCodeDelivery(false, inputGateReason.ifBlank { "control_code_popup_timeout" })
    if (!enterAndSubmitControlCodeDigitsFastForRequest(cleanDigits, transaction)) {
      return FastControlCodeDelivery(false, inputGateReason.ifBlank { "control_code_input_submit_failed" })
    }
    return waitForGeneratedControlCodeResultAfterSubmit().also {
      if (it.ok) {

        markViewerInput("control_code_request_digits")
      }
    }
  }

  private suspend fun openControlCodePopupFastForRequest(
    expectedPhoneContext: TicketVisualActionObservation,
    onFirstInput: () -> Unit
  ): FastControlCodePopupTransaction? {
    val initialVisualDetail = awaitStableTicketVisualActionObservation(
      "control_code_before_button",
      TICKET_DETAIL_VISUAL_PROOF_TIMEOUT_MILLIS,
      navigationProof = true
    )
    if (initialVisualDetail?.state !in setOf(
        TicketVisualPhoneState.ACTIVATED_DETAIL,
        TicketVisualPhoneState.UNACTIVATED_DETAIL
      )) {
      inputGateReason = "control_code_button_visual_unproved"
      recordTicketEvent("control_code_request_fast_fail", "reason=button_visual_unproved")
      return null
    }
    val visualDetail = initialVisualDetail ?: return null
    if (visualDetail.state != expectedPhoneContext.state ||
      visualDetail.currentAnchor != expectedPhoneContext.currentAnchor
    ) {
      inputGateReason = "phone_control_context_changed"
      return null
    }

    if (!ticketControlCodeDetailAnchorIsValid(visualDetail.currentAnchor)) {
      inputGateReason = "control_code_detail_identity_unproved"
      recordTicketEvent("control_code_request_fast_fail", "reason=detail_identity_unproved")
      return null
    }
    val detectedControlBounds = visualDetail?.controlCodeBounds ?: run {
      inputGateReason = "control_code_button_bounds_unproved"
      return null
    }
    activeControlCodeRawDetailAnchor = visualDetail.currentAnchor
    activeControlCodeRawDetailState = visualDetail.state
    activeControlCodeVisualResultMode = TicketControlCodeVisualResultMode.NONE
    activeControlCodeVisualSignatureExpiresAtMillis = SystemClock.elapsedRealtime() +
      CONTROL_CODE_VISUAL_SIGNATURE_TTL_MILLIS
    if (!persistControlCodeSignatureCleanupRequired(true)) {
      activeControlCodeRawDetailAnchor = ""
      activeControlCodeRawDetailState = TicketVisualPhoneState.UNKNOWN
      activeControlCodeVisualResultMode = TicketControlCodeVisualResultMode.NONE
      activeControlCodeVisualSignatureExpiresAtMillis = 0L
      inputGateReason = "control_code_cleanup_checkpoint_failed"
      return null
    }
    val mappedControlBounds = ticketVisualProbeBoundsToDevice(detectedControlBounds)
    val action = TicketViviPageAction(
      x = (mappedControlBounds.left + mappedControlBounds.right) / 2,
      y = (mappedControlBounds.top + mappedControlBounds.bottom) / 2,
      reason = "control_code_visual_anchor",
      bounds = "${mappedControlBounds.left},${mappedControlBounds.top},${mappedControlBounds.right},${mappedControlBounds.bottom}"
    )
    inputGateReason = action.reason
    markControlCodeTransition("control_code_request_open_popup_detected")
    onFirstInput()
    val tap = runFastNonTouchInput("exec cmd input tap ${action.x} ${action.y}")
    if (!tap.ok) {
      inputGateReason = "control_code_button_tap_failed"
      return null
    }

    val layoutProbe = awaitStableControlCodeSubmitLayout()
    val layout = layoutProbe?.result
    if (layout == TicketControlCodeVisualClassifier.CONTROL_POPUP_STATIC_READY ||
      layout == TicketControlCodeVisualClassifier.CONTROL_POPUP_VALUE_READY
    ) {
      val transaction = visualControlCodePopupTransaction(layoutProbe) ?: run {
        inputGateReason = "control_code_popup_geometry_unproved"
        return null
      }
      markOpenedControlCodePopupTransactionReady(
        source = "rooted_visual_probe",
      )
      return transaction
    }
    inputGateReason = "control_code_popup_bounds_unavailable"
    recordTicketEvent("control_code_request_fast_fail", "reason=popup_bounds_unavailable")
    return null
  }

  private fun scheduleControlCodeVisualSignatureExpiry() {
    val expectedExpiry = activeControlCodeVisualSignatureExpiresAtMillis
    if (!controlCodeSignatureCleanupRequired || expectedExpiry <= 0L) return
    serviceScope.launch {
      val remaining = expectedExpiry - SystemClock.elapsedRealtime()
      if (remaining > 0L) delay(remaining)
      if (controlCodeSignatureCleanupRequired &&
        activeControlCodeVisualSignatureExpiresAtMillis == expectedExpiry &&
        SystemClock.elapsedRealtime() >= expectedExpiry
      ) {
        activeControlCodeRawDetailAnchor = ""
        activeControlCodeRawDetailState = TicketVisualPhoneState.UNKNOWN
        activeControlCodeVisualResultMode = TicketControlCodeVisualResultMode.NONE
        activeControlCodeVisualSignatureExpiresAtMillis = 0L
      }
    }
  }

  private fun persistControlCodeSignatureCleanupRequired(required: Boolean): Boolean {
    val editor = applicationContext.getSharedPreferences(
      CONTROL_CODE_VISUAL_CHECKPOINT_PREFERENCES,
      Context.MODE_PRIVATE
    ).edit().putBoolean(CONTROL_CODE_VISUAL_CHECKPOINT_PENDING_KEY, required)
    // Both setting and clearing this gate are safety decisions. Public readiness may follow a
    // clear, so an asynchronous apply is not strong enough for the finalization boundary.
    if (!editor.commit()) return false
    controlCodeSignatureCleanupRequired = required
    return true
  }

  private fun preserveControlCodeCleanupCheckpoint(reason: String): Boolean {
    val persisted = persistControlCodeSignatureCleanupRequired(true)
    if (!persisted) {
      // Keep the live admission fence closed even if durable storage is temporarily unavailable.
      // The failed durable write is itself a needs-attention condition and must never reopen input.
      controlCodeSignatureCleanupRequired = true
      recordTicketEvent(
        "control_code_cleanup_checkpoint_set_unproved",
        "reason=$reason"
      )
    }
    return persisted
  }

  private suspend fun awaitStableControlCodeSubmitLayout(
    requireGeometry: Boolean = true,
    afterTyping: Boolean = false
  ): TicketControlCodeVisualProbe? {
    var proof = TicketControlCodeSubmitVisualProof()
    val probes = TicketVisualProbeSequence(SystemClock::elapsedRealtime) {
      streamEpoch to userDisplayCaptureEngine.snapshot().restartCount
    }
    val samples = if (afterTyping) CONTROL_CODE_SUBMIT_VISUAL_MAX_SAMPLES
      else CONTROL_CODE_FAST_INTERACTION_RETRY_COUNT + 2
    repeat(samples) { attempt ->
      if (probes.resetIfSourceChanged()) {
        proof = TicketControlCodeSubmitVisualProof()
      }
      val reason = "control_code_popup_visual_${attempt + 1}"
      val request = if (requireGeometry) probes.next(
        single = { userDisplayCaptureEngine.requestControlCodeSubmitPrivateProbe(reason) },
        pair = { userDisplayCaptureEngine.requestControlCodeSubmitPrivateProbePair(reason) }
      ) else SystemClock.elapsedRealtime().let { started ->
        userDisplayCaptureEngine.requestControlCodeSubmitVisualProbe(reason)?.let { it to started }
      }
      val probeId = request?.first
      val started = request?.second ?: SystemClock.elapsedRealtime()
      val current = probeId?.let {
        userDisplayCaptureEngine.awaitControlCodeVisualProbeAfter(started, it, CONTROL_CODE_SUBMIT_VISUAL_PROBE_WAIT_MILLIS)
      }?.takeIf {
        val now = SystemClock.elapsedRealtime()
        probes.isCurrent() &&
          it.captureStartUs / 1_000L >= started && now - it.captureStartUs / 1_000L in 0 until ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
      }
      fun recordProof(proved: Boolean) {
        if (!afterTyping) return
        val state = when {
          probeId == null -> "capture_unavailable"
          current == null -> "capture_missing"
          current.valueSpanRejected -> "value_span_rejected"
          current.result == TicketControlCodeVisualClassifier.CONTROL_POPUP_STATIC_READY -> "static_ready"
          current.result == TicketControlCodeVisualClassifier.CONTROL_POPUP_VALUE_READY -> "value_ready"
          current.result == TicketControlCodeVisualClassifier.CONTROL_POPUP_KEYBOARD_READY -> "keyboard_ready"
          else -> "unknown"
        }
        recordTicketEvent("control_code_submit_visual_$state",
          "count=${attempt + 1} available=${probeId != null} complete=$proved " +
            "popup_input_present=${current?.inputBounds != null} popup_submit_present=${current?.submitBounds != null}")
      }
      if (afterTyping && (probeId == null ||
          current?.result == TicketControlCodeVisualClassifier.CONTROL_POPUP_KEYBOARD_READY)) {
        recordProof(false)
        return null
      }
      // One pair proves the state and exact targets for either the bounded retype
      // or submission; neither uses geometry retained from before typing.
      if (proof.observe(current, requireGeometry, SystemClock.elapsedRealtime())) {
        recordProof(true)
        return current
      }
      if (attempt + 1 == samples) recordProof(false)
      if (attempt + 1 < samples) delay(if (afterTyping) CONTROL_CODE_SUBMIT_VISUAL_SAMPLE_GAP_MILLIS
        else CONTROL_CODE_FAST_POLL_MILLIS)
    }
    return null
  }

  private fun visualControlCodePopupTransaction(
    probe: TicketControlCodeVisualProbe
  ): FastControlCodePopupTransaction? {
    val inputBounds = probe.inputBounds ?: return null
    val submitBounds = probe.submitBounds ?: return null
    fun action(bounds: TicketControlCodeVisualBounds, reason: String): TicketViviPageAction {
      val mapped = controlCodeVisualBoundsToDevice(
        bounds = bounds,
        probeWidth = TicketControlCodeVisualClassifier.SUBMIT_SAMPLE_WIDTH,
        probeHeight = TicketControlCodeVisualClassifier.SUBMIT_SAMPLE_HEIGHT
      )
      return TicketViviPageAction(
        x = (mapped.left + mapped.right) / 2,
        y = (mapped.top + mapped.bottom) / 2,
        reason = reason,
        bounds = "${bounds.left},${bounds.top},${bounds.right},${bounds.bottom}"
      )
    }
    return FastControlCodePopupTransaction(
      input = action(inputBounds, "control_code_visual_input"),
      submit = action(submitBounds, "control_code_visual_submit")
    )
  }

  private fun markOpenedControlCodePopupTransactionReady(
    source: String
  ) {
    inputGateReason = "control_code_popup_transaction_ready:$source"

    markControlCodeModeEntered("control_code_request_popup_transaction_$source")
  }

  private suspend fun enterAndSubmitControlCodeDigitsFastForRequest(
    digits: String,
    transaction: FastControlCodePopupTransaction,
  ): Boolean {
    var typeResult = executeRootControlCodeType(digits, transaction, "control_code_root_input_manager_type")
    if (!typeResult.ok) {
      inputGateReason = "control_code_root_input_manager_type_failed"
      recordTicketEvent(
        "control_code_root_input_manager_type_failed",
        "exit_code=${typeResult.exitCode} timeout=${typeResult.exitCode == 124} duration_ms=${typeResult.durationMs}"
      )
      return false
    }

    var valueProof = awaitStableControlCodeSubmitLayout(afterTyping = true)
    if (valueProof?.result == TicketControlCodeVisualClassifier.CONTROL_POPUP_STATIC_READY) {
      delay(CONTROL_CODE_VALUE_RENDER_RECHECK_SETTLE_MILLIS)

      valueProof = awaitStableControlCodeSubmitLayout(afterTyping = true)
    }
    if (valueProof?.result == TicketControlCodeVisualClassifier.CONTROL_POPUP_STATIC_READY) {
      val retypeTransaction = visualControlCodePopupTransaction(valueProof) ?: return false
      typeResult = executeRootControlCodeType(
        digits,
        retypeTransaction,
        "control_code_root_input_manager_retype"
      )
      valueProof = if (typeResult.ok) {
        awaitStableControlCodeSubmitLayout(afterTyping = true)
      } else {
        recordTicketEvent(
          "control_code_root_input_manager_retype_failed",
          "exit_code=${typeResult.exitCode} timeout=${typeResult.exitCode == 124} duration_ms=${typeResult.durationMs}"
        )
        null
      }
    }
    val submitTransaction = valueProof?.takeIf {
      it.result == TicketControlCodeVisualClassifier.CONTROL_POPUP_VALUE_READY
    }?.let(::visualControlCodePopupTransaction)
    if (submitTransaction == null) {
      inputGateReason = "control_code_submit_target_unproved"
      recordTicketEvent("control_code_submit_target_unproved", "fresh_value_and_ok_geometry_required")
      return false
    }

    val submitted = runFastNonTouchInput(
      "exec cmd input tap ${submitTransaction.submit.x} ${submitTransaction.submit.y}",
      CONTROL_CODE_ROOT_SUBMIT_TIMEOUT_MILLIS.milliseconds
    ).ok
    if (!submitted) {
      recordTicketEvent(
        "control_code_root_submit_dispatch_uncertain",
        "proved_value_submit_tap_unacknowledged; reconciling_visual_state"
      )
    }
    return true
  }

  private suspend fun executeRootControlCodeType(
    digits: String,
    transaction: FastControlCodePopupTransaction,
    reason: String
  ): DeviceResult {
    if (!awaitControlCodeKeyboardClamp(reason)) {
      return DeviceResult(
        exitCode = 43,
        stdout = "",
        stderr = "request-scoped virtual keyboard suppression was not applied",
        command = "keyboard_clamp_gate:$reason",
        durationMs = 0L
      )
    }
    return runSensitiveFastNonTouchScript(
      // The popup and its input geometry were already proved on two fresh visual frames.
      // Re-tapping the header here can dismiss the current modal through its scrim, so the
      // one-shot InputManager helper must focus only the proved input before entering the value.
      command = TicketControlCodeDeviceInput.buildTypeScript(
        digits = digits,
        inputX = transaction.input.x,
        inputY = transaction.input.y
      ),
      timeout = CONTROL_CODE_ROOT_TRANSACTION_TIMEOUT_MILLIS.milliseconds
    )
  }

  private suspend fun awaitControlCodeKeyboardClamp(reason: String): Boolean {
    val lease = activeControlCodeKeyboardClamp
    if (lease == null) {
      recordTicketEvent(
        "keyboard_clamp_gate_failed",
        "reason=$reason request_scoped_lease_missing"
      )
      return false
    }
    val ready = lease.awaitApplied()
    if (!ready) {
      recordTicketEvent(
        "keyboard_clamp_gate_failed",
        "reason=$reason request_scoped_lease_not_ready"
      )
    }
    return ready
  }

  private suspend fun waitForGeneratedControlCodeResultAfterSubmit(): FastControlCodeDelivery {
    var lastState = "unknown"
    val candidate = awaitControlCodeCandidate("control_code_after_submit", CONTROL_CODE_FAST_RESULT_TIMEOUT_MILLIS) {
      lastState = it.result
    }
    if (candidate != null) {
      activeControlCodeVisualResultMode = TicketControlCodeVisualResultMode.GENERATED_WITH_CLOSE
      markControlCodeModeEntered("control_code_request_generated_with_close_after_submit")
      return FastControlCodeDelivery(
        ok = true, reason = "generated", streamEpoch = candidate.epoch, minFrameSequence = candidate.sequence,
        resultProof = "phone_visual_generated_with_close", resultProofAtMillis = System.currentTimeMillis()
      )
    }
    val reason = when (lastState) {
      TicketControlCodeVisualClassifier.CONTROL_POPUP -> "control_code_submit_still_open"
      TicketControlCodeVisualClassifier.RAW_TICKET -> "control_code_not_generated"
      else -> "control_code_generated_state_timeout"
    }
    recordTicketEvent("control_code_generated_state_timeout", "last_state=$lastState")
    return FastControlCodeDelivery(false, reason)
  }

  private suspend fun awaitControlCodeCandidate(
    reason: String,
    timeoutMillis: Long,
    onObservation: (TicketControlCodeVisualProbe) -> Unit = {}
  ): TicketControlCodeCandidate? {
    val pending = synchronized(controlCodeBrowserCaptureLock) { controlCodeCaptureWait } ?: return null
    val handoff = pending.handoff
    val selectionStarted = SystemClock.elapsedRealtime()
    val selection = handoff.beginSelection(selectionStarted) ?: return null
    val probes = TicketVisualProbeSequence(SystemClock::elapsedRealtime) {
      streamEpoch to userDisplayCaptureEngine.snapshot().restartCount
    }
    val deadline = minOf(SystemClock.elapsedRealtime() + timeoutMillis,
      handoff.deadlineMillis.takeIf { it > 0L } ?: Long.MAX_VALUE)
    fun selectedCandidate(): TicketControlCodeCandidate? = handoff.candidate(selection)?.also {
      recordTicketEvent("control_code_generated_private_pair",
        "count=${handoff.earlyEncodedFrames(selection)} duration_ms=${SystemClock.elapsedRealtime() - selectionStarted}")
    }
    try {
      while (SystemClock.elapsedRealtime() < deadline) {
        if (synchronized(controlCodeBrowserCaptureLock) {
            controlCodeCaptureWait !== pending || pending.acknowledgement.isCompleted
          }) return null
        selectedCandidate()?.let { return it }
        if (probes.resetIfSourceChanged()) {
          handoff.observePrivate(selection, null, streamEpoch, SystemClock.elapsedRealtime())
        }
        val (probeId, started) = probes.next(
          single = { started -> userDisplayCaptureEngine.requestControlCodeCleanupPrivateProbe(reason) {
            handoff.requestPrivateProbe(selection, it, started)
          } },
          pair = { started -> userDisplayCaptureEngine.requestControlCodeCleanupPrivateProbePair(reason) {
            handoff.requestPrivateProbe(selection, it.first, started, it.second)
          } }
        ) ?: return null
        val current = userDisplayCaptureEngine.awaitControlCodeVisualProbeAfter(started, probeId,
          minOf(ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS, (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(1L)))
          .takeIf { probes.isCurrent() }
        handoff.observePrivate(selection, current, streamEpoch, SystemClock.elapsedRealtime())
        current?.let(onObservation)
        selectedCandidate()?.let { return it }
        // Re-observe only; a missed picture never authorizes another Submit or input.
        delay(CONTROL_CODE_VISUAL_STATE_RETRY_MILLIS)
      }
      return null
    } finally {
      handoff.endSelection(selection)
    }
  }

  private suspend fun returnControlCodeSurfaceToRawTicket(
    reason: String,
    generatedResultObserved: Boolean = false
  ): Boolean {
    if (!generatedResultObserved) {
      tryDismissOpenControlCodePopupAfterInputFailure(reason)
        ?.let { return it }
      val state = waitForCleanTicketSurfaceFast(reason,
        CONTROL_CODE_FAST_CLEANUP_VERIFY_TIMEOUT_MILLIS, returnOnFreshGeneratedResult = true)
      if (state == TicketViviRecoveryState.TICKET_DETAIL) {
        return controlCodeCleanupHasInputOwner()
      }
      if (state != TicketViviRecoveryState.CONTROL_CODE_RESULT) return false
    }
    return closeGeneratedControlCodeResult(reason)
  }

  private suspend fun tryDismissOpenControlCodePopupAfterInputFailure(
    reason: String
  ): Boolean? {
    val visualResult = awaitStableControlCodeSubmitLayout(requireGeometry = false)?.result
    val popupProof = visualResult in setOf(
      TicketControlCodeVisualClassifier.CONTROL_POPUP_STATIC_READY,
      TicketControlCodeVisualClassifier.CONTROL_POPUP_VALUE_READY,
      TicketControlCodeVisualClassifier.CONTROL_POPUP_KEYBOARD_READY
    )
    if (!popupProof) {
      return null
    }

    recordTicketEvent(
      "control_code_failed_entry_popup_proved",
      "reason=$reason result=$visualResult"
    )
    val dismissed = runFastOneShotControlSurfaceCloseInput("exec cmd input keyevent KEYCODE_BACK").ok
    if (!dismissed) {
      recordTicketEvent("control_code_failed_entry_popup_back_failed", reason)
      return false
    }
    requestKeyFrame("control_code_failed_entry_popup_back")
    val cleanState = waitForCleanTicketSurfaceFast(
      reason = reason,
      timeoutMillis = CONTROL_CODE_FAST_CLEANUP_VERIFY_TIMEOUT_MILLIS
    )
    if (cleanState != TicketViviRecoveryState.TICKET_DETAIL) {
      recordTicketEvent(
        "control_code_failed_entry_popup_back_unproved",
        "state=${cleanState?.name ?: "unavailable"}"
      )
      return false
    }

    return controlCodeCleanupHasInputOwner()
  }

  private suspend fun closeGeneratedControlCodeResult(
    reason: String,
  ): Boolean {

    updateTicketSessionState(TICKET_SESSION_CONTROL_EXIT, reason)

    if (activeControlCodeVisualResultMode !=
      TicketControlCodeVisualResultMode.GENERATED_WITH_CLOSE
    ) {
      recordTicketEvent(
        "control_code_fast_cleanup_close_blocked_unproved",
        "fresh_state=result_mode_unproved source=rooted_visual_probe"
      )
      return false
    }

    val closeProbe = awaitStableGeneratedControlCodeCloseProbe()
    val closeBounds = closeProbe?.closeBounds
    if (closeProbe?.result != TicketControlCodeVisualClassifier.GENERATED || closeBounds == null) {
      recordTicketEvent(
        "control_code_fast_cleanup_close_blocked_unproved",
        "fresh_state=${closeProbe?.result ?: "unknown"} source=rooted_visual_probe"
      )
      return false
    }
    val mapped = controlCodeVisualBoundsToDevice(closeBounds)
    val action = TicketViviPageAction(
      x = (mapped.left + mapped.right) / 2,
      y = (mapped.top + mapped.bottom) / 2,
      reason = "control_code_generated_close_visual",
      bounds = "${mapped.left},${mapped.top},${mapped.right},${mapped.bottom}"
    )
    // Even a failed acknowledgement can follow a dispatched tap. Reconcile
    // its result with fresh pixels; never repeat the close at retained coordinates.
    sendFastGeneratedResultCloseTap(action, "control_code_fast_cleanup_close")
    requestKeyFrame("control_code_fast_cleanup_close")

    val cleanState = waitForCleanTicketSurfaceFast(reason,
      CONTROL_CODE_FAST_CLEANUP_VERIFY_TIMEOUT_MILLIS)
    if (cleanState != TicketViviRecoveryState.TICKET_DETAIL) {
      return false
    }
    val restoredDetail = awaitStableTicketVisualActionObservation(
      "control_code_cleanup_original_detail",
      TICKET_DETAIL_VISUAL_PROOF_TIMEOUT_MILLIS,
      navigationProof = true
    )
    val restoredDetailMismatch = ticketControlCodeRestoredOriginalDetailMismatch(
      restoredDetail,
      activeControlCodeRawDetailAnchor,
      activeControlCodeRawDetailState
    )
    if (restoredDetailMismatch != null) {
      recordTicketEvent(
        "control_code_fast_cleanup_original_detail_unproved",
        "state=${restoredDetail?.state?.wireName ?: "unknown"} dimension=$restoredDetailMismatch"
      )
      return false
    }

    return controlCodeCleanupHasInputOwner()
  }

  private suspend fun awaitStableGeneratedControlCodeCloseProbe(): TicketControlCodeVisualProbe? {
    val proof = TicketGeneratedWithCloseProof()
    val deadlineMillis = SystemClock.elapsedRealtime() +
      CONTROL_CODE_GENERATED_CLOSE_PROOF_TIMEOUT_MILLIS
    val probes = TicketVisualProbeSequence(SystemClock::elapsedRealtime) {
      streamEpoch to userDisplayCaptureEngine.snapshot().restartCount
    }
    repeat(CONTROL_CODE_FAST_INTERACTION_RETRY_COUNT + 2) { attempt ->
      val remainingMillis = deadlineMillis - SystemClock.elapsedRealtime()
      if (remainingMillis <= 0L) return null
      if (probes.resetIfSourceChanged()) {
        proof.observe(null)
      }
      val reason = "control_code_generated_close_${attempt + 1}"
      val (probeId, started) = probes.next(
        single = { userDisplayCaptureEngine.requestControlCodeCleanupPrivateProbe(reason) },
        pair = { userDisplayCaptureEngine.requestControlCodeCleanupPrivateProbePair(reason) }
      ) ?: return@repeat
      val current = userDisplayCaptureEngine.awaitControlCodeVisualProbeAfter(started, probeId,
        minOf(CONTROL_CODE_GENERATED_CLOSE_PROBE_WAIT_MILLIS, remainingMillis))?.takeIf {
          probes.isCurrent() &&
            it.captureStartUs / 1_000L >= started
        }
      if (proof.observe(current, SystemClock.elapsedRealtime())) return current
      val remainingAfterProbeMillis = deadlineMillis - SystemClock.elapsedRealtime()
      if (remainingAfterProbeMillis > 0L) {
        delay(minOf(CONTROL_CODE_FAST_POLL_MILLIS, remainingAfterProbeMillis))
      }
    }
    return null
  }

  private fun controlCodeVisualBoundsToDevice(
    bounds: TicketControlCodeVisualBounds,
    probeWidth: Int = TicketControlCodeVisualClassifier.SAMPLE_WIDTH,
    probeHeight: Int = TicketControlCodeVisualClassifier.SAMPLE_HEIGHT
  ): TicketViviGraphicBounds {
    val (displayWidth, displayHeight) = currentDisplaySize()
    return TicketCaptureGeometry.mapProbeBoundsToDevice(
      bounds = TicketVisualProbeBounds(bounds.left, bounds.top, bounds.right, bounds.bottom),
      probeWidth = probeWidth,
      probeHeight = probeHeight,
      sourceWidth = displayWidth,
      sourceHeight = displayHeight
    )
  }

  private suspend fun sendFastGeneratedResultCloseTap(
    action: TicketViviPageAction,
    commandReason: String
  ): Boolean {
    val closeCommand = "exec cmd input tap ${action.x} ${action.y}"
    val tap = runFastOneShotControlSurfaceCloseInput(closeCommand)
    if (!tap.ok) {
      recordTicketEvent("control_code_fast_cleanup_close_failed", "reason=$commandReason duration_ms=${tap.durationMs}")
      return false
    }

    return true
  }

  private suspend fun waitForCleanTicketSurfaceFast(
    reason: String,
    timeoutMillis: Long,
    returnOnFreshGeneratedResult: Boolean = false
  ): TicketViviRecoveryState? {
    val startedAtMillis = SystemClock.elapsedRealtime()
    val deadlineMillis = startedAtMillis + timeoutMillis.coerceAtLeast(CONTROL_CODE_FAST_CLEANUP_POLL_MILLIS)
    var lastState: TicketViviRecoveryState? = null
    val visualProof = TicketControlCodeCleanupVisualProof(CONTROL_CODE_FAST_CLEANUP_RAW_VISUAL_PROOF_COUNT)
    val probes = TicketVisualProbeSequence(SystemClock::elapsedRealtime) {
      streamEpoch to userDisplayCaptureEngine.snapshot().restartCount
    }
    while (SystemClock.elapsedRealtime() <= deadlineMillis) {
      if (probes.resetIfSourceChanged()) {
        visualProof.observe(null, SystemClock.elapsedRealtime())
      }
      val probeReason = "control_code_cleanup_visual_verify_${visualProof.consecutiveRawTicketSamples + 1}"
      val (visualProbeId, visualProbeStartedAtMillis) = probes.next(
        single = { userDisplayCaptureEngine.requestControlCodeCleanupPrivateProbe(probeReason) },
        pair = { userDisplayCaptureEngine.requestControlCodeCleanupPrivateProbePair(probeReason) }
      ) ?: run {
        recordTicketEvent("control_code_fast_cleanup_visual_unavailable", "reason=$reason")
        return null
      }
      val remainingMillis = (deadlineMillis - SystemClock.elapsedRealtime()).coerceAtLeast(1L)
      val visualProbe = userDisplayCaptureEngine.awaitControlCodeVisualProbeAfter(
        startedAtMillis = visualProbeStartedAtMillis,
        expectedProbeId = visualProbeId,
        timeoutMillis = minOf(CONTROL_CODE_CLEAN_SURFACE_PROBE_WAIT_MILLIS, remainingMillis)
      )?.takeIf {
        val now = SystemClock.elapsedRealtime()
        probes.isCurrent() &&
          it.captureStartUs / 1_000L >= visualProbeStartedAtMillis && it.captureGeneration > 0L &&
          now - it.captureStartUs / 1_000L in 0 until ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
      }
      if (visualProbe == null) {
        visualProof.observe(null, SystemClock.elapsedRealtime())
        continue
      }
      // This compact lane proves only that the result strip/popup is gone for two fresh frames.
      // Ordinary ViVi Aztec payloads rotate, so their full code signature must never gate return
      // to the ticket. Terminal cleanup authority follows below through two agreeing action probes
      // of the exact pre-submit state, static detail anchor, and ViVi control geometry.
      val proofResult = visualProbe.result
      val state = when (proofResult) {
        TicketControlCodeVisualClassifier.RAW_TICKET -> TicketViviRecoveryState.TICKET_DETAIL
        TicketControlCodeVisualClassifier.TICKET_LIST_WITH_REGISTRATION_BUTTON ->
          TicketViviRecoveryState.TICKET_LIST_WITH_CARD
        TicketControlCodeVisualClassifier.GENERATED -> TicketViviRecoveryState.CONTROL_CODE_RESULT
        TicketControlCodeVisualClassifier.CONTROL_POPUP -> TicketViviRecoveryState.CONTROL_CODE_POPUP
        else -> TicketViviRecoveryState.UNKNOWN_VIVI
      }
      val rawTicketConfirmed = visualProof.observe(visualProbe, SystemClock.elapsedRealtime())
      lastState = state
      if (rawTicketConfirmed ||
        (returnOnFreshGeneratedResult && state == TicketViviRecoveryState.CONTROL_CODE_RESULT)
      ) return state
      val sampleGapRemainingMillis = CONTROL_CODE_FAST_CLEANUP_VISUAL_SAMPLE_GAP_MILLIS -
        (SystemClock.elapsedRealtime() - visualProbeStartedAtMillis)
      if (sampleGapRemainingMillis > 0L && SystemClock.elapsedRealtime() < deadlineMillis) {
        delay(minOf(sampleGapRemainingMillis, (deadlineMillis - SystemClock.elapsedRealtime()).coerceAtLeast(1L)))
      }
    }
    val durationMillis = (SystemClock.elapsedRealtime() - startedAtMillis).coerceAtLeast(0L)
    recordTicketEvent(
      "control_code_fast_cleanup_visual_inconclusive",
      "reason=$reason state=${lastState?.name ?: "unavailable"} duration_ms=$durationMillis"
    )
    return if (lastState == TicketViviRecoveryState.TICKET_DETAIL) null else lastState
  }

  private fun publishGeneratedControlCode(
    requestId: String, epoch: Long, sequence: Long, proof: String, proofAtMillis: Long
  ) {
    enqueueTicketCodePublication(TicketCodePublication(
      requestId, TicketCodePublicationKind.GENERATED, status = "succeeded", reason = "generated",
      cleanupPending = true, epoch = epoch, sequence = sequence, proof = proof,
      proofAt = if (proofAtMillis > 0) Instant.ofEpochMilli(proofAtMillis).toString() else ""
    ))
  }

  private fun sendControlCodeFailure(
    requestId: String, reason: String, startedAtMillis: Long, cleanupPending: Boolean
  ) {
    val nowMillis = SystemClock.elapsedRealtime()
    val duration = if (startedAtMillis > 0) (nowMillis - startedAtMillis).coerceAtLeast(0) else 0
    lastControlCodeRequestId = requestId.takeIf { it.isNotBlank() }
    lastControlCodeRequestStatus = "failed"
    lastControlCodeRequestReason = reason
    lastControlCodeRequestDurationMillis = duration
    lastControlCodeRequestCompletedAtMillis = nowMillis
    enqueueTicketCodePublication(TicketCodePublication(
      requestId, TicketCodePublicationKind.FAILURE, status = "failed", reason = reason,
      cleanupPending = cleanupPending
    ))
    recordTicketEvent("control_code_final_state",
      "request=$requestId status=failed reason=$reason duration_ms=$duration cleanup_pending=$cleanupPending")
    if (!cleanupPending && streamActive) startForegroundGuard()
  }

  private fun sendControlCodeProgress(requestId: String, status: String, reason: String) {
    enqueueTicketCodePublication(TicketCodePublication(
      requestId.trim(), TicketCodePublicationKind.PROGRESS, status = status, reason = reason,
      cleanupPending = status == "generated"
    ))
  }

  private fun sendControlCodeCleanup(requestId: String, ok: Boolean, reason: String, startedAtMillis: Long) {
    if (!ok) lastControlCodeRequestReason = reason
    enqueueTicketCodePublication(TicketCodePublication(
      requestId, TicketCodePublicationKind.CLEANUP, status = if (ok) "" else "failed",
      reason = reason, cleanupPending = !ok
    ))
    val duration = if (startedAtMillis > 0) {
      (SystemClock.elapsedRealtime() - startedAtMillis).coerceAtLeast(0)
    } else 0
    recordTicketEvent("control_code_cleanup_final_state",
      "request=$requestId status=${if (ok) "succeeded" else "failed"} reason=$reason duration_ms=$duration")
  }

  private fun controlCodeRequestDuplicateActiveOrCompleted(requestId: String): Boolean {
    val id = requestId.takeIf { it.isNotBlank() } ?: return false
    if (lastControlCodeRequestId != id) {
      return false
    }
    val nowMillis = SystemClock.elapsedRealtime()
    val completedAgeMillis = if (lastControlCodeRequestCompletedAtMillis > 0L) {
      nowMillis - lastControlCodeRequestCompletedAtMillis
    } else {
      Long.MAX_VALUE
    }
    val duplicate = when (lastControlCodeRequestStatus) {
      "running" -> true
      "succeeded" -> completedAgeMillis in 0..CONTROL_CODE_RESULT_CACHE_TTL_MILLIS
      else -> false
    }
    if (!duplicate) {
      return false
    }
    duplicateControlCodeResultCount += 1
    lastDuplicateControlCodeRequestId = id
    lastDuplicateControlCodeResultAtMillis = nowMillis
    recordTicketEvent(
      "control_code_request_duplicate_ignored",
      "request=$id status=$lastControlCodeRequestStatus completed_age_ms=${if (completedAgeMillis == Long.MAX_VALUE) -1L else completedAgeMillis}"
    )
    return true
  }

  private fun physicalViewerPresent(): Boolean =
    PhoneAutomationServiceBridge.currentPhysicalVisibleWindow().deadlineUptimeMillis > SystemClock.uptimeMillis()

  private fun newTouchGuard() = TicketActionTouchGuard(PhoneAutomationServiceBridge.rootPhysicalTouchStates)

  /** The caller owns the phone mutation lane. A nested command keeps its action's touch boundary. */
  private suspend fun runTicketInputCommand(
    beforeDispatch: () -> Boolean = { true },
    command: suspend () -> DeviceResult
  ): DeviceResult {
    if (!selfRecoveryExecuting && ticketSelfRecoveryInputUncertain(loadTicketSelfRecovery())) {
      updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, "ticket_action_navigation_dispatch_uncertain")
      throw CancellationException("unreconciled recovery input")
    }
    activeInput?.let { return it.runCommand(beforeDispatch, command) }
    val guard = newTouchGuard()
    activeInput = guard
    return try {
      val result = guard.runCommand(beforeDispatch, command)
      if (!guard.finish() || result.exitCode == 46) {
        updateTicketSessionState(TICKET_SESSION_NEEDS_ATTENTION, "ticket_action_current_physical_touch_active")
        throw CancellationException("phone command interrupted by physical input")
      }
      result
    } finally {
      guard.finish()
      if (activeInput === guard) activeInput = null
    }
  }

  private suspend fun runFastNonTouchInput(
    command: String,
    timeout: Duration = NON_TOUCH_ROOT_COMMAND_TIMEOUT_MILLIS.milliseconds
  ): DeviceResult = runTicketInputCommand {
    inputDeviceExecutor.runScript(boundedNonTouchCommand(command, timeout), timeout)
  }

  private suspend fun runSensitiveFastNonTouchScript(
    command: String,
    timeout: Duration
  ): DeviceResult = runFastNonTouchInput(command, timeout)
    .copy(command = "[REDACTED]", stdout = "", stderr = "")

  private suspend fun runFastOneShotControlSurfaceCloseInput(command: String): DeviceResult = runTicketInputCommand {
    controlSurfaceCloseDeviceExecutor.run(
      command, CONTROL_CODE_FAST_CLOSE_COMMAND_TIMEOUT_MILLIS.milliseconds
    )
  }

  private suspend fun runFastRecoveryInput(
    command: String, beforeDispatch: () -> Boolean
  ): DeviceResult? = ticketResultAfterDispatch { started ->
    runTicketInputCommand(beforeDispatch) {
      started()
      recoveryInputDeviceExecutor.run(command, TICKET_WAKE_RECOVERY_INPUT_TIMEOUT_MILLIS.milliseconds)
    }
  }

  private suspend fun runFastNonTouchWakeScript(
    command: String, timeout: Duration
  ): DeviceResult = runTicketInputCommand {
    wakeDeviceExecutor.runScript(boundedNonTouchCommand(command, timeout), timeout)
  }

  // Keep the descendant deadline independently of the root transport deadline.
  private fun boundedNonTouchCommand(command: String, timeout: Duration): String {
    val millis = (timeout.inWholeMilliseconds - NON_TOUCH_COMMAND_SELF_TIMEOUT_CUSHION_MILLIS)
      .coerceAtLeast(250L)
    val seconds = "${millis / 1_000}.${(millis % 1_000).toString().padStart(3, '0')}s"
    return "timeout -k 0.250s $seconds sh -c ${shellQuote(command)}"
  }

  private fun shellQuote(value: String): String {
    return "'" + value.replace("'", "'\"'\"'") + "'"
  }

  private fun currentDisplaySize(): Pair<Int, Int> {
    return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      val bounds = getSystemService(WindowManager::class.java).currentWindowMetrics.bounds
      bounds.width() to bounds.height()
    } else {
      @Suppress("DEPRECATION")
      resources.displayMetrics.run { widthPixels to heightPixels }
    }
  }

  private fun sendJson(output: BufferedOutputStream, value: TicketStreamHealth) {
    sendJsonPayload(output, json.encodeToString(value))
  }

  private fun sendJsonPayload(output: BufferedOutputStream, payload: String) {
    sendHttp(
      output = output,
      status = 200,
      contentType = "application/json; charset=utf-8",
      body = payload.toByteArray(Charsets.UTF_8)
    )
  }

  private fun sendText(output: BufferedOutputStream, status: Int, text: String) {
    sendHttp(
      output = output,
      status = status,
      contentType = "text/plain; charset=utf-8",
      body = text.toByteArray(Charsets.UTF_8)
    )
  }

  private fun sendHttp(
    output: BufferedOutputStream,
    status: Int,
    contentType: String,
    body: ByteArray
  ) {
    val statusText = if (status == 200) "OK" else "Error"
    output.write(
      buildString {
        append("HTTP/1.1 $status $statusText\r\n")
        append("Content-Type: $contentType\r\n")
        append("Content-Length: ${body.size}\r\n")
        append("X-Ticket-Server-Version: $SERVER_VERSION\r\n")
        append("X-Ticket-Cache-Policy: no-store\r\n")
        append("Cache-Control: no-store, no-cache, must-revalidate, max-age=0\r\n")
        append("Pragma: no-cache\r\n")
        append("Expires: 0\r\n")
        append("Surrogate-Control: no-store\r\n")
        append("CDN-Cache-Control: no-store\r\n")
        append("Cloudflare-CDN-Cache-Control: no-store\r\n")
        append("Connection: close\r\n")
        append("\r\n")
      }.toByteArray(Charsets.ISO_8859_1)
    )
    output.write(body)
    output.flush()
  }

  private fun BufferedInputStream.readAsciiLine(): String {
    val bytes = mutableListOf<Byte>()
    while (true) {
      val value = read()
      if (value < 0) break
      if (value == '\n'.code) break
      if (value != '\r'.code) {
        bytes += value.toByte()
      }
      if (bytes.size > MAX_HEADER_LINE_BYTES) {
        break
      }
    }
    return bytes.toByteArray().toString(Charsets.ISO_8859_1)
  }

  companion object {
    @Volatile private var runningService: TicketStreamService? = null

    internal fun adoptCurrentIfRunning(runId: String): Boolean {
      val owner = runningService ?: return false
      if (!owner.streamActive || owner.serviceLifecycleStopping) return false
      owner.requestCurrentTicketAdoption(runId)
      return true
    }

    private const val SERVER_BACKLOG = 4
    private const val SOCKET_TIMEOUT_MILLIS = 30_000
    private const val MAX_HEADER_LINE_BYTES = 131_072
    private const val TICKET_SPACETIME_CRITICAL_MESSAGE_TTL_MILLIS = 5 * 60_000L
    private const val MAX_TICKET_EVENT_DETAIL_BYTES = 256
    private const val SESSION_START_TIMEOUT_MILLIS = 70_000L
    private const val SERVICE_DESTROY_JOIN_TIMEOUT_MILLIS = 12_000L
    const val SERVER_VERSION = "ticket-stream-2026-10-10-result-handoff-v400"
    private const val FRAME_ENVELOPE_VERSION = "tsf3"
    private const val TICKET_SESSION_IDLE = "idle"
    private const val TICKET_SESSION_STARTING = "starting"
    private const val TICKET_SESSION_LIVE = "live"
    private const val TICKET_SESSION_CONTROL_TRANSITION = "control_transition"
    private const val TICKET_SESSION_CONTROL_ACTIVE = "control_active"
    private const val TICKET_SESSION_CONTROL_EXIT = "control_exit"
    private const val TICKET_SESSION_SOFT_RECOVERY = "soft_recovery"
    private const val TICKET_SESSION_NEEDS_ATTENTION = "needs_attention"
    private const val TICKET_SESSION_CLIENT_DISCONNECTED = "client_disconnected"
    private const val TICKET_SESSION_UNAVAILABLE = "unavailable"
    private const val TICKET_SESSION_STOPPED = "stopped"
    private const val CAPTURE_MODE_IDLE = "idle"
    private const val CAPTURE_MODE_USER_DISPLAY_H264 = TicketScreenConfig.DISPLAY_HARDWARE_H264_CAPTURE_MODE
    private const val ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS = 3_000L
    private const val LIVE_FRAME_MAX_AGE_MILLIS = 2_000L
    private const val ACTIVE_STREAM_REUSE_TICKET_DETAIL_MAX_AGE_MILLIS = 5 * 60_000L
    private const val TICKET_FAST_PUBLIC_OPEN_ROOT_PROOF_TIMEOUT_MILLIS = 6_000L
    private const val STREAM_WATCHDOG_POLL_MILLIS = 500L
    private const val STREAM_WATCHDOG_NO_ENCODER_RESTART_MILLIS = 3_000L
    private const val STREAM_WATCHDOG_NO_FRAME_RESTART_MILLIS = 3_000L
    private const val STREAM_WATCHDOG_STALE_FRAME_RESTART_MILLIS = 3_000L
    private const val STREAM_WATCHDOG_STARTUP_FIRST_USEFUL_FRAME_GRACE_MILLIS =
      TICKET_FAST_PUBLIC_OPEN_ROOT_PROOF_TIMEOUT_MILLIS
    private const val STREAM_WATCHDOG_RECOVERY_COOLDOWN_MILLIS = 1_000L
    private const val SECURE_CAPTURE_PROBE_START_FRAME_COUNT = 3L
    private const val SECURE_CAPTURE_PROBE_DELAY_MILLIS = 700L
    private const val SECURE_CAPTURE_PROBE_MIN_INTERVAL_MILLIS = 8_000L
    private const val SECURE_CAPTURE_VISIBLE_PROBE_REUSE_MILLIS = 20_000L
    private const val SECURE_CAPTURE_PROBE_TIMEOUT_MILLIS = 1_500L
    private const val VIDEO_CLIENT_MAX_FRAME_BYTES =
      TicketTsf3FrameEnvelope.HEADER_BYTES + TicketH264FrameRecord.MAX_PAYLOAD_BYTES
    private const val VIDEO_CLIENT_SLOW_CLOSE_MILLIS = ROOT_KEYFRAME_CACHE_MAX_AGE_MILLIS
    private const val TICKET_FAST_PUBLIC_OPEN_BUDGET_MILLIS = 5_000L
    private const val TICKET_DETAIL_VISUAL_PROOF_TIMEOUT_MILLIS = 3_000L
    // Production rooted UiAutomator reads settle in roughly 2.5-3s after ViVi's Flutter
    // activation transition. Keep slider-geometry probes fast, but give activated semantics a
    // dedicated bounded read that can actually return the nonblank hierarchy.
    private const val TICKET_SLIDER_ACCESSIBILITY_RECONNECT_TIMEOUT_MILLIS = 5_000L
    private const val TICKET_SLIDER_GESTURE_TIMEOUT_MILLIS = 1_500L
    private const val TICKET_ACTION_V3_SAMPLE_WIDTH = 192
    private const val TICKET_ACTION_V3_SAMPLE_HEIGHT = 288
    private const val TICKET_ACTION_V3_VISUAL_TIMEOUT_MILLIS = 5_000L
    // Combined Open+Register proves its own registration readiness inline after navigation.
    // A settling detail can lack controls and validity for seconds; this bounds the wait for
    // a registration-ready capture pair before the action stops without sending a swipe.
    private const val TICKET_ACTION_V3_REGISTRATION_SETTLE_TIMEOUT_MILLIS = 8_000L
    // Idle refresh proves across an app restart on the private capture grid. Keep the stability
    // span the public tick used to imply; it is a floor on top of the 200 ms grid, not a deadline.
    private const val TICKET_IDLE_REFRESH_PAIR_SPAN_MILLIS = 1_000L
    private const val TICKET_ACTION_V3_FINAL_CONVERGENCE_MILLIS = 8_000L
    private const val TICKET_ACTION_V3_CAPTURE_RECOVERY_TIMEOUT_MILLIS = 15_000L
    private const val TICKET_ACTION_V3_ACTIVATION_PROOF_TIMEOUT_MILLIS = 16_000L
    // One agreeing pair for a visual renewal step: two ~200 ms captures plus settle time.
    private const val TICKET_ACTION_V3_RENEWAL_VISUAL_TIMEOUT_MILLIS = 10_000L
    private const val TICKET_ACTION_V3_PROBE_WAIT_MILLIS = 2_500L
    private const val TICKET_ACTION_V3_PROBE_GAP_MILLIS = 90L
    private const val TICKET_ACTION_V3_MAX_NAVIGATION_MUTATIONS = 4
    private const val TICKET_ACTION_V3_JOURNAL_PREFERENCES = "ticket_action_v3_journal"
    // ViVi commits the registration before its Flutter accessibility tree finishes replacing
    // the slider with the activated status/countdown. A rooted hierarchy read on the production
    // Pixel can itself take about three seconds after that transition. Keep this bounded, but
    // leave enough time for two complete fresh observations plus visual/fallback proof. The
    // caller still requires both explicit activated-detail semantics and fresh rooted H.264.
    private const val TICKET_WAKE_RECOVERY_INPUT_TIMEOUT_MILLIS = 2_000L
    private const val TICKET_WAKE_COMMAND_TIMEOUT_MILLIS = 3_000L
    private const val TICKET_WAKE_INTERACTIVE_TIMEOUT_MILLIS = 900L
    private const val TICKET_WAKE_FAST_POLL_MILLIS = 100L
    private const val NON_TOUCH_ROOT_COMMAND_TIMEOUT_MILLIS = 120_000L
    private const val NON_TOUCH_COMMAND_SELF_TIMEOUT_CUSHION_MILLIS = 250L
    private const val CONTROL_CODE_FAST_CLOSE_COMMAND_TIMEOUT_MILLIS = 2_000L
    private const val CONTROL_CODE_KEYBOARD_CLAMP_COMMAND_TIMEOUT_MILLIS = 2_500L
    private const val STARTUP_CLIENT_DISCONNECT_GRACE_MILLIS = 5_000L
    private const val CLIENT_DISCONNECT_IDLE_GRACE_MILLIS = 90_000L
    private const val VIVI_FOREGROUND_INITIAL_DELAY_MILLIS = 1_500L
    private const val VIVI_STABLE_FOREGROUND_CHECK_MILLIS = 5_000L
    private const val VIVI_FOREGROUND_GRACE_MILLIS = 8_000L
    private const val TICKET_SCREEN_WAKE_HOLD_MILLIS = 30_000L
    private const val TICKET_SCREEN_WAKE_REQUEST_COOLDOWN_MILLIS = 2_000L
    private const val VIVI_REAUTH_CLEAR_TIMEOUT_MILLIS = 5_000L
    private const val VIVI_REAUTH_LOGIN_PROOF_TIMEOUT_MILLIS = 12_000L
    private const val VIVI_REAUTH_ACCESSIBILITY_TIMEOUT_MILLIS = 3_000L
    private const val VIVI_REAUTH_FIELD_SETTLE_MILLIS = 150L
    private const val VIVI_REAUTH_VERIFY_TIMEOUT_MILLIS = 15_000L
    private const val VIVI_REAUTH_VERIFY_SLICE_MILLIS = 2_500L
    private const val VIVI_REAUTH_VERIFY_POLL_MILLIS = 200L
    private const val VIVI_REAUTH_LOGOUT_POLL_MILLIS = 80L
    private const val VIVI_REAUTH_TICKET_RESTORE_MAX_MUTATIONS = 3
    private const val VIVI_REAUTH_TICKET_REDETECT_MAX_MUTATIONS = 5
    private const val CONTROL_CODE_FAST_INTERACTION_RETRY_COUNT = 4
    private const val CONTROL_CODE_FAST_RESULT_TIMEOUT_MILLIS = 18_000L
    private const val CONTROL_CODE_VISUAL_SIGNATURE_TTL_MILLIS = 60_000L
    private const val CONTROL_CODE_VISUAL_CHECKPOINT_PREFERENCES =
      "ticket_control_code_visual_checkpoint_v1"
    private const val CONTROL_CODE_VISUAL_CHECKPOINT_PENDING_KEY = "cleanup_pending"
    // Updated ViVi builds can publish the generated-result row and finish the
    // browser paint handshake after the phone marker, while still staying on
    // the normal user-facing path. Keep the acknowledgement bounded, but give
    // that public handoff enough time to arrive before using fallback cleanup.
    private const val CONTROL_CODE_VISUAL_STATE_RETRY_MILLIS = 25L
    // The rooted helper can spend more than 250 ms capturing and classifying a frame while the
    // stream remains healthy. Do not overwrite that exact probe id before its reply has had a
    // bounded multi-frame opportunity to arrive. The two-frame generated signature proof still
    // remains mandatory; this only enlarges the transport wait inside one final proof window.
    private const val CONTROL_CODE_GENERATED_CLOSE_PROBE_WAIT_MILLIS = 1_250L
    private const val CONTROL_CODE_GENERATED_CLOSE_PROOF_TIMEOUT_MILLIS = 3_200L
    // Focus/caret animation can outlive four rooted probe frames even though the field settles
    // moments later. Extra samples are observation-only: value still needs two agreeing frames,
    // and retyping remains gated by two freshly proved static-blank frames.
    private const val CONTROL_CODE_SUBMIT_VISUAL_MAX_SAMPLES = 8
    private const val CONTROL_CODE_SUBMIT_VISUAL_PROBE_WAIT_MILLIS = 1_250L
    private const val CONTROL_CODE_SUBMIT_VISUAL_SAMPLE_GAP_MILLIS = 125L
    private const val CONTROL_CODE_VALUE_RENDER_RECHECK_SETTLE_MILLIS = 175L
    private const val CONTROL_CODE_ROOT_TRANSACTION_TIMEOUT_MILLIS = 4_000L
    private const val CONTROL_CODE_ROOT_SUBMIT_TIMEOUT_MILLIS = 2_500L
    private const val CONTROL_CODE_FAST_POLL_MILLIS = 45L
    // A rooted hierarchy read can take about three seconds after an idle
    // period. Keep the healthy path unchanged, but leave enough budget for
    // one repeat of that same proof when the first read is inconclusive.
    private const val CONTROL_CODE_RESULT_CACHE_TTL_MILLIS = 90_000L
    private val CONTROL_CODE_REQUEST_DIGITS_REGEX = Regex("""^[0-9]{2,8}$""")
    // Each exact cleanup probe gets one full 1 FPS frame opportunity. The surrounding proof keeps
    // at least three seconds for two distinct consecutive RAW_TICKET samples.
    private const val CONTROL_CODE_CLEAN_SURFACE_PROBE_WAIT_MILLIS = 1_250L
    private const val CONTROL_CODE_FAST_CLEANUP_VERIFY_TIMEOUT_MILLIS = 3_200L
  private const val CONTROL_CODE_FAST_CLEANUP_POLL_MILLIS = 38L
  private const val CONTROL_CODE_FAST_CLEANUP_RAW_VISUAL_PROOF_COUNT = 2
    private const val CONTROL_CODE_FAST_CLEANUP_VISUAL_SAMPLE_GAP_MILLIS = 100L
    private const val TICKET_CURRENT_VIEW_TIMEOUT_MILLIS = 3_000L
    private const val CONTROL_CODE_TRANSITION_GRACE_MILLIS = 3_000L
    private const val CACHED_FOREGROUND_MAX_AGE_MILLIS = 2_000L
    private const val TICKET_SAFE_DIM_PERCENT = 1
    private const val BRIGHTNESS_GUARD_REPEAT_MILLIS = 2_500L
    private val BRIGHTNESS_GUARD_DELAYS_MILLIS = longArrayOf(0L, 1_000L, 2_500L, 5_000L)
    private val FOCUSED_POWER_TOKENS = listOf(
      "globalactions",
      "global_actions",
      "powermenu",
      "power menu",
      "shutdown",
      "restart"
    )
    private val FOCUSED_NETWORK_TOKENS = listOf(
      "internetdialog",
      "internet dialog",
      "network",
      "wifi",
      "wi-fi",
      "mobiledata",
      "mobile data",
      "airplane",
      "bluetooth"
    )
    private val FOCUSED_SYSTEM_UI_TOKENS = listOf(
      "com.android.systemui",
      "notificationshade",
      "quicksettings",
      "quick settings",
      "statusbar",
      "control center",
      "qscontainer"
    )
    fun start(context: Context) {
      val intent = Intent(context, TicketStreamService::class.java)
        .setAction(TicketScreenConfig.ACTION_START_SERVER)
      context.startService(intent)
    }

    fun stop(context: Context) {
      val intent = Intent(context, TicketStreamService::class.java)
      context.stopService(intent)
    }
  }
}
