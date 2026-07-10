package lv.jolkins.pixelorchestrator.app

import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import org.junit.Assert.assertTrue
import org.junit.Test

class RuntimeEntrypointSpeedSourceTest {
  @Test
  fun ticketTunnelHasSingleInstanceOwnershipAndSignalCleanup() {
    val source = template("ticket/ticket-web-tunnel-service-loop.sh")
    assertTrue(source.contains("LOCK_DIR"))
    assertTrue(source.contains("acquire_lock"))
    assertTrue(source.contains("trap cleanup EXIT"))
    assertTrue(source.contains("trap handle_shutdown HUP INT TERM"))
    assertTrue(source.contains("TICKET_SCREEN_TUNNEL_START_GRACE_SEC:=0.2"))
  }

  private fun template(name: String): String = source("app/src/main/assets/runtime/templates/$name")

  private fun source(relative: String): String {
    val roots = listOf(Path.of(relative), Path.of("../$relative"), Path.of("../../$relative"))
    val path = roots.firstOrNull { Files.exists(it) } ?: error("Missing source file for $relative")
    return String(Files.readAllBytes(path), StandardCharsets.UTF_8)
  }
}
