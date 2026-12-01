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
class TicketMediaInstrumentedTest {
  @Test fun rootHelperUsesInstalledAssemblerAndFrameContractsAndClosesEachSession() = runBlocking {
    val instrumentation = InstrumentationRegistry.getInstrumentation()
    val product = instrumentation.targetContext.applicationInfo.sourceDir
    val fixture = instrumentation.context.applicationInfo.sourceDir
    val result = DeviceShellExecutor().runScript(
      "CLASSPATH=${ShellEscaper.singleQuote("$product:$fixture")} app_process " +
        "/system/bin " +
        "lv.jolkins.pixelorchestrator.app.ticket.TicketMediaFixtureMain",
      12.seconds
    )
    assertEquals("Display media bytes and owner lifetime: ${result.stderr}", 0, result.exitCode)
    assertEquals("MEDIA_OK rounds=256 assembler=java frame_codec=java", result.stdout.trim())
    instrumentation.sendStatus(0, Bundle().apply { putString("root_media_result", result.stdout.trim()) })
  }
}
