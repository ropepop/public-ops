# Cloud source handover trial — 2026-10-03

This is a small documentation-only handover through private `ropepop/ops:main`.
Only one environment may edit this file at a time. Do not deploy or run phone
operations as part of the trial.

## Mac outgoing checkpoint

Mac verified the workflow checkpoint
`fb027be4b42d084d900b7811a9fb250645c48b7e` on GitHub. The helper's 12 disposable
Git scenario groups passed, and whole-repository dependency setup passed twice
on Mac. The complete component check run is still in progress at this point.
This file is the Mac documentation update to be received by Codex Cloud next.

The later Mac recipe repair checkpoint
`e1d285dffa8f7a4b832fda28e39d6b756609cd92` was also received exactly by Codex's
preparation task. After repairs, current Mac setup passed twice, all portable
active component checks passed, and fresh Codex Linux setup passed twice.
The next documentation-only Codex task must receive the final Mac checkpoint
that saves these preparation results and the current infrastructure recipe.

## Codex Cloud receipt and outgoing checkpoint

This fresh Codex Cloud task received the exact Mac checkpoint
`1d50f415847d4e88e51061005e2bd612bd66ee3c`. After
`python3 tools/agents/sync.py start`, both local HEAD and GitHub
`refs/heads/main` matched that full commit; the restored checkout had started
at `e1d285dffa8f7a4b832fda28e39d6b756609cd92` and safely advanced one commit.

Linux UID was `1000`. Prepared tools survived task restoration: Node 26.9.0,
Rust/Cargo 1.94.0 with the WASM target, Go 1.26.7, SpacetimeDB 2.6.0,
CMake 4.3.2, and Brave were available. Dependency refresh with
`bash tools/cloud/setup.sh all` passed twice in this task. The initial fetch
needed the executor's network permission, and the initial setup attempt hit a
read-only Rust cache; both succeeded with scoped executor access to the
existing network and dependency caches. Environment permissions/security
controls, credentials, and billing configuration were unchanged. Setup emitted
an existing train schema duplicate-target warning but completed successfully.

`python3 tools/agents/test_sync.py` passed the real-Git synchronization scenario
suite. `bash tools/cloud/check.sh automation` passed both the drain-runner
self-test and smoke test. Setup and checks left tracked source unchanged before
this documentation edit; all other handover sections were preserved. This
scoped documentation checkpoint is submitted to shared `main` through
`python3 tools/agents/sync.py finish`; its full commit and document blob IDs are
reported after GitHub receipt verification. No deployment, host-mirror sync,
phone operation, new credentials, or API billing was involved.

Codex Cloud documentation handover confirmed on 2026-10-03.

For the final sequential trial, Codex Cloud received the exact Mac repair
checkpoint `87e209ff198c180521d2acb33cd44528ae3ed5fb`.
`python3 tools/agents/sync.py start` passed, and local HEAD and GitHub
`refs/heads/main` both matched that full commit before editing. The prior first
Codex submission was `dcdffbf39f0fa378c75bb4537fa511ae061cd906`, with document
blob `4f1261dbb9eb18b3437722caf44ed7f06b326171`.

As reported in the final-trial handover, Cursor's initial read-only receipt
matched that first Codex commit and blob, but source start rejected the
provider's existing credential-in-URL Git rewrite. Root paused Cursor before
source edits or credential/configuration workarounds, returned source ownership
to Mac, and Mac repaired the helper. The first Cursor attempt made no source
changes. The repair's 13 real-Git scenario groups, including a genuine auth
rewrite regression, and independent review passed on Mac.

In this cached Codex turn, `bash tools/cloud/setup.sh all` refreshed every active
profile successfully. `python3 tools/agents/test_sync.py` passed, including
provider credential rewrites and canonical destination checks, and
`bash tools/cloud/check.sh automation` passed the drain-runner self-test and
smoke test. Setup and checks left the checkout clean before this scoped append.
Authentication settings were unchanged. This document-only submission starts
the final Mac → Codex Cloud → Cursor Cloud → Mac trial; Cursor resumes after
verification of the ordinary scoped push to shared `main`.

Final Codex Cloud handover received the Cursor compatibility repair.

## Cursor Cloud receipt and outgoing checkpoint

This Cursor Cloud task received the exact Codex checkpoint
`9185d6be361acfe4f6bb34a95f44144492445d95` and document blob
`50dc5fe910147dd8800eb50bf31f147221bec79b`. Automatic startup already
had that full commit and blob on `main` before this task ran
`python3 tools/agents/sync.py start`. After start, both local HEAD and
GitHub `refs/heads/main` still matched that full commit; incoming was 0.

Linux UID was `1000`. The previously activated cached build
`bld-20261003-00000000-0000-4000-8000-000000000000` was prepared from
`fb027be4b42d084d900b7811a9fb250645c48b7e`. This task booted from the
newer stale-threshold-zero recurring build
`bld-20261003-00000000-0000-4000-8000-000000000000` with
`reuse_then_checkout`. The environment start command recorded
`Sync stopped: Origin differs from the expected canonical repository`
and did not run automatic setup; the received helper then accepted the
existing provider rewrite without changing authentication, origin, URL
rewrites, credentials, or account preferences. `python3 tools/agents/sync.py start`
passed against that received source.

`bash tools/cloud/setup.sh all` passed twice consecutively. Prepared
tools were Node 26.9.0, Cargo 1.94.0, Go 1.26.7, and SpacetimeDB 2.6.0.
Setup emitted the existing train schema duplicate-target warning but
completed successfully. `python3 tools/agents/test_sync.py` passed,
including provider credential rewrites and canonical destination checks.
`bash tools/cloud/check.sh automation` passed the drain-runner self-test
and smoke test. Setup and checks left tracked source unchanged before
this documentation edit; all other handover sections were preserved.
Authentication settings were unchanged. This scoped documentation
checkpoint is submitted to shared `main` through
`python3 tools/agents/sync.py finish`; its full commit and document blob
IDs are reported after GitHub receipt verification. No deployment,
host-mirror sync, phone operation, new credentials, or API billing was
involved.

Cursor Cloud documentation handover confirmed on 2026-10-03.

## Mac final receipt

Pending the two cloud submissions above.
