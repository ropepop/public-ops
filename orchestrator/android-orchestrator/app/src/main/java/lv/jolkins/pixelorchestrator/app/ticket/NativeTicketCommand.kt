package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.serialization.json.Json
import java.time.Instant

/** Stateless decoding; the subscribed inbox and Android executor retain authority. */
internal object NativeTicketCommand {
  init { System.loadLibrary("pixel_health") }
  @JvmStatic private external fun decode(raw: String, ticket: String, backend: String, seconds: Long, nanos: Int): String

  fun parse(raw: String, ticket: String, backend: String, json: Json, now: Instant): TicketSpacetimeCommandSubscriptionMessage =
    json.decodeFromString(decode(raw, ticket, backend, now.epochSecond, now.nano))
}
