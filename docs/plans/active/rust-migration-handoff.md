# Rust migration handoff

Cancelled: on September 30 the user restored full access and requested
completion in the original chat. The message to the destination was denied
before sending; no migration work was dispatched there. This file is a saved
summary only, not a request for concurrent execution.

Take over and complete the Rust migration task from the local chat "Migrate Ops and Pixel Code to Rust" (00000000-0000-4000-8000-000000000000). The human user explicitly requested that the task move to this newest chat, whose opening message was "hey 123", and be completed here. The sending chat is relinquishing editing/deployment ownership after this handoff. Continue autonomously; this is an implementation and deployment task, not another planning exercise.

Work in the current canonical checkouts:
- /home/example/Documents/ops
- /home/example/Documents/pixel-phone
Keep the current checkout; do not create a separate worktree or discard existing changes. Current inspected HEADs are ops 7d8d7f8e and Pixel dd41627. Pixel was clean; ops contains intended unfinished migration work plus unrelated edits.

Read these before changing anything:
1. Ops AGENTS.md and the relevant service-local guidance. Ticket starts with workloads/ticket-remote/CURRENT.md; Pixel has its own AGENTS.md.
2. /home/example/Documents/ops/docs/plans/active/rust-migration.md — canonical detailed implementation and acceptance ledger, including exact source/release identities and remaining work.
3. /home/example/Documents/ops/ops/reports/2026-09-30-session-access-investigation.md — explains the outgoing chat's access failure and current correction.
4. Component verification reports linked by the ledger. Read focused source/callers and existing tests, rather than restarting the entire investigation.

Goal and retained scope:
Move as much first-party non-browser code as practical to Rust across ops and Pixel, preserving functionality, sessions, secrets, database identities/schemas, public interfaces, phone command formats, Android package/signing identity, safety fences, ownership locks and release provenance. Use the installed Ponytail skill in Ultra mode: reuse existing code and workload-local packages, avoid unnecessary frameworks, and remove replaced implementations only after verification. Keep browser code/tooling, Pixel's Compose interface, necessary Android/platform adapters, and upstream Tailscale/Dropbear. Leave disabled services behind; Pixel DDNS is excluded. Kontrole is active and in scope. The user explicitly insisted that Satiksme Rizhskie Zaycy chat processing must remain working and be restored before migration.

The user superseded an older proposal for kitty-gration-only capped builds: keep the existing local build and deploy workflow. Deploy explicitly to example.invalid using the canonical scripts and preserve Compose project example.invalid and rollback releases. Preserve unrelated AGENTS, host-mirror/current release/env, and Tuvumā browser edits. Do not dump secrets, cookies, auth material or live databases into messages or evidence.

Acceptance is mandatory:
A changed component is complete only after its affected actual user journeys pass end to end after scoped deployment. Builds/unit/parity/health checks support that evidence but cannot substitute for it. Trace callers, establish a baseline, compare old/new with representative inputs and disposable state, exercise malformed input/interruption/timeouts/reconnect/restart/partial writes/lost acknowledgements, deploy one component at a time, and verify the whole journey. Record source/release versions, expected and observed results, measurements and exact gaps. Use existing signed-in Brave through the available extension-backed harness, preserve sessions/user tabs, and close only task-created tabs. Never duplicate live writers or replay an uncertain phone action. Use authorized disposable targets for destructive checks; do not fabricate physical-device or distinct-user evidence.

Required journeys:
- Web: saved login, real rendering, reads/writes with persisted results, authorization denial, reconnect.
- Train/Satiksme: fresh ingestion -> storage -> served schedules/map/incidents, plus Telegram when changed.
- Tuvumā: affected multi-user permissions, messages, media processing/retrieval, session continuity.
- Ticket/Pixel: browser request -> durable command -> actual phone execution -> returned result -> browser display -> final quiet state. The user requested all-feature ticket.jolkins testing and repairs and explicitly allowed trying registration. Check the current precondition and bounded at-most-once rules; never repeat the already-proven registration just to recover evidence. Physical capture/gesture/brightness/lifecycle acceptance needs actual physical proof where applicable.
- Ops tools: real canonical command -> observable outcome, permission/recovery/rollback checks with disposable destructive targets.
Measure cold/warm behavior, memory, CPU, success rate and tail latency where affected; investigate regressions.

Current access warning:
The outgoing task changed from full access to restricted workspace/network permissions at September 29, 22:56:16.664 Europe/Riga. This was recorded on a subsequent turn around capacity/compaction failures; exact cause is unknown. Global saved config still requests full access. Do not change filesystem ownership or bypass sandbox limits. Verify YOUR effective permissions through normal offered tools before doing dependent work. Latest outgoing checks: SSH to example.invalid is locally denied; ops .git and Pixel source are read-only in that old session. Actual ADB device reads to 192.0.2.1:5555 now return Pixel 9a and root id works, correcting earlier daemon failures. Those root reads do not prove final quiet or action acceptance. If your task has the same restriction, report its precise layer and the supported user-controlled correction; do not use another terminal/transport as a proxy.

