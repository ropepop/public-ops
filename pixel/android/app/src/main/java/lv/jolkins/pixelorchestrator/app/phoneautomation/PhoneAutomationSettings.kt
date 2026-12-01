package lv.jolkins.pixelorchestrator.app.phoneautomation

import android.content.Context
import android.content.SharedPreferences
import kotlinx.serialization.Serializable
import lv.jolkins.pixelorchestrator.app.preferences.SharedPreferencesBackend

@Serializable
data class PhoneAutomationSettingsSnapshot(
  val touchBrightnessEnabled: Boolean = false,
  val touchBrightnessState: TouchBrightnessRuntimeState = TouchBrightnessRuntimeState.DISABLED,
  val touchBrightnessDetail: String = TouchBrightnessRuntimeState.DISABLED.defaultDetail,
  val touchBrightnessDebugDetail: String = "",
  val touchBrightnessRestoreMode: Int? = null,
  val touchBrightnessRestoreValue: Int? = null,
  val updatedAtMillis: Long = 0L
) {
  fun touchBrightnessNotificationSummary(): String = if (touchBrightnessEnabled) touchBrightnessRuntimeSummary() else "off"
  fun touchBrightnessRuntimeSummary(): String = touchBrightnessDetail.ifBlank { touchBrightnessState.defaultDetail }
}

@Serializable
enum class TouchBrightnessRuntimeState(
  val wireName: String,
  val defaultDetail: String
) {
  DISABLED("disabled", "Feature is off"),
  STARTING("starting", "Starting touch brightness"),
  BRIGHT("bright", "Saved brightness is active"),
  PANEL_SLEEP("panel_sleep", "Panel brightness is zero while Android stays awake"),
  @Deprecated("Use PANEL_SLEEP; kept only so older source references still compile.")
  BLACKOUT_IDLE("blackout_idle", "Panel brightness is zero while Android stays awake"),
  SUSPENDED_SCREEN_OFF("suspended_screen_off", "Suspended while the screen is off"),
  STOPPED("stopped", "Stopped"),
  ERROR("error", "Touch brightness error");

  companion object {
    fun fromWireName(value: String?): TouchBrightnessRuntimeState {
      val normalized = value?.trim()?.lowercase()
      return when (normalized) {
        "dimmed", "blackout_idle" -> PANEL_SLEEP
        else -> entries.firstOrNull { it.wireName == normalized } ?: DISABLED
      }
    }
  }
}

interface PhoneAutomationSettingsStore {
  fun load(): PhoneAutomationSettingsSnapshot
  fun setTouchBrightnessEnabled(enabled: Boolean): PhoneAutomationSettingsSnapshot
  fun updateTouchBrightnessState(state: TouchBrightnessRuntimeState, detail: String): PhoneAutomationSettingsSnapshot
  fun updateTouchBrightnessDebugDetail(detail: String): PhoneAutomationSettingsSnapshot
  fun saveTouchBrightnessRestoreState(mode: Int?, value: Int?): PhoneAutomationSettingsSnapshot
  fun clearTouchBrightnessRestoreState(): PhoneAutomationSettingsSnapshot
}

class NotifyingPhoneAutomationSettingsStore(
  private val delegate: PhoneAutomationSettingsStore,
  private val onChanged: (PhoneAutomationSettingsSnapshot) -> Unit
) : PhoneAutomationSettingsStore by delegate {
  override fun setTouchBrightnessEnabled(enabled: Boolean) = delegate.setTouchBrightnessEnabled(enabled).also(onChanged)
  override fun updateTouchBrightnessState(state: TouchBrightnessRuntimeState, detail: String) = delegate.updateTouchBrightnessState(state, detail).also(onChanged)
  override fun updateTouchBrightnessDebugDetail(detail: String) = delegate.updateTouchBrightnessDebugDetail(detail).also(onChanged)
  override fun saveTouchBrightnessRestoreState(mode: Int?, value: Int?) = delegate.saveTouchBrightnessRestoreState(mode, value).also(onChanged)
  override fun clearTouchBrightnessRestoreState() = delegate.clearTouchBrightnessRestoreState().also(onChanged)
}

internal interface PhoneAutomationPreferencesBackend {
  fun contains(key: String): Boolean
  fun getBoolean(key: String, defaultValue: Boolean): Boolean
  fun getString(key: String, defaultValue: String): String
  fun getLong(key: String, defaultValue: Long): Long
  fun applyMutations(mutations: Map<String, Any>)
}

internal class SharedPreferencesPhoneAutomationBackend(
  private val sharedPreferences: SharedPreferences
) : SharedPreferencesBackend(sharedPreferences), PhoneAutomationPreferencesBackend {
  override fun contains(key: String): Boolean {
    return sharedPreferences.contains(key)
  }

}

