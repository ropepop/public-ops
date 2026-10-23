# Pixel Stack Architecture

This is the canonical architecture map for the Pixel/orchestrator stack. From the ops root, keep new runtime and deploy evidence in ignored `pixel/.artifacts/evidence/`, sanitized new measurements in `ops/reports/`, and historical Pixel measurements in `archive/pixel/reports/`; keep the stable system shape here. Use [ROOT_OPERATIONS](../runbooks/ROOT_OPERATIONS.md) for hands-on operations.

## 1. System Purpose And Boundaries

The rooted Pixel runs Ticket and its required device-side support, with ADB and
SSH access. The Android orchestrator manages that runtime, its health and
housekeeping. Existing Tailscale connectivity provides private access to the
device. Application servers, bots and other server workloads run on the VPS
from the canonical `ops` repository.

In scope:

- Android app control plane under `android`.
- Rooted runtime under `/data/local/pixel-stack`.
- Component registry, module manifests, and redeploy ownership.
- Ticket's device runtime under `android/app/src/main/java/lv/jolkins/pixelorchestrator/app/ticket/`.
- Evidence and health outputs under `ops/` and `runtime/schemas/`.

Out of scope:

- Independent legacy autostart mechanisms after cutover.
- Runtime mutations that bypass module ownership metadata.
- Treating reports as canonical architecture.
- Installing or restarting historical phone bots, DNS/DDNS, notification,
  subscription or task-runner services. Retained source and configuration
  fields are compatibility/reference material, not active deployment scope.

## 2. Control Plane

The control plane is the Android app plus its host-side deploy scripts.

```mermaid
flowchart TD
  A["deploy_orchestrator_apk.sh / tools/redeploy.sh"] --> B["SupervisorService action"]
  C["BootReceiver"] --> B
  UI["Material 3 Compose dashboard"] --> B
  B --> D["OrchestratorFacade"]
  D --> E["RuntimeInstaller"]
  D --> F["SupervisorEngine"]
  D --> G["RuntimeHealthChecker"]
  D --> H["StackStore"]
  E --> I["/data/local/pixel-stack"]
  F --> I
  G --> I
  B --> O["RAM-only orchestrator event queue"]
  O --> P["Private operationallog_event table in operational-logging-prod"]
```

Key roles:

- `SupervisorService` receives deploy, boot, start, stop, restart, health, and cleanup actions.
- The phone UI is one lifecycle-aware Material 3 Compose scroll. It presents state through `DashboardUiState` and typed `DashboardAction` values, while operations that can outlive the Activity run in `SupervisorService` and report back through bounded action results.
- `OrchestratorFacade` applies component ownership, config writes, runtime mutation order and typed redeploy admission.
- `RuntimeInstaller` syncs bundled runtime assets and installs component releases.
- `SupervisorEngine` starts, stops, restarts, and health-checks runtime components.
- Manual restart starts only after a successful stop. A failed stop saves the existing failed/degraded state and reaches the caller as a failure; an old healthy listener cannot mask it. Cancellation propagates without a normal failure receipt.
- Readiness starts acquire the same runtime mutation lock as deployment before writing configuration or starting a component, and retain it through health confirmation. An explicit redeploy may wait within the existing ten-second budget for its own component's start or known maintenance to finish, without clearing that owner's lock; unrelated owners remain blocked. Deployment cannot interrupt a readiness start. Standard Ticket redeployment requires healthy Ticket module evidence, alongside the existing cross-component policy.
- An explicit runtime-changing Supervisor intent defers Ticket monitor initialization until its command settles so it cannot launch a competing start before its own admission. This starts the enabled periodic monitor when the intent created a new Supervisor process, with its first ensure at the existing tick; disabled reliability cancels that monitor without issuing a new stop. It therefore does not immediately undo an explicit start or stop. Passive/resume checks and the persistent reliability toggle remain unchanged; all readiness starts still use the shared mutation lock.
- `RuntimeHealthChecker` synthesizes component health from runtime probes.
- `runtime_cleanup` is a scheduled/manual job component. It runs through the Android cleanup action, uses the runtime mutation lock, and reports health from cleanup reports.
- `StackStore` persists app-private config and state.

