package lv.jolkins.pixelorchestrator.supervisor

import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Test

class DdnsStabilityGateTest {

  @Test
  fun requiresConsecutiveStableReads() {
    val gate = DdnsStabilityGate(requiredStableReads = 2)

    assertFalse(gate.observe("192.0.2.1"))
    assertTrue(gate.observe("192.0.2.1"))
  }

  @Test
  fun resetsOnValueChange() {
    val gate = DdnsStabilityGate(requiredStableReads = 2)

    assertFalse(gate.observe("192.0.2.1"))
    assertFalse(gate.observe("192.0.2.1"))
    assertTrue(gate.observe("192.0.2.1"))
  }
}
