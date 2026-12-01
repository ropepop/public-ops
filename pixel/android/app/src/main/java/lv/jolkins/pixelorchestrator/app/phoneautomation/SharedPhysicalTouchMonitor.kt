package lv.jolkins.pixelorchestrator.app.phoneautomation

import android.os.SystemClock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.onCompletion
import kotlinx.coroutines.flow.shareIn

/** Brightness and Ticket subscribe independently to the same hardware reader. */
internal class SharedPhysicalTouchMonitor(
  private val source: TouchMonitor,
  scope: CoroutineScope,
  private val uptime: () -> Long = SystemClock::uptimeMillis
) : TouchMonitor by source {
  override val events = flow {
    while (true) {
      source.events.catch { emit(TouchEvent.FatalError("Physical touch reader unavailable")) }.collect { event ->
        when (event) {
          is TouchEvent.TouchCountChanged -> PhoneAutomationServiceBridge.recordPhysicalTouchState(
            active = event.activeTouchCount > 0 && event.snapshot?.isRawTouchActive() == true,
            observedAtUptimeMillis = event.observedAtUptimeMillis
          )
          is TouchEvent.SourceSelected -> PhoneAutomationServiceBridge.recordPhysicalTouchState(
            active = source.currentSnapshot().isRawTouchActive(), observedAtUptimeMillis = uptime()
          )
          TouchEvent.SourceLost, is TouchEvent.FatalError -> PhoneAutomationServiceBridge.recordPhysicalTouchState(active = false, available = false, observedAtUptimeMillis = uptime())
        }
        emit(event)
      }
      PhoneAutomationServiceBridge.recordPhysicalTouchState(active = false, available = false, observedAtUptimeMillis = uptime())
      delay(2_000L)
    }
  }.onCompletion {
    PhoneAutomationServiceBridge.recordPhysicalTouchState(active = false, available = false, observedAtUptimeMillis = uptime())
  }.shareIn(scope, SharingStarted.WhileSubscribed(replayExpirationMillis = 0), replay = 1)

  companion object {
    val device by lazy { SharedPhysicalTouchMonitor(AndroidTouchMonitor(), CoroutineScope(SupervisorJob() + Dispatchers.IO)) }
  }
}
