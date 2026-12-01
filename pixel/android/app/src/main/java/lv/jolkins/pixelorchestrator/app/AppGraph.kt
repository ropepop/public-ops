package lv.jolkins.pixelorchestrator.app

import android.content.Context
import kotlinx.serialization.json.Json
import lv.jolkins.pixelorchestrator.app.cpufrequency.CpuFrequencyComponentController
import lv.jolkins.pixelorchestrator.app.cpufrequency.CpuFrequencyPreferencesStore
import lv.jolkins.pixelorchestrator.app.ticket.TicketServiceComponentController
import lv.jolkins.pixelorchestrator.app.ticket.TicketServicePreferencesStore
import lv.jolkins.pixelorchestrator.coreconfig.StackConfigV1
import lv.jolkins.pixelorchestrator.coreconfig.StackStore
import lv.jolkins.pixelorchestrator.health.RuntimeHealthChecker
import lv.jolkins.pixelorchestrator.deviceexec.DeviceShellExecutor
import lv.jolkins.pixelorchestrator.runtimeinstaller.ArtifactSyncer
import lv.jolkins.pixelorchestrator.runtimeinstaller.RuntimeInstaller
import lv.jolkins.pixelorchestrator.supervisor.ComponentController
import lv.jolkins.pixelorchestrator.supervisor.ScriptController
import lv.jolkins.pixelorchestrator.supervisor.SupervisorEngine

object AppGraph {
  @Volatile
  private var facade: OrchestratorFacade? = null

  fun facade(context: Context): OrchestratorFacade {
    val existing = facade
    if (existing != null) {
      return existing
    }

    synchronized(this) {
      val recheck = facade
      if (recheck != null) {
        return recheck
      }

      val appContext = context.applicationContext
      val storeRoot = appContext.filesDir.toPath().resolve("stack-store")
      val store = StackStore(
        configPath = storeRoot.resolve("orchestrator-config-v1.json"),
        statePath = storeRoot.resolve("orchestrator-state-v1.json")
      )
      val deviceExecutor = DeviceShellExecutor()
      val healthChecker = RuntimeHealthChecker(CommandRunnerAdapter(deviceExecutor))
      val cpuFrequencyController = CpuFrequencyComponentController(
        context = appContext,
        settingsStore = CpuFrequencyPreferencesStore(appContext),
        deviceExecutor = deviceExecutor
      )

      val ticketServiceStore = TicketServicePreferencesStore(appContext)
      val components: Map<String, ComponentController> = ComponentRegistry.load(appContext).associate { entry ->
        val controller = ScriptController(
          name = entry.id,
          deviceExecutor = deviceExecutor,
          startCommand = entry.startCommand,
          stopCommand = entry.stopCommand,
          healthCommand = entry.healthCommand
        )
        entry.id to when (entry.id) {
          "ticket_screen" -> TicketServiceComponentController(controller, ticketServiceStore)
          RuntimeCleanupComponentController.COMPONENT_NAME -> RuntimeCleanupComponentController(
            deviceExecutor = deviceExecutor,
            json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
          )
          else -> controller
        }
      } + mapOf(cpuFrequencyController.name to cpuFrequencyController)

      val supervisor = SupervisorEngine(
        configProvider = { runCatching { store.loadConfigOrDefault() }.getOrElse { StackConfigV1() } },
        stateStore = store,
        healthChecker = healthChecker,
        components = components
      )

      val artifactSyncer = ArtifactSyncer(
        cacheDir = appContext.cacheDir.toPath().resolve("runtime-artifacts"),
        deviceExecutor = deviceExecutor
      )
      val installer = RuntimeInstaller(deviceExecutor, artifactSyncer)
      val assetProvider = AndroidAssetProvider(appContext.assets)
      val bundleExporter = SupportBundleExporter(
        context = appContext,
        deviceExecutor = deviceExecutor
      )

      val created = OrchestratorFacade(
        stackStore = store,
        deviceExecutor = deviceExecutor,
        runtimeInstaller = installer,
        supervisor = supervisor,
        healthChecker = healthChecker,
        cpuFrequencyController = cpuFrequencyController,
        assetProvider = assetProvider,
        supportBundleExporter = bundleExporter,
        json = Json { prettyPrint = true; ignoreUnknownKeys = true; encodeDefaults = true }
      )

      facade = created
      return created
    }
  }
}
