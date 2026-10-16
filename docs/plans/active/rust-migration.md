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

## Current implementation and remaining work

| Area | Accepted implementation | Remaining boundary |
| --- | --- | --- |
| Server applications | Ticket, Train, Kontrole and Housekeeper use Go; the private Kontrole analyzer, session and persistent lock remain separate. Current Kontrole publication/product journeys use Go and TypeScript and retain all 83 original assertions. The repaired public location response passed deployed and signed-in browser checks. | Complete remaining provider delivery and timing evidence. |
| Operations | Go operations programs handle validation, mirror, rollback, release/configuration, monitoring, reporting and Tiny VPN management, with Bash retaining deployment orchestration. Ticket's full workload validation uses one Go call instead of sixteen SSH calls; native Mac/Cursor checks passed in 5.153/5.319 seconds. Train's four readiness probes retain 90-second/5-second polling and one authentication suite in the Go owner; native checks passed in 20.520/22.448 seconds. Component admission now uses the existing Go batch through a 14-line Bash caller; private configuration uses its existing Go owner and ordinary errors. Installed tools build only after the verified cache miss. | Complete provider evidence and retain incomplete-process-scan refusal. The Go admission replaces policy within an already batched call; it is not a new network saving. |
| SDK services and databases | Ticket's private SDK sidecar and Tuvumā application use TypeScript. Operational logging, Tuvumā and Ticket databases passed retained-data TypeScript cutovers and rollback. Train's canonical database remains TypeScript; its obsolete Rust investigation is removed, retaining all-current-table storage/privacy checks in the existing journey. All 18 owned disposable database starts now use temporary signing-key paths. | Native Codex logging now passes all 63 database checks and 143 contract comparisons. Ticket report checks remain unrun: writable Brave storage now works, but extraction exhausted the native task disk allocation. Historical Rust artifacts remain available for verified recovery; finish remaining provider acceptance. |
| Android | One Kotlin/Java runtime core and packaged Go root tools are installed with the existing signer. The 37 obsolete Rust/Cargo files and unused builder are removed; all 39 current check files remain. Android and all 42 runtime fixtures passed after removal. Public JDK 17/SDK/managed Java trust use the existing writable fallback; standalone setup omits unused access prerequisites. SDK and Gradle share one preferences owner. Native Codex setup/signed `fast` APK passed in 67.522207/124.014256 seconds. The same `9d2a0def` signed `standard` producer passed on Mac/Cursor/Codex in 30.948867/44.402749/64.738082 seconds. Four changing release values now use the existing APK asset owner; the current Mac standard producer passed in 6.146955 seconds with unchanged tests and compiled code reused. | The current APK is installed and independently hash-verified; a cloud run of the latest asset recipe remains unmeasured. The earlier three-platform standard observations had different executed/reused work; equal-work and hardware speed parity remain unproved. A separate home-directory timestamp preservation check failed with no established cause. Retain physical calibration/effect owners and complete remaining provider delivery evidence. |
| Artifact flow | Selected components build on the active machine and use the existing receiver/pinned runtimes. SDK reuse follows its optional consumed-input digest, preserving original source/release and exact receipts; selected legacy manifests rebuild once. Housekeeper retains the exact whole-public-source comparison. Tuvumā builds with host Node and locked Linux production dependencies without a local Docker daemon. Standard/full prepares permissions once after host layout. | The matched SDK-only Mac/Cursor pair remains 26.260175/47.532779 seconds, outside ±10%; the later Mac-only warm run is 25.766251 seconds. A separate combined SDK/Tuvumā Mac deployment passed in 65.770667 seconds. SDK-only seed and wider-source equal-input reuse after recipe cleanup remain pending. Complete provider delivery and remaining matched workflow evidence. |

Four-digit and fresh eight-digit Ticket entry/result/acknowledgement/cleanup
journeys passed on installed Go/JVM releases. An earlier eight-digit request
failed its visual Submit guard and settled safely; its cause remains unproved,
and the successful later sample does not erase it. Physical touch, emitted
brightness and installed-iPhone appearance are separate acceptance boundaries.
Retired Android source is recoverable from Git; its pure policies no longer own
any runtime input. Current JVM/Go checks and physical-effect/calibration owners
remain. The former four-comparison label was stale and did not identify four
deletion targets. Third-party Dropbear's explicit access build retains its Android
NDK requirement. Current owned source contains no Rust or C implementation files.

Mac and Cursor have accepted source builds, Git handovers and live artifact
delivery. Their latest warm development checks/builds and complete deployments
are recorded in the existing cloud acceptance ledger. Cloud upload and whole
workflow timings still miss the requested comparison. Earlier Codex network
permission restored local Docker access; the latest read-only audit was denied
socket access, so current Docker access is not proved. The preferred user tool store remains
read-only, but the writable-workspace preflight and source-owned automatic public
tool/cache fallback now address that path choice. Native Codex Go-only setup,
58-case check and ordinary native/Linux build passed on `b3fbbce2`; logging
TypeScript setup/source build then passed on `9d3f649a` with the exact Mac bundle.
Native Codex Android setup and a signed `fast` APK then passed on `cc731f32`;
the same `9d2a0def` signed `standard` producer subsequently passed on all three
platforms. Normal-cache work differed, and Cursor/Codex remained 43.47%/109.18%
slower than Mac. Native Codex also committed and pushed its accepted measurements
through the ordinary source handover (`6975c144`), independently received on Mac.
An unexplained home-directory timestamp change remains a
separate failed preservation observation. Broader database profiles/publication,
equal-work Android speed parity, unconfirmed environment publication and absent
managed server TCP admission remain distinct boundaries.
Complete them through their existing owners; compilation stays on the active machine.

Tuvumā's complete native Codex source/integration profile now passes without
manual cloud environment setup after both disposable database owners received
explicit temporary signing-key paths. The current Mac/native pair is
41.796188/44.394953 seconds, a 6.22% difference within ±10% for this profile.
All 54 uploader checks passed; original failures remain in the ledger. A fresh
Cursor check has no confirmed result while its page reported elevated Grok errors;
its earlier 42.497309-second pass remains separately qualified. Server delivery
and other database profiles are not proved by this source-check result.

The remaining 16 disposable starts in 12 files now retain one owned temporary
key pair through restarts. Mac logging, Train, Satiksme and Ticket profiles passed;
the final report and Satiksme runtime owners passed separately. A fixture-only
version-probe correction then passed the complete logging profile on Mac/native
Codex in 22.344918/21.598419 seconds, including all 63 database checks and 143
contract comparisons. Writable Brave storage now works, but native Ticket
preparation exhausted its task disk allocation during extraction; report checks
remain unrun. The failed partial installation was removed. Portable Brave now
publishes only after extraction and startup succeed; interrupted preparation
does not create a discoverable browser. The earlier failed attempts remain recorded.

The SDK input digest and Go component-admission/private-configuration changes
are implemented. Next, the SDK-only seed after deployment-driver cleanup must
rebuild because `deploy.sh` is a consumed input; then verify wider-source reuse
with equal consumed inputs. Those runtime proofs and remaining provider
delivery/timing evidence are pending; the combined Mac checkpoint does not
replace them.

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
