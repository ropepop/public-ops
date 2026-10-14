package lv.jolkins.pixelorchestrator.app.health
import android.os.Bundle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.*
import lv.jolkins.pixelorchestrator.app.*
import lv.jolkins.pixelorchestrator.rootexec.SuRootExecutor
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

/** Read the existing cleanup report through its typed owner without invoking cleanup. */
@RunWith(AndroidJUnit4::class)
class CleanupNativeInstrumentedTest {
  @Test fun installedCleanupHealthReadsExistingReportWithoutMutation()=runBlocking {
    val json=Json {encodeDefaults=true;ignoreUnknownKeys=true}
    val actual=RuntimeCleanupComponentController(SuRootExecutor(),json).moduleHealthState()
    assertFalse("Existing cleanup report must be readable",actual.details["failure_reason"] in listOf("report_probe_failed","no_report","report_body_missing","report_parse_failed","report_time_invalid"))
    InstrumentationRegistry.getInstrumentation().sendStatus(0,Bundle().apply {
      putString("cleanup_native_readonly_result","CLEANUP_NATIVE_OK healthy=${actual.healthy} reason=${actual.details["failure_reason"]} no_cleanup_invocation=true")
    })
  }
}
