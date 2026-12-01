#!/usr/bin/env python3
"""Run the actual service cleanup callers and helper with the production outbox."""
from pathlib import Path
import argparse
import os
import subprocess
import tempfile


def block(source, marker):
    assert source.count(marker) == 1, marker
    start = source.index(marker)
    opening = source.index("{", start)
    depth = 1
    end = opening + 1
    while depth:
        depth += (source[end] == "{") - (source[end] == "}")
        end += 1
    return source[start:end]


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--source", type=Path)
parser.add_argument("--caller", choices=("all", "request", "recovery"), default="all")
args = parser.parse_args()
repo = Path(__file__).resolve().parents[2]
ticket = repo / "android/app/src/main/java/lv/jolkins/pixelorchestrator/app/ticket"
source = (args.source or ticket / "TicketStreamService.kt").read_text()
helper = block(source, "  private fun publishControlCodeReadyAfterCleanup(")
cleanup = block(source, "  private fun sendControlCodeCleanup(")
request = block(source, "          if (publishCleanup) {")
recovery = block(source, "    if (recorded.ok && recoveredControlCodeSurface && recoveredControlCodeCleanupCommitted) {")
decision_start = source.index("          deferredPhoneSurfaceCleaned = cleaned")
decision_end = source.index("\n        }\n        lastControlCodeRequestDurationMillis", decision_start)
decision = source[decision_start:decision_end]
local_status = block(source, "            if (failure != null || (publishCleanup && generatedResultDelivered)) {")
fixture = '''package lv.jolkins.pixelorchestrator.app.ticket
import lv.jolkins.pixelorchestrator.app.ticket.TicketCodePublicationKind.*
private object SystemClock { fun elapsedRealtime() = 100L }
private data class State(val contextRevision: String = "pc-fixture:clean")
private data class Updates(val value: State = State())
private data class PhoneControl(val updates: Updates = Updates())
private data class Outcome(val ok: Boolean)
private class Owner(val streamActive: Boolean) {
  val outbox = TicketSpacetimePhoneOutbox(300_000) { 100L }
  val effects = mutableListOf<String>()
  val phoneControlState = PhoneControl()
  var lastControlCodeRequestReason: String? = null
  var lastControlCodeRequestStatus: String? = null
  var lastControlCodeRequestCompletedAtMillis: Long = 0L
  val lastControlCodeRequestId: String? = "request"
  val TICKET_SESSION_LIVE = "live"
  fun updateTicketSessionState(state: String, reason: String) { effects += "$state:$reason" }
  fun startForegroundGuard() { effects += "foreground_guard" }
  fun recordTicketEvent(event: String, detail: String) {}
  fun enqueueTicketCodePublication(value: TicketCodePublication) { outbox.enqueue(value) }
''' + helper + '\n' + cleanup + '''
  fun finish(generatedResultDelivered: Boolean, browserCaptureFailure: String?, failure: String?, publishCleanup: Boolean = true) {
    val cleanRequestId = "request"
    val deferredCleanupReason = "return_to_raw_complete"
    val startedAtMillis = 0L
''' + request + '\n' + local_status + '''
  }
  fun cleanupDecision(cleaned: Boolean, browserCaptureFailure: String?): Boolean {
    var deferredPhoneSurfaceCleaned = false
    var deferredCleanupOk: Boolean? = null
    var deferredCleanupReason = ""
    val generatedResultDelivered = true
''' + decision + '''
    return deferredCleanupOk == true
  }
  fun recover(recordedOk: Boolean = true, surfaceCleaned: Boolean = true, committed: Boolean = true) {
    val recorded = Outcome(recordedOk)
    val recoveredControlCodeSurface = surfaceCleaned
    val recoveredControlCodeCleanupCommitted = committed
''' + recovery + '''
  }
}
fun main() {
  val caller = "CALLER_SELECTION"
  fun Owner.expect(vararg expected: TicketCodePublicationKind) {
    for (kind in expected) {
      val next = requireNotNull(outbox.peek())
      check(next.kind == kind) { "unexpected publication: ${next.kind}" }
      if (kind == CLEANUP) {
        check(!next.cleanupPending && next.status.isEmpty())
        check(next.reducerArguments("ticket", "pixel", "now").takeLast(2) == listOf(false, "now"))
      }
      outbox.acknowledge(next)
    }
    check(outbox.peek() == null)
    check(effects == if (streamActive) listOf("live:control_exit_popup_closed", "foreground_guard") else emptyList<String>())
  }
  if (caller != "recovery") {
    Owner(true).apply { finish(true, null, null); expect(READY, CLEANUP) }
    Owner(false).apply {
      outbox.enqueue(TicketCodePublication("request", FAILURE, status = "failed", cleanupPending = true))
      finish(false, null, null)
      expect(FAILURE, CLEANUP)
    }
    Owner(true).apply {
      val reason = "requester_closed_without_paint"
      check(cleanupDecision(true, reason) && !cleanupDecision(false, reason))
      finish(true, reason, null)
      expect(CLEANUP)
      check(lastControlCodeRequestStatus == "failed" && lastControlCodeRequestReason == reason)
    }
    Owner(true).apply {
      finish(true, null, null, publishCleanup = false)
      check(outbox.peek() == null && effects.isEmpty())
      finish(true, "browser_capture_failed", "cleanup_unproved")
      check(outbox.peek()?.kind == CLEANUP && outbox.peek()?.cleanupPending == true && effects.isEmpty())
    }
  }
  if (caller != "request") {
    Owner(true).apply {
      outbox.enqueue(TicketCodePublication("request", GENERATED, status = "succeeded", cleanupPending = true,
        epoch = 7, sequence = 11, proof = "generated_visual", proofAt = "2026-09-30T00:00:00Z"))
      recover()
      expect(GENERATED, CLEANUP)
    }
    for (denial in 0..2) {
      val denied = Owner(true)
      denied.recover(recordedOk = denial != 0, surfaceCleaned = denial != 1, committed = denial != 2)
      check(denied.outbox.peek() == null && denied.effects.isEmpty())
    }
  }
  println("PASS control-code cleanup publication order, pending effects and recovery admission")
}
'''.replace("CALLER_SELECTION", args.caller)
cache = Path.home() / ".gradle/caches/modules-2/files-2.1"
artifacts = [
    ("org.jetbrains.kotlin", "kotlin-compiler-embeddable", "2.1.10"),
    ("org.jetbrains.kotlin", "kotlin-stdlib", "2.1.10"),
    ("org.jetbrains.kotlin", "kotlin-script-runtime", "2.1.10"),
    ("org.jetbrains.kotlin", "kotlin-reflect", "1.6.10"),
    ("org.jetbrains.intellij.deps", "trove4j", "1.0.20200330"),
    ("org.jetbrains", "annotations", "13.0"),
    ("org.jetbrains.kotlinx", "kotlinx-coroutines-core-jvm", "1.8.1"),
]
jars = [next((cache / group / name / version).glob("*/*.jar")) for group, name, version in artifacts]
classpath = os.pathsep.join(map(str, jars))
java_home = os.environ.get("JAVA_HOME")
if not java_home and os.uname().sysname == "Darwin":
    java_home = subprocess.check_output(["/usr/libexec/java_home", "-v", "17"], text=True).strip()
java = str(Path(java_home) / "bin/java") if java_home else "java"
with tempfile.TemporaryDirectory(prefix="ticket-code-cleanup-") as directory:
    root = Path(directory)
    caller = root / "ActualCaller.kt"
    caller.write_text(fixture)
    subprocess.run([java, "-cp", classpath, "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
                    "-no-stdlib", "-no-reflect", "-classpath", classpath, "-d", str(root / "classes"),
                    str(caller), str(ticket / "TicketSpacetimePhoneOutbox.kt")], check=True)
    subprocess.run([java, "-cp", str(root / "classes") + os.pathsep + classpath,
                    "lv.jolkins.pixelorchestrator.app.ticket.ActualCallerKt"], check=True)
