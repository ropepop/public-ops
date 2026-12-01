package lv.jolkins.pixelorchestrator.app.ticket

import android.os.Bundle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import lv.jolkins.pixelorchestrator.deviceexec.ShellEscaper
import lv.jolkins.pixelorchestrator.deviceexec.DeviceShellExecutor
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.time.Duration.Companion.seconds

@RunWith(AndroidJUnit4::class)
class TicketVisualInstrumentedTest {
  @Test fun installedRootRecognizerPreservesDatesAndInvalidatesProcessIdentity() = runBlocking {
    val instrumentation = InstrumentationRegistry.getInstrumentation()
    val product = instrumentation.targetContext.applicationInfo.sourceDir
    val fixture = instrumentation.context.applicationInfo.sourceDir
    val pattern = Regex("VISUAL_OK date=([0-9a-f]{24}) detail=(d_[0-9a-f]{28}) (cold_us=\\d+ p95_us=\\d+ cpu_us=\\d+ java_heap_bytes=\\d+ native_heap_bytes=\\d+ list_first_us=\\d+ list_p95_us=\\d+ list_cpu_us=\\d+ list_wall_us=\\d+ list_iterations=8)")
    val runs = (1..2).map {
      val result = DeviceShellExecutor().runScript(
        "CLASSPATH=${ShellEscaper.singleQuote("$product:$fixture")} /system/bin/app_process " +
          "/system/bin " +
          "lv.jolkins.pixelorchestrator.app.ticket.TicketVisualFixtureMain",
        20.seconds
      )
      assertEquals("Display synthetic recognition: ${result.stderr}", 0, result.exitCode)
      requireNotNull(pattern.matchEntire(result.stdout.trim())) { "Display visual fixture result missing" }
    }
    assertEquals("Persisted date salt must survive device VM restart", runs[0].groupValues[1], runs[1].groupValues[1])
    assertNotEquals("Detail identity must invalidate after device VM restart", runs[0].groupValues[2], runs[1].groupValues[2])
    instrumentation.sendStatus(0, Bundle().apply {
      putString("display_visual_result", "date_restart_stable=true detail_restart_changed=true run1=${runs[0].groupValues[3]} run2=${runs[1].groupValues[3]}")
    })
  }
}
