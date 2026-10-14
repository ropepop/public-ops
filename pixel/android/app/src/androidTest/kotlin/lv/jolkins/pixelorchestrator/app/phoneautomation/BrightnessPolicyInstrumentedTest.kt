package lv.jolkins.pixelorchestrator.app.phoneautomation

import android.os.Bundle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import lv.jolkins.pixelorchestrator.rootexec.SuRootExecutor
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

/** Installed typed conversion and read-only device state; no brightness, touch or power mutation. */
@RunWith(AndroidJUnit4::class)
class BrightnessPolicyInstrumentedTest {
  @Test fun installedBrightnessPolicyReadsCurrentPanelWithoutMutation() = runBlocking {
    assertEquals(51, ScreenBrightnessControl.legacySystemValue(20))
    assertEquals(788, ScreenBrightnessControl.panelValueFromPercent(20, 3939))
    val result = SuRootExecutor().runScript(ScreenBrightnessControl.buildReadStateScript())
    assertTrue("Read-only actual panel probe failed", result.ok)
    val state = ScreenBrightnessControl.parseState(result.stdout)
    assertNotNull("Actual panel state is unavailable", state)
    InstrumentationRegistry.getInstrumentation().sendStatus(0, Bundle().apply {
      putString("brightness_policy_readonly_result",
        "BRIGHTNESS_POLICY_OK panel_power=${state!!.panelBacklightPower} no_mutation=true physical_light_unverified=true")
    })
  }
}