Ticket's rooted start/stop/health entrypoint paths are small exec adapters to
the packaged `pixel-runtime-cleanup` Go command in `tools/go`. Its
`ticket_lifecycle` owner chooses flags, config equality, waits, PID lock
arbitration and secure-setting restore/readback. POSIX env sourcing and the
existing Android/network tools perform effects. Original entrypoint basenames
remain argv dispatch modes so an older lock reader can recognize the native
owner during coordinated rollback. Full and Ticket-scoped asset sync installs
the executable before its callers, and freshness checks cover both. Asset
installation stages beside the destination and renames the completed file;
it never truncates a running executable. Source and installed acceptance are
recorded separately in the
[history recovery index](../../../docs/archive/README.md).

`pixel-management-health.sh` is also an exec adapter to that same standalone
binary. Its `management_health` owner reads platform facts, resolves network
and listener identity, compares authentication state and emits the established
ordered report and readiness result. POSIX SSH/VPN/DDNS config sourcing,
Android observation commands and upstream network tools remain effect adapters.
Full, SSH, VPN and management asset sync publishes the native owner before
this caller. Local probes remain local; explicit deep probes retain their
bounded public-IP/banner checks. Report translation remains in the existing typed Kotlin general-health owner,
with unchanged authentication acceptance policy.

## Implementation boundaries

The Android build has two modules: `app` for Android entrypoints and device
effects, and the pure Kotlin/JVM `runtime-core` for configuration, root-command
execution, installation, supervision and health. The core retains the existing
package names, public APIs, serialized data and private persistence paths.
Private StackStore file I/O and migration/redaction, artifact admission and
SHA-256 hashing, supervisor state reductions and restart backoff execute in
Kotlin using the existing typed APIs and platform file/crypto operations.
General-health probe construction, complete marker admission and snapshot
decisions also execute directly in Kotlin using the typed configuration and
result. Redeploy route/config admission, neighbor health stabilization and
rollback reasons execute directly in the existing typed OrchestratorFacade;
its mutation, cancellation, install and rollback effect positions are unchanged.

Weekly cleanup calendar and exact-alarm decisions execute directly in Kotlin
with Java time and the existing Android alarm adapter. No maintenance JNI
entrypoints remain.
Telemetry admission, retry arithmetic and bounded RAM queue decisions execute
directly in the existing typed Kotlin owner. Its external scalar reducer bytes,
process-only lifetime, current lock, in-flight exclusion and transport effects
are unchanged; no internal JSON/JNI metadata conversion remains.
Kotlin retains public DTOs, synchronization, clocks and device calendar conversion,
controller calls, root/network effects, coroutine scheduling and existing writes.
Ticket capture/codec policy and calibrated action/date/control classifiers execute
in Java at their existing Android effect boundaries. The app has no separately
built JNI decision library. The Go root commands keep the existing packaged asset
and executable paths, and remain outside the JVM core. These boundaries add no
service, state store, polling loop or physical-action authority.

The signed APK carries its four release-provenance values in one generated asset.
The existing `OrchestratorReleaseProvenance.current(assets)` owner reads it through
the shared asset provider for action receipts, dashboard identity and telemetry.
Per-build identity changes repackage and sign the APK without invalidating JVM
tests or compiled application code. Assembly verifies all four packaged values
against the current build; missing or malformed identity fails rather than
inventing a fallback. Current action results always include that identity;
historical results without it remain readable with an absent provenance value.
Android's native DEX compression keeps this as one signed APK, received and
verified by the existing installer without a separate transfer format.

