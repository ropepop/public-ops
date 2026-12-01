package lv.jolkins.pixelorchestrator.app.preferences

import android.content.SharedPreferences
import androidx.core.content.edit

internal open class SharedPreferencesBackend(
  private val sharedPreferences: SharedPreferences
) {
  fun getBoolean(key: String, defaultValue: Boolean): Boolean {
    return sharedPreferences.getBoolean(key, defaultValue)
  }

  fun getString(key: String, defaultValue: String): String {
    return sharedPreferences.getString(key, defaultValue).orEmpty().ifBlank { defaultValue }
  }

  fun getLong(key: String, defaultValue: Long): Long {
    return sharedPreferences.getLong(key, defaultValue)
  }

  fun applyMutations(mutations: Map<String, Any>) {
    sharedPreferences.edit(commit = true) {
      mutations.forEach { (key, value) ->
        when (value) {
          is Boolean -> putBoolean(key, value)
          is String -> putString(key, value)
          is Long -> putLong(key, value)
          else -> error("Unsupported preferences value for $key: ${value::class.java.name}")
        }
      }
    }
  }
}