class PhoneAutomationPreferencesStore internal constructor(
  private val backend: PhoneAutomationPreferencesBackend
) : PhoneAutomationSettingsStore {
  constructor(context: Context) : this(SharedPreferencesPhoneAutomationBackend(
    context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
  ))

  fun retireLegacyAutomation() {
    // Keep rollback from reviving the retired automation; preserve all other preferences.
    if (backend.getBoolean("enabled", false)) backend.applyMutations(mapOf("enabled" to false))
  }

  override fun load() = PhoneAutomationSettingsSnapshot(
      touchBrightnessEnabled = backend.getBoolean(KEY_TOUCH_BRIGHTNESS_ENABLED, false),
      touchBrightnessState = TouchBrightnessRuntimeState.fromWireName(
        backend.getString(KEY_TOUCH_BRIGHTNESS_STATE, TouchBrightnessRuntimeState.DISABLED.wireName)
      ),
      touchBrightnessDetail = backend.getString(
        KEY_TOUCH_BRIGHTNESS_DETAIL,
        TouchBrightnessRuntimeState.DISABLED.defaultDetail
      ),
      touchBrightnessDebugDetail = backend.getString(KEY_TOUCH_BRIGHTNESS_DEBUG_DETAIL, ""),
      touchBrightnessRestoreMode = backend.getLong(KEY_TOUCH_BRIGHTNESS_RESTORE_MODE, CLEAR_SENTINEL)
        .takeIf { it != CLEAR_SENTINEL }
        ?.toInt(),
      touchBrightnessRestoreValue = backend.getLong(KEY_TOUCH_BRIGHTNESS_RESTORE_VALUE, CLEAR_SENTINEL)
        .takeIf { it != CLEAR_SENTINEL }
        ?.toInt(),
      updatedAtMillis = backend.getLong(KEY_UPDATED_AT_MILLIS, 0L)
    )

  override fun setTouchBrightnessEnabled(enabled: Boolean): PhoneAutomationSettingsSnapshot {
    val state = if (enabled) {
      TouchBrightnessRuntimeState.STARTING
    } else {
      TouchBrightnessRuntimeState.DISABLED
    }
    val detail = if (enabled) {
      "Waiting for the supervision service"
    } else {
      TouchBrightnessRuntimeState.DISABLED.defaultDetail
    }
    val updates = mutableListOf<Pair<String, Any>>(
      KEY_TOUCH_BRIGHTNESS_ENABLED to enabled,
      KEY_TOUCH_BRIGHTNESS_STATE to state.wireName,
      KEY_TOUCH_BRIGHTNESS_DETAIL to detail,
      KEY_TOUCH_BRIGHTNESS_DEBUG_DETAIL to if (enabled) {
        "Waiting for live touch data"
      } else {
        ""
      }
    )
    if (enabled) {
      updates += KEY_TOUCH_BRIGHTNESS_RESTORE_MODE to CLEAR_SENTINEL
      updates += KEY_TOUCH_BRIGHTNESS_RESTORE_VALUE to CLEAR_SENTINEL
    }
    return mutate(*updates.toTypedArray())
  }

  override fun updateTouchBrightnessState(
    state: TouchBrightnessRuntimeState,
    detail: String
  ): PhoneAutomationSettingsSnapshot {
    return mutate(
      KEY_TOUCH_BRIGHTNESS_STATE to state.wireName,
      KEY_TOUCH_BRIGHTNESS_DETAIL to detail.ifBlank { state.defaultDetail }
    )
  }

  override fun updateTouchBrightnessDebugDetail(detail: String): PhoneAutomationSettingsSnapshot {
    return mutate(
      KEY_TOUCH_BRIGHTNESS_DEBUG_DETAIL to detail
    )
  }

  override fun saveTouchBrightnessRestoreState(
    mode: Int?,
    value: Int?
  ): PhoneAutomationSettingsSnapshot {
    return mutate(
      KEY_TOUCH_BRIGHTNESS_RESTORE_MODE to (mode?.toLong() ?: CLEAR_SENTINEL),
      KEY_TOUCH_BRIGHTNESS_RESTORE_VALUE to (value?.toLong() ?: CLEAR_SENTINEL)
    )
  }

  override fun clearTouchBrightnessRestoreState(): PhoneAutomationSettingsSnapshot {
    return mutate(
      KEY_TOUCH_BRIGHTNESS_RESTORE_MODE to CLEAR_SENTINEL,
      KEY_TOUCH_BRIGHTNESS_RESTORE_VALUE to CLEAR_SENTINEL
    )
  }

  private fun mutate(vararg updates: Pair<String, Any>): PhoneAutomationSettingsSnapshot {
    val mutations = linkedMapOf<String, Any>()
    updates.forEach { (key, value) ->
      mutations[key] = value
    }
    mutations[KEY_UPDATED_AT_MILLIS] = System.currentTimeMillis()
    backend.applyMutations(mutations)
    return load()
  }

  companion object {
    private const val CLEAR_SENTINEL = -1L
    private const val PREFS_NAME = "phone_automation_settings"
    private const val KEY_TOUCH_BRIGHTNESS_ENABLED = "touch_brightness_enabled"
    private const val KEY_TOUCH_BRIGHTNESS_STATE = "touch_brightness_state"
    private const val KEY_TOUCH_BRIGHTNESS_DETAIL = "touch_brightness_detail"
    private const val KEY_TOUCH_BRIGHTNESS_DEBUG_DETAIL = "touch_brightness_debug_detail"
    private const val KEY_TOUCH_BRIGHTNESS_RESTORE_MODE = "touch_brightness_restore_mode"
    private const val KEY_TOUCH_BRIGHTNESS_RESTORE_VALUE = "touch_brightness_restore_value"
    private const val KEY_UPDATED_AT_MILLIS = "updated_at_millis"
  }
}
