# Unified ops / Pixel verification — 2026-10-03

Status: implementation and verification in progress. This record does not claim cloud deployment or real Ticket acceptance has passed.

## Migration

- Pixel source revision: `1c9adfd3167c39e9129eae3a67eb157cdca40658` (current local source, including three unpublished reversal commits).
- Import: native Git subtree import without squashing or rewriting original history.
- Inventory: all 906 imported tracked files retained their exact original Git blobs after physical relocation, before subsequent intended path repairs.
- The complete sanitized path/blob inventory is saved in `archive/pixel/import/source-inventory.json`. Original reversal commits are reachable from the combined history: `1c9adfd`, `a8f1d21`, `d0c6d23`.
- Import commit: `3d9cbfd4151bcdd1ea6a49cbea8aa9ecd718bab8`.
- The untouched original checkout was moved to `/home/example/ops-recovery/2026-10-03/pixel-phone-original`. The independent first recovery copy remains alongside it. One temporary old-folder shortcut resolves to `ops/pixel`; Git routing verifies the shared ops root. Old explicit Pixel trust entries were removed; ops trust remains. The paused Pixel automation stays paused with current source, archive-report and ignored evidence paths.
- A complete recovery checkout, including ignored local files, is preserved outside the GitHub Manager's Documents scan. It was verified clean at the original revision.
- Local SDK properties, private mirror, state and output were copied into ignored Pixel locations. Access identities remain restricted; no credential contents entered this report.

## Source and local checks

- Shared synchronization: all 13 disposable real-Git scenario groups passed again on Mac, including incoming work, unfinished saves, unrelated index/worktree edits, conflicts, rejected/racing pushes and interrupted verification retries.
- GitHub confirmed `ropepop/ops` remains private, on `main`, with write access through the existing account.
- Mac server dependency setup passed twice for Ticket, Train, Satiksme, Tuvuma, Housekeeper, logging, infrastructure and automation.
- GitHub Manager ownership protection passed 51 tests, including renamed canonical checkouts, nested projects, ignored private files, alias paths, recovery copies and preservation of existing public staging/remote history. Manager changes are local installed policy; its directory is not a Git checkout.
- Portable archive regression passed using real Mac BSD tar and Linux GNU tar. The old archive option failed on Linux for the intended reason; the revised owner preserved file bytes, executable modes, symlinks and exclusions.
- Pixel keyboard gate passed in a disposable network-disabled Linux container: 36 cases plus owner/child cancellation. This local Linux proof is separate from provider execution.
- Native source-footprint CLI passed 46 frozen comparisons plus a relocated-subtree regression. Frozen limits and baseline commits are unchanged. The actual older reduction contract still has the same eight failures before and after migration: combined source changed from 64,014 to 63,948 lines against the retained 37,622 limit; all ten previously changed protected-file names remain identical. This is inherited Rust-migration debt, not a passing reduction claim.
- All active server checks passed on Mac: Ticket, Train, Satiksme, Tuvuma, Housekeeper, logging, infrastructure and automation. Ticket and Satiksme were rerun against a stable recipe after an editing race interrupted their first wrapper exit.
- Combined Mac setup passed twice against final code: all eight server profiles on each pass plus two complete Pixel passes (205.08 and 201.87 seconds). Each Pixel pass built the Android app/test APK and passed 160 suites / 1,162 JVM tests with zero failures, errors or skips. Deliberately invalid inherited deployment/signing bindings were cleared before build programs and did not appear in logs.
- Pixel access checks passed: existing transport/ADB fixtures and actual Android-arm64 Dropbear 2025.89 / Tailscale v1.80.3 cross-builds. Generated access files remain ignored and user-owned.
- Pixel runtime passed all 42 existing scripts plus 26 actual cleanup CLI/filesystem/process comparisons. Pixel tools passed the registry/contracts checks, nine executable monitor tests replaying 49 old tests, 24 workspace-cleanup comparisons with private/server isolation, and 22 cleanup caller/outbox cases.
- The existing atomic installer proof passed in a network-disabled Linux container using the current Kotlin-emitted command: reproduced the old text-file-busy failure, verified atomic replacement and preservation of the executable on a partial-copy failure.
- All 19 Android historical comparison scripts passed (175.91 seconds). The supported artifact-admission comparisons passed 15,530 historical cases and 57 integrity/cache/release cases. Ten active-only tests reject retired DNS/rootfs, mismatched ownership and unsupported components before effects. Only the two stale fixture owners changed; product policy, frozen comparisons and limits remain unchanged.
- The deployment runner passed actual Mac and Linux cancellation/cleanup fixtures, including parent-only cancellation of login, SSH preflight and the delegated command; authenticated preflight has a 20-second bound.
- The durable Cursor revision passed Mac and Linux lifecycle fixtures. Native Tailscale 1.102.4, with networking disabled except a helper-owned local HTTPS endpoint, read a synthetic 0600 OAuth file and requested exactly `ephemeral=false`, `preauthorized=true` and `tag:ops-cursor`. The fixture denied credential issuance before any real authorization or tailnet join. This proves native protocol support, not live access. Persistent private state, exclusive ownership and cancellation are exercised separately by runner fixtures.
- A final Mac Pixel setup with the new OAuth binding passed in 217.36 seconds, with 160 suites / 1,162 tests and zero failures/errors/skips. No inherited synthetic deployment, signing or OAuth marker appeared in output.
- The existing Mac signing keystore permissions were restricted to the workspace user (0600).
- Mac's strict read-only server authentication also passed. No server deployment was performed for this migration yet.

