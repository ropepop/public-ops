# Cloud source handover trial — 2026-10-03

This is a small documentation-only handover through private `ropepop/ops:main`.
Only one environment may edit this file at a time. Do not deploy or run phone
operations as part of the trial.

## Mac outgoing checkpoint

Mac verified the workflow checkpoint
`fb027be4b42d084d900b7811a9fb250645c48b7e` on GitHub. The helper's 12 disposable
Git scenario groups passed, and whole-repository dependency setup passed twice
on Mac. The complete component check run was still in progress at that initial
checkpoint.

The later Mac recipe repair checkpoint
`e1d285dffa8f7a4b832fda28e39d6b756609cd92` was also received exactly by Codex's
preparation task. After repairs, current Mac setup passed twice, all portable
active component checks passed, and fresh Codex Linux setup passed twice.
The first documentation-only Codex task received the preparation checkpoint
`1d50f415847d4e88e51061005e2bd612bd66ee3c`.

The final sequential trial started from the Mac's verified repair checkpoint
`87e209ff198c180521d2acb33cd44528ae3ed5fb`. It retained Cursor's existing
authentication rewrite while accepting the exact canonical repository. All
13 real-Git scenario groups passed, including the regression reproduced in
the first Cursor attempt; independent review also passed. Mac refreshed all
dependencies before handing source ownership back to Codex.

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
scoped documentation checkpoint was submitted to shared `main` through
`python3 tools/agents/sync.py finish` and independently verified by Mac.
No deployment, host-mirror sync,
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
Authentication settings were unchanged. This document-only append was
published as `9185d6be361acfe4f6bb34a95f44144492445d95`, with document blob
`50dc5fe910147dd8800eb50bf31f147221bec79b`, and then received exactly by Cursor.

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
checkpoint was submitted to shared `main` through
`python3 tools/agents/sync.py finish` as
`8e18f8d0259ca6f90051646de3dd98d93d7f0980`, with document blob
`a51f8089fbf708db7fc9cd9fd38d3f571522a65c`; Mac independently verified receipt.
No deployment,
host-mirror sync, phone operation, new credentials, or API billing was
involved.

Cursor Cloud documentation handover confirmed on 2026-10-03.

## Mac final receipt

Mac independently fetched and checked both cloud submissions on GitHub. The
final Codex submission was `9185d6be361acfe4f6bb34a95f44144492445d95`, with
document blob `50dc5fe910147dd8800eb50bf31f147221bec79b`. Cursor received that
exact pair and submitted `8e18f8d0259ca6f90051646de3dd98d93d7f0980`, with
document blob `a51f8089fbf708db7fc9cd9fd38d3f571522a65c`.

After Cursor completed and released source ownership, Mac ran the shared start
helper and safely advanced two commits. Mac HEAD and GitHub main both exactly
matched `8e18f8d0259ca6f90051646de3dd98d93d7f0980`; the local document blob
exactly matched `a51f8089fbf708db7fc9cd9fd38d3f571522a65c`. The received
checkout was clean. All dependency profiles refreshed successfully; the 13
real-Git scenario groups and automation checks passed again on Mac.

| Handover | Exact received version |
| --- | --- |
| Mac → Codex Cloud | `87e209ff198c180521d2acb33cd44528ae3ed5fb` |
| Codex Cloud → Cursor Cloud | `9185d6be361acfe4f6bb34a95f44144492445d95` |
| Cursor Cloud → Mac | `8e18f8d0259ca6f90051646de3dd98d93d7f0980` |

Mac documentation handover receipt confirmed on 2026-10-03. Both cloud writes
used the ordinary scoped finish helper and were independently verified against
GitHub. No production deployment, host-mirror synchronization, phone operation,
credential change, API billing, or unrelated source edit was involved.

The older Cursor cached startup recorded the old repository-identity error.
Manual invocation of the received shared recipes passed without authentication
changes. This was resolved by rebuilding the saved image with the repaired
helper, then verifying automatic startup in a new task.

## Refreshed Cursor image and automatic startup

Build `bld-20261003-00000000-0000-4000-8000-000000000000` prepared source
`9185d6be361acfe4f6bb34a95f44144492445d95`. Its full install exited `0`, the
snapshot became ready, and the build was activated for the same personal `ops`
environment. Stale-build updating remained enabled at threshold zero.

The fresh read-only task used that exact build (`gitSetup=reuse`,
`warmFork=cold`). Its actual automatic command was:

```bash
python3 tools/agents/sync.py start && bash tools/cloud/setup.sh all
```

The automatic start exited `0`: source start applied two incoming commits,
then setup completed all profiles. Local HEAD, origin/main, and GitHub main all
exactly matched the Mac result checkpoint
`420956ddbccce62791268355896e0d4d08cd4e19`. Manual setup then passed again
using the caches (about 25 seconds); the 13 real-Git scenario groups and
automation checks passed. Source remained clean, authentication settings were
unchanged, and pathless finish verified that same checkpoint on GitHub.
No replacement manual start was needed to obtain the automatic-start pass.

Private task records: [Codex handover](https://chatgpt.com/local/00000000-0000-4000-8000-000000000000),
[Cursor handover](https://cursor.com/agents/bc-00000000-0000-4000-8000-000000000000),
and [Cursor automatic startup](https://cursor.com/agents/bc-00000000-0000-4000-8000-000000000000).

The complete trial and startup verification passed. The three original local
reversal commits remain in history. Mac saved this final receipt through the
ordinary scoped finish helper, with private configuration and ignore rules
preserved.
