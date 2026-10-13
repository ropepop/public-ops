package lv.jolkins.pixelorchestrator.app

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OrchestratorActionReceiverTest {
  @Test fun currentAdoptionRequiresPlatformVerifiedRootOrShell() {
    assertTrue(ticketAdoptionSenderVerified(34, 0, 0))
    assertTrue(ticketAdoptionSenderVerified(36, 2000, 0))
    assertTrue(ticketAdoptionSenderVerified(36, -1, 0x00400000))
    assertFalse(ticketAdoptionSenderVerified(36, -1, 0))
    assertFalse(ticketAdoptionSenderVerified(36, 10205, 0x00400000))
    assertFalse(ticketAdoptionSenderVerified(36, 1000, 0x00400000))
    assertFalse(ticketAdoptionSenderVerified(33, 0, 0x00400000))
    assertFalse(ticketAdoptionSenderVerified(35, -1, 0x00400000))
    assertFalse(ticketAdoptionSenderVerified(37, -1, 0x00400000))
  }
}
