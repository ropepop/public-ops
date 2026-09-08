package lv.jolkins.pixelorchestrator.app.ticket

import org.junit.Assert.assertEquals
import org.junit.Test

class TicketCaptureProcessCountsTest {
  @Test fun missingOrFailedProcessReadbackIsNeverZeroProof() {
    assertEquals(HardwareProcessCounts(-1, -1), parseTicketHardwareProcessCounts(""))
    assertEquals(HardwareProcessCounts(-1, -1), parseTicketHardwareProcessCounts("permission denied"))
    assertEquals(HardwareProcessCounts(0, -1), parseTicketHardwareProcessCounts("encoder=0"))
    assertEquals(HardwareProcessCounts(0, 0), parseTicketHardwareProcessCounts("encoder=0 wrappers=0\n"))
    assertEquals(HardwareProcessCounts(1, 2), parseTicketHardwareProcessCounts("encoder=1 wrappers=2\n"))
  }
}
