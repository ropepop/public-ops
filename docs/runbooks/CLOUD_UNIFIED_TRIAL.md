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

Cursor draft Build `bld-20261003-00000000-0000-4000-8000-000000000000` received that exact checkpoint, provisioned Java 17 and native prerequisites, then its install exited 1 at malformed Tailscale checksum pins. This is a failed setup, regardless of snapshot availability. Both pins were corrected from the official publisher and independently checked against actual amd64/arm64 archives with Linux checksum verification. Replacement Build `bld-20261003-00000000-0000-4000-8000-000000000000` received `aa07c94a82ccbbc41578cbc8298e21bbdd8fe568`, completed the combined install with exit 0, and produced a ready snapshot. Its Android build passed all 121 executed tasks. The existing private ops environment's Active Build pointer now names this successful build. A fresh bounded verification task `bc-00000000-0000-4000-8000-000000000000` was started from main; repeated setup and complete component checks there remain pending.

The first-class cloud-task creation tool created a generic scratch executor rather than the selected ops environment; its bounded check stopped without changes. A new task submitted through the visible Cloud / ops composer verified `/workspace/ops`, safely checked its canonical origin and received exactly `aa07c94a82ccbbc41578cbc8298e21bbdd8fe568`. It verified the 906-entry inventory and all reversal ancestors. Actual startup policy is version 1, `vpn_configured=false`, with no TCP grants; both private CONNECT probes reached a refused `proxy:8088` listener. This is an unavailable route, not deployment access.

Both fresh Codex setup attempts failed on missing Linux prerequisites without supported administrator access. The actual Debian 13 executor has its CA package, glibc 2.41 and OpenSSL 3.5.7; the recipe's unconditional CA package request contributed to the misleading missing-package message. Java 21 was present; Java 17, socat and the required SDK/build tools/NDK were absent. Node, Rust, Go and Spacetime matched the pins. The shared recipe is being repaired for supported user-local provisioning and must not install Tailscale in the managed Codex executor. Codex's sync regression and keyboard container gate passed. Its aggregate checks are still running and Ticket's HTTP journey timed out; that failure is under diagnosis. The original footprint contract still fails its eight inherited checks. These failures remain failures until the affected checks pass there.

The durable-access source checkpoint `ed37fe51b61cf2c43bdb724fb05776571f8b3cb6` was saved to shared `main` and remotely verified. Cursor's fresh task received that checkpoint with a clean tree, completed automatic startup and both explicit combined setup passes, verified its toolchains, and passed disposable synchronization tests. Full component checks there remain pending; no runtime secret value was inspected or reported.

The nonroot prerequisite repair passed isolated Ubuntu 24 x86_64 checks with actual vendor archives: Java 17 compilation, maintained socat installation/cache/execution, setup twice with and without a local runtime helper, recovery of an incomplete pinned Android tools directory twice, and preservation of unrelated SDK versions. A strict HTTPS/CONNECT fixture rejected an unknown CA and passed after the recipe imported only its supplied public CA; independent review verified caller proxy ports and trust selectors plus repeatability. Mac's revised automation setup passed twice using existing tools. This is representative Linux proof, not the required live Codex all-profile retry.

Codex's initial aggregate also found Train's scratch marker parent missing. Its test already creates disposable data; the revised check creates only `output/rust-migration` before the unchanged target. Its first Satiksme live-test also failed and needs a concrete diagnosis. A bounded Java21 request through the inherited HTTPS proxy returned CONNECT 403, while curl to the same public Google host returned 302 with strict CA checks. This mixed result does not establish a destination-policy denial or a working Java download route.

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
- Google sign-in succeeded in the existing Brave profile after the user approved the page's terms step. The user then explicitly requested unrestricted network access for the new cloud identities. The saved Tailscale policy adds `tag:ops-codex` and `tag:ops-cursor` while preserving its existing wildcard grants, SSH rules and Funnel attributes. All seven existing devices are human-owned and keep their access. The temporary two-port draft and its deny assertions were replaced before saving, in accordance with that instruction.
- Cursor's durable OAuth credential form is prepared for its own tagged registration; new credential creation still requires the user's final submission under the browser-control rules. No OAuth credential has been issued, cloud node joined, private vault populated, or production deployment performed yet.
- A fresh supported edit of the existing private Codex ops environment exposes only a reusable Tailscale auth-key field, without OAuth/tag controls. Its private-destination editor rejected a CIDR range as a path. No replacement key, narrower destination grant or network workaround was applied. Current provider documentation and offered tools do not establish the requested durable managed enrollment; this remains an access gap.

## Codex Cloud documentation receipt, 2026-10-03

Verified the private canonical `ropepop/ops` checkout, initially receiving
`aa07c94a82ccbbc41578cbc8298e21bbdd8fe568`. After the aggregate completed,
received exactly the clean Mac checkpoint
`156591fac8a1b5834cdcfacba9adb96e8fc4a34a`, with no unexpected newer main.
Pixel's imported revision and three reversal commits remain ancestors, and the
inventory has 906 entries. This receipt is the only intended tracked change.

