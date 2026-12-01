package lv.jolkins.pixelorchestrator.coreconfig

import java.nio.file.Path
import java.nio.file.Paths
import kotlinx.serialization.encodeToString
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import java.io.IOException
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS

open class StackStore(
  private val configPath: Path = Paths.get(StackPaths.CONFIG_JSON),
  private val statePath: Path = Paths.get(StackPaths.STATE_JSON),
  private val json: Json = Json {
    prettyPrint = true
    ignoreUnknownKeys = true
    encodeDefaults = true
  }
) {

  @Synchronized
  open fun loadConfigOrDefault(): StackConfigV1 {
    val raw = StackFiles.readUtf8OrNull(configPath) ?: return StackConfigV1()
    return runCatching {
      json.decodeFromString(StackConfigV1.serializer(), raw)
    }.getOrElse { StackConfigV1() }
  }

  @Synchronized
  open fun saveConfig(config: StackConfigV1) {
    val current = StackFiles.readUtf8OrNull(configPath)
    if (current == null && Files.exists(configPath, NOFOLLOW_LINKS)) {
      throw IOException("Refusing to overwrite unreadable configuration")
    }
    val prior = current?.let {
      try {
        json.parseToJsonElement(it) as? JsonObject ?: throw IOException("Config must be an object")
      } catch (error: SerializationException) {
        throw IOException("Refusing to overwrite unreadable configuration", error)
      }
    }
    val known = json.encodeToJsonElement(StackConfigV1.serializer(), config) as JsonObject
    StackFiles.writeAtomic(configPath, if (prior == null) {
      json.encodeToString(StackConfigV1.serializer(), config)
    } else {
      json.encodeToString(JsonElement.serializer(), mergeConfig(prior, known, isRoot = true))
    })
  }

  // Keep retired and future fields, including nested settings, available to rollback builds.
  private fun mergeConfig(prior: JsonObject, known: JsonObject, isRoot: Boolean): JsonObject = JsonObject(
    prior + known.mapValues { (key, value) ->
      val previous = prior[key]
      // Module entries may be removed; opaque fields inside retained entries survive.
      val retained = if (isRoot && key == "modules" && previous is JsonObject && value is JsonObject) {
        JsonObject(previous.filterKeys { it in value })
      } else previous
      if (retained is JsonObject && value is JsonObject) mergeConfig(retained, value, isRoot = false) else value
    }
  )

  @Synchronized
  open fun loadStateOrDefault(): StackStateV1 {
    val raw = StackFiles.readUtf8OrNull(statePath) ?: return StackStateV1()
    return runCatching {
      json.decodeFromString(StackStateV1.serializer(), raw)
    }.getOrElse { StackStateV1() }
  }

  @Synchronized
  open fun saveState(state: StackStateV1) {
    StackFiles.writeAtomic(statePath, json.encodeToString(StackStateV1.serializer(), state))
  }
}
