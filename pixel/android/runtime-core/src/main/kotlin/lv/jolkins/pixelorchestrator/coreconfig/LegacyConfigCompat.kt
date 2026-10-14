package lv.jolkins.pixelorchestrator.coreconfig

import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

object LegacyConfigCompat {
  fun migrateConfigJson(raw: String, json: Json): String {
    val parsed = runCatching { json.parseToJsonElement(raw) }.getOrNull() as? JsonObject ?: return raw
    val remote = parsed["remote"] as? JsonObject ?: return raw
    fun isSet(key: String): Boolean = (remote[key] as? JsonPrimitive)?.takeIf { it.isString }?.content?.isNotBlank() == true
    val aliases = listOf(
      "dohPathToken" to "dohSecretToken",
      "adminUsername" to "adminBasicAuthUser",
      "adminPasswordFile" to "adminBasicAuthPasswordFile"
    ).filter { (new, old) -> !isSet(new) && isSet(old) }
    if (aliases.isEmpty()) return raw
    val migratedRemote = remote.toMutableMap()
    aliases.forEach { (new, old) ->
      migratedRemote[new] = remote.getValue(old)
    }
    return json.encodeToString(JsonElement.serializer(), JsonObject(parsed + ("remote" to JsonObject(migratedRemote))))
  }
}
