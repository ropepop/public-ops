package lv.jolkins.pixelorchestrator.app.ticket

import android.os.Bundle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import lv.jolkins.pixelorchestrator.rootexec.ShellEscaper
import lv.jolkins.pixelorchestrator.rootexec.SuRootExecutor
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.time.Duration.Companion.seconds

@RunWith(AndroidJUnit4::class)
class TicketRootRuntimeInstrumentedTest {
  @Test fun existingRootAppProcessRunsInstalledTypedRuntimeOwners() = runBlocking {
    val instrumentation = InstrumentationRegistry.getInstrumentation()
    val product = instrumentation.targetContext.applicationInfo.sourceDir
    val fixture = instrumentation.context.applicationInfo.sourceDir
    val result = SuRootExecutor().runScript(
      "CLASSPATH=${ShellEscaper.singleQuote("$product:$fixture")} app_process /system/bin " +
        "lv.jolkins.pixelorchestrator.app.ticket.TicketRootRuntimeFixtureMain",
      8.seconds
    )
    assertEquals("Root installed runtime: ${result.stderr}", 0, result.exitCode)
    assertEquals("ROOT_RUNTIME_OK", result.stdout.trim())
    instrumentation.sendStatus(0, Bundle().apply { putString("root_runtime_result", "installed typed owners passed") })
  }
}