StackStore uses private same-directory atomic replacement. Corrupt or unreadable
files load defaults without a repair write. Write failures stay visible and
preserve the previous destination. Interrupted temporary files are ignored,
and a failed write removes only its own staging file. Malformed UTF-16 is rejected
for stored bytes and artifact source paths; supervisor values are never repaired
by a lossy text conversion. Generic file errors stay bounded while named artifact
missing-file and access-denied exceptions remain visible. Telemetry selection and
marking stay atomic under the existing lock, delivery stays outside it, and the
queue remains memory-only. Weekly cleanup preserves device timezone gaps/overlaps
and the existing Monday 03:00 alarm with permission-dependent exactness.

## 3. Runtime Plane

The rooted runtime root is `/data/local/pixel-stack`.

```mermaid
flowchart LR
  A["/data/local/pixel-stack/conf"] --> B["bin entrypoints"]
  C["bundled runtime assets"] --> D["templates"]
  D --> B
  B --> E["rooted services and jobs"]
  E --> F["run state and pid files"]
  E --> G["logs"]
  E --> H["component app roots"]
```

Primary paths:

- `/data/local/pixel-stack/bin`: Ticket and access entrypoints such as `pixel-ticket-start.sh` and `pixel-ssh-start.sh`. Historical entrypoints may remain as inert residue; their presence does not authorize starting them.
- `/data/local/pixel-stack/templates`: rendered service loops, launchers, and helper templates.
- `/data/local/pixel-stack/conf`: config, env files, secrets, runtime manifests, and staged component releases.
- `/data/local/pixel-stack/run`: runtime state, pids, and action-result files.
- `/data/local/pixel-stack/logs`: component logs.
- `/data/local/pixel-stack/apps/*`: app-style workload roots with immutable releases where applicable.
- Retired DNS chroots and their historical state are outside the active runtime. Normal bootstrap must not repopulate them; cleanup still requires current protected-path and process/mount proof.

App-private persisted state stays in the Android app files directory under `stack-store/`.

## 4. Component Ownership

The active registry is `runtime/modules.yaml`, with the
generated Android asset `runtime/component-registry.json`. It declares these
five components. `management` is a health result and `runtime_cleanup` is a
housekeeping job; neither is another application server.

| Component | Owner path | Runtime type | Redeploy mode | Notes |
| --- | --- | --- | --- | --- |
| `ssh` | `android` | rooted service | `artifact_release` | Owns Dropbear bundle and port 2222 management path. |
| `vpn` | `android` | rooted service | `artifact_release` | Existing Tailscale connectivity for ADB/SSH and Ticket access; distinct from VPS Tiny-VLESS. |
| `management` | `android` | synthetic health | `derived` from `vpn` | Represents management reachability. |
| `runtime_cleanup` | `android` | job | `job` | Weekly Monday 03:00 cleanup owns 30-day artifacts and releases. A frequent lane runs immediately and hourly for root history, 24-hour action receipts, and bounded allowlisted logs. |
| `ticket_screen` | `android` | rooted service | `job` | Private Pixel-side Ticket health, session, and video interfaces; durable auto-start is controlled by the Android ticket service toggle. |

Derived components must not be redeployed as independent owners. Historical
DNS, DDNS, remote, Train, Satiksme, notifier and subscription fields can remain
visible as disabled saved state. They are absent from the active registry and
must not be revived or migrated on the phone.

Management access remains minimal: Android init owns `adbd` on 5555, and the
existing SSH/VPN owners provide Dropbear on 2222 and Tailscale. The one-shot
`runtime/boot/99-wireless-adb.sh` replaces the existing
device boot hook at the same path under `/data/adb/service.d/`; it installs IPv4
and IPv6 ADB guards allowing Tailscale and local Wi-Fi before enabling TCP,
requires Android key authentication, preserves non-expiring approved keys, and
adds no resident service. SSH uses key-only authentication
and its existing Tailscale-only guards. Native dynamic wireless debugging is
disabled in the production VPN configuration. See the root-operations runbook
for installation, host-key verification and acceptance checks. The private
repository intentionally tracks the access instructions and credentials in
`access/`; they must not enter public mirrors.

