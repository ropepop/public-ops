package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import lv.jolkins.pixelorchestrator.rootexec.RootExecutor
import lv.jolkins.pixelorchestrator.rootexec.RootResult
import kotlin.time.Duration
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

class TicketVisualTerminalOwnershipTest {
  @Test fun navigationReservationsUseOneWriteAndLateAbandonedIdsCannotAnswerAnotherWait() {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
    val root = object : RootExecutor {
      override suspend fun isRootAvailable(): Boolean = error("No root operation expected")
      override suspend fun run(command: String, timeout: Duration): RootResult = error("No root operation expected")
      override suspend fun runScript(script: String, timeout: Duration): RootResult = error("No root operation expected")
    }
    val writes = ByteArrayOutputStream()
    val process = object : Process() {
      override fun getOutputStream() = writes
      override fun getInputStream() = ByteArrayInputStream(byteArrayOf())
      override fun getErrorStream() = ByteArrayInputStream(byteArrayOf())
      override fun waitFor() = 0
      override fun exitValue() = 0
      override fun destroy() = Unit
      override fun isAlive() = true
    }
    try {
      val engine = TicketRootHardwareH264CaptureEngine(scope, root, onFrame = { error("No public media expected") })
      engine.javaClass.getDeclaredField("encoderProcess").apply { isAccessible = true }.set(engine, process)
      val generation = engine.advanceCaptureGeneration()
      val abandoned = requireNotNull(engine.requestTicketNavigationVisualProbePair("initial"))
      assertEquals(1L to 2L, abandoned)
      assertEquals("ticket_navigation_visual_probe_pair:1:2\n", writes.toString("UTF-8"))
      fun frame(id: Long, captured: Long, received: Long, source: Long = generation,
        state: String = "ticket_list") = engine.ingestStderrLine(
        "CONTROL_CODE_VISUAL result=$state probe_id=$id method=ticket_action_visual_probe " +
          "capture_start_us=${captured * 1_000L}", received, source)
      frame(abandoned.first, 1_100L, 1_500L)
      assertEquals(null, engine.recentControlCodeVisualProbeAfter(abandoned.second, 1_000L))
      // The initial waiter may have been cancelled for a guarded live-cache hit; the native read is bounded, not joined.
      val next = requireNotNull(engine.requestTicketNavigationVisualProbePair("post_navigation"))
      assertEquals(3L to 4L, next)
      frame(abandoned.second, 1_600L, 2_100L, state = "vivi_home")
      frame(next.first, 2_000L, 2_400L)
      assertEquals(null, engine.recentControlCodeVisualProbeAfter(next.second, 1_900L))
      frame(next.second, 2_500L, 2_900L)
      val consensus = TicketVisualObservationConsensus()
      for (id in listOf(next.first, next.second)) {
        val raw = requireNotNull(engine.recentControlCodeVisualProbeAfter(id, 1_900L)).ticketActionObservation!!
        val observation = raw.copy(atMillis = 1_900L)
        assertEquals(true, ticketVisualObservationIsFreshForDispatch(observation, 2_900L, 3_000L))
        val accepted = consensus.offer(observation)
        assertEquals(if (id == next.second) next.second else null, accepted?.probeId)
        assertEquals(if (id == next.first) 2_000_000L else 2_500_000L, observation.captureStartUs)
      }
      engine.advanceCaptureGeneration()
      frame(next.second, 3_000L, 3_400L)
      assertEquals(null, engine.recentControlCodeVisualProbeAfter(next.second, 1_900L))
      assertEquals(5L, engine.requestTicketActionVisualProbe("legacy"))
      assertEquals(6L to 7L, engine.requestTicketNavigationVisualProbePair("next_source"))
      assertEquals("ticket_navigation_visual_probe_pair:1:2\nticket_navigation_visual_probe_pair:3:4\n" +
        "ticket_action_visual_probe:5\nticket_navigation_visual_probe_pair:6:7\n", writes.toString("UTF-8"))
      assertEquals(8L, engine.requestTicketNavigationVisualProbe("continuation"))
      assertEquals("ticket_navigation_visual_probe:8", writes.toString("UTF-8").trimEnd().lineSequence().last())
    } finally { process.destroy(); writes.close(); scope.cancel() }
  }

