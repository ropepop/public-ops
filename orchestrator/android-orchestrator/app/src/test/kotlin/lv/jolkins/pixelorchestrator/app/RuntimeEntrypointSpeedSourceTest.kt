package lv.jolkins.pixelorchestrator.app

import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import org.junit.Assert.assertTrue
import org.junit.Test

class RuntimeEntrypointSpeedSourceTest {
  @Test
  fun serviceStartsWaitForFreshHeartbeatInsteadOfFixedStartupSleep() {
    listOf("train", "satiksme", "subscription", "notifier").forEach { service ->
      val source = entrypoint("pixel-$service-start.sh")
      assertTrue("$service start must prove runtime readiness", source.contains("wait_for_runtime_ready"))
      assertTrue("$service start must require a heartbeat", source.contains("heartbeat_ready"))
      assertTrue("$service start must use short readiness polling", source.contains("sleep 0.1"))
      assertTrue("$service start must avoid unchanged template copies", source.contains("cmp -s"))
    }
  }

  @Test
  fun serviceStopsTerminateInABatch() {
    listOf("train", "satiksme", "subscription", "notifier").forEach { service ->
      val source = entrypoint("pixel-$service-stop.sh")
      assertTrue("$service stop must collect targets", source.contains("TERMINATION_PIDS"))
      assertTrue("$service stop must wait for the group", source.contains("wait_for_terminated"))
      assertTrue("$service stop must use a short shared wait", source.contains("sleep 0.1"))
    }
  }

  @Test
  fun tunnelLoopsPreferLocalChecksAndThrottlePublicProbes() {
    listOf("train", "satiksme", "subscription").forEach { service ->
      val source = template("$service/${service}-web-tunnel-service-loop.sh")
      assertTrue(source.contains("PUBLIC_PROBE_INTERVAL_SEC:=60"))
      assertTrue(source.contains("last_public_probe_epoch=0"))
      assertTrue(source.contains("LOOP_POLL_SEC:=5"))
    }
  }

  @Test
  fun ticketTunnelHasSingleInstanceOwnershipAndSignalCleanup() {
    val source = template("ticket/ticket-web-tunnel-service-loop.sh")
    assertTrue(source.contains("LOCK_DIR"))
    assertTrue(source.contains("acquire_lock"))
    assertTrue(source.contains("trap cleanup EXIT"))
    assertTrue(source.contains("trap handle_shutdown HUP INT TERM"))
    assertTrue(source.contains("TICKET_SCREEN_TUNNEL_START_GRACE_SEC:=0.2"))
  }

  @Test
  fun satiksmeHealthKeepsPublicChecksOnTheExplicitFullPath() {
    val source = entrypoint("pixel-satiksme-health.sh")
    assertTrue(source.contains("--full|--strict|--deep"))
    assertTrue(source.contains("if [ \"${'$'}{DEEP_MODE}\" = \"1\" ] && [ \"${'$'}{healthy}\" = \"1\" ]"))
  }

  @Test
  fun trainAndNotifierUseTheirConfiguredReadinessTimeouts() {
    val train = entrypoint("pixel-train-start.sh")
    val notifier = entrypoint("pixel-notifier-start.sh")
    assertTrue(train.contains("timeout_seconds=\"${'$'}{1:-${'$'}{TRAIN_START_TIMEOUT_SECONDS:-10}}\""))
    assertTrue(notifier.contains("timeout_seconds=\"${'$'}{NOTIFIER_START_TIMEOUT_SECONDS:-10}\""))
  }

  @Test
  fun tunnelStartupPollsRatherThanSleepingForTheFullGracePeriod() {
    listOf("train", "subscription").forEach { service ->
      val source = template("$service/${service}-web-tunnel-service-loop.sh")
      assertTrue(source.contains("wait_for_tunnel_ready"))
      assertTrue(source.contains("sleep 0.1"))
    }
    val satiksme = template("satiksme/satiksme-web-tunnel-service-loop.sh")
    assertTrue(satiksme.contains("attempts=${'$'}((grace_seconds * 10))"))
    assertTrue(satiksme.contains("sleep 0.1"))
  }

  private fun entrypoint(name: String): String = source("app/src/main/assets/runtime/entrypoints/$name")

  private fun template(name: String): String = source("app/src/main/assets/runtime/templates/$name")

  private fun source(relative: String): String {
    val roots = listOf(Path.of(relative), Path.of("../$relative"), Path.of("../../$relative"))
    val path = roots.firstOrNull { Files.exists(it) } ?: error("Missing source file for $relative")
    return String(Files.readAllBytes(path), StandardCharsets.UTF_8)
  }
}