## 5. Deployment And Update Model

Use the narrowest action that matches the intended mutation.

- `bootstrap`: clean-room install, first provision, or intentional shared-platform refresh.
- `redeploy_component`: day-2 update path for one service, job, or derived owner. It syncs only the target-owned runtime assets and verifies health according to redeploy metadata.
- `restart_component`: lifecycle control only. It must not publish a new release or repair stale runtime assets.
- `start_component` and `stop_component`: runtime control without release mutation.
- `health` and `health_component`: validation without APK installation. Full health can resume an already-running persisted supervisor, as described below.
- `cleanup` and `start_component runtime_cleanup`: manual cleanup paths. The scheduled cleanup alarm runs the same action weekly on Monday at 03:00 device-local time.

Explicit redeploy waits up to ten seconds when this process knows frequent maintenance owns the mutation lock. The cancellable wait releases the admission mutex between checks, then acquires the lock atomically before executing the action once. Other active in-process owners retain immediate refusal; existing stale-lock recovery is unchanged. No action is replayed.

Host-side deployment uses three explicit profiles:

- `fast`: the inner development lane. It defaults to orchestrator-only scope, builds the orchestrator once through the Gradle cache, and installs only when the installed package is absent or its bytes differ. An explicit `--apk` freezes that file: a normal run uses it for one Ticket redeploy before health, and installation happens only when the installed package is absent or different, while `validate-only` uses the same snapshot only as the runtime-asset byte oracle and does not build, sign, install, or repair. Health does not require a local APK. Freshness for a selected APK reads a fixed ZIP allowlist and does not execute extracted scripts. It performs local readiness checks, and records per-phase timings from a monotonic clock. A direct `redeploy_component ticket_screen` selects this profile when no profile was supplied, so the normal Ticket update path stays below its one-minute budget; other actions still default to `standard`. Timing telemetry contains only safe run metadata and is handed to the sibling deployment reporter asynchronously, so it cannot delay or change a deploy result; interrupted runs are marked `cancelled` while preserving their signal exit code. For `redeploy_component ticket_screen`, it keeps the mutation lock, target asset sync, runtime-input write, restart, and local `/api/v1/health` proof, but intentionally skips unrelated full-system/network probes. The host wrapper trusts artifact-backed embedded proof after a mutating Ticket deploy; validate-only runs and non-artifact fallbacks use `health_component ticket_screen`. Use `standard` or `full` when cross-component validation is required.
- `standard`: the normal targeted deployment lane. Its APK build runs all runtime-core and app debug unit tests and packages a signed, non-debuggable APK at the existing debug artifact path. It applies the changed scope and checks the affected component without running every destructive or external probe.
- `full`: the release-assurance lane. Its APK build retains unit tests for all Android variants. It packages the complete selected runtime set, runs strict checks, and performs retention cleanup.

All Ticket redeploy profiles preserve the orchestrator process and logs before dispatch: APK replacement already replaces the process, and the component action owns Ticket's stop/start. Permission repair and each profile's health checks remain in place.

APK installation requests Android's package-scoped `speed` compilation in the same native installer transaction. Before supervisor dispatch, deployment verifies pinned installed bytes and the exact base APK's effective primary ARM64 `speed` status. An explicit `--install-apk` may reinstall identical bytes once when that optimization is missing; a failed or unproved optimization stops deployment without clearing profiles or app data. Health and cleanup preview do not install or optimize. Only `fast` permits a typed debuggable legacy APK rollback with an explicit unoptimized warning; it does not count as performance acceptance.

APK/runtime deployment and the local-first host mirror remain separate safety boundaries: a normal redeploy does not silently push pending secret or environment changes. A configuration-coupled APK change must run `mirror-audit`, explicitly stage it with `mirror-push`, verify the protected files, and then deploy the APK. During a filename migration, keep the old files beside the new files until the new APK proves its cloud write, then remove the legacy copies with a second audited mirror push. `deploy-config` recognizes Ticket and operational-logging environment/token changes and restarts `ticket_screen` so both the Ticket worker and process-only general telemetry reload their configuration.