  @Test
  fun privateDiscoveryProbePreservesOldPayloadsAndRejectsMalformedOrOldSourceAuthority() {
    val observations = mutableListOf<TicketVisualActionObservation>()
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
    val root = object : RootExecutor {
      override suspend fun isRootAvailable(): Boolean = error("No root operation expected")
      override suspend fun run(command: String, timeout: Duration): RootResult = error("No root operation expected")
      override suspend fun runScript(script: String, timeout: Duration): RootResult = error("No root operation expected")
    }
    try {
      val engine = TicketRootHardwareH264CaptureEngine(scope, root,
        onFrame = { error("No media expected") }, onObservation = { observations += it })
      val generation = engine.advanceCaptureGeneration()
      fun ingest(extra: String = "", source: Long = generation, state: String = "ticket_list") {
        engine.ingestStderrLine("CONTROL_CODE_VISUAL result=$state probe_id=1 " +
          "method=ticket_action_visual_probe capture_start_us=1001000 $extra", 1002, source)
      }
      ingest()
      assertEquals(null, observations.last().discoveryBounds)
      assertEquals(0L, observations.last().captureCompleteUs)
      ingest("capture_complete_us=1001800")
      assertEquals(1_001_800L, observations.last().captureCompleteUs)
      for (invalid in listOf("bad", "-1", "0")) {
        ingest("capture_complete_us=$invalid")
        assertEquals(0L, observations.last().captureCompleteUs)
      }
      ingest("discovery=12,125,180,144")
      val proof = observations.last()
      assertEquals(TicketVisualProbeBounds(12, 125, 180, 144), proof.discoveryBounds)
      assertEquals(true, ticketVisualObservationIsFreshForDispatch(proof.copy(atMillis = 1000), 1002, 3000))
      assertEquals(false, ticketVisualObservationIsFreshForDispatch(proof.copy(atMillis = 1000), 5000, 3000))
      val received = observations.size
      ingest("discovery=12,125,180,144", source = generation - 1)
      for (invalid in listOf("12,bad,125,180,144", "-1,125,180,144", "12,125,200,144", "12,145,180,144")) {
        ingest("discovery=$invalid")
      }
      ingest("discovery=12,125,180,144", state = "vivi_home")
      assertEquals(received, observations.size)
    } finally { scope.cancel() }
  }

  @Test fun fastPredecessorPairsCannotFinishTheJournaledNavigationWait() {
    val request = TicketVisualActionRequest("action", TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
      "", "", "", "", "", "", "")
    val journal = TicketVisualActionJournalState(actionId = "action", target = request.target.wireName,
      phase = "navigation_dispatched", navigationFromState = "unactivated_detail", navigationToState = "ticket_list")
    val consensus = TicketVisualObservationConsensus()
    fun frame(id: Long, state: TicketVisualPhoneState) = TicketVisualActionObservation(id, state,
      captureGeneration = 7, captureStartUs = (1_000L + id * 500L) * 1_000L, atMillis = 1_000L + id * 500L)
    fun offer(id: Long, state: TicketVisualPhoneState) = consensus.offer(frame(id, state), acceptStable = {
      ticketVisualJournalReconciled(journal, request, it)
    })
    assertEquals(null, offer(1, TicketVisualPhoneState.UNACTIVATED_DETAIL))
    assertEquals(null, offer(2, TicketVisualPhoneState.UNACTIVATED_DETAIL))
    assertEquals(null, consensus.acceptedPairStartUs)
    assertEquals(null, offer(3, TicketVisualPhoneState.TICKET_LIST))
    assertEquals(4L, offer(4, TicketVisualPhoneState.TICKET_LIST)?.probeId)
    assertEquals(2_500_000L, consensus.acceptedPairStartUs)
    consensus.reset()
    assertEquals(null, consensus.acceptedPairStartUs)
    assertEquals(null, offer(5, TicketVisualPhoneState.TICKET_LIST))
    assertEquals(null, consensus.offer(frame(6, TicketVisualPhoneState.TICKET_LIST).copy(captureGeneration = 8), acceptStable = {
      ticketVisualJournalReconciled(journal, request, it)
    }))
    assertEquals(7L, consensus.offer(frame(7, TicketVisualPhoneState.TICKET_LIST).copy(captureGeneration = 8), acceptStable = {
      ticketVisualJournalReconciled(journal, request, it)
    })?.probeId)
    assertEquals(4_000_000L, consensus.acceptedPairStartUs)
    consensus.reset()
    assertEquals(null, offer(8, TicketVisualPhoneState.UNACTIVATED_DETAIL))
    assertEquals(null, offer(9, TicketVisualPhoneState.TICKET_LIST))
    assertEquals(10L, offer(10, TicketVisualPhoneState.TICKET_LIST)?.probeId)
  }