Important completed and unfinished state:
Many Rust replacements already deployed and have substantial journey proof: housekeeper, memory/reporting/mirror/cleanup tools, Train server/importer/bundles, Tuvumā server, Ticket server, and multiple Pixel config/persistence/keyboard/health/media/supervisor/visual/action components. See the ledger; do not recreate these or discard their evidence.
- Public Satiksme Rust server deployed as rust-satiksme-server-20260929, immutable source 78aaefa5, validation passed Sep29 22:56:54 Riga. Saved Brave map/stop/incident/reload passed. Fresh post-cutover ingestion/write/Telegram/restart/reconnect/resource/cleanup acceptance still missing.
- Rizhskie Zaycy working private Go worker was restored and fresh source -> stored report -> Brave proved. Current Compose deliberately retains that Go worker while Rust public serving is selected. Full native worker candidate and narrow gotd transport extraction have extensive local process/database proof but native private cutover is NOT accepted/deployed. Maintain one session/lock owner; complete safe handoff and real ingestion/store/public/Telegram/resource/cleanup acceptance before deleting the Go business code.
- Train/Satiksme database Rust cutovers have a demonstrated SpacetimeDB SDK 2.6.1 error-response ABI incompatibility: panic String loses reason; Result changes status/body/schema. Populated disposable table/visibility/restart/rollback proof exists. Working TypeScript modules are retained; don't publish an incompatible module. A demonstrated blocker with the working implementation retained is a valid disposition under the user's completion contract.
- Ticket Rust r2 source 8589d879 deployed with retained Go rollback and existing Rust sidecar. Browser -> durable -> actual installed checkpoint phone -> visible registered result passed once Sep29 22:29:45–22:29:48 Riga. Later final quiet was not proved. Distinct-user/access, account changes, notifications, train check-in, clipboard, installation/brightness/real physical touch still have explicit gaps; see workloads/ticket-remote/rust/LIVE_VERIFICATION.md.
- Pixel installed checkpoint APK source 076d0ffc, release rust-checkpoint-20260929, SHA 8f5e316f9dbbc7171ec1e97788ebe7d60e0d6a38694981ae5bbffe3297c7ea8f.
- Saved decoder/lifecycle candidate APK source 7c7b4ac (decoder f4b72a3), SHA 3f869f57599125f6a6fe0f01503499a7f98264016c3e29bc34474561f573522c, is NOT installed. It has 221 old/new JNI comparisons, 13 parser/socket cases and 1,156 Android test records. Complete scoped installation, restart/health-only then affected browser/phone journeys and final quiet before acceptance. Monitor-only source dd41627 did not alter these saved APK inputs.
- Pixel Rust health monitor is canonical and actual invocation passed healthy_warm; warm is not quiet. Remaining substantial Kotlin decisions include monitoring, command outcomes/ACKs, telemetry queue, action admission/consensus, capture policy and supervision/install/cleanup. Small Android adapters stay.
- qBittorrent/cloudflared native configuration candidates and installer already implemented but canonical Python callers intentionally retained pending actual host install/outcome/interruption/rollback proof.
- Uncommitted tools/example.invalid Rust release_source and release_env candidates exist in the current working tree. Source root passed 37 comparisons and five real local bundle/archive journeys; environment root passed 26 file cases and partial-write/SIGTERM/committed-retry recovery. Fixed actual deep-directory stack overflow and SIGXFSZ mismatch. Canonical Python callers remain unchanged. Root CPU/RSS, socket or negative-chown checks were denied and explicitly unverified; separately measured agent proof is labelled. Source hashing is slower on this Mac and not production-accepted. Read tools/example.invalid/rust/RELEASE_SOURCE_VERIFICATION.md and RELEASE_ENV_VERIFICATION.md.
- Remaining substantial deployment/shell logic goes last, after runtime acceptance gates. Keep minimal contract launchers.
Ops has intended uncommitted Satiksme adapter extraction, caller/Compose activation deferrals, utility candidates/tests/reports and the ledger, plus unrelated dirty files; inspect and preserve the distinction.

Use gpt-6.1-sol for newly spawned subagents, as explicitly requested by the user. Delegate independent bounded work with clear ownership; one live deployment/device owner at a time. Do not assume the outgoing agents are your agents; all visible outgoing agents were completed before handoff.

Completion criterion: every in-scope component must either have a deployed Rust replacement with passing affected end-to-end evidence, or a demonstrated blocker with the working implementation retained and missing proof explicitly stated. Do not stop because local code compiles or because much is already done. Fix confirmed failures, repeat the affected journeys, keep the ledger accurate, and give the user a clear plain-English final report of what moved, what remains, and exactly what passed. Start by checking your effective access and current deployed state, then take ownership of the remaining gates.