## Cloud setup and handover

The first unified Mac checkpoint `fdc0bbec572eb91aa1afe8ddf593d6572980699d` is saved and verified on GitHub. The existing Codex environment was republished with combined-work start guidance.

Cursor draft Build `bld-20261003-00000000-0000-4000-8000-000000000000` received that exact checkpoint, provisioned Java 17 and native prerequisites, then its install exited 1 at malformed Tailscale checksum pins. This is a failed setup, regardless of snapshot availability. Both pins were corrected from the official publisher and independently checked against actual amd64/arm64 archives with Linux checksum verification. Replacement draft Build `bld-20261003-00000000-0000-4000-8000-000000000000` is running; installation success and fresh/cached setup in both clouds remain pending.

The first-class cloud-task creation tool created a generic scratch executor rather than the selected ops environment; its bounded check stopped without changes. A new task submitted through the visible Cloud / ops composer is checking the configured `/workspace/ops` checkout. Creation or a parent-directory mismatch alone is not provider setup evidence.

The new sequential Mac → Codex Cloud → Cursor Cloud → Mac trial remains pending. Record exact received/submitted commits and image/build identities here.

## Deployment and real acceptance

Mac's strict read-only Pixel management preflight passed (root access, key authentication, SSH/VPN/ADB health). The actual installed APK was preserved in ignored private recovery storage before any mutation:

- Installed APK SHA-256: `337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`.
- Installed public signing certificate SHA-256: `a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9`, independently confirmed equal to the existing Mac signing identity.

Direct cloud SSH preflight, server/device deployments, installed candidate artifact checks, signed-in activation/code acceptance and natural quiet remain pending. No production installation or physical Ticket action has been performed for this migration yet.

## Known access constraints

- The local app harness blocks control of the running Codex app. Offered project tools have no remove/repoint operation; obsolete project-entry UI cleanup needs supported app controls. Its database is not edited.
- Codex's actual published TCP proxy policy and private-host access must be verified from a new cloud task.
- The user rejected 30-day ephemeral access and required durable deployment without Mac reliance. The procedure now uses native, tag-scoped OAuth authorization and private provider vaults; no expiring-key or Mac-relay fallback is accepted. Codex's managed sidecar still needs verified OAuth/tag support.
- New cloud credential and private-network grants require the browser harness's action-time review. Concrete code and an ops-only, empty Cursor Runtime Secret form are prepared. Tailscale is signed out in the existing Brave profile and needs user sign-in and new-credential submission. No new production access has been granted.