Mirror collection streams one native tar archive through the existing root transport into a local private temporary file (0600). It creates no remote snapshot archive; its private remote file list is removed on completion or cancellation. Runtime artifact exclusions and native mirror conflict checks still apply. Collection requires key-based SSH or ADB: the legacy password/Expect path uses a text terminal and cannot preserve binary archive bytes.

The same transport owns temporary SSH forwarding for local health reads. Its listener binds explicitly to 127.0.0.1 and fails if the selected local port cannot be acquired, regardless of inherited SSH gateway settings. Cloud reads use the cloud's HTTP client through that authenticated forward and retain the existing bounded cloud-owner cleanup; they do not require an unowned HTTP client on the phone.

Runtime start commands are idempotent. When installed inputs are current and the owned process plus local listener are healthy, they return without rewriting files or restarting the service. Independent health probes and deployment actions run with bounded timeouts, use owner-aware locks, and poll actual readiness instead of sleeping for a fixed delay. Slow public-network checks belong to deep/full health modes so a healthy local component does not wait on an unrelated external round trip.

The full deployment health result is configuration-aware. Root access, the supervisor heartbeat, and the local Ticket listener are always strict gates. Other components are gates only while enabled or explicitly required; a disabled DNS, DDNS, remote surface, train bot, Satiksme bot, site notifier, or subscription bot remains visible as `disabled` but is neutral to deployment success. Ticket remains strict even when its generic module auto-start flag is off, because the separate Android Ticket toggle owns that runtime. Management reachability remains strict while enabled. Authentication drift stays visible through `managementAuthHealthy`, module details, and warning evidence, but it blocks deployment only when `supervision.managementRequireAuthConsistency=true`.

After Android process loss, the explicit full-health action resumes an already-running persisted supervisor before checking its heartbeat. It uses the existing engine guard: stopped or absent supervision stays stopped, an active loop is retained, and component starts are not replayed. This does not rewrite configuration or runtime environment files.

`ticket_screen` has an extra Android-side reliability toggle. When off, the supervisor loop must not auto-start that component. When on, SupervisorService keeps the local ticket server and tunnel ready after app start, package replace, and phone reboot, while leaving ViVi and capture idle until a viewer requests the stream. A clean-device or recovery deployment may opt in with `deploy_orchestrator_apk.sh --action redeploy_component --component ticket_screen --enable-ticket-service`. The flag is rejected for every other action or component, defaults to no preference change, and persists the setting through the Android preferences store before the redeploy rather than editing app-owned XML from a root shell. If redeploy fails, a previously disabled setting is restored and readiness work is stopped; an already-enabled setting remains enabled.

Release modes:

- `artifact_release`: a versioned artifact is staged and installed, usually into an immutable release root.
- `job`: sync config/assets and run or restart a command without an immutable release artifact.
- `derived`: health/update surface owned by another component.
- `asset_refresh`: component-owned asset refresh without a release artifact, if a future module declares it.

Deployment payloads use one content-addressed device store at `/data/local/pixel-stack/conf/runtime/artifacts/sha256/<sha256>`. Runtime and component manifests reference that canonical path; a deploy transfers only a missing hash, verifies every hash before atomically activating the new manifest, and removes interrupted staging on exit. The active manifest always exists after the first successful activation. A previous manifest exists only after a distinct active manifest is successfully superseded and protects that one rollback generation; identical restaging does not manufacture a false rollback generation. The Android installer deletes its app-private staging copy in a `finally` path after success or failure. Retired DNS artifacts are excluded from normal runtime packaging and cannot be recreated by bootstrap.

Operational details live in [ROOT_OPERATIONS](../runbooks/ROOT_OPERATIONS.md). Module-specific overlays live under `docs/runbooks/`.