  @Test fun requestedProofTimingSeparatesWaitCaptureSpanAndReceiptAgeWithoutInventingCacheMetrics() {
    var now = 1_000L
    val timing = TicketActionTiming({ now })
    val consensus = TicketVisualObservationConsensus()
    fun frame(id: Long, captured: Long) = TicketVisualActionObservation(id, TicketVisualPhoneState.TICKET_LIST,
      captureGeneration = 7, captureStartUs = captured * 1_000L, atMillis = captured - 100L)
    val first = frame(1, 1_600)
    assertEquals(null, consensus.offer(first))
    val last = requireNotNull(consensus.offer(frame(2, 2_100)))
    now = 2_275L
    timing.proof(TicketActionTiming.ProofStage.LIST, 1_000L, requireNotNull(consensus.acceptedPairStartUs), last.captureStartUs,
      2_140_000L, 2, firstObserved = first, accepted = last)
    val expected = mapOf("list_proof_wait_ms" to "1275", "list_proof_span_ms" to "500", "list_proof_age_ms" to "175",
      "list_proof_capture_ms" to "40", "list_proof_probes" to "2")
    assertEquals("0", TicketTracePrivacy.allowlistedFields(timing.proofDetail())["list_proof_pending_sibling"])
    assertEquals(expected, TicketTracePrivacy.allowlistedFields(timing.detail()))
    now = 2_500L
    timing.proof(TicketActionTiming.ProofStage.LIST, 1_000L, 1_600_000L, 2_100_000L)
    assertEquals(expected, TicketTracePrivacy.allowlistedFields(timing.detail()))
    for ((start, firstCapture, latest) in listOf(Triple(1_000L, 900_000L, 2_100_000L),
        Triple(1_000L, 2_100_000L, 2_100_000L), Triple(1_000L, 2_100_000L, 2_600_000L),
        Triple(1_000L, 2_100_000L, 70_000_000L))) {
      timing.proof(TicketActionTiming.ProofStage.DETAIL, start, firstCapture, latest)
      assertEquals(expected, TicketTracePrivacy.allowlistedFields(timing.detail()))
    }
    timing.proof(TicketActionTiming.ProofStage.INITIAL, 1_000L, 1_600_000L, 2_100_000L)
    timing.discardProof(TicketActionTiming.ProofStage.INITIAL)
    now = 3_000L
    timing.proof(TicketActionTiming.ProofStage.INITIAL, 2_300L, 2_400_000L, 2_900_000L, requestedProbes = 4)
    assertEquals(expected + mapOf("initial_proof_wait_ms" to "700", "initial_proof_span_ms" to "500",
      "initial_proof_age_ms" to "100", "initial_proof_probes" to "4"), TicketTracePrivacy.allowlistedFields(timing.detail()))
    timing.discardProof(TicketActionTiming.ProofStage.INITIAL)
    assertEquals(expected, TicketTracePrivacy.allowlistedFields(timing.detail() +
      " capture_start_us=2100000 capture_complete_us=2140000 ticket_anchor=private"))
    for ((field, value) in expected) assertEquals(value.toLong(), TicketTracePrivacy.typedFieldValue(field, value)?.content?.toLong())
    for (completion in listOf(0L, 2_000_000L, 2_100_000L, 4_000_000L, Long.MAX_VALUE)) {
      val unavailable = TicketActionTiming({ 3_000L })
      unavailable.proof(TicketActionTiming.ProofStage.LIST, 1_000L, 1_600_000L, 2_100_000L, completion)
      unavailable.proof(TicketActionTiming.ProofStage.LIST, 1_000L, 1_600_000L, 2_100_000L, 2_140_000L)
      assertEquals(mapOf("list_proof_wait_ms" to "2000", "list_proof_span_ms" to "500", "list_proof_age_ms" to "900"),
        TicketTracePrivacy.allowlistedFields(unavailable.detail()))
    }
    for (count in listOf(0, 1, 129, Int.MAX_VALUE)) {
      val unavailable = TicketActionTiming({ 3_000L })
      unavailable.proof(TicketActionTiming.ProofStage.LIST, 1_000L, 1_600_000L, 2_100_000L, requestedProbes = count)
      assertFalse(TicketTracePrivacy.allowlistedFields(unavailable.detail()).containsKey("list_proof_probes"))
    }
  }

