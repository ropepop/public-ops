package lv.jolkins.pixelorchestrator.app.phoneautomation

import java.util.Locale
import kotlinx.serialization.Serializable

/** Aggregate facts from the app's currently exposed accessibility window. */
@Serializable
data class ViviTicketPublicCapabilities(
  val ticketRefreshSurface: String = "unavailable",
  val ticketRefreshControls: Int = 0,
  val genericRefreshControls: Int = 0,
  val ticketDetailLabel: Boolean = false,
  val purchaseReferenceLabel: Boolean = false,
  val ticketReferenceLabel: Boolean = false,
  val validFromLabel: Boolean = false,
  val validThroughLabel: Boolean = false,
  val registrationTimeLabel: Boolean = false,
  val ticketLoadingLabel: Boolean = false,
  val progressIndicator: Boolean = false
)

internal object ViviTicketPublicLabels {
  val refreshControls = setOf("refresh ticket details", "reload ticket details", "refresh ticket information",
    "atjaunināt biļetes informāciju", "pārlādēt biļetes informāciju", "atjaunot biļetes informāciju")
  val genericRefresh = setOf("refresh", "reload", "atjaunināt", "pārlādēt", "atjaunot")
  val detail = setOf("ticket details", "ticket information", "biļetes informācija", "biļetes dati")
  val ticketReferences = setOf("ticket number", "ticket reference", "ticket purchase reference", "biļetes numurs", "biļetes pirkuma atsauce")
  val purchase = setOf("purchase reference", "purchase number", "order number", "pirkuma numurs", "pasūtījuma numurs")
  val from = setOf("valid from", "derīga no", "derīgs no")
  val through = setOf("valid until", "valid through", "derīga līdz", "derīgs līdz")
  val registration = setOf("registration time", "registered at", "reģistrācijas laiks", "reģistrēta")
  val loading = setOf("refreshing ticket details", "loading ticket details", "tiek atjaunināta biļetes informācija",
    "tiek ielādēta biļetes informācija")

  fun normalized(value: CharSequence?): String = value?.takeIf { it.length <= 160 }?.toString()
    ?.trim()?.lowercase(Locale.ROOT).orEmpty()
}

internal class ViviTicketCapabilityCounter {
  private var refresh = 0
  private var generic = 0
  private var details = false
  private var purchase = false
  private var ticketReference = false
  private var from = false
  private var through = false
  private var registration = false
  private var loading = false
  private var progress = false

  fun node(text: CharSequence?, description: CharSequence?, clickable: Boolean, progressBar: Boolean,
           actions: Sequence<CharSequence?>) {
    val labels = listOf(text, description).map(ViviTicketPublicLabels::normalized).filter(String::isNotBlank)
    val names = actions.map(ViviTicketPublicLabels::normalized).filter(String::isNotBlank).toList()
    val fields = labels.map { it.substringBefore(':').trim() }
    val known = ViviTicketPublicLabels
    val namedControl = clickable && labels.isNotEmpty() && labels.all { it in known.refreshControls }
    if (namedControl || names.any { it in known.refreshControls }) refresh = (refresh + 1).coerceAtMost(2)
    if (clickable && labels.isNotEmpty() && labels.all { it in known.genericRefresh } || names.any { it in known.genericRefresh })
      generic = (generic + 1).coerceAtMost(2)
    details = details || labels.any { it in known.detail }
    ticketReference = ticketReference || fields.any { it in known.ticketReferences }
    purchase = purchase || fields.any { it in known.purchase }
    from = from || fields.any { it in known.from }
    through = through || fields.any { it in known.through }
    registration = registration || fields.any { it in known.registration }
    loading = loading || labels.any { it in known.loading }
    progress = progress || progressBar
  }

  fun result() = ViviTicketPublicCapabilities(when {
    loading -> "loading"
    refresh == 1 -> "ready"
    refresh > 1 -> "ambiguous"
    else -> "absent"
  }, refresh, generic, details, purchase, ticketReference, from, through, registration, loading, progress)
}
