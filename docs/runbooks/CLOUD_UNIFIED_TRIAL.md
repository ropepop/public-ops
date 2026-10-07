# Cloud acceptance snapshot — October 7, 2026

Status: **unfinished**. This is the last recorded acceptance state, consolidated
from source `12fc129186241d23ca1ac90ef4d3537d27b4a680`; the documentation
cleanup did not rerun cloud or production trials. Use
[Cloud development](CLOUD_DEVELOPMENT.md) for current procedures and the
[Ticket product map](../../workloads/ticket-remote/CURRENT.md) for later releases.

## What was established

| Area | Dated evidence and its limit |
| --- | --- |
| Source handover | The October 3 Mac → Codex → Cursor → Mac documentation trial completed with exact Git receipts. This was source-only proof, including a Codex setup executor, not independent deployment parity. |
| Cursor preparation | The October 5–6 fresh task received clean `4b6ec7dec1c46b3f113722e56b27c197770dd146`, delivered nine runtime bindings, passed setup, all twelve active source profiles, separate Docker, pinned server/Pixel access and fresh Ticket subscription restoration. It booted a prepared Build, not blank Linux. |
| Cursor server | Release `20261005T233246Z` from `4b6ec7` passed standard validation, all four immutable release headers and mirror closure. The unchanged database module was not republished in that trial. |
| Cursor Pixel | Original APK `2be316c1…c547` installed, but the later runtime action refused a competing mutation and the installer remained exit 1. Independent installed identity and validate-only passed. Hotfix source `eb5c0b16` subsequently installed APK `3cc874f198aa7de462fb170888d34644769facb6f1628050dc2db2a686fb0084` with exit 0; production signer, preserved app/data identity, six assets, accessibility and validation passed. |
| Real use | Fresh Cursor activation, exact code display, dismissal and cleanup completed; same-journey natural quiet failed `capture_inactive`. After the hotfix, Mac separately verified the signed-in live picture/readiness. Quiet and warm/cold waiting were waived for that active-use repair. |
| Published Codex task | October 7 task `00000000-0000-4000-8000-000000000000` received `0300300f66087846f26c47f948b1563181bd96fd`, passed setup and strict public HTTPS, observed eight nonempty runtime bindings, and verified source handover. TCP grants were empty; deployment/browser parity was not tested. |
| Codex private HTTPS | October 7 published dummy task `00000000-0000-4000-8000-000000000000` reached the existing Jellyfin health endpoint on its full Tailscale hostname with HTTP 200 and normal TLS through the inherited proxy. It verified source `4f357dc7559bc15e4b9c90c1ef9d2b14f1979dfe`. This does not prove SSH, general DNS behavior or production deployment. |
| Cloud lifecycle | Fresh and cached Cursor invocations enrolled ephemeral nodes and removed them on graceful exit. Fifteen specifically approved old offline nodes were removed; seven permanent devices retained disabled expiry. |

## Unresolved work and preserved failures

1. **Codex Edit/Republish and SSH capability.** October 7 production Edit task
   `00000000-0000-4000-8000-000000000000` failed before an executor at
   `vpn_enrollment / command_failed`, with `environment_startup_failed`
   and `vpn_enrollment_failed`. Publication separately reported “Couldn't
   publish environment”; its inner cause was unavailable. The dummy Edit task
   `00000000-0000-4000-8000-000000000000` reproduced enrollment failure at
   16:38 UTC while its published task worked. No actual command, numeric exit,
   stderr, timeout or consumed credential reference was exposed. Working HTTPS
   does not repair either failed path.
2. **Provider access and credential delivery.** Last inspected TCP domains/IP
   grants were empty for server `192.0.2.1/32:22` and Pixel
   `192.0.2.1/32:2222`; no TCP control was exposed by the inspected UI.
   Native All/unrestricted HTTP and the tested wildcard/IP variants did not
   supply those grants. The later published `ops-fresh-20261007` started with
   the correct clean checkout but its eight declared Personal variables were
   absent at runtime. Retain the working environment. The prepared shared-file
   handoff is not proof that credentials were transferred or that TCP works.
   Conflicting provider/Tailscale DNS and SSH descriptions need a supported
   capability answer, not policy edits or another tunnel.
