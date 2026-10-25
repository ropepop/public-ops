# Portable development migration

## Target and completion

Mac, Codex Cloud and Cursor Cloud develop, publish, build and deploy through the
same repository-owned workflow without manual cloud environment-variable setup.
The active machine builds artifacts; the server receives, verifies and runs them.
Prefer the fastest practical iteration and report network time separately.
Retain the requested ±10% Mac/cloud comparison for equivalent work; unmatched
or out-of-range results remain open.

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
| Owned database modules | TypeScript |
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
| SDK services and databases | Ticket's private SDK sidecar and Tuvumā application use TypeScript. Operational logging, Tuvumā and Ticket databases passed retained-data TypeScript cutovers and rollback. Train's canonical database remains TypeScript; its obsolete Rust investigation is removed, retaining all-current-table storage/privacy checks in the existing journey. All 18 owned disposable database starts now use temporary signing-key paths. | Native Codex logging now passes all 63 database checks and 143 contract comparisons. Ticket report checks remain unrun: writable Brave storage now works, but extraction exhausted the native task disk allocation. Historical artifacts remain preserved as evidence. Supported recovery uses current-language releases and populated republish/recovery tests; ordinary checks do not execute retired implementations. Finish remaining provider acceptance. |
| Android | One Kotlin/Java runtime core and packaged Go root tools are installed with the existing signer. The 37 obsolete Rust/Cargo files and unused builder are removed; all 39 current check files and 42 runtime fixtures remain. Native Codex setup/signed `fast` APK passed in 67.522207/124.014256 seconds; the earlier `9d2a0def` standard producer passed on all three platforms. Current `2346a52a` passed Android and Pixel-tools gates. Cursor's changed-code standard build took 44.806966 seconds; following metadata-only builds took 6.147179 seconds on Mac and 8.167565 on Cursor, both reusing compilation/tests. The corrected Cursor APK is installed, independently hash-verified, with an artifact-backed successful redeploy and all 17 runtime assets fresh. Known maintenance now permits bounded waiting in the existing atomic owner; healthy permission repair reuses its native binding check and removes two remote calls. | The corrected cloud installer passed in 163.237777 seconds and restored its prior false maintenance state. Whole-workflow parity remains open: the warm build observation is 32.87% slower on Cursor, with different normal platform caches/hardware. Cursor captured no before/after public-file or credential/user-state snapshots, so those preservation comparisons remain unverified. The earlier native home-directory timestamp failure remains unexplained. Retain physical calibration/effect owners and complete remaining provider acceptance. |
| Artifact flow | Selected components build on the active machine and use the existing receiver/pinned runtimes. SDK reuse preserves original source/release and exact receipts; Housekeeper retains its whole-source comparison. Public archive permissions now survive private umasks. Cursor reused the exact Mac SDK manifest/program while building Tuvumā locally with Node and locked Linux dependencies, without a local Docker daemon. Existing private modes and spending gates remain. | Current Mac SDK-only seed is 27.055308 seconds; Cursor's combined SDK/Tuvumā deployment is 198.336161 seconds with different work. Its 133.212-second upload owner is not isolated throughput. The matched SDK-only pair remains 26.260175/47.532779 seconds, outside ±10%. Exact 41 MB synthetic upload passed on Mac in 3.254304 seconds; Cursor timed out after 300 seconds with an incomplete payload. Whole-workflow parity and native capacity/TCP/publication/browser/physical gaps remain open. |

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
All 54 uploader checks passed; original failures remain in the ledger. The latest
`104b15ca` Mac/Cursor profile pair passed in 40.963209/43.431135 seconds, a 6.02%
difference for these single normal-cache observations only. Cursor's synthetic
database was cleaned up; preservation snapshots were not captured. Server
delivery and other database profiles are not proved by this source-check result.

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
are implemented. The SDK-only seed after deployment-driver cleanup rebuilt and
passed in 29.408122 seconds because `deploy.sh` is a consumed input. The actual
wider-source/equal-input reuse then passed in 26.140073 seconds, preserving the
original SDK identity and bytes without rebuilding. A one-line public extraction
fix then preserved consumed-file permissions across Mac/cloud umasks. Cursor's
accepted combined deployment reused the Mac SDK and built Tuvumā on Cursor.
Whole-workflow speed parity, native delivery and remaining acceptance gaps are
still open; the existing per-operation spending attestation was retained.

Tuvumā dependency reuse and two-second startup checks now pass on Mac/Cursor.
The same-source, Tuvumā-only standard commands took 29.782638/44.107606 seconds:
Cursor is 48.10% slower, outside ±10%, with unequal native-tool cache work.
The [timing ledger](../../runbooks/CLOUD_UNIFIED_TRIAL.md) records every phase,
payload and startup observation; native capacity/TCP and physical/UI gaps remain.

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
