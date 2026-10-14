# Portable development migration

## Target and completion

Mac, Codex Cloud and Cursor Cloud develop, publish, build and deploy through the
same repository-owned workflow without manual cloud environment-variable setup.
The active machine builds artifacts; the server receives, verifies and runs them.
Prefer the fastest practical iteration and report network time separately.

Preserve all current features, including the private Kontrole analyzer, Ticket
notifications and HDR. Preserve data, sessions, private/public separation,
rollback and uncertain-action replay fences. This plan replaces the earlier
migration toward Rust; existing production behavior is the compatibility owner.

| Owner | Target |
| --- | --- |
| Ticket, Train, Kontrole public services and Housekeeper | Go |
| Kontrole private analyzer | Go, retaining its existing Telegram transport and separate private service |
| Deployment, mirror, rollback, monitoring, reporting and VPN management | Go |
| Independent phone tools, including the keyboard helper | Go |
| Android app and one shared runtime core | Kotlin/Java |
| Ticket private database sidecar and Tuvumā application | TypeScript |
| Remaining Rust database modules | TypeScript |
| Browser UI | Existing ArrowJS with JavaScript/TypeScript |

Keep useful thin Bash/Python entrypoints and upstream services. Do not revive
retired phone workloads or change working account/access identities.

## Implementation order

1. Establish the minimal artifact flow and remove repeated dependency install,
   binding generation and unchanged compilation from ordinary iteration.
2. Move operations programs to Go while retaining their command contracts.
3. Replace Android Rust, consolidate its five support modules into one JVM
   runtime core, and retain Android capture, codec, accessibility and lifecycle.
4. Migrate server applications, the retained analyzer and private SDK services.
5. Convert database modules: operational logging, Tuvumā, then Ticket. Prove an
   in-place upgrade and rollback with synthetic data before production; keep
   existing schemas, permissions, schedules, identities and transaction outcomes.
6. Remove superseded implementations and build routes after accepted cutovers.

Housekeeper now uses standard-library Go and the first executable artifact flow:
locally build the program, export public CA trust from the pinned runtime and
verify both against the release manifest. Current Rust and Go passed the same
58 daemon scenarios; isolated real qBittorrent acceptance and the ordinary Go
production release passed. The Rust source and Cargo files are removed. A first
pipeline activation failure exercised automatic rollback; both corrected Rust
and Go releases passed server admission and health with read-only release mounts.
The wider operations, Android, server and database migrations remain pending.

The memory reporter is also standard-library Go. Its ordinary local installation
passed on the host with the existing timer, report validator and permissions;
application containers remained unchanged. Generated Go binaries are excluded
from release inputs, and Go producers ignore persisted compiler settings.

The complete deployment validator, release-source checker, Compose rollback,
host mirror and local release cleanup now use standard-library Go through their
existing entrypoints. Their command, permission, interruption and data-preserving
contracts passed, including isolated Linux installation and real SSH mirror and
Compose recovery checks with synthetic state. Superseded Rust source is removed;
the next eight operations owners now also use Go: qBittorrent configuration,
cloudflared configuration, release metadata, Tailscale routes, Jellyfin bootstrap,
qBittorrent storage, public validation and Docker cleanup. All eight installed
configuration tools now compile on the active machine without Rust or a Docker
build. The existing finite source receipt and receiver remain unchanged. The
complete Linux installation, interruption and recovery journey passed before
publication. Netdata, Mesh certificate renewal, the phone bridge and qBittorrent
runtime now also use Go through the same callers; source, isolated checks and
their ordinary production updates passed. The operations Rust package and compiler route are removed.
The eight-tool receipt records the actual Go toolchain and needs no local Docker
admission step. Tiny remains separate migration work. Their live acceptance and
deployment observations belong in the cloud acceptance record below.

Deployment reporting now uses Go through the existing launcher and private
publisher. Its source checks and a real completed-run write/readback passed;
the four inactive Rust reporter inputs are removed. Logging's database remains
Rust while its separate TypeScript migration awaits production acceptance.

Ticket's private database sidecar now uses the official TypeScript SDK and Node's
existing signing facilities, with one bundled executable. The public service is
Go; the database, browser bindings and phone retain their current owners.
A sidecar-only deployment builds and activates that service alone while retaining
full Ticket validation. Source gates and populated database transition/recovery
checks passed; production acceptance is recorded with its release below.
The sidecar now sends only its checked script and existing manifest, mounted
read-only into the pinned reusable Node runtime. It no longer builds or transfers
a custom runtime image. Actual AMD64 receiver checks, live database/logging
connection, signed-in fresh Ticket and unchanged nonselected services passed.