  @Test fun firstRequestedCaptureAndUnusedSiblingAreSeparateFromTheAcceptedPair() {
    for (firstState in listOf(TicketVisualPhoneState.TICKET_LIST, TicketVisualPhoneState.UNKNOWN, TicketVisualPhoneState.VIVI_HOME)) {
      val requiresThird = firstState != TicketVisualPhoneState.TICKET_LIST
      var now = 1_000L
      val timing = TicketActionTiming({ now })
      val consensus = TicketVisualObservationConsensus()
      fun frame(id: Long, captured: Long, state: TicketVisualPhoneState = TicketVisualPhoneState.TICKET_LIST) =
        TicketVisualActionObservation(id, state, currentAnchor = "private_ticket_anchor",
          captureGeneration = 77, captureStartUs = captured * 1_000L, atMillis = 1_000L)
      val first = frame(10, 1_100, firstState)
      assertEquals(null, consensus.offer(first))
      val second = frame(11, 1_600)
      val third = frame(12, 2_100)
      val accepted = if (requiresThird) {
        assertEquals(null, consensus.offer(second))
        requireNotNull(consensus.offer(third))
      } else requireNotNull(consensus.offer(second))
      now = accepted.captureStartUs / 1_000L + 175L
      val pending = if (requiresThird) 13L else null
      timing.proof(TicketActionTiming.ProofStage.LIST, 1_000L, requireNotNull(consensus.acceptedPairStartUs),
        accepted.captureStartUs, requestedProbes = if (requiresThird) 3 else 2,
        firstObserved = first, accepted = accepted, pendingSiblingId = pending)
      fun fields() = TicketTracePrivacy.allowlistedFields(timing.detail() + " " + timing.proofDetail())
      assertEquals("100", fields()["list_proof_first_capture_offset_ms"])
      assertEquals(if (firstState == TicketVisualPhoneState.UNKNOWN) "1" else "0", fields()["list_proof_first_unknown"])
      assertEquals(if (requiresThird) "0" else "1", fields()["list_proof_first_matches_accepted"])
      assertEquals(if (requiresThird) 600L else 100L, fields()["list_proof_wait_ms"]!!.toLong() -
        fields()["list_proof_span_ms"]!!.toLong() - fields()["list_proof_age_ms"]!!.toLong())
      assertEquals(if (requiresThird) "1" else "0", fields()["list_proof_pending_sibling"])
      assertEquals("0", fields()["list_proof_unused_sibling_captured"])
      timing.observeProbe(frame(13, 2_600).copy(captureGeneration = 78))
      timing.observeProbe(frame(14, 2_600))
      assertEquals("0", fields()["list_proof_unused_sibling_captured"])
      timing.observeProbe(frame(13, 2_600))
      assertEquals(if (requiresThird) "1" else "0", fields()["list_proof_unused_sibling_captured"])
      assertFalse(timing.detail().contains("private_ticket_anchor"))
      assertFalse(timing.detail().contains("probe_id"))
      assertFalse(timing.detail().contains("generation"))
      assertEquals(fields(), TicketTracePrivacy.allowlistedFields(timing.detail() + " " + timing.proofDetail() +
        " probe_id=13 pending_sibling_id=13 capture_generation=77 ticket_anchor=private_ticket_anchor"))
      fields().forEach { (field, value) -> assertEquals(value.toLong(), TicketTracePrivacy.typedFieldValue(field, value)?.content?.toLong()) }
      timing.discardProof(TicketActionTiming.ProofStage.LIST)
      timing.observeProbe(frame(13, 3_100))
      assertEquals(emptyMap<String, String>(), fields())
      // A helper callback can arrive before consensus records the successful pair.
      timing.proof(TicketActionTiming.ProofStage.DETAIL, 1_000L, requireNotNull(consensus.acceptedPairStartUs),
        accepted.captureStartUs, firstObserved = first, accepted = accepted, pendingSiblingId = 13)
      assertEquals("1", fields()["detail_proof_unused_sibling_captured"])
      timing.proof(TicketActionTiming.ProofStage.INITIAL, 1_000L, requireNotNull(consensus.acceptedPairStartUs),
        accepted.captureStartUs, firstObserved = first, accepted = accepted, pendingSiblingId = 15)
      assertEquals("0", fields()["initial_proof_unused_sibling_captured"])
      timing.mark(TicketActionTiming.Phase.TERMINAL)
      val terminal = fields()
      timing.observeProbe(frame(15, 3_600))
      assertEquals(terminal, fields())
    }
  }