SSH and Tailscale executable updates use `access-release` in the existing native
runtime binary. Only named executable bytes enter immutable
`ssh/releases/<artifact-sha>/bin` or `vpn/releases/<artifact-sha>/bin` generations;
configuration, host keys, credentials and VPN state stay outside them. Existing
`bin` directories remain directories. Initial migration saves the complete legacy
generation first, then atomically replaces each executable with a link through
`current/bin` while `current` still resolves to legacy. The final `current` switch
is a same-directory atomic rename. Complete generations and transaction records
are flushed before activation. `confirmed`, `previous`, the intended `staged`
generation and any generation used by a live executable are retained; uncertain
process inspection prevents pruning.

The pending record belongs to the existing Android mutation acquisition: app PID,
process start/boot identity and a unique acquisition token. Supervisor recovery
drains before deployment and remains paused until that acquisition is released.
Enabled updates require a proved stop, candidate start and readiness before
confirmation. A failed or uncertain installation consults the pending record;
failures before activation do not restart working access. Rollback stops the
candidate before restoring the prior pointer and clearing the journal, then
starts and verifies the prior generation. Lifecycle startup/resume reconciles
abandoned records even if a listener remains healthy; diagnostic health reports
pending work without repairing it. Disabled components receive validated staging
only and require an enabled redeploy to activate. Keep a verified recovery APK
that understands this layout before migrating the installed access paths.

Cleanup preview uses the exact installed native executable after capability
verification. The host requires a signed preview-capable APK matching installed
bytes, so an older `versionCode=1` APK cannot be cold-started accidentally. Preview
does not build/install/provision, repair permissions, sync runtime assets, recover
an old mutation lock, force-stop the app or delete prior deployment staging.
Cold preview service startup starts no normal maintenance/readiness work and is
not sticky. Protected history and preview checks precede interrupted DB recovery;
preview never deletes/restores DB, WAL, SHM, backups, artifacts or logs. Bounded
preview reporting/scratch is separate from the last real cleanup report.

## 6. Observability And Evidence Flow

The system uses `PIXEL_RUN_ID` to correlate host deploys, Android actions, component logs, and evidence outputs.

Action results carry the packaged APK provenance described above. Dirty or
uncommitted builds remain allowed for local iteration, but their status is
explicitly visible in the result and must not be described as a clean release.

Canonical evidence locations:

- `pixel/.artifacts/evidence/<module>/`: ignored local runtime or deploy evidence for active investigations, relative to the ops root.
- `ops/reports/`: sanitized new analysis and measurement reports.
- `archive/pixel/reports/`: historical Pixel analysis and measurements.
- `runtime/schemas/`: observability event and health schemas.
- `/data/local/pixel-stack/run/orchestrator-action-results`: short-lived on-device action results. A confirmed consumer deletes them immediately; interrupted consumers have a 24-hour fallback.
- `/data/local/pixel-stack/run/runtime-maintenance-latest.json`: one atomic, path-free result for the immediate/hourly maintenance lane, including its limits, post-run sizes, bounded category totals, and deferred or failed state.
- `/data/local/pixel-stack/logs`: unavoidable allowlisted service logs only. Each known process keeps one 1 MiB active file and one 1 MiB rotation, with a 32 MiB total stack ceiling.
- `/data/local/pixel-stack/logs/events/cleanup-*.json`: exactly one latest cleanup summary, containing counts and reclaimed bytes but no path lists.
- `operational-logging-prod.operationallog_event`: the single private operational-history data table for deployment, general Pixel, and Ticket diagnostic events. General Pixel events retain fixed enums/scalars and database-time 24-hour expiry. Ticket application/control state remains in `ticket-remote-prod-v3`; only bounded Ticket diagnostics use the shared logging table.

