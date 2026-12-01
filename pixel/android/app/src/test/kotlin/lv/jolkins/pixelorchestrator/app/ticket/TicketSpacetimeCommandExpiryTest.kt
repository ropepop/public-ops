package lv.jolkins.pixelorchestrator.app.ticket

import java.time.Instant
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TicketSpacetimeCommandExpiryTest {
  private val now = Instant.parse("2026-07-23T18:00:00Z")

  @Test fun startRequiresAFreshLocalDeadlineAndRemoteAuthority() {
    val future = "2026-07-23T18:00:00.001Z"
    assertTrue(shouldDispatchRevalidatedStartCommand("start", true, future, now))
    assertFalse(shouldDispatchRevalidatedStartCommand("start", false, future, now))
    for (deadline in listOf(now.toString(), "2026-07-23T17:59:59Z", "", "invalid")) {
      assertFalse(shouldDispatchRevalidatedStartCommand("start", true, deadline, now))
    }
  }
}