3. **Support follow-up.** Case `16533296`, feedback
   `00000000-0000-4000-8000-000000000000`, Gmail thread
   `1a10dbd6cff701c4`. Specialist-requested recording was sent and read back
   October 7; latest paired Edit/published-task update is
   `1a1173f38fcc42f8`. Requested: actual enrollment diagnostics/non-secret
   credential correlation, supported TCP control or explicit SSH limitation,
   DNS semantics and a next update date. No root cause, repair or deadline was
   promised. The resolved public incident is not proof of this failure's cause.
4. **Codex deployment acceptance.** Fresh authenticated Ticket restoration,
   independent server and Pixel deployment, exact installed artifact proof,
   real-use acceptance and the full Mac → fresh Codex coding task → Cursor →
   Mac handover remain unproved. Existing setup, HTTPS and source-only passes
   must not be counted as those later gates.
5. **Lifecycle and token limits.** The accepted Codex reusable ephemeral key
   was observed October 6 with `tag:ops-codex` and expiry **January 3, 2027**;
   replace it before then. Saved metadata does not prove which key a failed
   publisher consumed. Interrupted-offline node removal and successful Codex
   managed enrollment remain unverified. Later persistent registrations lack
   provider/runtime correlation and are not covered by the earlier deletion
   approval. Native ephemeral removal superseded the old 14-day-removal idea;
   do not change permanent-device/global expiry. Production Ticket-token aging
   and replacement were not exercised; waiting for natural expiry is not a new
   acceptance requirement.
6. **Historical phone failures remain failures.** The original install's
   competing mutation owner and the alert's original list pixels were not
   captured. The classifier defect/regression was proved; attribution of that
   particular alert remains qualified. The repaired quiet verifier passed its
   existing local suite, but a separate passive follow-up stopped before final
   full-health reads and did not prove the repaired capture gate. Do not replay
   completed actions or use later health/quiet to rewrite the failed receipts.
7. **Inherited reduction and routing work.** At exact `4b6ec7`, the separate
   historical footprint check still failed eight requirements: 63,976 active
   lines / 2,572,686 bytes against a 37,622-line cap, with protected originals
   0/10. These are dated measurements, not current counts. Keep original
   comparison commits and limits; changing them or restoring retired code is
   not a reduction. The obsolete local Pixel project/shortcut and old private
   repository retirement remained pending acceptance; do not edit the app
   database or remove recovery copies to clear that item.

Use the current runbook's host pins, signing/data safeguards, admission fences,
mirror closure and private browser/credential cleanup. Source, deployment,
durable results, physical actions and quiet are separate evidence. The earlier
Statistics screenshot was removed locally after being exported; that removal
did not retract the exported copy. No new sensitive screenshots belong in
provider artifacts.

## Exact history

Completed/repetitive trial logs were removed from the working tree; their
original receipts remain in Git at the consolidation baseline:

- [Full acceptance ledger](https://github.com/ropepop/ops/blob/12fc129186241d23ca1ac90ef4d3537d27b4a680/docs/runbooks/CLOUD_UNIFIED_TRIAL.md)
- [Completed source-only handover](https://github.com/ropepop/ops/blob/12fc129186241d23ca1ac90ef4d3537d27b4a680/docs/runbooks/CLOUD_HANDOVER_TRIAL.md)
- [October 3–6 provider, setup and lifecycle diagnostics](https://github.com/ropepop/ops/tree/12fc129186241d23ca1ac90ef4d3537d27b4a680/docs/archive/cloud)
- [Fresh Cursor parity, failed receipts and hotfix](https://github.com/ropepop/ops/blob/12fc129186241d23ca1ac90ef4d3537d27b4a680/ops/reports/2026-10-06-fresh-cursor-cloud-parity.md)
- [Statistics deployment and mirror handover](https://github.com/ropepop/ops/blob/12fc129186241d23ca1ac90ef4d3537d27b4a680/ops/reports/2026-10-06-ticket-statistics-cloud-handover.md)