The Android observability sender reads `OPERATIONAL_LOGGING_HOST`, `OPERATIONAL_LOGGING_DATABASE`, and `OPERATIONAL_LOGGING_SERVICE_TOKEN_FILE` from `/data/local/pixel-stack/conf/apps/operational-logging.env`; its token remains in `/data/local/pixel-stack/conf/apps/operational-logging-token`. It owns a serialized, priority-aware queue only in process RAM. The queue is capped at 4 MiB and 24 hours, retries with backoff, exposes the newest 20 safe events to the dashboard, and is intentionally lost on app death or reboot. It never creates a queue file, database, cache entry, or backup. Durable phone state remains limited to settings, safe display/performance recovery, the latest cleanup summary, and a temporary in-progress cleanup checkpoint.

Support sharing creates one redacted ZIP in the app's internal cache and grants a receiving app read-only access through the restricted FileProvider. It includes no raw runtime logs and expires on share close, next launch/export, or within 24 hours.

Do not promote a measurement report into architecture by reference alone. If a report changes understanding of the stable design, update this architecture doc or the relevant subsystem doc and link the report as evidence.

## 7. Safety Boundaries And Do-Not-Weaken Invariants

These boundaries are architectural constraints:

- Keep root access behind orchestrator-owned commands and component entrypoints.
- Root command execution must drain stdout and stderr concurrently, enforce timeouts, and clean up timed-out shell process trees. Long-lived orphaned root helpers are treated as reliability bugs because they can heat the phone while no visible project work is happening.
- Ticket start/stop serialization must inspect lock-owner command lines through a one-second bounded reader. A confirmed Ticket lifecycle owner retains the lock; a live owner whose command line cannot be read also retains it conservatively; dead owners and live PID reuse may be removed only after the owner file is read unchanged a second time. Cleanup remains limited to `owner.pid` plus the empty Ticket lock directory.
- Keep component redeploy ownership explicit in manifests and registry entries.
- Do not use `restart_component` as an update shortcut.
- Do not share mutable runtime roots between sibling app-style workloads.
- Do not weaken notification lockdown, secure-window handling, input safety, or tunnel access controls without updating the relevant architecture and runbook.
- Do not treat public and Pixel-local ticket surfaces as the same deploy target.
- Do not clear browser profiles, cookies, or stored auth state unless explicitly requested.
- Runtime cleanup must remain allowlisted and protected-path driven. Its existing shell path launches the Go Android executable packaged by the APK. Go owns target admission, retention, rotation and rollback; Android retains protected active/rollback generations, scheduling, mutation locking, root execution/timeouts and reports. It must not delete active runtime artifacts, chroots, current releases, state, run, conf, ssh, vpn, `/data/app`, or Termux repo roots. See [history recovery index](../../../docs/archive/README.md).
- Frequent maintenance runs immediately when the supervisor starts and hourly thereafter. If the runtime mutation lock is occupied, it records the deferral and retries once after 60 seconds. It rotates root-command history above 32 MiB with overflow-safe DB/WAL/SHM accounting and root re-verification, removes action receipts older than 24 hours, and enforces one-MiB allowlisted log and 32-MiB aggregate limits. Cleanup never changes root authorization.
- Ticket hierarchy XML is transient only: known filenames are swept at Ticket startup and deleted on success, failure, timeout, or cancellation.
- When touch brightness is enabled, it is the sole owner of physical panel brightness, physical-touch timing, and side-button darkening. Ticket brightness guards and other screen guards must park instead of writing the panel.

Historical rollout measurements and removed release notes are recoverable through
[the repository history index](../../../docs/archive/README.md). They do not prove
the installed version or current device acceptance.

Android cleanup decisions are typed Kotlin inside their existing caller owners:
NightlyCleanupSupport retains protected active/rollback generations, two newest
notifier cohorts, report summaries and path-free persistence;
RuntimeCleanupComponentController retains read-only health/protocol/freshness
decisions. Their internal JSON/JNI dispatch and NativeCleanupPolicy are removed.
Existing cleanup locking, preview admission, root commands, cancellation behavior
and report pruning stay in place. Malformed artifact paths are rejected before
cleanup. Standalone cleanup target admission and physical effects retain their
separate owner and require integrated device acceptance.
