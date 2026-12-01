package lv.jolkins.pixelorchestrator.runtimeinstaller

import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.Paths
import java.time.Instant
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlin.time.Duration
import lv.jolkins.pixelorchestrator.coreconfig.StackConfigV1
import lv.jolkins.pixelorchestrator.coreconfig.StackPaths
import lv.jolkins.pixelorchestrator.deviceexec.DeviceExecutor
import lv.jolkins.pixelorchestrator.deviceexec.ShellEscaper

class RuntimeInstaller(
  private val deviceExecutor: DeviceExecutor,
  private val artifactSyncer: ArtifactSyncer
) : RuntimeInstallerControl {

  override suspend fun bootstrap(
    config: StackConfigV1,
    assets: AssetProvider,
    manifest: ArtifactManifest,
    rootfsArtifactId: String?
  ): BootstrapResult {
    ensureRequiredArtifactsPresent(manifest, rootfsArtifactId)
    trace("bootstrap:start")
    val preflight = preflight()
    trace("bootstrap:preflight deviceAccessGranted=${preflight.deviceAccessGranted}")
    if (!preflight.deviceAccessGranted) {
      return BootstrapResult(
        success = false,
        deviceAccessGranted = false,
        installedAtEpochSeconds = Instant.now().epochSecond,
        message = "Device access not available",
        installedArtifacts = emptyList()
      )
    }

    trace("bootstrap:syncBundledRuntimeAssets:start")
    val syncResult = syncBundledRuntimeAssets(assets)
    trace("bootstrap:syncBundledRuntimeAssets:done success=${syncResult.success}")
    if (!syncResult.success) {
      return BootstrapResult(
        success = false,
        deviceAccessGranted = true,
        installedAtEpochSeconds = Instant.now().epochSecond,
        message = "Bootstrap failed: ${syncResult.message}",
        installedArtifacts = emptyList()
      )
    }
    val installed = mutableListOf<String>()
    manifest.artifacts.forEach { entry ->
      try {
        trace("bootstrap:artifact sync:start id=${entry.id}")
        val file = artifactSyncer.sync(entry)
        try {
          trace("bootstrap:artifact sync:done id=${entry.id} path=${file.fileName}")
          installed += entry.id
          installArtifactEntry(
            entry = entry,
            file = file,
            config = config,
            releaseId = manifest.manifestVersion
          )
        } finally {
          artifactSyncer.release(file)
        }
      } catch (error: Exception) {
        trace("bootstrap:artifact failure id=${entry.id} error=${error::class.java.name}:${error.message ?: "(no message)"}")
        if (entry.required) {
          throw error
        }
      }
    }

    trace("bootstrap:installSshCredentialSources:start")
    installSshCredentialSources(config)
    trace("bootstrap:installSshCredentialSources:done")

    return BootstrapResult(
      success = true,
      deviceAccessGranted = true,
      installedAtEpochSeconds = Instant.now().epochSecond,
      message = "Bootstrap complete",
      installedArtifacts = installed
    )
  }

  override suspend fun installComponentRelease(
    config: StackConfigV1,
    component: String,
    manifest: ComponentReleaseManifest,
    activate: Boolean
  ): SyncResult {
    return runCatching {
      ensureComponentReleasePresent(component, manifest)
      var rollbackMetadata: ReleaseRollbackMetadata? = null
      manifest.artifacts.toList().forEach { entry ->
        trace("component-release:artifact sync:start component=$component id=${entry.id}")
        val file = artifactSyncer.sync(entry)
        val artifactMetadata = try {
          trace("component-release:artifact sync:done component=$component id=${entry.id} path=${file.fileName}")
          installComponentReleaseArtifact(
            component = component,
            entry = entry,
            file = file,
            config = config,
            releaseId = manifest.releaseId,
            activate = activate
          )
        } finally {
          artifactSyncer.release(file)
        }
        if (artifactMetadata != null) {
          rollbackMetadata = artifactMetadata
        }
      }
      SyncResult(
        success = true,
        message = "Component release installed for $component",
        rollbackMetadata = rollbackMetadata
      )
    }.getOrElse { error ->
      if (error is kotlinx.coroutines.CancellationException) throw error
      trace("component-release:failed component=$component error=${error::class.java.name}:${error.message ?: "(no message)"}")
      SyncResult(
        success = false,
        message = "Component release install failed for $component (${error::class.java.name}): ${error.message ?: "(no message)"}"
      )
    }
  }

  override suspend fun rollbackComponentRelease(
    config: StackConfigV1,
    component: String,
    rollbackMetadata: ReleaseRollbackMetadata?
  ): SyncResult {
    return runCatching {
      when (component) {
        "ssh", "vpn" -> {
          accessReleaseCommand(config, component, "rollback")
          return@runCatching SyncResult(true, "Access rollback complete")
        }
        else -> error("Rollback is unsupported for component: $component")
      }
      SyncResult(
        success = true,
        message = "Component rollback complete for $component",
        rollbackMetadata = rollbackMetadata
      )
    }.getOrElse { error ->
      SyncResult(
        success = false,
        message = "Component rollback failed for $component (${error::class.java.name}): ${error.message ?: "(no message)"}",
        rollbackMetadata = rollbackMetadata
      )
    }
  }

  override suspend fun pruneComponentReleases(
    config: StackConfigV1,
    component: String,
    keepReleases: Int
  ): SyncResult {
    return runCatching {
      if (component == "ssh" || component == "vpn") {
        accessReleaseCommand(config, component, "prune")
        return@runCatching SyncResult(true, "Access release retention complete")
      }
      SyncResult(true, "Release pruning skipped for $component")
    }.getOrElse { error ->
      SyncResult(
        success = false,
        message = "Release pruning failed for $component (${error::class.java.name}): ${error.message ?: "(no message)"}"
      )
    }
  }

  override suspend fun syncBundledRuntimeAssets(assets: AssetProvider, component: String?): SyncResult {
    return runCatching {
      trace("syncBundledRuntimeAssets:ensureLayout")
      ensureLayout()
      trace("syncBundledRuntimeAssets:installBundledScripts component=${component ?: "all"}")
      installBundledScripts(assets, component)
      SyncResult(
        success = true,
        message = "Bundled runtime assets synced"
      )
    }.getOrElse { error ->
      trace("syncBundledRuntimeAssets:failed error=${error::class.java.name}:${error.message ?: "(no message)"}")
      SyncResult(
        success = false,
        message = "Bundled runtime asset sync failed (${error::class.java.name}): ${error.message ?: "(no message)"}"
      )
    }
  }

  private suspend fun installArtifactEntry(
    entry: ArtifactEntry,
    file: Path,
    config: StackConfigV1,
    releaseId: String
  ) {
    when (entry.id) {
      DROPBEAR_ARTIFACT_ID -> {
        trace("bootstrap:artifact install:dropbear:start")
        installAccessBundle(file, config, "ssh", entry.sha256, releaseId, config.modules["ssh"]?.enabled != false)
        trace("bootstrap:artifact install:dropbear:done")
      }
      TAILSCALE_ARTIFACT_ID -> {
        trace("bootstrap:artifact install:tailscale:start")
        installAccessBundle(file, config, "vpn", entry.sha256, releaseId, config.vpn.enabled && config.modules["vpn"]?.enabled != false)
        trace("bootstrap:artifact install:tailscale:done")
      }
    }
  }

  private suspend fun installComponentReleaseArtifact(
    component: String,
    entry: ArtifactEntry,
    file: Path,
    config: StackConfigV1,
    releaseId: String,
    activate: Boolean
  ): ReleaseRollbackMetadata? {
    when (component) {
      "ssh" -> {
        require(entry.id == DROPBEAR_ARTIFACT_ID) {
          "Unsupported artifact '${entry.id}' for ssh release; expected $DROPBEAR_ARTIFACT_ID"
        }
        return installAccessBundle(file, config, component, entry.sha256, releaseId, activate)
      }
      "vpn" -> {
        require(entry.id == TAILSCALE_ARTIFACT_ID) {
          "Unsupported artifact '${entry.id}' for vpn release; expected $TAILSCALE_ARTIFACT_ID"
        }
        return installAccessBundle(file, config, component, entry.sha256, releaseId, activate)
      }
      else -> error("Component $component does not support artifact release installs")
    }
  }

  private fun trace(message: String) {
    println("RuntimeInstaller: $message")
  }

  suspend fun preflight(): PreflightResult {
    val deviceAccessGranted = deviceExecutor.isDeviceAccessAvailable()
    if (!deviceAccessGranted) {
      return PreflightResult(
        deviceAccessGranted = false,
        selinuxMode = "unknown",
        writablePaths = emptyMap(),
        details = "su check failed"
      )
    }

    val selinux = deviceExecutor.run("getenforce 2>/dev/null || echo unknown")
    val probe = listOf(
      StackPaths.BASE,
      StackPaths.CONF,
      StackPaths.RUN,
      StackPaths.LOG,
      StackPaths.SSH,
      StackPaths.VPN,
      StackPaths.APPS,
      StackPaths.BACKUPS
    )

    val writable = mutableMapOf<String, Boolean>()
    for (path in probe) {
      val cmd = "mkdir -p ${ShellEscaper.singleQuote(path)} && test -w ${ShellEscaper.singleQuote(path)}"
      writable[path] = deviceExecutor.run(cmd).ok
    }

    return PreflightResult(
      deviceAccessGranted = true,
      selinuxMode = selinux.stdout.trim().ifBlank { "unknown" },
      writablePaths = writable,
      details = "ok"
    )
  }

  suspend fun ensureLayout() {
    val dirs = listOf(
      StackPaths.BASE,
      StackPaths.BIN,
      StackPaths.CONF,
      StackPaths.RUN,
      StackPaths.LOG,
      StackPaths.SSH,
      StackPaths.VPN,
      StackPaths.APPS,
      StackPaths.BACKUPS
    )
    val mkdir = dirs.joinToString(" ") { ShellEscaper.singleQuote(it) }
    deviceExecutor.run("mkdir -p $mkdir")
  }

  private suspend fun installBundledScripts(assets: AssetProvider, component: String? = null) {
    when (component) {
      null -> {
        installRuntimeCleanupNative(assets)
        installTemplateGroups(
          assets,
          listOf("ssh", "vpn", "ticket")
        )
        installOrchestratorEntrypoints(assets, orchestratorEntrypoints())
        installTicketRootKeyboard(assets)
      }
      "ssh" -> {
        installRuntimeCleanupNative(assets)
        installTemplateGroups(assets, listOf("ssh"))
        installOrchestratorEntrypoints(assets, orchestratorEntrypoints("pixel-ssh-start.sh", "pixel-ssh-stop.sh", "pixel-management-health.sh"))
      }
      "vpn" -> {
        installRuntimeCleanupNative(assets)
        installTemplateGroups(assets, listOf("vpn"))
        installOrchestratorEntrypoints(assets, orchestratorEntrypoints("pixel-vpn-start.sh", "pixel-vpn-stop.sh", "pixel-vpn-health.sh", "pixel-management-health.sh"))
      }
      "management" -> {
        installRuntimeCleanupNative(assets)
        installOrchestratorEntrypoints(assets, orchestratorEntrypoints("pixel-management-health.sh"))
      }
      "runtime_cleanup" -> {
        installRuntimeCleanupNative(assets)
        installOrchestratorEntrypoints(assets, orchestratorEntrypoints("pixel-runtime-cleanup.sh"))
      }
      "ticket_screen" -> {
        installRuntimeCleanupNative(assets)
        installTemplateGroups(assets, listOf("ticket"))
        installOrchestratorEntrypoints(
          assets,
          orchestratorEntrypoints(
            "pixel-ticket-start.sh",
            "pixel-ticket-stop.sh",
            "pixel-ticket-health.sh",
            "pixel-ticket-lifecycle-lock.sh"
          )
        )
        installTicketRootKeyboard(assets)
      }
      else -> error("Unsupported component runtime asset sync target: $component")
    }
  }

  private suspend fun installTicketRootKeyboard(assets: AssetProvider) {
    installSingleAsset(
      assets,
      sourceAssetPath = "ticket-root-keyboard",
      targetPath = "${StackPaths.BIN}/pixel-ticket-root-keyboard",
      mode = "0755"
    )
  }

  private suspend fun installRuntimeCleanupNative(assets: AssetProvider) {
    installSingleAsset(assets,"pixel-runtime-cleanup","${StackPaths.BIN}/pixel-runtime-cleanup",mode="0755")
  }

  private suspend fun installTemplateGroups(assets: AssetProvider, groups: List<String>) {
    val roots = mapOf(
      "ssh" to "${StackPaths.BASE}/templates/ssh",
      "vpn" to "${StackPaths.BASE}/templates/vpn",
      "ticket" to "${StackPaths.BASE}/templates/ticket"
    )

    for (group in groups) {
      val targetRoot = roots[group] ?: error("Unsupported template group: $group")
      installAssetTree(
        assets = assets,
        sourceRoot = "runtime/templates/$group",
        targetRoot = targetRoot,
        mode = "0755"
      )
    }
  }

  private fun orchestratorEntrypoints(vararg names: String): Map<String, String> {
    val scripts = mapOf(
      "runtime/entrypoints/pixel-ssh-start.sh" to "${StackPaths.BIN}/pixel-ssh-start.sh",
      "runtime/entrypoints/pixel-ssh-stop.sh" to "${StackPaths.BIN}/pixel-ssh-stop.sh",
      "runtime/entrypoints/pixel-vpn-start.sh" to "${StackPaths.BIN}/pixel-vpn-start.sh",
      "runtime/entrypoints/pixel-vpn-stop.sh" to "${StackPaths.BIN}/pixel-vpn-stop.sh",
      "runtime/entrypoints/pixel-vpn-health.sh" to "${StackPaths.BIN}/pixel-vpn-health.sh",
      "runtime/entrypoints/pixel-management-health.sh" to "${StackPaths.BIN}/pixel-management-health.sh",
      "runtime/entrypoints/pixel-runtime-cleanup.sh" to "${StackPaths.BIN}/pixel-runtime-cleanup.sh",
      "runtime/entrypoints/pixel-ticket-start.sh" to "${StackPaths.BIN}/pixel-ticket-start.sh",
      "runtime/entrypoints/pixel-ticket-stop.sh" to "${StackPaths.BIN}/pixel-ticket-stop.sh",
      "runtime/entrypoints/pixel-ticket-health.sh" to "${StackPaths.BIN}/pixel-ticket-health.sh",
      "runtime/entrypoints/pixel-ticket-lifecycle-lock.sh" to "${StackPaths.BIN}/pixel-ticket-lifecycle-lock.sh"
    )
    if (names.isEmpty()) {
      return scripts
    }
    return names.associate { name ->
      val source = "runtime/entrypoints/$name"
      source to (scripts[source] ?: error("Unsupported orchestrator entrypoint: $name"))
    }
  }

  private suspend fun installOrchestratorEntrypoints(
    assets: AssetProvider,
    scripts: Map<String, String>
  ) {

    for ((source, target) in scripts) {
      installSingleAsset(assets, source, target, mode = "0755")
    }
  }

  private suspend fun installAssetTree(
    assets: AssetProvider,
    sourceRoot: String,
    targetRoot: String,
    mode: String
  ) {
    val entries = assets.list(sourceRoot)
    for (entry in entries) {
      val source = "$sourceRoot/$entry"
      val target = "$targetRoot/$entry"
      installSingleAsset(assets, source, target, mode)
    }
  }

  private suspend fun installSingleAsset(
    assets: AssetProvider,
    sourceAssetPath: String,
    targetPath: String,
    mode: String
  ) {
    val tempFile = withContext(Dispatchers.IO) {
      val file = Files.createTempFile("asset-stage-", "-${Paths.get(targetPath).fileName}")
      assets.open(sourceAssetPath).use { input ->
        Files.newOutputStream(file).use { output ->
          input.copyTo(output)
        }
      }
      file
    }

    val quotedTemp = ShellEscaper.singleQuote(tempFile.toAbsolutePath().toString())
    val quotedTarget = ShellEscaper.singleQuote(targetPath)
    val quotedParent = ShellEscaper.singleQuote(Paths.get(targetPath).parent.toString())
    val command = """
      set -eu
      mkdir -p $quotedParent
      stage=${'$'}(mktemp $quotedTarget.asset.XXXXXX)
      trap 'rm -f "${'$'}stage"' EXIT
      trap 'exit 143' HUP INT TERM
      cp $quotedTemp "${'$'}stage"
      chmod $mode "${'$'}stage"
      chcon u:object_r:shell_data_file:s0 "${'$'}stage" 2>/dev/null || true
      mv -f "${'$'}stage" $quotedTarget
    """.trimIndent()
    try {
      val result = deviceExecutor.run(command)
      if (!result.ok) {
        error("Failed to install asset $sourceAssetPath -> $targetPath: ${result.stderr}")
      }
    } finally {
      withContext(NonCancellable + Dispatchers.IO) { Files.deleteIfExists(tempFile) }
    }
  }

  private fun accessRoot(config: StackConfigV1, component: String): String =
    if (component == "ssh") StackPaths.SSH else config.vpn.runtimeExecutor

  private suspend fun accessReleaseCommand(config: StackConfigV1, component: String, operation: String): lv.jolkins.pixelorchestrator.deviceexec.DeviceResult {
    val result = deviceExecutor.runScript(
      "/data/local/pixel-stack/bin/pixel-runtime-cleanup access-release $operation " +
        ShellEscaper.singleQuote(accessRoot(config, component)) + " " + ShellEscaper.singleQuote(component)
    )
    check(result.ok) { "Access release $operation failed: ${result.stderr}" }
    return result
  }

  override suspend fun confirmComponentRelease(config: StackConfigV1, component: String): SyncResult =
    runCatching {
      if (component == "ssh" || component == "vpn") accessReleaseCommand(config, component, "confirm")
      SyncResult(true, "Access release confirmed")
    }.getOrElse { SyncResult(false, "Access confirmation failed: ${it.message}") }

  override suspend fun hasPendingComponentRelease(config: StackConfigV1, component: String): Boolean {
    val quotedAccessRoot = ShellEscaper.singleQuote(accessRoot(config, component))
    val result = deviceExecutor.runScript("if [ -f $quotedAccessRoot/access-update.json ]; then /data/local/pixel-stack/bin/pixel-runtime-cleanup access-release pending $quotedAccessRoot $component; else echo pending=false; fi")
    check(result.ok) { "Cannot inspect pending access update: ${result.stderr}" }
    check(result.stdout.trim() in setOf("pending=true", "pending=false")) { "Invalid pending access update result" }
    return result.stdout.trim() == "pending=true"
  }

  override suspend fun recoverAbandonedComponentRelease(config: StackConfigV1, component: String): SyncResult =
    runCatching { accessReleaseCommand(config, component, "recover"); SyncResult(true, "Abandoned access release restored") }
      .getOrElse { SyncResult(false, "Abandoned access recovery failed: ${it.message}") }

  private suspend fun installAccessBundle(
    bundleTar: Path, config: StackConfigV1, component: String, sha256: String, releaseId: String, activate: Boolean = true
  ): ReleaseRollbackMetadata {
    val script = """
      set -eu
      owner_pid="${'$'}(pidof lv.jolkins.pixelorchestrator)"
      case "${'$'}owner_pid" in ''|*[!0-9]*) echo 'Ambiguous Android update owner' >&2; exit 1;; esac
      exec /data/local/pixel-stack/bin/pixel-runtime-cleanup access-release ${if (activate) "install" else "stage"} \
        ${ShellEscaper.singleQuote(accessRoot(config, component))} ${ShellEscaper.singleQuote(component)} \
        ${ShellEscaper.singleQuote(bundleTar.toAbsolutePath().toString())} ${ShellEscaper.singleQuote(sha256)} \
        "${'$'}owner_pid" /data/local/pixel-stack/run/orchestrator-mutation.lock
    """.trimIndent()
    val result = deviceExecutor.runScript(script)
    check(result.ok) { "Access release install failed: ${result.stderr}" }
    return parseReleaseRollbackMetadata(result.stdout, component, releaseId)
  }

  private fun parseReleaseRollbackMetadata(
    stdout: String,
    component: String,
    releaseId: String
  ): ReleaseRollbackMetadata {
    val meta =
      stdout
        .lineSequence()
        .map { it.trim() }
        .filter { it.startsWith("__PIXEL_RELEASE_META__ ") }
        .flatMap { line ->
          line.removePrefix("__PIXEL_RELEASE_META__ ")
            .split(" ")
            .asSequence()
            .filter { it.contains("=") }
        }
        .associate { token ->
          val index = token.indexOf('=')
          token.substring(0, index) to token.substring(index + 1)
        }

    val currentPath = meta["current_path"].orEmpty()
    val installedTarget = meta["installed_target"].orEmpty()
    require(currentPath.isNotBlank()) { "Missing current_path release metadata for $component" }
    require(installedTarget.isNotBlank()) { "Missing installed_target release metadata for $component" }
    return ReleaseRollbackMetadata(
      component = component,
      releaseId = meta["release_id"].orEmpty().ifBlank { releaseId },
      currentSymlinkPath = currentPath,
      previousTargetPath = meta["previous_target"].orEmpty(),
      installedTargetPath = installedTarget
    )
  }

  private suspend fun installSshCredentialSources(config: StackConfigV1) {
    val sourceAuthorizedKeys = ShellEscaper.singleQuote(config.ssh.authorizedKeysSourceFile)
    val sourcePasswordHash = ShellEscaper.singleQuote(config.ssh.passwordHashSourceFile)
    val targetAuthorizedKeys = ShellEscaper.singleQuote("${StackPaths.SSH}/home/example/.ssh/authorized_keys")
    val targetPasswd = ShellEscaper.singleQuote("${StackPaths.SSH}/etc/passwd")
    val legacyTargetAuthorizedKeys = ShellEscaper.singleQuote("/data/adb/pixel-stack/ssh/home/example/.ssh/authorized_keys")
    val legacyTargetPasswd = ShellEscaper.singleQuote("/data/adb/pixel-stack/ssh/etc/passwd")
    val sshAuthMode = when (config.ssh.authMode.trim().lowercase()) {
      "key_only", "password_only", "key_password" -> config.ssh.authMode.trim().lowercase()
      else -> "key_password"
    }
    val keyRequired = sshAuthMode != "password_only"

    val script = """
      set -eu
      src_auth=${sourceAuthorizedKeys}
      src_hash=${sourcePasswordHash}
      dst_auth=${targetAuthorizedKeys}
      dst_passwd=${targetPasswd}
      legacy_dst_auth=${legacyTargetAuthorizedKeys}
      legacy_dst_passwd=${legacyTargetPasswd}
      ssh_auth_mode=${ShellEscaper.singleQuote(sshAuthMode)}
      ssh_key_required=${if (keyRequired) "1" else "0"}

      if [ "${'$'}ssh_key_required" = "1" ] && [ ! -f "${'$'}src_auth" ]; then
        echo "missing SSH authorized_keys source: ${'$'}src_auth" >&2
        exit 13
      fi
      if [ ! -f "${'$'}src_hash" ]; then
        echo "missing SSH password hash source: ${'$'}src_hash" >&2
        exit 14
      fi

      mkdir -p ${ShellEscaper.singleQuote("${StackPaths.SSH}/home/example/.ssh")} ${ShellEscaper.singleQuote("${StackPaths.SSH}/etc")} '/data/adb/pixel-stack/ssh/home/example/.ssh' '/data/adb/pixel-stack/ssh/etc'
      if [ "${'$'}ssh_key_required" = "1" ]; then
        cp "${'$'}src_auth" "${'$'}dst_auth"
        cp "${'$'}src_auth" "${'$'}legacy_dst_auth"
        chmod 0600 "${'$'}dst_auth"
        chmod 0600 "${'$'}legacy_dst_auth"
      else
        : > "${'$'}dst_auth"
        : > "${'$'}legacy_dst_auth"
        chmod 0600 "${'$'}dst_auth"
        chmod 0600 "${'$'}legacy_dst_auth"
      fi

      hash_line="$(sed -n '/[^[:space:]]/ { s/^[[:space:]]*//; s/[[:space:]]*${'$'}//; p; q; }' "${'$'}src_hash")"
      if [ -z "${'$'}hash_line" ]; then
        echo "empty SSH password hash source: ${'$'}src_hash" >&2
        exit 15
      fi

      if printf '%s' "${'$'}hash_line" | grep -Eq '^root:[^:]*:[^:]*:[^:]*:[^:]*:[^:]*:[^:]*${'$'}'; then
        passwd_line="${'$'}hash_line"
      elif printf '%s' "${'$'}hash_line" | grep -Eq '^\${'$'}6\${'$'}'; then
        passwd_line="root:${'$'}hash_line:0:0:root:${StackPaths.SSH}/home/root:/system/bin/sh"
      else
        echo 'invalid SSH password hash format (expected $6$ hash or full passwd line)' >&2
        exit 16
      fi

      printf '%s\n' "${'$'}passwd_line" > "${'$'}dst_passwd"
      printf '%s\n' "${'$'}passwd_line" > "${'$'}legacy_dst_passwd"
      chmod 0600 "${'$'}dst_passwd"
      chmod 0600 "${'$'}legacy_dst_passwd"
      if [ -f "${'$'}dst_passwd" ]; then
        expected_hash="$(printf '%s\n' "${'$'}passwd_line" | awk -F: '$1=="root"{print $2; exit}' 2>/dev/null || true)"
        umount /system/etc/passwd >/dev/null 2>&1 || true
        mount -o bind "${'$'}dst_passwd" /system/etc/passwd >/dev/null 2>&1 || true
        system_hash="$(awk -F: '$1=="root"{print $2; exit}' /system/etc/passwd 2>/dev/null || true)"
        if [ "${'$'}system_hash" != "${'$'}expected_hash" ]; then
          cat "${'$'}dst_passwd" > /system/etc/passwd
          chmod 0644 /system/etc/passwd >/dev/null 2>&1 || true
        fi
      fi
    """.trimIndent()

    val result = deviceExecutor.runScript(script)
    if (!result.ok) {
      error("SSH credential source installation failed: ${result.stderr}")
    }
  }

  private fun ensureRequiredArtifactsPresent(manifest: ArtifactManifest, rootfsArtifactId: String?) {
    ArtifactAdmission.validateRequired(manifest, rootfsArtifactId)
  }

  private fun ensureComponentReleasePresent(component: String, manifest: ComponentReleaseManifest) {
    ArtifactAdmission.validateComponent(component, manifest, false)
  }

  private companion object {
    const val DROPBEAR_ARTIFACT_ID = "dropbear-bundle"
    const val TAILSCALE_ARTIFACT_ID = "tailscale-bundle"
  }
}


data class BootstrapResult(
  val success: Boolean,
  val deviceAccessGranted: Boolean,
  val installedAtEpochSeconds: Long,
  val message: String,
  val installedArtifacts: List<String>
)


data class SyncResult(
  val success: Boolean,
  val message: String,
  val rollbackMetadata: ReleaseRollbackMetadata? = null
)


data class ReleaseRollbackMetadata(
  val component: String,
  val releaseId: String,
  val currentSymlinkPath: String,
  val previousTargetPath: String,
  val installedTargetPath: String
)


data class PreflightResult(
  val deviceAccessGranted: Boolean,
  val selinuxMode: String,
  val writablePaths: Map<String, Boolean>,
  val details: String
)