  @Test fun firstProofDisagreementReportsOnlyTheExistingAgreementCategories() {
    val bounds = TicketVisualProbeBounds(10, 20, 40, 60)
    val accepted = TicketVisualActionObservation(3, TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "private_anchor", sliderBounds = bounds, backBounds = bounds,
      detailCardAnchor = "private_card", detailValidityCurrent = true, detailValidityDay = 123,
      captureGeneration = 7, captureStartUs = 1_600_000, atMillis = 1_000)
    val first = accepted.copy(probeId = 1, captureStartUs = 1_000_000)
    val cases = listOf(
      first to 0L,
      first.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL) to 1L,
      first.copy(currentAnchor = "different_private_anchor") to 2L,
      first.copy(detailCardAnchor = "different_private_card") to 2L,
      first.copy(sliderBounds = bounds.copy(left = 14)) to 4L,
      first.copy(sliderBounds = bounds.copy(left = 13)) to 0L,
      first.copy(detailValidityCurrent = null) to 8L,
      first.copy(detailValidityDay = null) to 8L,
      first.copy(cards = listOf(TicketVisualCardAnchor("private_list_card", bounds))) to 16L,
      first.copy(bottomTab = TicketViviBottomTab.HOME, ticketsTabBounds = bounds) to 0L,
      first.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL, currentAnchor = "other",
        sliderBounds = null, detailValidityDay = null,
        cards = listOf(TicketVisualCardAnchor("private_list_card", bounds))) to 31L
    )
    for ((observed, mask) in cases) {
      val timing = TicketActionTiming({ 1_800L })
      timing.proof(TicketActionTiming.ProofStage.DETAIL, 1_000, 1_100_000, accepted.captureStartUs,
        firstObserved = observed, accepted = accepted)
      val fields = TicketTracePrivacy.allowlistedFields(timing.proofDetail())
      assertEquals(mask.toString(), fields["detail_proof_first_disagreement_mask"])
      assertEquals(mask == 0L, ticketVisualObservationsAgree(observed, accepted))
      assertFalse(timing.proofDetail().contains("private_"))
    }
    val list = first.copy(state = TicketVisualPhoneState.TICKET_LIST, cards = listOf(
      TicketVisualCardAnchor("one", bounds), TicketVisualCardAnchor("two", bounds)))
    for ((observed, mask) in listOf(list.copy(bottomTab = TicketViviBottomTab.HOME) to 16L,
      list.copy(ticketsTabBounds = bounds) to 4L, list.copy(cards = list.cards.reversed()) to 0L)) {
      val timing = TicketActionTiming({ 1_800L })
      val last = list.copy(probeId = 3, captureStartUs = 1_600_000)
      timing.proof(TicketActionTiming.ProofStage.LIST, 1_000, 1_100_000, last.captureStartUs,
        firstObserved = observed, accepted = last)
      assertEquals(mask.toString(), TicketTracePrivacy.allowlistedFields(timing.proofDetail())["list_proof_first_disagreement_mask"])
      assertEquals(mask == 0L, ticketVisualObservationsAgree(observed, last))
    }
  }

  @Test fun completeActionTimingsSurviveTheActualOperationalEnvelopeBounds() {
    var now = 1_000L
    val timing = TicketActionTiming({ now })
    now = 60_000L
    TicketActionTiming.Phase.entries.forEach(timing::mark)
    val first = TicketVisualActionObservation(1, TicketVisualPhoneState.TICKET_LIST,
      currentAnchor = "private_ticket_anchor", captureGeneration = 7, captureStartUs = 1_100_000L, atMillis = 1_000L)
    val accepted = first.copy(probeId = 2, captureStartUs = 1_600_000L)
    TicketActionTiming.ProofStage.entries.forEach {
      timing.proof(it, 1_000L, first.captureStartUs, accepted.captureStartUs, 1_640_000L, 2,
        first, accepted, 3)
    }
    val original = TicketTracePrivacy.allowlistedFields(timing.detail())
    val diagnostic = TicketTracePrivacy.allowlistedFields(timing.proofDetail())
    assertEquals(25, original.size)
    assertEquals(18, diagnostic.size)
    assertEquals(emptySet<String>(), original.keys.intersect(diagnostic.keys))
    assertEquals("59000", original["terminal_ms"])
    assertEquals("2", original["detail_proof_probes"])
    assertEquals("1", diagnostic["detail_proof_pending_sibling"])
    assertEquals("ticket_action_proof_timing", TicketTracePrivacy.eventName("ticket_action_proof_timing"))
    for (fields in listOf(original, diagnostic)) {
      val envelope = buildJsonObject {
        put("eventAtEpochMillis", 1_792_786_500_000L)
        put("eventAtPhoneUptimeMillis", 8_000_000_000L)
        fields.forEach { (key, value) -> put(key, requireNotNull(TicketTracePrivacy.typedFieldValue(key, value))) }
      }
      assertEquals(envelope, Json.parseToJsonElement(boundedTicketOperationalDetailJson(envelope.toString())).jsonObject)
      assertEquals(true, envelope.size <= 32)
      assertEquals(true, envelope.toString().toByteArray(Charsets.UTF_8).size <= 1_024)
      assertFalse(envelope.toString().contains("private_ticket_anchor"))
    }
  }

  @Test
  fun provisionalUnusedOpenerRequiresItsActualValidDetailAndNeverAdmitsActivation() {
    val bounds = TicketVisualProbeBounds(12, 125, 180, 144)
    val before = TicketVisualActionObservation(1, TicketVisualPhoneState.TICKET_LIST, discoveryBounds = bounds)
    val detail = TicketVisualActionObservation(2, TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "d_" + "a".repeat(28), detailCardAnchor = "v_" + "b".repeat(28),
      sliderBounds = bounds, backBounds = bounds, detailValidityCurrent = true,
      detailValidityDay = java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).toEpochDay())
    for (target in TicketVisualActionTarget.entries) {
      val allowed = target in setOf(TicketVisualActionTarget.OPEN_LATEST_UNACTIVATED,
        TicketVisualActionTarget.REDETECT_LATEST)
      assertEquals(allowed, target.usesNavigationProofCadence)
      assertEquals(if (allowed) bounds else null, before.unusedDiscoveryBoundsFor(target))
      val request = TicketVisualActionRequest("action", target, "", "", "", "", "", "", "")
      val journal = TicketVisualActionJournalState(actionId = "action", target = target.wireName,
        phase = "navigation_dispatched", navigationFromState = "ticket_list",
        navigationToState = TICKET_ACTION_LIST_TO_DISCOVERY_DETAIL)
      assertEquals(allowed, ticketVisualJournalReconciled(journal, request, detail))
      for (invalid in listOf(detail.copy(state = TicketVisualPhoneState.ACTIVATED_DETAIL),
          detail.copy(detailCardAnchor = ""), detail.copy(detailValidityCurrent = null),
          detail.copy(detailValidityCurrent = false), detail.copy(detailValidityDay = detail.detailValidityDay!! - 1),
          detail.copy(detailValidityDay = detail.detailValidityDay!! + 1),
          detail.copy(sliderBounds = null), detail.copy(currentAnchor = ""), before)) {
        assertEquals(false, ticketVisualJournalReconciled(journal, request, invalid))
      }
      assertEquals(false, ticketVisualJournalReconciled(journal.copy(actionId = "other"), request, detail))
      assertEquals(false, ticketVisualJournalReconciled(journal.copy(navigationAnchor = "old-card"), request, detail))
      assertEquals(false, ticketVisualJournalReconciled(journal.copy(navigationFromState = "vivi_home"), request, detail))
    }
    assertEquals(true, ticketVisualObservationsAgree(before, before.copy(probeId = 2)))
    assertEquals(false, ticketVisualObservationsAgree(before, before.copy(discoveryBounds = null)))
    assertEquals(false, ticketVisualObservationsAgree(before,
      before.copy(discoveryBounds = bounds.copy(top = bounds.top + 10))))
    val target = ticketViviNavigationTarget(TicketViviNavigationMode.LATEST, null, before)
    assertEquals(TicketViviNavigationKind.UNUSED_DETAIL, target?.kind)
    assertEquals(TicketViviReauthRestoreTransitionStatus.PROVED, ticketViviNavigationPostcondition(
      TicketViviNavigationMode.LATEST, null, requireNotNull(target), before, detail))
    assertEquals(TicketViviReauthRestoreTransitionStatus.REJECTED, ticketViviNavigationPostcondition(
      TicketViviNavigationMode.LATEST, null, target, before, detail.copy(detailValidityCurrent = false)))
    assertEquals(TicketViviReauthRestoreTransitionStatus.REJECTED, ticketViviNavigationPostcondition(
      TicketViviNavigationMode.LATEST, null, target.copy(kind = TicketViviNavigationKind.ACTIVATED_DETAIL), before, detail))
    assertEquals(null, ticketViviNavigationTarget(TicketViviNavigationMode.EXACT, null, before))
  }

  @Test
  fun redetectMayLeaveOldListOnlyThroughProvedTabAndReconcilesItsSuccessor() {
    val singleUse = TicketVisualProbeBounds(12, 19, 91, 33)
    val time = TicketVisualProbeBounds(104, 19, 177, 33)
    val oldCard = TicketVisualCardAnchor("old", TicketVisualProbeBounds(8, 45, 184, 140),
      activatedDetailBounds = TicketVisualProbeBounds(150, 81, 181, 95))
    val timeList = TicketVisualActionObservation(1, TicketVisualPhoneState.TICKET_LIST,
      ticketsTabBounds = singleUse, cards = listOf(oldCard))
    assertEquals(singleUse to TICKET_ACTION_LIST_TO_SINGLE_USE,
      ticketVisualRedetectListTabTarget(timeList, false))
    assertEquals(null, ticketVisualRedetectListTabTarget(timeList, true))
    assertEquals(null, ticketVisualRedetectListTabTarget(timeList.copy(state = TicketVisualPhoneState.BLOCKED), false))
    assertEquals(null, ticketVisualRedetectListTabTarget(timeList.copy(cards = listOf(
      oldCard.copy(registrationBounds = time))), false))

    val request = TicketVisualActionRequest("action", TicketVisualActionTarget.REDETECT_LATEST,
      "", "", "", "", "", "", "")
    val journal = TicketVisualActionJournalState(actionId = "action", target = "redetect_latest",
      phase = "navigation_dispatched", navigationFromState = "ticket_list",
      navigationToState = TICKET_ACTION_LIST_TO_SINGLE_USE)
    assertEquals(false, ticketVisualJournalReconciled(journal, request, timeList))
    val singleUseList = timeList.copy(probeId = 2, ticketsTabBounds = null, timeTicketsTabBounds = time)
    assertEquals(true, ticketVisualJournalReconciled(journal, request, singleUseList))
    assertEquals(true, ticketVisualJournalReconciled(journal, request,
      TicketVisualActionObservation(2, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
        timeTicketsTabBounds = time)))
    assertEquals(time to TICKET_ACTION_LIST_TO_TIME,
      ticketVisualRedetectListTabTarget(singleUseList, false))
    val returnJournal = journal.copy(navigationToState = TICKET_ACTION_LIST_TO_TIME)
    assertEquals(false, ticketVisualJournalReconciled(returnJournal, request, singleUseList))
    assertEquals(true, ticketVisualJournalReconciled(returnJournal, request, timeList.copy(probeId = 3)))
  }

  @Test
  fun registrationRetainsTheProvedCardAcrossColdCaptureRestarts() {
    val original = TicketVisualActionObservation(1, TicketVisualPhoneState.ACTIVATED_DETAIL,
      currentAnchor = "d_old_helper", detailCardAnchor = "same_card", captureGeneration = 1)
    val activated = requireNotNull(ticketVisualActivationObservationAfterCompletedGesture(original, "d_old_helper"))
    assertEquals("same_card", activated.currentAnchor)
    val anchors = TicketVisualSwitchAnchors(recentActivatedAnchor = activated.currentAnchor)
    val reopened = original.copy(probeId = 2, currentAnchor = "d_new_helper", captureGeneration = 2)
    assertEquals(true, ticketVisualCheckpointMatchesActivatedAnchor(reopened, anchors))
    assertEquals(false, ticketVisualCheckpointMatchesActivatedAnchor(reopened.copy(detailCardAnchor = "other_card"), anchors))
    assertEquals(false, ticketVisualCheckpointMatchesActivatedAnchor(reopened.copy(state = TicketVisualPhoneState.UNACTIVATED_DETAIL), anchors))
    assertEquals("d_old_helper", ticketVisualActivationObservationAfterCompletedGesture(
      original.copy(detailCardAnchor = ""), "d_old_helper")?.currentAnchor)
    assertEquals("d_new_helper", ticketVisualActivationObservationAfterCompletedGesture(
      reopened.copy(state = TicketVisualPhoneState.UNACTIVATED_DETAIL), "d_old_helper")?.currentAnchor)
  }

  @Test
  fun oldSettlementGeometryIsPreservedOnlyByItsRetainedEnvelope() {
    val old = TicketVisualActionJournalState(
      commandId = "command", commandRevision = "revision", actionId = "action",
      target = "open_latest_unactivated", phase = "terminal", terminalStatus = "succeeded",
      terminalView = "latest_unactivated", terminalOk = true, completedAt = "2026-09-07T00:00:00Z",
      streamEpoch = 8, frameSequence = 12, sliderLeftBasisPoints = 100,
      sliderTopBasisPoints = 200, sliderRightBasisPoints = 900, sliderBottomBasisPoints = 800
    )
    assertEquals(RetainedTicketSliderGeometry(100, 200, 900, 800),
      ticketActionFinalizationEnvelope(old)?.retainedGeometry)
    assertEquals(null, ticketActionFinalizationEnvelope(old.copy(
      semanticProof = true, streamEpoch = 0, frameSequence = 0
    ))?.retainedGeometry)
    assertEquals(null, ticketActionFinalizationEnvelope(old.copy(
      sliderLeftBasisPoints = 950
    ))?.retainedGeometry)
  }

  @Test
  fun navigationOnlyCannotChangeRegistrationNotDispatchedToUnknown() {
    assertEquals("not_dispatched", ticketActivationFailureTerminalPhase(null, "not_dispatched"))
    val fresh = TicketActivationCheckpoint("test-command", "test-revision", "test-action",
      stage = TicketActivationCheckpointStage.FRESH_TICKET_PROVEN)
    assertEquals("not_dispatched", ticketActivationFailureTerminalPhase(fresh, "not_dispatched"))
  }

  @Test
  fun checkpointDispatchAndExplicitUncertaintyNeverBecomeNoDispatch() {
    val checkpoint = TicketActivationCheckpoint("test-command", "test-revision", "test-action",
      dispatchOrdinal = 1, stage = TicketActivationCheckpointStage.ACTIVATION_DISPATCHING)
    assertEquals("outcome_unknown", ticketActivationFailureTerminalPhase(checkpoint, "not_dispatched"))
    assertEquals("outcome_unknown", ticketActivationFailureTerminalPhase(null, "outcome_unknown"))
    val unchanged = checkpoint.copy(stage = TicketActivationCheckpointStage.NO_TRANSITION_PROVEN)
    assertEquals("retry_not_dispatched", ticketActivationFailureTerminalPhase(unchanged))
    assertEquals("no_transition", ticketActivationFailureTerminalPhase(unchanged.copy(dispatchOrdinal = 2)))
  }

  @Test
  fun announcementCannotProveAccountNavigationOrSignInThroughItsBackgroundTab() {
    val bounds = TicketVisualProbeBounds(10, 20, 30, 40)
    val before = TicketVisualActionObservation(10, TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "d_" + "a".repeat(28), sliderBounds = bounds, backBounds = bounds)
    val target = TicketViviNavigationTarget(TicketViviNavigationKind.CLOSE_DETAIL, bounds)
    for (tab in TicketViviBottomTab.values().filter { it != TicketViviBottomTab.NONE }) {
      val notice = TicketVisualActionObservation(11, TicketVisualPhoneState.VIVI_NOTICE,
        currentAnchor = "notice", backBounds = bounds, bottomTab = tab, ticketsTabBounds = bounds)
      assertEquals(false, ticketViviLogoutBottomRouteObservation(notice))
      assertEquals(false, ticketViviLogoutBottomRouteObservation(notice, tab))
      assertEquals(false, ticketViviReauthPostSubmitSignedInObservation(notice))
      assertEquals(null, ticketViviNavigationTarget(TicketViviNavigationMode.LATEST, null, notice))
      assertEquals(TicketViviReauthRestoreTransitionStatus.REJECTED,
        ticketViviNavigationTransition(TicketViviNavigationMode.LATEST, null, target, before, notice))
    }
  }

  @Test
  fun exactAccountRestoreRejectsWrongTicketAndWaitsForFreshEvidence() {
    val bounds = TicketVisualProbeBounds(10, 20, 30, 40)
    val original = TicketViviReauthReturnTarget(TicketVisualPhoneState.UNACTIVATED_DETAIL, "d_" + "a".repeat(28))
    val before = TicketVisualActionObservation(10, TicketVisualPhoneState.TICKET_LIST)
    val target = TicketViviNavigationTarget(TicketViviNavigationKind.UNUSED_DETAIL, bounds)
    val wrong = TicketVisualActionObservation(11, TicketVisualPhoneState.UNACTIVATED_DETAIL,
      currentAnchor = "d_" + "b".repeat(28), sliderBounds = bounds, backBounds = bounds)
    assertEquals(TicketViviReauthRestoreTransitionStatus.REJECTED,
      ticketViviNavigationTransition(TicketViviNavigationMode.EXACT, original, target, before, wrong))
    assertEquals(TicketViviReauthRestoreTransitionStatus.WAITING,
      ticketViviNavigationTransition(TicketViviNavigationMode.EXACT, original, target, before,
        wrong.copy(probeId = before.probeId, currentAnchor = original.detailAnchor)))
    assertEquals(TicketViviReauthRestoreTransitionStatus.PROVED,
      ticketViviNavigationTransition(TicketViviNavigationMode.EXACT, original, target, before,
        wrong.copy(currentAnchor = original.detailAnchor)))
  }

  @Test
  fun onlyRedetectionCanCompleteWithBothTicketTabsEmpty() {
    val bounds = TicketVisualProbeBounds(10, 20, 30, 40)
    val original = TicketViviReauthReturnTarget(TicketVisualPhoneState.UNACTIVATED_DETAIL, "d_" + "a".repeat(28))
    val before = TicketVisualActionObservation(10, TicketVisualPhoneState.TICKETS_SINGLE_USE_EMPTY,
      timeTicketsTabBounds = bounds)
    val after = TicketVisualActionObservation(11, TicketVisualPhoneState.TICKETS_TIME_EMPTY,
      ticketsTabBounds = bounds)
    val target = TicketViviNavigationTarget(TicketViviNavigationKind.TIME_TAB, bounds)
    assertEquals(TicketViviReauthRestoreTransitionStatus.REJECTED,
      ticketViviNavigationTransition(TicketViviNavigationMode.EXACT, original, target, before, after))
    for (mode in listOf(TicketViviNavigationMode.ORIGINAL, TicketViviNavigationMode.LATEST)) {
      assertEquals(TicketViviReauthRestoreTransitionStatus.PROVED,
        ticketViviNavigationTransition(mode, original, target, before, after))
    }
  }
  @Test
  fun malformedActionIdentityCannotBecomeRegistrationAuthority() {
    val invalid = "pc-\uD800🔒"
    val payload = kotlinx.serialization.json.Json.parseToJsonElement(
      "{\"version\":3,\"actionId\":\"\\uD800🔒\",\"target\":\"register_current\",\"attemptId\":\"\\uD800🔒\",\"expectedInteractionRevision\":\"pc-context\"}").let { it as kotlinx.serialization.json.JsonObject }
    val failure = runCatching { parseTicketVisualActionRequest(payload) }.exceptionOrNull()
    assertEquals(IllegalArgumentException::class.java, failure?.javaClass)
    assertEquals("invalid action input", failure?.message)
    assertEquals(null, ticketRegistrationProofRevisionForRegisterCurrent(invalid, invalid))
    val proof = TicketRegistrationProof("unactivated_ready", "", "pc-context", 0, 0, 0, 0,
      ticketAnchor = "ticket", detailAnchor = invalid)
    assertEquals(false, ticketRegistrationProofMatchesVisualDetail(proof, invalid))
  }

}