The complete public Go service is adopted in shared source. Its current
full database authority journey passed with authenticated member removal and
reconnect state, and its existing package/selection checks passed. Browser assets
and current database sources are unchanged. Actual Linux receiver execution,
the standard public-service release and signed-in fresh-browser acceptance passed.
Production public Ticket now runs Go. The first attempt exercised exact Rust
rollback after an old curl-only check failed; the corrected existing check uses
the smaller runtime's wget. The 43 inactive public Rust/build/comparison files
are removed; current Go/Python behavior checks and immutable rollback images
remain. Public selection now builds and activates only the public service across
all profiles, retaining full Ticket diagnostics and validation. Changed companions
are selected explicitly. Existing negative scans are grouped without dropping
checks; actual release timings belong in the cloud acceptance record.

The complete Ticket TypeScript database source is checkpointed beside the active
Rust module. Real local membership, numeric/string and raw-metadata checks passed,
including defaults, permissions, schedules and view dispatch order. A populated
Rust-to-TypeScript-to-Rust journey also preserved members, invitations, sessions
and revocations. This is not a production cutover; populated activity and the
remaining action/calendar behavior still need acceptance. Keep Rust active until
affected behavior and production migration pass. Stage only the 38 TypeScript inputs for its
explicit native `--js-path` publication; never use implicit mixed Cargo/package
selection. No generated bundle or audit inventory is shared as product source.

Train's complete public runtime, importer and bundle publisher now use Go.
The active machine builds three executables and public CA trust for the pinned
Alpine runtime; server admission checks the same small component manifest.
Current source, database/runtime, bot and operator checks passed. Production
serves all five compiled release facts, a fresh timetable and the retained
signed-in Arrow map. The 54 superseded Rust/build/comparison files are removed;
current Python journeys remain, and the canonical database stays TypeScript.
The old Rust release is retained for rollback. Timings and the repaired first
deployment failures are recorded in the cloud acceptance record.

Android source now uses one Kotlin/Java runtime core instead of five support
projects, with Go for the packaged root tools and host monitoring/cleanup.
The ordinary APK path no longer compiles owned Rust/JNI or requires an NDK;
the separate upstream Dropbear build retains its NDK requirement. Existing
signing, provenance, installation, calibration and action ownership stay with
their current callers. Scoped Mac checks, a signed source-dirty APK and an
isolated native Linux executable-retention check passed. The inherited workspace
cleanup index-failure gap now stops before deletion. The saved-source APK is
installed with its original signer, exact packaged Go tools and a fresh signed-in
Ticket stream. Runtime capability and keyboard invalid-input refusal execute on
Android. Actual keyboard entry, restoration, touch/brightness acceptance and
current cloud measurements remain pending. The two superseded host Rust monitor
and workspace-cleanup programs are removed after their independent Go acceptance;
37 phone Rust/Cargo files and four comparison owners remain until those accepted
boundaries.

## Artifact and acceptance contract

Build changed components and affected dependencies only. Keep browser assets,
programs, database modules and phone utilities independent. Use one ready-to-run
component bundle, a small manifest, pinned reusable runtimes and the existing
deployment owner. Verify checksums, target, identity and permissions before
activation; preserve locks, health checks and a working rollback release.
Approved credential consumers keep private inputs outside artifacts and reports.

Use focused checks during iteration and the relevant final profile once. Compare
equivalent cold/warm builds, edit-to-running time, Git publication, transfer,
activation, complete source handover and build/runtime resources on all three
platforms. Record unavailable measurements explicitly. No new five-run matrix
or fabricated aggregate of nested phase clocks is required.

Done requires measured faster iteration, retained-feature parity, verified live
releases/rollback, recorded platform results and ordinary development without
project-owned Rust or C compilation. A source build alone is not deployed,
authenticated, durable or physical-device proof.

## Owners and recovery

Root [guidance](../../../AGENTS.md) and [cloud development](../../runbooks/CLOUD_DEVELOPMENT.md)
own source handover. [Ticket](../../../workloads/ticket-remote/CURRENT.md),
[Pixel](../../../pixel/AGENTS.md), [Train](../../../workloads/train-bot/AGENTS.md),
[Kontrole](../../../workloads/satiksme-bot/AGENTS.md) and each workload's current
guide own acceptance. Keep physical actions guarded; never replay uncertain input.

The old Rust migration's source-footprint comparisons and unverified acceptance
layers remain historical evidence in the [original ledger](https://github.com/ropepop/ops/blob/12fc129186241d23ca1ac90ef4d3537d27b4a680/docs/plans/active/rust-migration.md)
and [September report](../../../ops/reports/2026-09-30-rust-migration-final.md).
Current delivery observations and timings belong in the existing
[cloud acceptance record](../../runbooks/CLOUD_UNIFIED_TRIAL.md), not this plan.