- Initial setup stopped on unsupported non-admin provisioning (0.32s / 0.20s).
  Initial `check all` exited 1 in 2,729.48s: Housekeeper, Logging and Automation
  passed; Ticket, Train, Satiksme, Tuvuma, Infra and all four Pixel profiles failed.
- Revised setup both exited 1 (328.20s / 100.22s), reaching real supervisor test
  assertions. Installed versions are Node 26.9.0, Rust 1.94.0, Go 1.26.7,
  Spacetime 2.6.0, Java 17.0.18, Gradle 9.3.1, SDK35, build tools 34.0.0 and
  NDK27.1.12297006. Maintained socat is available; executor Tailscale was not
  installed or reconfigured. Android retry failed seven supervisor cases
  (62.61s; VPN-management assertion at `SupervisorEngineTest.kt:1084`); JNI
  parity did not start. Setup and Android are not passes.
- Repaired Train passed (247.39s). The unchanged Satiksme live and Infra archive
  permission fixtures passed under explicit disposable subshell umask 022
  (2.14s / 0.05s), proving modes 0644 / 0755; the inherited umask was 0077.
  Their remaining full-profile checks were not completed by these fixture runs.
- Original Ticket auth HTTP fixture failed alone (7.98s), preserving its 5s
  deadline. The ignored observer reproduced a 5.005s response-status timeout
  with native process and local TCP listener alive. A bounded internal-name DNS
  probe returned `gaierror` in 0.003s; DNS latency was not proved as the cause.
  Tuvuma lacks `wasm-opt` and its expected optimized publish input; Pixel runtime
  lacks `nc`, access lacks `expect`, and monitor parity assertions remain failed.
  No source workaround, timeout increase or weakened assertion was counted.
- Sync regressions passed (7.40s); the existing network-disabled keyboard gate
  passed 36 cases plus owner/child cancellation (52.45s). Atomic installer proof
  remains unverified without its original Kotlin-emitted input. Footprint check
  failed (89.93s) with all eight inherited failures: 63,948 lines versus the
  unchanged 37,622 limit; frozen baselines and limits were preserved.
- Actual policy is version 1, VPN false, with empty TCP domain/IP grants; both
  private CONNECT probes met a refused proxy listener. Java returned 302 with
  redirects disabled, so the earlier redirect-following 403 did not establish
  an initial Google transport failure. Logs are ignored and user-readable.

Durable cloud enrollment, provider runtime vaults, direct server/Pixel deployment,
signing and live acceptance remain unverified. Later build/sign/deploy must run
in the owning cloud with durable private access and no Mac relay. This WIP
receipt records source verification, not deployment acceptance.

## Cursor Cloud documentation receipt, 2026-10-03

This selected ops executor verified workspace `/workspace` as the
`ropepop/ops` checkout. Automatic start plus explicit start first received
exactly `ed37fe51b61cf2c43bdb724fb05776571f8b3cb6`. After the authorized
handover start, incoming 2 applied and HEAD plus `origin/main` were exactly
`36801e6f5e1cbcc5724b401043fdd57fe374bc9a`, whose parent is Mac
`156591fac8a1b5834cdcfacba9adb96e8fc4a34a`. No unexpected newer main. Active
Build `bld-20261003-00000000-0000-4000-8000-000000000000` is SUCCEEDED on
environment `00000000-0000-4000-8000-000000000000`.

- Combined `setup.sh all` passed twice (80s / 79s) after boot setup exit 0.
  Pins matched: Java 17, Gradle 9.3.1, SDK 35, build-tools 34.0.0,
  NDK 27.1.12297006, Node 26.9.0, Rust 1.94.0, Go 1.26.7, Spacetime 2.6.0.
- Disposable sync tests passed (5s). Live source-footprint still has the same
  eight inherited failures (63,948 vs unchanged 37,622). Frozen CLI compared
  33 of 46 calls; two oracle/native mismatches were labeled and not weakened.
- First `check.sh all` on `ed37fe51` exited 1 in 2,762s. Passed: Housekeeper,
  Logging, Automation, pixel-android, pixel-tools. Failed: Ticket, Train,
  Satiksme, Tuvuma, Infra, pixel-runtime, pixel-access.
- Affected Train retry on the received Codex checkpoint passed (203s) after
  the recipe created ignored `output/rust-migration`. Remaining first
  failures: Ticket recovery focus/size (81/82), Satiksme `formatEventTime`
  UTC `16:55` vs `18:55` (162/163), Tuvuma missing `wasm-opt` / `.opt.wasm`,
  Infra netdata Unicode `2ebf0` snapshot mismatch (later infra not reached),
  pixel-runtime missing `nc`, pixel-access missing `expect`.
- All seven Cursor runtime secret bindings were absent (names/booleans only).
  No deploy, phone, vault materialization, new credentials or provider
  changes. Source ownership returns to Mac after this verified save.
