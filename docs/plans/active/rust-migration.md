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
| Operations | Deployment validation, mirror, rollback, release/configuration tools, monitoring, reporting and Tiny VPN management use Go. Active-machine builds and guarded live releases/restorations passed. The host-mirror convenience check and both executable witnesses use Go; the complete 22-case privileged Linux fixture passed. | Complete remaining provider timing/delivery evidence; keep incomplete-process-scan pruning fail-closed. |
| SDK services and databases | Ticket's private SDK sidecar and Tuvumā application use TypeScript. Operational logging, Tuvumā and Ticket databases passed retained-data TypeScript cutovers and rollback. Train's canonical database remains TypeScript; its obsolete Rust investigation is removed, retaining all-current-table storage/privacy checks in the existing journey. | Historical Rust artifacts remain available for verified recovery; finish remaining provider acceptance. |
| Android | One Kotlin/Java runtime core and packaged Go root tools are installed with the existing signer. The 37 obsolete Rust/Cargo files and unused builder are removed; all 39 current check files remain. Android and all 42 runtime fixtures passed after removal. | Complete remaining provider measurements; retain the existing physical calibration/effect owners. |
| Artifact flow | Selected components build on the active machine and use the existing receiver/pinned runtimes. Ticket's sidecar and Tuvumā use small file packages; selected SDK and Housekeeper packages reuse verified retained bytes only for the exact public source, preserving original manifests. Matching Linux builds reuse native outputs. | Latest SDK warm deployments passed on Mac/Cursor at 40.474976/63.690506 seconds; Cursor remains 57.36% slower, outside ±10%. Complete Codex publication/provider acceptance and remaining matched workflow evidence. |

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
workflow timings still miss the requested comparison. Codex's supported network
permission restored local Docker access; its compiler-install directory remains
read-only even after an exact directory grant, and managed server TCP admission
remains absent. Complete its actual provider route and deployment proof rather than
substituting server-side compilation or bypassing the permission owner.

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
