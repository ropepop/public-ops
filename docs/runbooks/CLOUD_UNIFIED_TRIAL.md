# Unified ops / Pixel verification — 2026-10-03

Status: Cursor built and installed the Pixel APK exactly once from source
`6d69919cde8882373fa8a31bc076b108d30e4599` at 13:39:41–13:45:47 UTC on
2026-10-04. Native SSH preflight, installation and independent standard
validation passed; the installed hash matches the cloud-built artifact.
Server release `20261004T121807Z` is unchanged. A later read-only Pixel
owner failed before its child with `ssh_error=banner_timeout` /
`ssh_exit=255`; stable cloud access remains unproved. Numerical app-UID
continuity also remains unproved after an ignored checker's output error.
Source ownership has returned to Mac at the verified `6d69919c` checkpoint.
Codex's fresh published runtime, durable access and both deployments remain
unverified. The signed-in Ticket activation and inspection-code journeys
passed; natural quiet is still pending because later viewing activity renewed
the unchanged warmth lease. No other viewer was disconnected. The latest
receipts are at the end; earlier failed observations stay failed.

Each section records its own checkpoint. Later receipts supersede earlier
pending source/setup checks. Source and setup receipts alone do not establish
production deployment; the scoped Cursor server and later Pixel installation
receipts record those effects separately.

## Migration

- Pixel source revision at import: `1c9adfd3167c39e9129eae3a67eb157cdca40658` (including three reversal commits that were unpublished before import).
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
- Combined Mac setup passed twice against that migration checkpoint: all eight server profiles on each pass plus two complete Pixel passes (205.08 and 201.87 seconds). Each Pixel pass built the Android app/test APK and passed 160 suites / 1,162 JVM tests with zero failures, errors or skips. Deliberately invalid inherited deployment/signing bindings were cleared before build programs and did not appear in logs.
- Pixel access checks passed: existing transport/ADB fixtures and actual Android-arm64 Dropbear 2025.89 / Tailscale v1.80.3 cross-builds. Generated access files remain ignored and user-owned.
- Pixel runtime passed all 42 existing scripts plus 26 actual cleanup CLI/filesystem/process comparisons. Pixel tools passed the registry/contracts checks, nine executable monitor tests replaying 49 old tests, 24 workspace-cleanup comparisons with private/server isolation, and 22 cleanup caller/outbox cases.
- The existing atomic installer proof passed in a network-disabled Linux container using the current Kotlin-emitted command: reproduced the old text-file-busy failure, verified atomic replacement and preservation of the executable on a partial-copy failure.
- All 19 Android historical comparison scripts passed (175.91 seconds). The supported artifact-admission comparisons passed 15,530 historical cases and 57 integrity/cache/release cases. Ten active-only tests reject retired DNS/rootfs, mismatched ownership and unsupported components before effects. Only the two stale fixture owners changed; product policy, frozen comparisons and limits remain unchanged.
- The deployment runner passed actual Mac and Linux cancellation/cleanup fixtures, including parent-only cancellation of login, SSH preflight and the delegated command; authenticated preflight has a 20-second bound.
- The durable Cursor revision passed Mac and Linux lifecycle fixtures. Native Tailscale 1.102.4, with networking disabled except a helper-owned local HTTPS endpoint, read a synthetic 0600 OAuth file and requested exactly `ephemeral=false`, `preauthorized=true` and `tag:ops-cursor`. The fixture denied credential issuance before any real authorization or tailnet join. This proves native protocol support, not live access. Persistent private state, exclusive ownership and cancellation are exercised separately by runner fixtures.
- A final Mac Pixel setup with the new OAuth binding passed in 217.36 seconds, with 160 suites / 1,162 tests and zero failures/errors/skips. No inherited synthetic deployment, signing or OAuth marker appeared in output.
- The existing Mac signing keystore permissions were restricted to the workspace user (0600).
- Mac's strict read-only server authentication also passed. At that initial checkpoint, no server deployment had been performed for this migration.

## Cloud setup and handover

The first unified Mac checkpoint `fdc0bbec572eb91aa1afe8ddf593d6572980699d` is saved and verified on GitHub. The existing Codex environment was republished with combined-work start guidance.

Cursor draft Build `bld-20261003-00000000-0000-4000-8000-000000000000` received that exact checkpoint, provisioned Java 17 and native prerequisites, then its install exited 1 at malformed Tailscale checksum pins. This is a failed setup, regardless of snapshot availability. Both pins were corrected from the official publisher and independently checked against actual amd64/arm64 archives with Linux checksum verification. Replacement Build `bld-20261003-00000000-0000-4000-8000-000000000000` received `aa07c94a82ccbbc41578cbc8298e21bbdd8fe568`, completed the combined install with exit 0, and produced a ready snapshot. Its Android build passed all 121 executed tasks. At that checkpoint, the existing private ops environment's Active Build pointer named this successful build; the later revised Build receipt below supersedes that image. A fresh bounded verification task `bc-00000000-0000-4000-8000-000000000000` was started from main; repeated setup and complete component checks there remain pending.

The first-class cloud-task creation tool created a generic scratch executor rather than the selected ops environment; its bounded check stopped without changes. A new task submitted through the visible Cloud / ops composer verified `/workspace/ops`, safely checked its canonical origin and received exactly `aa07c94a82ccbbc41578cbc8298e21bbdd8fe568`. It verified the 906-entry inventory and all reversal ancestors. Actual startup policy is version 1, `vpn_configured=false`, with no TCP grants; both private CONNECT probes reached a refused `proxy:8088` listener. This is an unavailable route, not deployment access.

Both fresh Codex setup attempts failed on missing Linux prerequisites without supported administrator access. The actual Debian 13 executor has its CA package, glibc 2.41 and OpenSSL 3.5.7; the recipe's unconditional CA package request contributed to the misleading missing-package message. Java 21 was present; Java 17, socat and the required SDK/build tools/NDK were absent. Node, Rust, Go and Spacetime matched the pins. The shared recipe is being repaired for supported user-local provisioning and must not install Tailscale in the managed Codex executor. Codex's sync regression and keyboard container gate passed. Its aggregate checks are still running and Ticket's HTTP journey timed out; that failure is under diagnosis. The original footprint contract still fails its eight inherited checks. These failures remain failures until the affected checks pass there.

The durable-access source checkpoint `ed37fe51b61cf2c43bdb724fb05776571f8b3cb6` was saved to shared `main` and remotely verified. Cursor's fresh task received that checkpoint with a clean tree, completed automatic startup and both explicit combined setup passes, verified its toolchains, and passed disposable synchronization tests. Full component checks there remain pending; no runtime secret value was inspected or reported.

The nonroot prerequisite repair passed isolated Ubuntu 24 x86_64 checks with actual vendor archives: Java 17 compilation, maintained socat installation/cache/execution, setup twice with and without a local runtime helper, recovery of an incomplete pinned Android tools directory twice, and preservation of unrelated SDK versions. A strict HTTPS/CONNECT fixture rejected an unknown CA and passed after the recipe imported only its supplied public CA; independent review verified caller proxy ports and trust selectors plus repeatability. Mac's revised automation setup passed twice using existing tools. This is representative Linux proof, not the required live Codex all-profile retry.

Codex's initial aggregate also found Train's scratch marker parent missing. Its test already creates disposable data; the revised check creates only `output/rust-migration` before the unchanged target. Its first Satiksme live-test also failed and needs a concrete diagnosis. A bounded Java21 request through the inherited HTTPS proxy returned CONNECT 403, while curl to the same public Google host returned 302 with strict CA checks. This mixed result does not establish a destination-policy denial or a working Java download route.

The sequential documentation trial is now complete. The receipts below and the Mac receipt record the exact received versions; source handover does not establish deployment acceptance.

## Deployment and real acceptance

Mac's strict read-only Pixel management preflight passed (root access, key authentication, SSH/VPN/ADB health). The actual installed APK was preserved in ignored private recovery storage before any mutation:

- Installed APK SHA-256: `337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`.
- Installed public signing certificate SHA-256: `a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9`, independently confirmed equal to the existing Mac signing identity.

At the initial 2026-10-03 checkpoint, direct cloud SSH preflight, server/device
deployments, installed candidate artifact checks, signed-in activation/code
acceptance and natural quiet were pending. No production installation or
physical Ticket action had been performed then. The later dated Cursor server
and Pixel receipts supersede that deployment status. Activation/code acceptance
passed in the later Mac receipt; natural quiet remains pending.

## Initial access constraints, 2026-10-03

These were the initial constraints. The later dated receipts and current
remaining criteria supersede credential and verification status below.

- The local app harness blocks control of the running Codex app. Offered project tools have no remove/repoint operation; obsolete project-entry UI cleanup needs supported app controls. Its database is not edited.
- Codex's actual published TCP proxy policy and private-host access must be verified from a new cloud task.
- The user rejected 30-day ephemeral access and required durable deployment without Mac reliance. The runner supports native, tag-scoped OAuth authorization and private provider-vault bindings; those vaults remain unpopulated. No expiring-key or Mac-relay fallback is accepted. Codex's managed sidecar still needs verified OAuth/tag support.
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

## Mac receipt and Linux check repairs, 2026-10-03

The Mac independently fetched Cursor's saved
`4674a2941fa1691e129b9bdf11bdabe0302b3131`, verified that its parent was
Codex's `36801e6f5e1cbcc5724b401043fdd57fe374bc9a`, and verified its sole
changed file was this report. `sync.py start` received that exact version with
a clean tree. The received report blob matched Cursor's
`9875d0fff62a2ac2a314f58ea3dd3e62f4fa25d2`.

| Transition | Exact saved version received |
| --- | --- |
| Mac to Codex | `156591fac8a1b5834cdcfacba9adb96e8fc4a34a` |
| Codex to Cursor | `36801e6f5e1cbcc5724b401043fdd57fe374bc9a` |
| Cursor to Mac | `4674a2941fa1691e129b9bdf11bdabe0302b3131` |

Source ownership is back on the Mac. The following repairs retain the original
assertions, deadlines, historical revisions and reduction limits:

- The cloud setup supplies Binaryen 130 for the existing optimized module
  build, and missing `nc`/Expect for the existing Pixel fixtures. A real
  non-admin Linux proof exercised the verified vendor tools, native HTTP and
  Expect child exit behavior, optimized the existing Tuvuma module twice, and
  confirmed a warm setup downloaded nothing. Actual provider retries remain
  necessary. The disposable check owner now uses canonical umask 022.
- Seven supervisor tests now wait for the state they assert to be published;
  the existing fake store publishes that state across threads. No production
  supervisor behavior or test deadline changed.
- The monitor TLS fixture now declares its existing response body's length.
  Before the repair, actual Codex curl received HTTP 302 but failed with exit
  56 at an unframed TLS close. The ignored length-only candidate passed in
  that actual environment: all three collectors reported `healthy_idle`,
  HTTP 302/200/401, and native curl exited zero. TLS validation and product
  error handling remain unchanged. The Mac's full existing monitor suite
  passed: 9 tests, 44 verdicts, 22 configurations and 49 retained cases.
- The Satiksme browser fixture explicitly represents a Riga viewer, preserving
  its expected 18:55 and the product's viewer-local time behavior. All 163
  existing JavaScript tests passed with the runner set to UTC.
- Actual Cursor measurements confirmed the Ticket code dialog widened the
  picture from 375×750 to 390×780 while focus succeeded. The existing layout
  now retains that 15-pixel scrollbar gutter; it also passed the original
  keyboard, dismissal and resize checks with Mac overlay scrollbars. The
  canonical web build and all 82 browser checks passed on Mac (2.64s / 179.59s).
  This browser fix is not deployed yet; actual Cursor replay remains required.
- The unchanged frozen footprint suite passed all five tests and all 46 CLI
  comparisons after the layout repair. The live reduction contract still fails
  its same eight checks: the two production layout lines bring the combined
  count to 63,950 versus the unchanged 37,622 cap; the audited 53,747-line
  baseline passes and none of the ten protected Pixel files changed in this
  repair. This is inherited reduction debt, not a completed reduction.
- A reused Mac Gradle process retained a stopped proxy at 127.0.0.1:1082.
  Strict curl and fresh Java both fetched the official Google Maven input;
  a fresh Gradle process passed where the cached process failed. One project
  setting now uses a fresh build process for setup, checks and direct builds,
  preserving dependency caches and unrelated user daemons. Revised combined
  Mac setup passed twice (100.09s / 94.61s); 160 suites and all 1,162 Android
  tests passed, with no skipped cases.
- After applying the Python and bounded-resolver changes, the final combined
  Mac recipe passed twice again (100.83s / 98.59s). It retained Mac Python
  3.14.3, Node 26.9.0, Rust 1.94.0, Go 1.26.0 and SpacetimeDB 2.6.0.
  The original Ticket auth fixture also passed all 74 labeled HTTP checks;
  its disposable processes, identities and listeners were cleaned up.

The Linux Python comparison mismatch was an interpreter prerequisite:
Mac Python 3.14.3/Unicode 16 passes all 46 frozen footprint CLI comparisons and
all 67 Netdata cases; Cursor Python 3.12.3 and Codex Python 3.12.14 use Unicode
15 and different argparse/JSON behavior. The existing recipe now pins 3.14.3
in a versioned Linux environment while preserving older cached environments
and the existing Mac path. Native ARM64 Linux passed all 46 comparisons and
67 Netdata cases. The installer passed repeated setup, interrupted-state,
missing SSL/ensurepip, matching-interpreter reuse and offline pip recovery
checks. AMD64 interpreter execution used emulation; fresh actual-provider
reruns remain required. Both archive hashes were independently checked against
the publisher. No comparison oracle is rewritten.

The isolated Ticket HTTP fixture also removes inherited cloud networking
selectors. Actual Codex's default-environment internal-name lookup failed in
0.003s, while the exact PATH-only child environment exceeded a 2s probe.
The earlier default probe did not represent the failing native child's lookup.
A child-only bounded-resolver repair passed the original complete fixture in
actual Codex Cloud (4.93s, 316 assertion checks), with its original native
binary, 5s HTTP deadline and forwarded-peer validation retained. Only the
isolated fixture child's resolver attempts are bounded; production networking
and inherited cloud proxy/certificate settings are unchanged.

All seven Cursor runtime vault bindings remain absent. No cloud node joined,
production deployment, phone installation or real activation/code action has
been performed. Durable Codex managed enrollment, credentials, direct cloud
deployments, full repaired cloud checks and live acceptance remain outstanding.

## Revised recipes received by both clouds, 2026-10-03

The Mac saved the reviewed repairs as
`f17dfaa0bc614da1821e3fdad7d0f74679257a24`. Both existing cloud tasks received
that exact commit with clean source. Codex's combined setup passed twice
(237.99s / 133.11s); Cursor's cached task passed twice (153s / 86s).
These cached starts installed the newly required Python 3.14.3/Unicode 16,
Binaryen 130 and missing fixture tools after pulling the revised recipe.
Both retained the required Node, Rust, Go, Spacetime and Android toolchains.
Cursor's single aggregate check completed with three failures, recorded below.
Codex's unchanged aggregate was still in progress at this checkpoint; its
completed outcome is recorded below. Partial component passes do not establish
an aggregate pass.

Cursor's manually rebuilt snapshot
`bld-20261003-00000000-0000-4000-8000-000000000000` became Active and Success,
with repository ref exactly `f17dfaa0bc614da1821e3fdad7d0f74679257a24`.
The provider reports a 14:33–14:49 Europe/Riga build interval. The repository
configuration retains `bash tools/cloud/setup.sh all` for install and
`python3 tools/agents/sync.py start && bash tools/cloud/setup.sh all` for start.
The later `c8a` receipt supersedes this image. Earlier images and failed Build
receipts remain historical evidence.

A fresh task, `bc-00000000-0000-4000-8000-000000000000`, verified that its
actual harness selected this exact environment and Build. It received the
exact `f17dfaa` source in attached `main` at `/workspace`. Automatic startup
completed with exit 0 at 11:55:18 UTC, about 103s after its detached start.
The provider's start-log endpoint exposed only launch, so the task verified
the task-local start log/status as completion proof rather than counting
launch as success. Both explicit combined setup passes then exited zero
(85.686s / 85.512s). The task did not duplicate the aggregate check owned by
the older task.

Fresh Cursor versions were Python 3.14.3/Unicode 16.0.0, Binaryen 130,
Node 26.9.0, Rust 1.94.0, Go 1.26.7, Spacetime 2.6.0, Java 192.0.2.1,
Gradle 9.3.1, SDK35, build tools 34.0.0 and NDK27.1.12297006; `nc` and
Expect were present. Its existing Ubuntu Java 17 was reused. Sourcing
`env.sh` alone leaves the provider's Java 21 on PATH; the owning Pixel
environment/setup function correctly selects Java 17 and the Android SDK.
No global Java preference was changed.

The fresh task checked only credential-presence booleans: all six shared
SSH/signing bindings and Cursor's OAuth binding were absent. It finished
without source edits, remotely verifying the same `f17dfaa` commit with
`main` equal to `origin/main`. This is preparation and source proof, not
production access, signing or deployment proof.

The existing private Codex environment's saved install/start instructions
were also verified unchanged and correct, with Only me access and only
`ropepop/ops`. Its UI still reports VPN Not Set and no runtime variables.
The offered cloud-task creation tool and visible Work composer did not
select that managed environment for a new task; a generic waiting helper
made no repository changes and was archived. Controlling the native Codex
app was explicitly denied by the app harness. A fresh task from the latest
managed Codex preparation remains a launch/UI gap; the actual existing
selected ops task supplies the cached-refresh proof above.

Current [Codex private-network guidance](https://learn.chatgpt.com/docs/environments/cloud-environments#private-networking-vpn)
documents reusable, ephemeral Tailscale auth keys, but no OAuth/tag fields.
[Tailscale's durable OAuth registration](https://tailscale.com/docs/features/oauth-clients#register-new-nodes-using-oauth-credentials)
requires its associated advertised tag. A raw OAuth secret in
an auth-key-only field is not documented managed support. Provider support
for OAuth/tag propagation and non-ephemeral registration, followed by an
actual fresh VPN/TCP probe, is still required. Executor-installed VPNs,
expiring-key substitutes and Mac relays remain excluded.

Credential creation/entry remains the browser harness's user handoff, with
the user's access approval already recorded. No new credential, private
vault entry, real tailnet join or production effect was performed. The old
private Pixel repository and local compatibility shortcut remain until the
required deployment/acceptance and project-routing verification complete.

## Cursor's complete revised-source check, 2026-10-03

The existing Cursor task ran the canonical `check.sh all` once on exact
`f17dfaa0bc614da1821e3fdad7d0f74679257a24`. It exited 1 after 1876.64s.
Nine profiles passed; three failed. This is not an aggregate pass.

| Profile | Result | Seconds |
|---|---|---:|
| Ticket | Pass | 510.88 |
| Train | Pass | 162.09 |
| Satiksme | Pass | 155.90 |
| Tuvuma | Pass | 56.99 |
| Housekeeper | Pass | 32.92 |
| Operational logging | Pass | 17.95 |
| Infrastructure | Fail | 331.37 |
| Automation | Pass | 0.14 |
| Pixel Android | Pass, including all 19 historical/native gates | 432.00 |
| Pixel runtime | Fail | 103.42 |
| Pixel access | Fail | 6.50 |
| Pixel tools | Pass | 66.49 |

Infrastructure reached the existing private-file policy check: Git checkout
modes did not retain 0600. The canonical setup now restores private modes
through the existing mirror owner before dependency programs run. Disposable
Git clones reproduced the 022-versus-077 difference; two corrected setup
runs retained contents, owners, public modes and outside symlink targets.
All 160 unchanged frozen mirror journeys passed. The Mac's existing
secret-policy check also passed after the repair.

Pixel access reached the Dropbear build but its toolchain selector considered
only Mac NDK directories. The selector now chooses Linux's `linux-x86_64`
directory on Linux while retaining the existing Mac choices. Six representative
host-selection cases and the installed Mac NDK compiler passed.

Pixel runtime stopped in the original disposable redeploy fixture's
`deploy-config` action after all three expected restart receipts. A harmless
native Bash probe independently reproduced Linux's nested `RETURN` trap
retaining an inner temporary variable after it leaves scope: exit 1,
`tmpdir: unbound variable`. The original Mac fixture passed all 133 phone
admission cases and retained run-ID dispatch checks. Each temporary owner
now runs in its own native shell scope with `EXIT` cleanup; command order,
admission checks and restarts are unchanged. The original Mac fixture passed
with that exact candidate in 17.49s. Actual cloud retries are recorded below.

Cursor's separate source-preservation suite passed in 6s. The frozen footprint
suite passed all 46 comparisons in 4s, with every oracle and limit retained.
The live source-footprint gate still failed its eight inherited reduction
  checks at this checkpoint: 63,950 lines versus the 37,622 cap. Source was
clean and pathless finish remotely verified the exact saved commit. No real
mirror, device, credential or production effects were performed.

Codex's unchanged aggregate on the same `f17dfaa` source also completed:
exit 1 after 2760.39s, with ten profiles passing. Infrastructure passed in
538.05s because its original checkout already had private modes. Pixel
Android passed in 700.13s, including all JNI gates. Runtime failed in 133.46s
at the same original redeploy fixture; access failed in 8.41s at the same NDK
selector. Pixel tools passed. Its separate disposable synchronization suite
and all five frozen-footprint tests (46 comparisons) passed. The exact
source remained clean; affected-profile retries will use the Mac's separately
published corrections.

| Codex profile | Result | Approximate seconds |
|---|---|---:|
| Ticket | Pass | 574.26 |
| Train | Pass | 199.88 |
| Satiksme | Pass | 395.73 |
| Tuvuma | Pass | 63.31 |
| Housekeeper | Pass | 33.15 |
| Operational logging | Pass | 23.96 |
| Infrastructure | Pass | 538.05 |
| Automation | Pass | 0.17 |
| Pixel Android | Pass | 700.13 |
| Pixel runtime | Fail | 133.46 |
| Pixel access | Fail | 8.41 |
| Pixel tools | Pass | 89.86 |

## Final Linux-owner corrections submitted, 2026-10-03

The Mac saved only the seven intended recipe, owner, regression and runbook
files as `ffc05a98b09b94cea3e170c841ff1337bf6ceef3`; GitHub receipt was
verified and both cloud tasks received that exact source with clean trees.
The Mac's combined setup passed twice again (94.231s / 88.307s). Its five
frozen footprint tests passed all 46 comparisons in 10.420s, retaining the
eight separate live reduction failures. The 160 frozen mirror journeys,
private-policy regression, six NDK host cases and original 133-admission
redeploy fixture passed as recorded above.

Only the failed profiles were retried: infrastructure/runtime/access in
Cursor, and runtime/access in Codex. The earlier all-profile outcomes remain
recorded at `f17dfaa`; a corrected profile does not retroactively turn that
failed aggregate into a pass. No credential, network, phone or deployment
effects were included in this checkpoint.

| Provider, exact `ffc05a98` | Setup twice, seconds | Infrastructure | Pixel runtime | Pixel access |
|---|---|---|---|---|
| Cursor | 120 / 86, pass | Pass, 113s | Fail, 110s | Pass, 73s |
| Codex | 183.89 / 131.16, pass | Prior pass retained | Fail, 151.29s | Download failed, exit 22, 8.20s |

Both runtime retries passed the repaired redeploy-wrapper gate, including
the 133 admission cases and run-ID safeguards. The next failure was in SSH
fixture helpers: Bash helpers were explicitly launched with Linux's Dash
system shell. Cursor reported an unexpected simulated listener; Codex's
helper failed to start. Native Dash negative controls reproduced both
failures; four corrected, unchanged-assertion fixtures passed on Mac
(0.92s / 1.54s / 1.23s / 1.91s). Four helpers now honor their executable Bash
shebangs. The reconcile fixture's fake loop alone uses equivalent POSIX
syntax, preserving its three Android-shaped process arguments. Product
startup scripts, process adapters, assertions, time limits and historical
comparisons are unchanged. Complete runtime retry passes are recorded below.

Codex passed the Linux NDK selector but its existing Dropbear archive
download returned HTTP 403. The [publisher-endorsed mirror](https://github.com/mkj/dropbear/releases/tag/DROPBEAR_2025.89)
delivered the exact existing pinned archive on Mac (2,374,006 bytes,
SHA256 `0d1f7ca711cfc336dc8a85e672cab9cfd8223a02fe2da0a4a7aeb58c9e113634`).
A single bounded Codex probe of that mirror also failed before receiving
the archive (curl 22, HTTP 000, 0.024s). Its temporary file was removed;
proxy, certificate and provider policy stayed unchanged. The mirror URL
was not adopted. At that checkpoint, Cursor's complete access build passed
using the existing download path, while Codex had verified only NDK selection.
The later pinned-publisher repair and complete access retries below close
that source-build gap in both clouds.

Cursor's new build
`bld-20261003-00000000-0000-4000-8000-000000000000` became Active and
Success, with repository ref `ffc05a98` and a 15:30–15:44 Europe/Riga
build interval. Its fresh task verified the exact Build, automatic source
refresh and setup completion as recorded below.

## Complete runtime retries and fresh Cursor start, 2026-10-03

Both actual cloud tasks pulled exactly
`581f11ce89bd66cd5143ff5fe31b06fe3f62cdda`, with clean source. Their complete
unchanged Pixel runtime profile passed, including all 42 fixture headers:

| Provider | Runtime setup | Complete runtime check |
|---|---|---|
| Cursor | Pass, 108s | Pass, 151s |
| Codex | Pass, 165.69s | Pass, 190.84s |

Both finished without source writes and remotely verified the same commit.
These are affected-profile retries, not fresh all-profile aggregates. The
original failed aggregates and unchanged live footprint debt remain recorded.

Fresh Cursor task `bc-00000000-0000-4000-8000-000000000000` verified its
actual environment and Build through the offered harness tools. The exact
Build ID is `bld-20261003-00000000-0000-4000-8000-000000000000`; a spelling
error in its first report was corrected against the live `buildId` field.
The prepared source was exactly `ffc05a98`. Automatic start began at
12:49:23 UTC, applied incoming 1 to exact `581f11ce` before dependencies,
and completed with status 0 at 12:51:07 UTC (104.879s). The task-local
completion file and exited parent process supplied completion proof.

After startup, both explicit combined setup passes succeeded (89.891s /
87.971s). The task verified the existing Node/Rust/Go/Spacetime/Python/Unicode/
Binaryen and Android pins listed above. Its owning Pixel environment selected
the existing Java 17, while the provider's default remained Java 21. No global
Java preference changed. Metadata-only checks verified all 34 classified
private mirror files at 0600, the real Pixel access directory at 0700, and
both existing access identities at 0600. No credential contents were read.

All seven runtime vault bindings were still absent. Docker was also absent:
no CLI, daemon, socket or unit files. The task did not start a daemon or count
the separate keyboard container gate as passed in Cursor. Earlier local and
Codex container receipts remain separate evidence. Pathless finish verified
`HEAD = origin/main = 581f11ce` with a clean attached `main`.

Codex's first-class environment status confirmed restricted, enforced HTTP
policy with neither existing Dropbear download host permitted. It offered
read-only status and execution permission tools, but no managed domain-grant
tool. Proxy, CA and policy were preserved; no denied destination was reached
through another transport.

A separate public publisher probe used the already permitted official GitHub
repository. It verified exact upstream commit
`179de98f7b9584a309ffc48e39c61da940760740` before running the publisher's
unchanged `release.sh`. On actual Codex Linux, cloning and release preparation
both exited zero, producing exactly the existing 2,374,006-byte archive and
pinned SHA256 in 3.081s. Its disposable directory was removed. This proves
the public source/archive producer, not the complete access build or production
connectivity. Adoption in the existing build owner and its affected-profile
check are recorded separately when verified.

## Pinned Linux access-source owner and credential isolation

The existing Dropbear builder now uses that official publisher on Linux for
its current default version. It clones without checking out files, verifies
the immutable upstream commit, then checks out and executes the original
publisher script. The existing archive checksum still gates extraction and
compilation. Mac and explicit custom versions retain their existing vendor
path. Fresh child staging is cleaned on exit, including a reused work-directory
retry; Linux setup explicitly provisions a missing `cpp`.

Representative entrypoint guards passed: wrong upstream commit before script
execution, wrong archive hash before downstream effects, clone/publisher
failures, missing publisher tools, non-GNU Linux tar rejection, unchanged
Mac/custom-version routing, manual-work sentinel preservation and retry cleanup.
Independent review found no alternate download owner, URL retry chain, proxy
change or private source relay. The Mac's complete access profile passed with
the modified builder, including the existing transport/ADB fixtures and actual
Android-arm64 Dropbear/Tailscale builds. The later complete cloud access
receipts below verify integration of this source repair in both providers.

Source-check recipes now clear the same eight deployment inputs as setup,
before fixture or upstream build programs. A disposable actual-entrypoint
witness showed that the original check recipe forwarded all eight synthetic
markers to Dropbear/Gradle, while the corrected recipe forwarded zero. Both
bounded probes stopped before downloads or builds, and no marker values
entered output. The deployment owner and shared environment selector are
unchanged; their existing deployment regression passed in 4.77s, retaining
signer delivery, strict identity checks, persistent-state ownership and
cancellation/cleanup behavior.

## Complete access retries on the saved owner repair

The Mac submitted only the five intended builder, recipe and runbook files
as `8646d21c6d639de5eae3df670a48ff43c45856e4`. Both cloud tasks received
that exact source with clean trees and ran only the affected access profile:

| Provider | Setup after pull | Complete access check |
|---|---|---|
| Cursor | Pass, 121s | Pass, 35s |
| Codex | Pass, 165.34s | Pass, 131.90s |

Both checks included the original transport/ADB fixtures and actual Android
Dropbear/Tailscale cross-builds. The pinned official publisher and existing
archive check passed in each environment. No HTTP-domain, proxy or CA changes
were needed. Both finished pathlessly, remotely verifying the same saved
source with no tracked edits. This closes the access-source build failure;
it does not establish direct SSH, installed signing or production deployment.

Across the earlier original aggregate and these affected-profile retries,
every active source profile now has a passing result in each cloud. No new
all-profile aggregate was run on `8646d21c`, and neither earlier failed
aggregate has been relabelled as a pass. The latest Mac live reduction gate
still exits 1 with the same eight failures: 63,950 lines versus the unchanged
37,622 cap. No frozen comparison, baseline or limit was changed.

## Refreshed Codex preparation trial

The supported Settings > Codex Cloud > existing `ops` > Edit action created
an attached managed draft with the canonical repository. Its shared start
received exact `8646d21c` cleanly. The default trial shell initially failed
both install attempts (1.784s / 1.678s): after the Python archive checksum,
the existing installation directory returned EROFS. Metadata and runtime
inspection proved read-only execution-sandbox mounts over a writable overlay,
not an ownership error or a recipe defect.

No path-scoped permission or dedicated install-phase tool was offered. Its
actual command-specific automatic review permitted the exact saved setup
command, without a broad task/account permission change. Both complete
combined setup runs then exited zero (585.92s / 141.00s), with the original
pins, proxy/CA and deployment-input clearing retained. No `HOME` override,
new cache/installer, network-policy edit or credential entry was used.
Source, task diff and configuration stayed clean/unchanged; pathless finish
verified exact `8646d21c` on shared main. All six runtime bindings remained
absent. This is fresh preparation proof, not production access.

After both passes, the supported Save and publish action completed publication
of that existing Only me environment, with only `ropepop/ops` and its saved
install/start guidance. The visible result showed both Published and
Environment published. A user-owned screenshot is retained in ignored
`state/cloud-tests/codex-refreshed-published.jpg`; it contains no credential
values. No account preference, network grant or private binding changed.

Fresh restoration remains unverified. The Work composer project picker did
not expose this managed environment. The official signed-in Codex CLI offered
`cloud exec --env`, but one read-only filtered list using the configuration ID
reported that environment was not found. Runtime metadata did not establish
that the current and legacy environment catalogs share selectors. No guessed
ID, unrelated legacy environment, hidden API or generic scratch task was used
as a substitute. Successful draft preparation and publication do not prove a
new task restored the published snapshot.

## Remaining completion criteria

- The user created the durable Cursor OAuth credential on 2026-10-04. Its
  unchanged value is now saved as `OPS_TAILSCALE_OAUTH_SECRET`, a Runtime Secret
  restricted to `ropepop/ops`. A fresh Cursor task received all seven bindings
  and authenticated to the server. Cursor subsequently deployed and validated
  Ticket server and Pixel; a later read-only Pixel owner again failed before
  receiving its SSH banner. Fresh machine authorization and native identity
  continuity across separate owned
  invocations are proved. Stable authenticated server and Pixel access still
  need proof. The six existing
  SSH/signing bindings are saved in both provider vaults and were delivered to
  a fresh Cursor task. Codex's personal request registration and pending
  fresh-delivery check are recorded separately below. The ignored, user-owned
  0600 private import remains restricted and outside Git.
- Codex's durable managed enrollment and actual private TCP route still need
  supported configuration and a fresh cloud probe. Broad tailnet access was
  authorized and saved; it does not establish those provider capabilities.
- Cursor's scoped Ticket server release and single Pixel APK installation
  passed their independent standard validations. Source, server release,
  artifact/hash and signing identity are recorded separately below. Codex
  still must independently deploy and validate both systems. Pixel's app-data
  directory is present, but numerical before/after UID continuity was not
  established because the ignored checker did not retain a true pre-install
  UID. That evidence gap is not a reason to repeat installation.
- The signed-in bounded Ticket activation and control-code journeys, their
  durable completion and code cleanup passed in the later Mac acceptance
  receipt below. Natural final quiet is still pending: later viewing activity
  renewed the warmth lease, and an active video client was observed. No other
  viewer was disconnected to manufacture a quiet-state pass.
- Fresh restoration of the republished Codex environment remains unverified;
  Cursor's fresh Linux setup passed twice and its actual native container gate
  passed. The repaired saved Docker start command passed explicitly twice;
  automatic provider startup from the replacement successful Build also passed.
  Its fresh container replay exposed a process-disappearance checking error;
  the narrow repair then passed locally and in that actual cloud task. The
  eight inherited live reduction failures remain failures.
- Supported local app controls must remove the obsolete Pixel project entry
  before removing its temporary shortcut. The original private Pixel
  repository remains unarchived pending full deployment and acceptance.

The Mac remains the sole source writer for this checkpoint. These gaps are
saved as unfinished work; none is counted as a successful finishing criterion.

## Hermes collaboration and existing runtime credential storage

The user requested an extensive handoff to the installed Hermes app. Its
dedicated session received the plan, source ownership, prior results, approved
existing-credential scope, exact deployment owners and remaining acceptance
checks. Hermes independently reviewed the current official provider guidance,
offered capabilities and source safeguards. Its actual desktop tool prohibits
secret entry and provides no supported provider-vault import, so it retained
read-only review ownership; Codex performed the authorized existing imports.
This division did not delegate the mandatory human new-credential step.

All six existing, unchanged SSH/signing bindings were saved through supported
Brave forms, without values entering chat, source, screenshots or setup:

| Binding | Cursor saved scope/type | Codex saved scope/type | Fresh Cursor presence |
|---|---|---|---|
| `OPS_DEPLOY_SSH_KEY_B64` | `ropepop/ops`, Runtime Secret | only `ops`, Environment variable | true |
| `OPS_DEPLOY_KNOWN_HOSTS_B64` | `ropepop/ops`, Runtime Secret | only `ops`, Environment variable | true |
| `OPS_ANDROID_KEYSTORE_B64` | `ropepop/ops`, Runtime Secret | only `ops`, Environment variable | true |
| `OPS_ANDROID_KEYSTORE_PASSWORD` | `ropepop/ops`, Runtime Secret | only `ops`, Environment variable | true |
| `OPS_ANDROID_KEY_ALIAS` | `ropepop/ops`, Runtime Secret | only `ops`, Environment variable | true |
| `OPS_ANDROID_KEY_PASSWORD` | `ropepop/ops`, Runtime Secret | only `ops`, Environment variable | true |

Both saved UIs showed exactly these six names. Codex Personal Vault used
Selected environments, not All environments; Cursor used Runtime Secret, not
Build inputs. Value-free, user-owned receipts remain ignored at
`state/cloud-tests/{cursor,codex}-runtime-vault-existing6.jpg`. The original
private import retains its restricted ownership/permissions. No identity was
generated, rotated or replaced, and no new OAuth credential was issued.
Earlier absent-binding results in this chronological report remain historical
checkpoints, superseded for storage by these receipts.

Hermes confirmed a current/CLI catalog gap rather than treating a similarly
named CLI environment as the published managed environment. Its official CLI
read-only selector exposed an ops entry, but status for the known managed task
returned HTTP 404 / Invalid task ID. That establishes this attempted CLI
verification failed, not that the environment was deleted. No Legacy/scratch
task, hidden API, executor VPN or Mac relay substituted for actual restoration.
The reviewed current managed VPN documentation still does not establish the
required durable OAuth/tag enrollment and private TCP route. No production or
phone effect was performed. Its sanitized, ignored report is
`state/hermes-cloud-handoff.md`.

## Fresh Cursor delivery probe

Fresh selected task `bc-00000000-0000-4000-8000-000000000000` reported actual
`ops` environment `00000000-0000-4000-8000-000000000000`, version
`00000000-0000-4000-8000-000000000000`, repository-file configuration and
successful boot Build `bld-20261003-00000000-0000-4000-8000-000000000000`.
Its offered metadata established fresh restoration with `reuse_then_checkout`
and `warm_fork`. The process presence-only check returned all six existing
bindings present/nonempty and `OPS_TAILSCALE_OAUTH_SECRET` absent, before any
explicit recipe child cleared deployment inputs. This proves runtime delivery
in Cursor, not decoding, authenticated access, signing or deployment.

The automatic prepared start failed its Git fetch with status 1 and retained
work, so its `&&` prevented dependency setup. The explicit shared start then
succeeded, receiving exact `4f1a055e438eee0927ebaee9c5f565ea1aebe905`, with
HEAD matching origin/main and a clean tree. Pathless finish remotely verified
that same checkpoint. The initial failure remains a failed automatic start;
existing logs and offered Git/start metadata provided no narrower sanitized
cause. The single post-pull `bash tools/cloud/setup.sh all` exited zero in
99.861s, reported all dependencies ready, and left source clean. Its pathless
finish again verified exact `4f1a055e`. No new retry loop, source edits,
credential materialization, network join, SSH, deployment or phone actions
were performed. The unresolved automatic-fetch failure is distinct from the
successful explicit recovery and refresh.

## Codex name-only Personal Vault requests

The prior published draft's metadata could not establish ownership of the
current vault target, so it stopped without registering requests. Root used
the current Settings > Codex Cloud > private `ops` > Edit action to open a
new bound configuration draft. Its native Manage environment variables editor
registered exactly the six existing keys above with Personal scope. Every
value input remained empty; the reviewed configuration showed all six as
User-provided, with Only me, only `ropepop/ops`, and unchanged install/start,
internet and network-secret settings. The only configuration change was the
environment-variable requests. Save and publish completed with both Published
and Environment published visible. A value-free receipt remains ignored at
`state/cloud-tests/codex-personal-requests-published.jpg`. Fresh restoration and
delivery must still be confirmed separately. This is not a secret copied into
a prepared snapshot or evidence of production connectivity.

After publication, the actual web Work composer still exposed Choose project
rather than a selectable Cloud environment. Searching that visible picker for
`ops` returned No projects found. The publication result exposed no Start a new
task action. A real attempt to use the supported native Codex app controls was
rejected by the harness: Computer Use is not allowed to use `com.openai.codex`
for safety reasons. This is an app-control restriction, not a broken Brave
extension; it also leaves the old local Pixel project-entry cleanup blocked.
No generic task or unverified catalog identity was substituted for this fresh
restoration/delivery criterion. The empty Cursor OAuth form and Tailscale
creation form remain handed to the user; no new credential was entered or
submitted by either agent.

## Durable Cursor credential storage receipt

On 2026-10-04 the user completed Tailscale credential creation and explicitly
requested storage. The generated, unchanged credential was transferred from
its visible one-time display to the prepared Cursor vault form through the
supported existing Brave profile. The saved list then showed seven bindings;
`OPS_TAILSCALE_OAUTH_SECRET` was restricted to `ropepop/ops` with Runtime Secret
type. No credential value entered chat, tracked source, a screenshot, setup or
a local import file. The transfer variable was cleared and the one-time
credential display was closed after the save succeeded. The name/scope-only,
user-owned receipt remains ignored at
`state/cloud-tests/cursor-runtime-vault-oauth-saved.png`.

This establishes storage only. No fresh cloud runtime, network enrollment,
authenticated SSH, signing, deployment or phone operation was performed in
this storage step. The prior absent-OAuth observations above remain historical
checkpoints, superseded by this saved-vault receipt.

## Fresh Cursor durable-access probe

Task `bc-00000000-0000-4000-8000-000000000000` restored the existing `ops`
environment `00000000-0000-4000-8000-000000000000`, using Build
`bld-20261003-00000000-0000-4000-8000-000000000000`. Before explicit setup,
its process returned present/nonempty `true` for all seven runtime bindings.
Shared source was exactly `da9f75f7b3b292972bd9eb6e7271a74ed37c38a3`.

Automatic shared start again failed its fetch with status 1; its `&&` skipped
setup. One explicit source start succeeded with ahead/incoming zero, followed
by one successful `setup.sh all` refresh (exit 0). The original automatic
failure remains unresolved and is not reclassified as a pass.

The existing native durable userspace wrapper then completed authenticated
server preflight twice (exit 0), with a failed Pixel preflight between them
(exit 1). Enrollment succeeded; a single authorized repeat privately captured
and filtered Pixel's concrete SSH category to `timeout`, then discarded the
capture. No key, route, host pin, policy or source code was changed. The
supported Tailscale admin UI independently showed Pixel at the expected
address, Connected, with expiry disabled; that control-plane status does not
prove its SSH listener is reachable from Cursor.

Native node continuity was not queried, so repeated successful server access
is not counted as a public node-ID comparison. Another fresh-machine
authorization is also still pending. Private durable state/lock were retained
as user-owned regular files with restricted directory/file modes (0700/0600);
transient wrapper credential/config files were absent after exits. Pathless
finish verified unchanged source on shared main. There were no tracked source
edits, PRs, deployment, service restart, ADB or phone/ticket effects in either
probe. The Mac remains the only tracked-source writer.

## Initial-plan continuation on 2026-10-04

The original consolidated-workspace plan remains the acceptance contract.
Source/build/storage evidence is not a substitute for either cloud's direct
production deployment or the bounded live Ticket journeys.

The Mac ran the shared start successfully at
`0173ca1184232fe14fe784683f34310c6f2d39cc`. A fresh, strict, nonmultiplexed
connection to Pixel's private SSH address succeeded with numeric UID 0, and
the existing SSH-readiness owner passed. Two native Tailscale pings used the
Warsaw relay. The phone had its expected address and listener; its existing
guard accepted SSH on `tailscale0` without a Mac-only source restriction.
These are Mac diagnostic results only, not cloud access or deployment proof.

The existing Cursor task received that exact newer documentation checkpoint
through a successful explicit shared start. Its next server-wrapper invocation
timed out during the SSH banner exchange; the agent's same-command retry and
later invocation also timed out. No delegated diagnostic child ran because
the existing authenticated gate stopped each command and cleaned its temporary
daemon/log. Consequently, Pixel peer state, native node-ID continuity and the
cloud dataplane cause remain unverified. Durable private state and lock retained
their restricted ownership/modes, source remained clean, and pathless finish
verified the checkpoint. There were no production or phone effects.

Current official Cursor documentation assigns dependency installation to the
Build, optional `start` to services, and cloud work instructions to `AGENTS.md`.
The repository now omits its redundant provider-start Git fetch and requires
`sync.py start && setup.sh all` to succeed in the agent command phase before
editing and on cached resumes. Native stale-build updating remains enabled
with threshold zero. This is a supported phase correction, not proof of why
the historical automatic fetch failed. A revised Build and fresh task must
still prove the new preparation path. See [Cursor setup](https://cursor.com/docs/cloud-agent/setup)
and [Cursor Builds](https://cursor.com/docs/cloud-agent/builds).

A fresh run of the existing native footprint owner preserved and verified the
immutable baselines, then failed the same eight earlier migration checks:
Ops 37,636 lines, Pixel 26,314, combined 63,950 versus the retained 37,622-line
cap; combined 2,571,265 bytes. All ten protected historical Rīgas Satiksme paths
remain absent after the recorded earlier retirement. The counted large owners
are live-wired, and the audit found no proved redundant removal that could
close this contract incidentally. No baseline, exclusion, limit, metric, source
formatting or retired phone component was changed to manufacture a pass.
These failures remain separate, substantial Ticket migration work.

The deployment owner now emits typed, selected-destination network diagnostics
before cleaning a failed Cursor preflight. Its gate still fails and never runs
the delegated deployment command. The existing disposable lifecycle suite and
new hostile-data, destination-selection and stalled-native-command cases pass;
the missing-diagnosis regression failed against the previous owner. Private
status/log/ping data never appears in output. Shell syntax, Python compilation,
diff checks and independent review passed. Actual cloud diagnosis remains a
separate next probe.

The explicit Linux keyboard-container setup now installs missing Docker through
the existing package installer, preserves installed tools, and prepares the
current Build user's group access. Cursor's Build invokes that existing profile
after `all`; its startup command only starts Docker. Mac provisioning stays
unchanged. The original isolated container command and pinned Rust image remain
unchanged. Fresh Cursor administrator access, effective group/socket access,
daemon capability and the actual container gate remain to be proved. The stale
keyboard README build-owner path was also repaired.

After the user completed OpenAI passkey sign-in, root reopened the existing
private `ops` editor through supported Settings actions. Its inherited panel
still showed the shared install/start instructions, six User-provided Personal
Vault requests, Only me access and the original allowed-domain settings.
Advanced exposed only an unset reusable Tailscale auth-key field, with no
visible OAuth/tag/state-renewal controls. No credential or grant was changed.
The bound edit/setup agent received a capability-only brief; it is not counted
as a fresh restored task from the published environment.

That setup agent reported environment
`ccarenv_b64_Y2NhcmVudl8zNDBiMTA0YjczYmM4MTkxYWJjZjgzOTlhNjc2ZTYzMg`,
configuration `00000000-0000-4000-8000-000000000000~cecfg_6ac09670163c819c8d552fff6d5972c8`,
and draft `00000000-0000-4000-8000-000000000000~cecfgdraft_6f0140f009c4819c87f5f87d20194828`.
Its runtime source configuration/version matched the draft base, but no exposed
field proved newly restored publication. It received exact `0173ca11` with
successful source start. One setup attempt failed with `read_only_filesystem`;
the sanitized receipt did not retain a path/operation, so no more precise
cause is claimed. All six runtime bindings were absent in that setup process.
These are setup-task observations, not a fresh Personal Vault delivery trial.

Its actual policy reported VPN false and no TCP destinations. Draft tools
confirmed the inherited six User-provided variable requests and Package
managers plus `go.dev`, `nodejs.org`, `sh.rustup.rs`, and
`storage.googleapis.com`. Exposed callable tools had no sidecar OAuth/tag/state
renewal or TCP-grant fields, draft-test action, publication action or new-task
launcher. Connectivity was correctly skipped. The installed reference supports
raw TCP CONNECT when separately granted, but actual durable Codex sidecar
authorization and fresh private connectivity remain provider boundaries.

The Mac explicit container setup passed with its installed tools. The first
container gate found no running daemon; root resumed the existing stopped
`ops-cloud-check` Colima instance without activating it, changing its saved
configuration or rewriting SSH configuration. Using its explicit Docker
context, the unchanged isolated gate then passed all 36 keyboard command cases
plus owner/child cancellation. The default Docker context stayed unchanged and
the helper instance was stopped after the check. This proves the Mac gate,
not the still-required Cursor or Codex container/runtime criteria.

The unchanged private Codex configuration was republished through the supported
Save and publish control. Both Environment published and Published were visible,
with six User-provided names, Only me and VPN Not set. A value-free, user-owned
receipt remains ignored at `state/cloud-tests/codex-ops-republished-20261004.jpg`.
Publication still exposed no bound new-task launcher; the Cloud chat control
made no visible change. The current project tool lists local `ops` but no
ChatGPT `ops` project that could select this managed environment. The user was
asked to launch a fresh published `ops` Cloud task through the Codex app, whose
automation remains explicitly blocked by this harness. Fresh restoration,
vault delivery, durable VPN and private TCP access are still unproved.

Cursor's existing repository-managed environment independently read the new
configuration. Update stale builds was on with threshold exactly zero. Its
new recurring Build `bld-20261004-00000000-0000-4000-8000-000000000000` reported
source `053950b35b48ae1abb37575a6470f927e1589ddf`, the revised shared/container
install script and service-only Docker start. At this checkpoint that fresh
Linux Build is in progress, not a successful runtime/container trial.

That Build subsequently completed successfully at 12:49 Riga time. Its actual
restored agent, runtime vault, effective Docker permissions and container gate
still require a fresh task trial; Build success alone does not prove them.

The existing cached Cursor task also received exact `053950b3` and successfully
completed explicit shared start plus `setup.sh all`. All seven runtime bindings
were present/nonempty. One authenticated server check succeeded; one Pixel
check failed without running its deployment child. The new owner reported
backend Running, selected Pixel present/online in the map and MagicSock,
inactive/not in the engine, zero received/transmitted traffic, then a successful
default discovery ping over DERP with no fixed daemon-log error category.
Peer fields were captured before that ping; discovery ping success does not
prove WireGuard TCP or SSH success. The current SSH stderr was discarded by
the agent, so its concrete class is unavailable and is not labelled as the
older timeout or a proved `nc` defect.

Native persisted node identity is now directly proved across separate wrapper
invocations: the Pixel failure owner's validated `nGHFSrvgyY11CNTRL` matched
the first successful server-command native Self.ID read. The second requested
server-command preflight failed, and its discarded diagnostic is not counted
as another identity or connection observation. State/lock permissions and
transient cleanup passed; pathless finish remotely verified unchanged source.
No production or phone effect occurred. A further fresh-machine authorization
and stable authenticated access remain distinct requirements.

The existing Cursor preflight owner now captures its failed SSH stderr in the
private task directory before cleanup and emits only the exit code and a fixed
error class alongside the selected-peer diagnosis. Regression checks failed
against the prior version for missing metadata and raw error disclosure, then
passed for ten error classes, private file permissions, command blocking,
cleanup, cancellation and unchanged Mac behavior. Independent review found no
issues. These fixture results do not classify the earlier discarded live error;
the next actual cloud probe must provide that evidence.

## Fresh Cursor restoration and native container trial, 2026-10-04

Task `bc-00000000-0000-4000-8000-000000000000` was launched through the successful
Build's Start Agent control, with private ops/main visibly selected. Its native
environment receipt was `00000000-0000-4000-8000-000000000000`, version
`00000000-0000-4000-8000-000000000000`, Build
`bld-20261004-00000000-0000-4000-8000-000000000000` (gitSetup reuse, warm fork).
The Build saved `053950b3`; explicit shared start applied one incoming commit
and received exact `9992089db5c52bc712c3ba9453410aafbf93b83e`. Both all-profile
setup runs passed. All seven runtime bindings were present/nonempty, reported
as booleans only. The affected deployment lifecycle/privacy suite passed.

The provider's service-only Docker start failed with unrecognized_service:
docker.io and its systemd units existed, but neither the systemd runtime nor
the Docker init script existed. The effective Docker group was present; the
socket and daemon were absent. The first container gate failed, explicit
container setup passed, and the same service command failed again. These
original failures remain failures.

The installed native privileged dockerd was then started directly, as supported
by [Docker's daemon instructions](https://docs.docker.com/engine/daemon/start/),
with default socket/config/data, no extra flags and a user-owned 0600 log.
Bounded readiness passed; the default socket was 0660 root:docker, storage
overlayfs, cgroupfs driver and cgroup v2. The unchanged keyboard container gate
pulled the pinned image and passed all 36 cases plus owner/child cancellation.
Only the trial's daemon was stopped; no dockerd or socket remained. This proves
the fresh Cursor container gate, while automatic repository startup still
requires repair and verification. No rootless, remote or alternative daemon,
world-writable socket, security flag or cgroup bypass was used.

The server authenticated once. Pixel failed with ssh_exit 255 and banner_timeout,
without running its command. The selected Pixel was present/online in the map
and MagicSock, inactive/not in the engine, with zero traffic before a successful
discovery DERP ping. A first subsequent server-command child succeeded; the
second failed with the same banner_timeout despite active peer traffic and a
successful direct discovery ping. These pings do not prove TCP/SSH access.

Native state was absent before the first owner, proving fresh-machine OAuth
authorization rather than cloned Build credentials. The Pixel failure owner's
validated native Self.ID, the successful server child and the later failed
server owner's native diagnosis all matched `n2BdmAFVM721CNTRL`: identity
continuity across invocations passed. Two successful child calls were not
achieved, and stable authenticated access remains failed. Native state/lock
permissions, ownership and transient cleanup passed. Pathless finish verified
unchanged shared main; the cloud performed no source changes or production or
phone effects.

The live Tailscale policy was inspected without mutation. Its general rule
allows all users/devices to all destinations, ports and protocols, consistent
with the user's broadened grant. No additional ACL expansion was applied.
Encrypted peer-path versus TCP/banner failure still needs distinct diagnosis;
the supported native userspace connection path is not declared broken merely
because a discovery ping succeeded.

Based on the proved fresh service-manager failure and native daemon success,
the repository startup owner was revised to start the same installed dockerd
directly, clear inherited credential variables, retain its default socket and
configuration, reuse a healthy daemon and fail on an existing unavailable
daemon. Readiness is bounded; the private log remains user-owned. Syntax and
JSON checks pass. The exact saved start command still needs an actual cloud
execution and a fresh provider startup receipt.

The existing failed-preflight diagnostic now runs one bounded native TSMP probe
only after confirmed connection/banner/preflight timeout, to distinguish the
encrypted peer path from host TCP/SSH. It emits fixed fields only and explicitly
labels peer status as sampled before probes. Regression, privacy, cancellation,
timeout, selected-target and full lifecycle checks passed, with independent
review. A successful TSMP response would not authorize deployment or prove
TCP/SSH; the next cloud observation remains required.

## Saved startup and encrypted-path receipt, 2026-10-04

The same actual Cursor task received exact
`f27fa0a002e9caf8a5e0179e5184429ba17ba3bb` after shared start applied one
incoming commit. Shared all-profile setup passed. Its exact saved Docker start
string passed twice, reusing native daemon PID 16355 with no duplicate launch.
The default socket was 0660 root:docker, the user had Docker group access, and
the private log directory/file were user-owned with 0700/0600 modes. The
unchanged keyboard container gate passed all 36 cases plus owner/child
cancellation. Only that trial daemon was stopped; no daemon or socket remained.
This cached exact-command trial supersedes the pending explicit-command check,
while preserving the earlier failed service start and initial container gate.

The affected Linux deployment lifecycle suite passed ten SSH classes, three
TSMP outcomes and 84 assertions. One authenticated server preflight passed.
One Pixel preflight failed with ssh_exit 255 and banner_timeout, without
running its child or retrying. Its selected peer was online/present in the
map and MagicSock, inactive/not in the engine with zero traffic in the sample
taken before probes. Discovery responded through DERP and the one native TSMP
probe also responded. The encrypted peer path therefore responded at diagnosis;
this does not establish TCP/SSH access or production deployment. Native identity
matched the earlier owned invocations; state/lock permissions, ownership and
transient cleanup passed. Pathless finish remotely verified unchanged main.

Replacement Build `bld-20261004-00000000-0000-4000-8000-000000000000` selected
that exact source and the revised install/start strings. Installation exited
zero at 10:18 UTC, snapshot creation and warming completed, and Success/Active
were visible at 13:22 Riga time. A value-free, user-owned receipt is ignored at
`state/cloud-tests/cursor-native-build-success-20261004.jpg`. A new task was
launched from this Build's Start Agent control with private ops/main selected;
its automatic startup verification remains separate from the cached trial.

At 10:19 UTC the existing passive Mac Pixel readiness owner exited zero,
confirming current authenticated management/VPN/listener readiness from the
Mac. This is diagnosis only, not a relay or cloud deployment proof. The
installed IPv4 INPUT chain enters ts-input before PIXEL_SSH_GUARD; its explicit
Pixel guard accepts tailscale0 TCP 2222 before dropping other-interface TCP
2222. A cumulative counter alone does not identify the failed cloud flow.
These observations performed no production installation or Ticket action.

## Automatic Cursor startup receipt, 2026-10-04

New task `bc-00000000-0000-4000-8000-000000000000` restored the replacement
successful Build above in environment `00000000-0000-4000-8000-000000000000`,
version `00000000-0000-4000-8000-000000000000` (reuse / warm fork), and received
exact `f27fa0a002e9caf8a5e0179e5184429ba17ba3bb`. Its actual provider start
receipt was zero with empty stderr and fixed error category none. The saved
native command launched dockerd PID 2578 at 10:24:33 UTC; the socket was
created at 10:24:34. Docker was already ready before any manual startup,
with the correct user group, default socket 0660 root:docker and private
user-owned log directory/file 0700/0600. No manual daemon repair was performed;
the healthy provider daemon remained running.

All seven runtime bindings were present/nonempty as booleans only. Shared
source start received exact main with zero incoming commits; shared all-profile
setup passed in approximately 107 seconds, including the 121-task Android
build. Pathless finish remotely verified unchanged source. Native Tailscale
state was absent before enrollment. This is actual fresh provider startup
proof, distinct from the older cached exact-command trial.

The first unchanged container replay failed after 31.903 seconds during its
owner/child cancellation observation: the process disappeared while its proc
stat entry was being read, which raised ProcessLookupError. There was
no passing cancellation receipt or PASS line. Docker remained healthy and no
test containers remained. This failed check is preserved separately from
the successful startup and earlier successful container trials; its narrow
observer repair and affected replay are still required.

The checking helper now recognizes only FileNotFoundError and ProcessLookupError
as a disappeared process. Permission and unrelated errors still fail. A
controlled Linux open-proc-stat, terminate/reap, then read experiment reproduced
the exact ESRCH error. The unchanged local isolated gate passed all 36 command
cases plus owner/child cancellation after this one-line repair. Its helper VM
was stopped and the default Docker context remained unchanged. Assertions,
deadlines and product behavior are unchanged; cloud replay remains required.

The fresh task then performed one unchanged server owner invocation. Strict
authentication and its metadata-only child passed; native state was absent
before that authorization. The selected native identity was
`ns3dfW48GD21CNTRL`. The task's first Pixel gate, 10:34:17–10:34:30 UTC,
failed with banner_timeout / ssh_exit 255 and no deployment child. Its native
identity matched, while discovery and TSMP responded through the encrypted
peer path. State ownership, 0700/0600 modes and transient cleanup passed.

A bounded passive observation on the phone's existing tailscale0 interface
was armed before the scheduled gate, filtered to that task's validated source
and Pixel TCP 2222. It retained fixed header counts only, no raw packets or
payload output. The 40-second window ended normally at its deadline, with
zero selected TCP packet counts, zero parser failures and zero kernel drops.
Absolute capture timestamps were not retained, so precise full-window overlap
is not asserted and zero counts are not definitive packet-loss localization.
The explicit Pixel guard DROP counter remained at nine packets before/after;
the earlier ts-input acceptance counters include the Mac observer's own
traffic. None of this is authenticated cloud Pixel access or deployment proof.

The fresh task received exact repair checkpoint
`b8a5a3fc5ab1238c576765cb035b50db0d2c3826` after one incoming commit. Its
second explicit all-profile setup passed in 99.975 seconds, with unchanged
pins and a successful 121-task Android build. The affected keyboard container
replay passed in 18.037 seconds: all 36 command cases plus owner/child
cancellation, with no leftover containers. Provider dockerd PID 2578 remained
healthy throughout without any manual start/restart; socket and private-log
permissions remained correct. Pathless finish remotely verified the saved
source. The original f27 gate remains a historical failed observation. This
phase performed no network probes, source edits or production/device actions.

## Native TCP diagnosis checkpoint, 2026-10-04

The failure owner now makes one five-second native LocalAPI TCP dial only
after an SSH banner timeout and a successful TSMP response. It uses the same
owned Tailscale Unix socket and fixed selected destination, never an OS route
fallback. Numeric status 101 records a TCP connection opened after those
probes; it does not prove authentication or identify the original cold-path
failure. Native curl's separate exit is retained because its handling of the
upgraded connection may report an empty reply despite that numeric receipt.
Status 200 is rejected and redirects are not followed. Failed SSH still
blocks the child. Headers, response contents and raw errors are not retained
or printed; no production command or second SSH attempt is added.

The actual installed curl was tested against disposable Unix-socket responses:
101, native failure 502, rejected direct-route 200, redirect 302, malformed
private response, a hung endpoint and cancellation. The test-owned TCP
canary survives daemon cleanup and independently checks that neither direct
fallback nor redirect connected. A hostile .curlrc is ignored at the actual
request. The negative control with a connect timeout and successful TSMP
does not dial. All failed-auth cases retain the block, pins, private state,
locks, credential cleanup and configuration restoration. Before the repair,
the new assertion failed for the missing TCP receipt. The full lifecycle
suite, shell syntax, Python compilation and diff checks passed after repair;
independent final review passed. This is local fixture proof. The affected
Linux replay and one instrumented actual cloud observation remain required.

The actual task then received exact
`f8a7a3dee90a7829c9ce1df6b72484f8d01105e6` with clean source. Its all-profile
refresh passed in 99.885 seconds and the affected Linux lifecycle suite passed
in 36.088 seconds. The one scheduled Pixel identity gate, 10:52:57–10:53:02
UTC, exited zero and authenticated normally. Failure diagnostics, discovery,
TSMP and native TCP receipt therefore did not run; status 101 was not observed.
No second SSH attempt, deployment or device effect occurred. The last validated
native identity for this task remains `ns3dfW48GD21CNTRL`; this passing gate
did not independently print it. Owned daemon/transient cleanup and private
state/lock permissions passed, and provider dockerd PID 2578 stayed healthy.
Pathless finish remotely verified unchanged source. The earlier banner-timeout
observations remain failures; this later login does not prove their cause or
stable access during deployment. The new failure-only native TCP receipt has
actual Linux fixture proof but no live failure-path observation yet.

A fresh existing source-footprint check still reports the same eight failures
and unchanged totals (63,950 lines / 2,571,265 bytes). No limits or baselines
were changed. Cursor's deployment sequence may now proceed through the existing
strict owners, with a further authentication gate on every operation; successful
connection checks alone are not deployment acceptance.

## Cursor deployment preparation stopped at authentication, 2026-10-04

Mac saved the passing gate receipt at
`258e6e31791039c71de698871c3b0633b3a3b451`, then transferred source ownership
to the same Cursor task. Its strict server wrapper for mirror-pull failed at
10:55:23–10:55:36 UTC, before the child ran. SSH reported banner_timeout / 255;
discovery and TSMP responded. The new same-socket post-TSMP native TCP dial
returned status 101 in 179ms, with curl exit 52 / empty_reply. This is actual
native TCP completion at that later phase, not authentication, deployment
approval or proof of the original failure's cause. Native identity matched.

The separately planned mirror-audit wrapper ran before the stop message was
delivered, 10:55:46–10:55:53 UTC, and authenticated successfully. This extra
read-only operation is retained as an actual observation, not hidden or counted
as a repaired pull. It reported no remote changes or conflicts, but three
ignored secret files absent from this cloud checkout compared with its existing
pull manifest. They were not staged, pushed, recreated or treated as intended
deletions. Mirror-pull still needs to succeed before deployment; audit does not
replace it. No tracked source/mirror changed, production restarted or phone
deployment occurred. Cleanup and pathless remote verification passed, and
source ownership returned to Mac.

Root briefly opened the ordinary Ticket page in the existing signed-in Brave
profile. The page connected and visually confirmed an unused open ticket.
No activation or code was submitted; that helper tab was closed. This is
readiness only, not either required post-deployment journey or quiet proof.

The successful phone gate and intermittent server gates justify a controlled
encrypted-path prerequisite experiment. A single bounded TSMP check before
the original SSH attempt is being tested in the same owner, with no retry,
alternate route or weakened authentication. Success must still pass strict
SSH. The later 101 receipt does not establish that this prerequisite fixes
the original cause; target-independent actual observations remain required.

The temporary `OPS_CLOUD_PRE_SSH_TSMP=1` switch is disabled by default and
applies only to Cursor. Its original five-second native probe has a matching
outer bound. Wrong-mode, nonzero and timeout responses block SSH and the
child; a genuine response still requires the unchanged 10/20-second strict
SSH gate. Fixed UTC phase receipts measure ordering. Later failure diagnosis
reuses the private 0600 receipt, without a second encrypted-path probe; missing
or invalid receipt is unavailable, never a reason to retry. The switch must
be removed after actual server/Pixel observations decide adoption or rejection.

The new owner-boundary assertion failed against the baseline for the absent
prerequisite/order. The full local lifecycle suite then passed, including
both targets, strict SSH failure after a successful probe, false/wrong-mode
responses, a real five-second stalled native command and cancellation before
SSH. State/configuration preservation, pins, privacy and cleanup passed. Shell
syntax, Python compilation, diff checks and independent final code/docs review
passed. Normal-command behavior is unchanged. This is local fixture proof;
the controlled actual cloud attempts remain pending.

The actual task then received exact
`f64b44eb3a1b216f18f71e5ec30a7619e20b16b1`, refreshed all dependencies in
96.938 seconds and passed the affected Linux lifecycle suite in 44.292
seconds. Its one server experiment, 11:11:12–11:11:13 UTC, exited one before
SSH. The fixed prerequisite receipt ran from 11:11:12.942351 to
11:11:12.949872 UTC: TSMP was attempted but returned `peer_unavailable`.
Neither SSH nor the planned metadata-only child ran. There was no second
probe, deployment or phone action. Owned cleanup and pathless GitHub
verification passed; provider dockerd PID 2578 remained healthy. Pixel was
held. This immediate prerequisite is not accepted as a repair.

The effective cloud binaries were then checked through public version/help
commands only. Both are the pinned Tailscale 1.102.4. Native `up --timeout`
waits for the local backend to run. The actual `wait --help` says that in
userspace mode it also waits only for that local backend; it offers no
selected-peer or network-map resource. It was therefore not run as a
substitute for peer readiness. No status, connectivity probe, state or
policy change occurred during this capability check. A bounded selected-peer
map observation in the existing temporary experiment is being prepared;
it must still be measured before adoption. The normal deployment path
remains unchanged.

An independent read-only review refreshed the
[official Codex private-network guide](https://learn.chatgpt.com/docs/environments/cloud-environments#private-networking-vpn).
It still documents reusable, ephemeral Tailscale auth keys, without a durable
OAuth/tag or VPN-federation contract. This is a provider documentation gap,
not proof that every underlying SDK lacks OAuth support. Pinned Tailscale
1.102.4 [tsnet AuthKey resolution](https://github.com/tailscale/tailscale/blob/v1.102.4/tsnet/tsnet.go#L999-L1017)
can resolve OAuth credentials when that feature is included and advertised
tags are supplied. Its [resolver](https://github.com/tailscale/tailscale/blob/v1.102.4/feature/oauthkey/oauthkey.go#L26-L114)
rejects OAuth without tags and permits no tag attribute in the credential
suffix. Codex's sidecar build, tag wiring and non-ephemeral behavior remain
unpublished and unproved. No credential was entered into an incompatible
field, and no ephemeral substitute, hidden API or alternative network route
was introduced. The refreshed app thread inventory contained no new task
bound to the published ops environment.

The temporary prerequisite now shares the existing native status parser and
selected-IP lookup. One five-second monotonic budget waits for that peer's
typed `InNetworkMap=true`, including a stalled native status read. A capped
250ms interval only applies while the peer is absent; invalid or failed
reads stop immediately. Online/activity/engine flags are not additional
gates. Failure stops before TSMP, SSH and the child. A ready map permits
exactly one existing five-second TSMP probe and then the unchanged strict
SSH gate. The typed receipt records map outcome, elapsed time and the actual
TSMP start; later diagnostics reuse that start without re-probing. Normal
commands retain their original behavior while the switch is disabled.

The new readiness assertion failed against the previous owner. After the
change, the full local lifecycle suite passed: another peer and a string
`true` cannot admit access; an arriving selected peer can; invalid status,
native failure, absent map, real native hang and cancellation block all later
actions. Both targets, strict-login failure after a successful prerequisite,
private receipt reuse, cleanup, pins, state, configuration and output privacy
passed. Shell syntax, Python compilation, diff and user-access checks passed;
independent final review passed. These are local fixtures only. The next
actual cloud observation is still required, and no causal fix or deployment
pass is inferred from them.

The actual Cursor task received exact
`4fdd2bbc8de77502c0d33a011b86b24dcebad48a` with clean source. All-profile
dependency refresh exited zero in 95.678 seconds, and the affected Linux
lifecycle suite exited zero in 57.400 seconds. Its single server owner ran
11:29:56–11:30:02 UTC and exited zero. Selected-map readiness took 6ms; the
single TSMP probe responded, then original strict SSH passed in about 2.2
seconds. The metadata-only child confirmed the same native identity
`ns3dfW48GD21CNTRL` and source IPv4 `192.0.2.1`. No production or mirror
child ran. Cleanup, private permissions, dockerd PID 2578 and pathless source
verification passed.

The separately scheduled single Pixel owner ran 11:31:17–11:31:22 UTC and
exited zero. Its selected peer needed 1,300ms to appear in the map, after
which the single TSMP probe responded and strict SSH passed in about two
seconds. Failure diagnostics did not run. There was no retry, extra probe,
source write, deployment or device effect. Cleanup and pathless verification
passed with unchanged provider dockerd PID 2578.

A passive native phone observation was ready at epoch 1791113458 and ended
at its 60-second native deadline, epoch 1791113518. It filtered only the
confirmed cloud IPv4 and Pixel SSH port; the entire cloud invocation epochs
1791113477–1791113482 fell within that window. Typed counts were one SYN
and one SYN-ACK, 24/23 acknowledgment packets, 12/10 packets with data and
zero resets, unparsed headers or kernel drops. No payload, packet file or
raw output was retained. Exit 124 records the normal observation deadline;
the observation and its management connection ended. This proves that this
cloud connection reached the phone and authenticated. The Mac observation
may affect phone wake state, so it is not autonomous deployment acceptance
or proof of the earlier failures' cause. Any deployment must run after that
observer has ended. Both targets passed the controlled prerequisite; actual
deployment and validation remain required before final adoption.

## Cursor preserved clean host-mirror reinitialization, 2026-10-04

Cursor retained source ownership on shared `main` at
`a326deac5ea2bba2120a01883f050f2837807f27`. Mac stayed read-only. No force
flag, manifest edit, second mirror owner, config push or production deploy
was used.

The original blocked server pull on that checkpoint ran 11:37:42–11:37:45
UTC through the existing owner with `OPS_CLOUD_PRE_SSH_TSMP=1`. Selected-map
readiness took 11ms; the single TSMP probe responded; strict SSH passed and
printed ready. The child then stopped: three local-change entries, exactly
the ignored satiksme-chat-analyzer secrets listed in the existing manifest
and absent from disk. The owner printed `pull blocked because local mirror
has unpushed changes`. No other local-change or conflict lines were emitted.
Those three paths remain Git-ignored. They were not staged, deleted, or
treated as intended removals. The earlier extra audit after a failed pull
stays a historical observation and was not repeated here.

Local verification before this reinitialization showed only those three
ignored absences, zero staged paths, and zero unrelated tracked or untracked
edits. A fresh recovery directory under ignored `state/cloud-access` is
excluded by Git. The entire existing `infra/example.invalid/host-mirror` tree was
moved intact to `state/cloud-access/host-mirror-20261004T114122Z` (mode
0700; 34 files including the original manifest). That backup was not
modified or deleted. The canonical path was then empty.

The same server owner reinitialized that canonical path with
`OPS_CLOUD_PRE_SSH_TSMP=1` and the normal `mirror-pull` command,
11:45:14–11:45:21 UTC, exit 0. Selected-map readiness took 1,297ms; TSMP
responded; SSH printed ready. The child pulled 36 files. The three
previously absent ignored secrets are present again on disk, remain ignored,
and were not staged. Recovery still has 34 files at mode 0700. Normal
`mirror-audit` on the same owner, 11:45:33–11:45:40 UTC, exit 0, reported
clean: zero local-change, remote-change and conflict lines.

The previously scheduled Pixel owner then ran `mirror-pull`
`--transport ssh --ssh-host 192.0.2.1 --ssh-port 2222` with
`OPS_CLOUD_PRE_SSH_TSMP=1`, 11:46:03–11:46:14 UTC, exit 0. Selected-map
readiness took 1,292ms; TSMP responded; SSH printed ready. The child pulled
35 files into the ignored Pixel mirror. Pixel `mirror-audit` with the same
flags, 11:46:22–11:46:27 UTC, exited 255 after that owner preflight printed
ready. The child emitted no audit result. The sequence stopped there. There
was no retry, extra probe, force path or second owner.

Raw owner output stays in private 0600 captures. Workspace-owned nonsecret
files remain readable by the regular user; secrets stay 0600. Recovery and
the ignored Pixel tree were not added to Git. The only intended tracked
mirror difference is the refreshed server host-mirror manifest, plus this
receipt. Provider dockerd PID 2578 remained healthy.

This checkpoint stopped before production deployment. Cursor subsequently
returned source ownership to Mac, which received the exact saved commit with
the normal start helper. The failed Pixel audit remains a failed audit; no
production deployment, config push, Compose restart or phone installation
occurred.

## Pixel mirror collection and failure diagnosis, 2026-10-04

The failed audit's first child SSH returned immediately with shell status
255 and no diagnostic text. Later download and native mirror-audit stages
were not reached. That number alone does not establish a network or
authentication failure, nor prove that the remote command had no effect.

Read-only inspection found that Python's negative child return code is
forwarded unchanged through `SystemExit`. A child killed by signal 1 can
therefore also become shell status 255. This is a loss of failure information;
there is no evidence yet that this signal caused the observed audit failure.
The next receipt must distinguish native exit 255 from a killed child,
without emitting private arguments, commands or raw diagnostic data.

Inspection also found that the old mirror collector stored a private config
snapshot in a remote archive with mode 0644, before downloading and removing
it in separate SSH calls. The earlier 0600 permission receipts describe local
captures and mirrors; they do not prove that remote snapshot was private.
The revised collector streams native tar output through
one existing root transport into a local 0600 temporary file, with no remote
archive. Both key-based SSH and ADB use their existing transport owner. The
legacy password/Expect mirror path fails before remote contact because its
text terminal cannot preserve archive bytes; production uses key-based SSH.

The disposable regression failed against the old collector because a private
remote archive existed. All eleven final cases passed through the normal CLI
with native tar: binary bytes, private staging, runtime exclusions, empty and
missing configuration, truncated failure, cancellation cleanup, unrelated
file preservation and password-path rejection. The native signal regression
also failed before its fix and passed after it, preserving binary stdout and
distinguishing a signalled child from a normal exit 255. Existing transport
and host-mirror secret-policy checks, syntax checks, scoped diff checks and
independent reviews passed. The cloud `pixel-access` recipe includes the new
mirror fixture. Modified workspace files remain user-owned and readable.

Native local mirror permission restoration also passed after receiving the
Git checkpoint. The server manifest is private again (0600); no contents or
ownership changed. Actual Android transfer, cloud audit and any legacy
remote archive permissions still need live verification. Deployment remains
stopped pending a fresh successful cloud mirror audit.

## Cursor private-permission observation, 2026-10-04

Cursor received exact clean source
`227adf78f69033e52c00d83e5c066ad8632ea0a6`. Cached `setup.sh all`, all eleven
native-tar mirror fixtures, the transport suite including the native signal
distinction, and scoped syntax checks passed in Linux.

One existing cloud Pixel owner ran at 12:08:30–12:08:38 UTC with the explicit
pre-SSH TSMP prerequisite, wrapper and child exit 0. Map readiness took
1,296ms. TSMP started at 12:08:32.720899Z; strict SSH ran from
12:08:33.905135Z to 12:08:35.935756Z and printed ready. The child then used
exactly one existing root-shell call to inspect only regular, non-symlink
legacy mirror snapshot/list files and restrict any matches to 0600 while
preserving their data. Matched count was 0 and hardened count was 0. Thus no
matching leftover files were found at this observation; it does not establish
what happened during the earlier failed audit. No signal receipt or typed
error occurred. No filename or contents entered the report.

Task-owned transient leftovers were zero, private state remained 0700/0600,
the original provider dockerd PID 2578 remained healthy, and pathless finish
verified the same source on GitHub. Recovery and both mirrors were preserved.
Mac retained source ownership. No deployment, runtime restart, config push,
APK installation or physical Ticket action ran. The earlier audit remains a
failed and unexplained observation.

## Cursor native Pixel mirror audit, 2026-10-04

The same Cursor task performed one read-only `mirror-audit` through the revised
collector at 12:10:38–12:10:47 UTC, wrapper and child exit 0, on exact source
`227adf78f69033e52c00d83e5c066ad8632ea0a6`. Strict preflight printed ready.
Native Android tar bytes arrived through the existing key-based root transport;
the native mirror audit ran and reported zero local changes, remote changes
and conflicts. No process-signal receipt or typed error occurred.

Task-owned transient leftovers were zero, private state remained 0700/0600,
provider dockerd PID 2578 stayed healthy, and pathless finish verified the
unchanged source on GitHub. Recovery and both mirrors remained intact. There
was no retry, extra probe, config write, deployment, APK or physical action.
Mac retained source ownership. This later pass does not diagnose or replace
the earlier immediate audit 255.

## Cursor scoped Ticket server production, 2026-10-04

Mac froze clean remote-verified source
`27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1` and handed sole tracked-source
ownership to this Cursor task. That prepared source is recorded separately
from the later release identifier. Shared start received that exact clean
revision. Combined dependency setup exited 0. Previous failed aggregates and
footprint limits were left unchanged. Required active component and native
Linux packaging checks were not rerun; the 227adf transport/mirror fixtures
were not rerun.

One server owner `mirror-audit` ran 12:17:33–12:17:40 UTC, exit 0, map ready
in 1,299ms, TSMP responded, SSH ready. The child reported clean:
local/remote/conflict `0/0/0`. No force, dirty override, bootstrap, unscoped
deploy or alternate identity was used.

The approved production command then ran 12:18:02–12:21:55 UTC, exit 0:
`ticket_remote` only, validation profile `fast`, host `example.invalid`. Map
ready in 9ms; TSMP responded; SSH ready. The owner receipt named actual
release `20261004T121807Z`. Tiny-VLESS was not selected. Automatic rollback
was not invoked. Source stayed clean at `27d9e6`.

One independent owner `validate` of that same release, profile `standard`,
ran 12:22:11–12:23:43 UTC, exit 0. Targeted Ticket health, retired-HDR
absence, public HTTPS redirect, safety headers, auth and stale-viewer checks
passed. One public HTTPS `/api/v1/livez` identity check at 12:23:58–12:23:59
UTC returned status 200. Allowlisted headers: `x-release-id`
`20261004T121807Z`, `x-release-commit`
`27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1`, `x-release-dirty` `clean`,
`x-release-build-time` `2026-10-04T12:19:59Z`, `x-release-source-sha256`
`618e8ec5af5ae06dfa190c4a41371f329c4920feec9f6be4aaf744c2e78e3cb4`. Body,
cookies and account data were not read.

Normal `mirror-pull` then `mirror-audit` aligned the local server mirror
(12:24:10–12:24:56 and 12:25:03–12:25:11 UTC, both exit 0). Pull copied 36
files. Post-align audit was clean (`0/0/0`). Tracked filenames that changed
were only the server host-mirror manifest and `etc/example.invalid/current/release.env`.
Three ignored satiksme-chat-analyzer secrets remained untracked and were not
staged. Recovery and the Pixel mirror were preserved.

HOLD before any Pixel install, phone health, recovery copy, Ticket
activation/code, browser account work or new grants. Provider dockerd PID
2578 remained the original process. Task-owned runtime leftovers were zero;
private state stayed 0700/0600. Source ownership returns to Mac with this
receipt. The earlier Pixel audit 255 remains a failed observation.

## Cursor bounded Pixel pre-mutation stage, 2026-10-04

Mac received exact `c015a97120c4267c540ff694579d0ed02a5e6ab8` and handed sole
tracked-source ownership to this Cursor task for the bounded Pixel stage.
Mac remained frozen on that clean revision. Shared start received the same
exact clean source. Combined dependency setup exited 0. No server redeploy
ran.

Source, server release, and installed artifact are recorded separately:

- Checkout source: `c015a97120c4267c540ff694579d0ed02a5e6ab8`.
- App-code identity: `27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1`. The
  `27d9e6..c015` tracked diff has no paths under `pixel/android`,
  `pixel/runtime`, or `workloads/ticket-remote`. This stage did not rewrite
  provenance and did not invoke later print-defaults.
- Server release: `20261004T121807Z`, unchanged from the earlier production
  receipt.
- Installed artifact: the previously installed orchestrator package. No
  cloud-built APK was installed.

One Pixel owner saved the currently installed package through the existing
cloud/root transport at 12:34:20–12:35:32 UTC, wrapper and child exit 0.
Map ready in 1,297ms. TSMP responded. Strict SSH printed ready. The child
used `pm path` plus the existing pull owner, rejected empty or unsafe paths,
and required a complete copy. Recovery sits in a new ignored directory under
`state/cloud-access`, outside the Pixel cleanup subtree, directory 0700 and
file 0600, owned by the workspace user. The earlier host-mirror recovery
directory was left untouched.

Previous APK verification, hashes and booleans only:

- APK present: true
- Copy complete: true
- Path accepted: true
- Saved APK SHA-256:
  `337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`
- Saved hash equals native remote APK hash: true
- Public signing certificate SHA-256:
  `a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9`
- Certificate matches installed identity: true

That recovery copy is preserved. No app data, keys or credentials were
copied or reported.

One later Pixel owner performed a single phone-local health observation at
12:35:40–12:35:49 UTC through existing root-shell use of native
`/data/local/pixel-stack/bin/curl` to the loopback health URL with a
5-second timeout. Wrapper preflight printed ready. The native curl process
failed to start because a required shared library was missing. No HTTP body
was received. Allowlisted health fields were therefore not observed.
Observation ok: false. Installer permitted: false. This remains a partial
observation attempt, not an action-drain proof.

Last proven stage: pre-mutation APK recovery passed; health observation
failed before a health document existed. The `ticket_screen` standard
redeploy, APK install, Ticket asset mutation, activation/code and forced
cleanup were not started. Installation did not occur. No retry, alternate
HTTP client, rollback, new monitor, token grant, database publish or
maintenance mutation ran.

HOLD after this stage. Provider dockerd PID 2578 remained the original
process. Task-owned transient leftovers were zero. Private native captures
stayed 0700/0600. Recovery and both mirrors remain intact. Codex
deployment, live bounded Ticket journeys, natural quiet and the inherited
footprint failures remain unpassed. The earlier Pixel audit 255 remains a
failed and unexplained observation. Source ownership returns to Mac with
this receipt.

## Mac receipt and retained gaps, 2026-10-04

Mac received exact Cursor server checkpoint
`c015a97120c4267c540ff694579d0ed02a5e6ab8` through the shared start owner.
The tracked application diff from prepared `27d9e6` is empty for
`pixel/android`, `pixel/runtime`, and `workloads/ticket-remote`. Combined
Mac dependency setup passed, including Android build and existing tests:
121 tasks, 24 executed and 97 current, in 1 minute 31 seconds. No source,
private configuration, deployment or phone operation was performed by setup.

After Cursor explicitly returned source ownership on its failed health gate,
Mac received exact sanitized checkpoint
`7aff1ecbd00e7808d6205ca01d1eabe925de55db`. Cached Mac `pixel-access` setup
passed, including the same 121 Android tasks, in 1 minute 31 seconds. The
unrelated local `error.log` remains untracked and untouched.

The existing source-footprint owner was run once on `c015a971`. Its exit 1
retains all eight older failures and unchanged measured totals: ops 37,636
lines, Pixel 26,314 lines, combined 63,950 lines and 2,571,265 bytes. The
combined line limit remains 37,622; its original 53,747-line baseline was
verified. No frozen comparison, baseline, cap or measurement map changed.
Recent workflow and transport changes are outside that existing fixed map;
this does not make the reduction contract pass.

The signed-in web Work project picker was also inspected through the existing
Brave profile. Its exact `ops` search returned no projects. This picker cannot
select the published native Codex environment. No replacement project, task,
grant or network transport was created. The helper-owned tab was closed.
Native Codex app control remains refused by the app-control harness, and the
offered task tool does not select this managed environment. Fresh Codex vault
delivery and durable VPN/TCP access still require an actual published-runtime
receipt; neither Codex production deployment is counted as passed.

## Temporary health forwarding repair, 2026-10-04

The detailed pre-install read can use the existing authenticated Pixel SSH
forward and the cloud's HTTP client. Source review found two concrete issues
in that existing start owner: native SSH could report success despite a local
port collision, and inherited gateway settings could widen its listener. The
owner now requires forwarding success and explicitly binds to 127.0.0.1 with
gateway forwarding disabled. Phone binaries, runtime dependencies and retired
root filesystems were not changed.

One standalone manual fixture uses installed native OpenSSH, an unprivileged
disposable loopback SSH server, synthetic keys, strict host pins and native
listener inspection. The `4de6db73` baseline failed both intended regressions:
occupied-port success and a wildcard listener. The repaired owner passed exact
forwarded bytes, occupied-port rejection, explicit loopback isolation, unrelated
listener preservation and owned socket/listener cleanup. An independent Mac
rerun also passed. The older redundant fake-forward call assertion was removed;
the existing transport suite still passes. No SSH-server setup dependency was
added. This is actual Mac proof, not a claimed native Linux fixture pass.

The shared runbook retains the private cloud-owner directory and existing
bounded control-socket cleanup. A subsequent cloud read must prove its own
response and cleanup before installation is permitted. The earlier failed
phone curl observation remains a failure; no phone deployment has yet run.

## Cursor bounded Pixel forward-health stage, 2026-10-04

Mac froze clean remote-verified source
`446ee4db29adea3b3276cb11b2e261a14193102c` and handed sole tracked-source
ownership to this Cursor task. Shared start received that exact clean
revision. Combined dependency setup exited 0. No server redeploy ran. The
`27d9e6..446ee4` tracked diff has no paths under `pixel/android`,
`pixel/runtime`, or `workloads/ticket-remote`. Provenance was not rewritten
and later print-defaults were not invoked.

Affected local checks: `bash -n` on `pixel/tools/transport.sh` and
`pixel/tools/test_transport.sh` exited 0. `bash pixel/tools/test_transport.sh`
passed. Native `sshd` was not installed; `lsof` was present. The standalone
`python3 pixel/tools/test_forward_native.py` was not run and no package was
installed. That unavailable path is not a Linux pass. Mac's independent
native proof remains the existing pass. Unrelated aggregates, caps and
history maps were not rerun or changed.

Source, server release, and installed artifact are recorded separately:

- Checkout source: `446ee4db29adea3b3276cb11b2e261a14193102c`.
- App-code identity: `27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1`.
- Server release: `20261004T121807Z`, unchanged.
- Installed artifact: the previously installed orchestrator package. No
  cloud-built APK was installed.

The earlier ignored recovery copy under `state/cloud-access` remains present,
complete, outside the Pixel cleanup subtree, directory 0700 and file 0600,
owned by the workspace user. No replacement backup was made. Saved APK
SHA-256:
`337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`.
Public signing certificate SHA-256:
`a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9`.
Saved hash matches expected: true. Saved certificate matches expected: true.

One Pixel owner then hashed the current `pm path` artifact through the
existing remote-hash owner at 12:55:36–12:55:48 UTC, wrapper and child
exit 0. Map ready in 9ms. TSMP responded. SSH ready. Current APK present:
true. Path accepted: true. Current native SHA-256:
`337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`.
Current hash equals saved hash: true. Artifact changed: false. No package
path, app data or keys were reported.

One Pixel owner then performed the required cloud forward health read at
12:57:08–12:57:16 UTC. Map ready in 11ms. TSMP responded. SSH ready.
Owner/child exit 2. Local port 19388 was unused on IPv4 and IPv6 loopback
before the listener. Existing `pixel_transport_forward_start 19388 9388
127.0.0.1` exited 0. The known private control master check exited 0. One
cloud curl to the forwarded loopback health URL exited 0. Phone curl was
not used. Reduced allowlisted fields only:

- observation ok: true
- installer permitted: false
- sessionState: `client_disconnected`
- clients: 0
- streamActive: false
- hardwareH264.active: false
- actionPanelDarkLease.active: false
- controlCodeRequest.status: `succeeded`
- viviReauth.status: `idle`
- recovery.streamStage: `idle`
- recovery.lastWatchdogAction: `none`
- recovery.lastStreamRecoveryResult: `none`

Invalid or ambiguous session and a non-idle control-code status are a HOLD.
This is a partial observation, not an action-drain proof. The known forward
socket was left for the existing outer cloud-owner bounded cleanup. After
that owner exited, the exact recorded socket was absent and IPv4/IPv6 port
19388 listeners were absent. Cleanup ok: true. Cleanup unknown: false.

An earlier owner in this same stage at 12:56:42–12:56:49 UTC never issued
HTTP: its control-master check exited 255 after a destination-less `ssh -O
check` usage failure. Forward start had exited 0. That owner also left the
socket to the existing cleanup; after exit the exact socket and port 19388
listeners were absent. No second HTTP client or repeated HTTP read was used
after the completed observation.

Last proven stage: recovery and current-hash gates passed; one forwarded
health document was reduced; installer was not permitted. The
`ticket_screen` standard redeploy, APK install, Ticket asset mutation,
activation/code and forced cleanup were not started. Installation did not
occur. No retry, rollback, new monitor, token grant, database publish,
ViVi/action/physical input or maintenance mutation ran. The earlier phone
curl failure remains a failure.

HOLD after this stage. Provider dockerd PID 2578 remained the original
process. Task-owned transient leftovers were zero. Private captures stayed
0700/0600. Recovery and both mirrors remain intact. Codex deployment, live
bounded Ticket journeys, natural quiet and the inherited footprint failures
remain unpassed. The earlier Pixel audit 255 remains a failed and
unexplained observation. Source ownership returns to Mac with this receipt.

## Mac receipt and pre-install state review, 2026-10-04

Mac received Cursor's exact returned checkpoint
`f59b8cf3f6f6570ebf680ea8061e0d3ee993e5a4` through the shared start helper.
The required `pixel-access` dependency refresh passed on Mac; its existing
Android build/check preparation completed in 1m 28s with 121 tasks (24
executed, 97 current). No private configuration or phone operation ran.
The forwarded health request and its cleanup passed; the temporary checker
held installation because of its own state allowlist. Source review found
that the canonical idle monitor explicitly accepts `client_disconnected`
alongside `idle` and `stopped`. The disconnect owner stops and joins capture,
releases screen/secure-capture ownership, and changes to `needs_attention`
if secure-capture release is unproved. A remembered control-code status of
`succeeded` is terminal; `queued` and `running` are active. Requiring those
terminal observations to say `idle` was an unnecessary gate. No product
state, timer, effect journal or phone cleanup was changed to obtain this
finding. A fresh bounded observation is still required before installation.

A read-only follow-up in the existing Codex trial returned current spec and
observed versions `55/55`, but still selected runtime version
`cecfgver_6ac0c73fe0fc819c8e8e5fae7f1eb6a1`, rather than the later published
`cecfgver_6ac113b264b8819cba906f3b901d90d9`. That old runtime reports VPN
disabled, no TCP grants to either target, and all six runtime bindings absent.
It offers read-only environment status and a wait for its already-selected
environment; no fresh published-runtime launcher is offered there. This is
not a failure of the later published vault storage, nor proof of fresh
credential delivery. A visible New chat entry from the published environment
again opened the ordinary Work composer without a managed-environment
selector. No task, grant, credential or provider setting was changed by that
probe, and its helper tab was closed. Codex's fresh delivery, durable network
access and both production deployments remain unverified.

## Cursor bounded Pixel preinstall stage, 2026-10-04

Mac froze clean remote-verified source
`b1567f75a32726bfd6e164951e1ec636d0ec8d84` and handed sole tracked-source
ownership to this Cursor task. Shared start received that exact clean
revision. Combined dependency setup exited 0. No server redeploy ran. The
`27d9e6..b1567f75` tracked diff has no paths under `pixel/android`,
`pixel/runtime`, or `workloads/ticket-remote`. Tracked application and tool
source was not modified. The ignored one-time reduced checker was corrected
to accept settled `idle`/`stopped`/`client_disconnected`, integer-zero
clients, inactive capture/lease flags, and control-code `idle`/`succeeded`.
`queued`/`running` remain active. Existing recovery-error checks were kept.
If `ticketState` is present it must equal `sessionState`. Product code,
timers, journals and the source-owned monitor were not changed.

Source, server release, and installed artifact are recorded separately:

- Checkout source: `b1567f75a32726bfd6e164951e1ec636d0ec8d84`.
- App-code identity: `27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1`.
- Server release: `20261004T121807Z`, unchanged.
- Installed artifact: the previously installed orchestrator package. No
  cloud-built APK was installed.

The earlier ignored recovery copy remains present, complete, outside the
Pixel cleanup subtree, directory 0700 and file 0600. Saved APK SHA-256:
`337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`.
Public signing certificate SHA-256:
`a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9`.
Saved hash matches expected: true. Saved certificate matches expected: true.

One Pixel owner hashed the current installed package through the existing
remote-hash owner at 13:07:27–13:07:39 UTC, wrapper and child exit 0. Map
ready in 1,295ms. TSMP responded. SSH ready. Current APK present: true.
Path accepted: true. Current native SHA-256:
`337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`.
Current hash equals saved hash: true. Artifact changed: false.

The required fresh forwarded health owner ran at 13:07:49–13:07:57 UTC,
wrapper exit 1. Map ready in 7ms. TSMP error: `timeout`. TSMP responded:
false. The wrapper printed that the readiness experiment failed and that
SSH and deployment were not run. No local forward was started. No cloud
HTTP request ran. Phone curl was not used. Reduced health fields were
therefore not observed. Observation ok: false. Installer permitted: false.
HOLD reason: `preinstall_tsmp_timeout`. After that owner exited, the
recorded socket path was absent and IPv4/IPv6 port 19388 listeners were
absent. Cleanup ok: true. This failed command was not retried.

Last proven stage: recovery and current-hash gates passed; the fresh
preinstall health owner failed before SSH. The `ticket_screen` standard
update, APK install, Ticket asset mutation, activation/code and forced
cleanup were not started. Installation did not occur. No installer retry,
rollback, new monitor, token grant, database publish or physical input
ran. The earlier phone-curl failure, the earlier strict-checker HOLD, and
Pixel audit 255 remain failed observations.

HOLD after this stage. Provider dockerd PID 2578 remained the original
process. Task-owned transient leftovers were zero. Private captures stayed
0700/0600. Recovery and both mirrors remain intact. Codex still needs a
fresh published runtime and durable network proof and is not counted
passed. Live bounded Ticket journeys, natural quiet and the inherited
footprint failures remain unpassed. Source ownership returns to Mac with
this receipt.

## Cursor default-route Pixel owner, 2026-10-04

Mac received and remotely verified
`3fe917bc1e4e16eb4603df526b65392dc6b07f37` and handed sole tracked-source
ownership to this Cursor task. Shared start received that exact clean
revision. Combined dependency setup exited 0. No server redeploy ran.
Tracked application and tool source was not modified. The withdrawn TSMP
experiment was not set. The earlier TSMP-timeout invocation was not
resumed.

One ignored private child was prepared to reuse existing build, recovery,
hash, forward-health and `--skip-build` redeploy owners inside a single
outer Pixel owner. That child was never executed.

The one default-route owner ran at 13:14:11–13:14:25 UTC, wrapper exit 1.
Authenticated Pixel preflight failed; the deployment command was not run.
The owner's existing typed diagnostic reported `ssh_error=banner_timeout`
and `ssh_exit=255`. TCP dial status 101 / `empty_reply` does not override
that failed SSH. No retry was performed.

Source, server release, and installed artifact remain separate:

- Checkout source: `3fe917bc1e4e16eb4603df526b65392dc6b07f37`.
- App-code identity: `27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1`.
- Server release: `20261004T121807Z`, unchanged.
- Installed artifact: unchanged. No cloud-built APK was produced or
  installed in this owner.

Last proven stage: authenticated SSH preflight failed. Build, recovery
re-hash, forwarded health, installer and postinstall validation did not
start. Installation occurred: false. After the owner exited, no owned
forward socket or IPv4/IPv6 port 19388 listener remained. Cleanup ok:
true. The previous recovery copy remains present and private. Provider
dockerd PID 2578 remained the original process.

HOLD after this stage. The earlier TSMP timeout, phone-curl failure,
strict-checker HOLD and Pixel audit 255 remain failed observations. Codex
fresh published runtime, durable network proof and both production
deployments remain unproved. Live bounded Ticket journeys, natural quiet
and the inherited footprint failures remain unpassed. Source ownership
returns to Mac with this receipt.

## Narrow SSH diagnosis, 2026-10-04

Mac received `d39a351d94bf188942a4b031eec4a87d02d326da`, refreshed the
automation dependencies successfully, and retained sole source ownership.
Cursor read its existing private capture without another probe or edit.
That failed invocation sampled the phone online and mapped before its
diagnostic probes, with no engine entry or received/sent bytes. SSH timed
out before its banner. Later TSMP responded and native TCP returned 101 in
199ms. Those later connections do not establish why the earlier SSH failed.
The removed inner logs were unavailable for subsequent inspection; the
original parser reported no fixed daemon-error categories while they existed.

One canonical Mac Pixel `check` then authenticated successfully, exit 0,
in about 0.7 seconds. This was counterpart diagnosis only, not a cloud pass,
deployment or phone action. Tailscale's device page reported connected with
expiry disabled, but could not retrieve live device status. No policy changed.

An ignored local native fixture preserved complete coalesced and delayed
HTTP-upgrade bytes and authenticated loopback SSH with native Tailscale
1.96.4. Its no-banner case observed the proxy marker but no remote-protocol
marker. The installed Mac 1.102.4 app was sandbox-denied before contacting
the fixture; no setting or sandbox bypass was attempted. This is not pinned
cloud proof. The pinned 1.102.4 client and Go HTTP transport source retain
buffered upgrade bytes; no coalesced-banner loss or cloud failure cause was
proved. Temporary fixtures, processes and sockets were cleaned.

The existing Cursor preflight now captures only private native diagnostics
and emits fixed stage observations. The unsuccessful pre-SSH experiment was
removed. The intended prebuilt installer command was corrected before any
installer ran: high-level `redeploy.sh --skip-build` suppresses installation.
The original default-route child never executed, so this correction has no
device effect. Production acceptance remains unfinished.

Mac's complete existing deployment-runtime test passed, including 23 SSH
failure cases, private-log redaction and modes, missing/unreadable-log
distinction, strict identity checks, cancellation and cleanup. The same
updated matrix rejected the previous helper for missing stage diagnostics.
Native OpenSSH parsed delegated configuration at normal verbosity; Mac
preflight did not enable the Cursor diagnostic mode. A native loopback
fixture proved SSH exit-status lines use CRLF; the existing identity-failure
case now checks that format too. Shell syntax, embedded Python syntax,
independent review and whitespace checks passed. These are local helper
checks, not a new production or cloud deployment pass.

## Cursor single Pixel installation and return to Mac, 2026-10-04

Cursor's bounded Pixel owner used exact clean source
`6d69919cde8882373fa8a31bc076b108d30e4599` at
13:39:41–13:45:47 UTC. Its original native `nc` / strict SSH preflight
passed, and the child built and installed the APK exactly once using the
existing installer with the standard profile. Installer exit: 0. The outer
wrapper exited 1 because its later UID checker consumed receipt labels;
that wrapper failure remains recorded separately from the successful effect.
Independent standard `validate-only` exit: 0. The separately observed
installed APK hash matches the cloud-built artifact.

Source, server release and installed artifact remain separate:

- Checkout source: `6d69919cde8882373fa8a31bc076b108d30e4599`.
- App-code identity: `27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1`.
  The tracked `27d9e6..6d69919c` diff is empty under `pixel/android`,
  `pixel/runtime` and `workloads/ticket-remote`.
- Server release: `20261004T121807Z`, unchanged; no server redeploy ran.
- Installed APK SHA-256:
  `f55a88b06886680ffbb9d0a5676ff76f8c641f9143b137b610677a400e836ba8`.
- Public signing certificate SHA-256:
  `a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9`.
  This matches the retained installed signing identity.
- Application version: `0.1.0`, version code `1`.

The owned cloud forward on port 19388 was healthy before installation and
was cleaned after the owner exited. The original provider dockerd process,
PID 2578, was preserved. The earlier recovery APK remains unchanged at
SHA-256 `337a09f38b66c9ab35f328afcdbb4a252ece8a29846be9d9420dc3e7d5208cad`.
No additional installation, rollback, activation/code journey or new
physical input was performed.

The app-data directory was present after installation. The ignored checker
did not prove UID continuity: its `pre_uid_ok` / `post_uid_ok` labels were
printed to standard output and consumed by the value read, so no true
pre-install numerical UID was retained. The checker was corrected, but the
installation was not repeated. The numerical before/after UID comparison
remains an explicit evidence gap; a present directory alone does not close it.

A separate read-only completion owner ran at 13:50:56–13:51:09 UTC and
failed with wrapper exit 1 before its child ran. Original strict SSH exit:
255, `ssh_error=banner_timeout`. The private native diagnostic observed
`ssh_config_applied=true`, `ssh_proxy_attempted=true` and
`ssh_remote_banner_received=false`. Later TSMP responded, then native TCP
returned HTTP 101 / `empty_reply` (client exit 52) in 208ms. Those later connections neither
explain nor turn the original failed SSH gate into a success. No deployment
command or physical effect ran in that owner, and no failure cause was proved.

The [documented Cursor userspace route](https://cursor.com/docs/cloud-agent/setup#running-tailscale)
offers native SOCKS5 and HTTP listeners. Pinned Tailscale 1.102.4 wires SOCKS5
to the [same `UserDial`](https://github.com/tailscale/tailscale/blob/v1.102.4/cmd/tailscaled/proxy.go#L87-L110)
and [netstack TCP owner](https://github.com/tailscale/tailscale/blob/v1.102.4/cmd/tailscaled/netstack.go#L44-L66)
used by LocalAPI / `nc`; its [relay also closes after the first copying direction finishes](https://github.com/tailscale/tailscale/blob/v1.102.4/net/socks5/socks5.go#L208-L260).
Different local framing does not establish a different network path or a fix
for the observed failure. No route, timeout, grant or credential was changed.

Pathless finish remotely verified exact `6d69919c`, and source ownership
returned to Mac. Mac's combined `setup.sh all` passed again on 2026-10-04.
At that handover, the separate passive read stage was pending. Signed-in
bounded Ticket activation/code journeys and normal cleanup/natural quiet
had not started; the later Mac receipt records their subsequent results.
Codex's fresh published runtime, durable private access and both deployments
remain unproved; the eight inherited footprint failures remain failures.

## Mac installed-state and bounded Ticket acceptance, 2026-10-04

Mac received and verified exact shared `6d69919c`. Combined dependency setup
passed again. Two passive checks did not complete: the metadata SSH stage
timed out at 14:00:25–14:00:50 UTC, and a later ADB stage timed out while
copying the APK at 14:04:36–14:05:07 UTC. Their temporary connections and
files were removed; existing ADB bindings were preserved. Neither stage
installed, restarted or acted on the phone. The SSH timeout alone does not
identify its failed protocol phase. An incorrect task-only `ControlPersist=0`
override left a native master, which was terminated and checked absent;
the production transport was not changed.

The narrowed, metadata-only ADB stage passed at 14:07:10–14:07:13 UTC:

- Installed SHA-256 equals the cloud-built
  `f55a88b06886680ffbb9d0a5676ff76f8c641f9143b137b610677a400e836ba8`;
  version is `0.1.0` / `1`. Matching bytes bind the installed artifact to the
  cloud-verified public signing certificate; Mac did not copy the APK or
  independently reread its certificate.
- The current numerical package UID is valid and matches the existing
  app-data directory's owner. All three app-owned action/activation/visual
  journal or checkpoint files are present, nonempty and owned by that UID.
  Two checkpoint modification times predate the installation invocation;
  the action journal's does not. No file contents were read or transferred.
  These current observations do not recover the missing pre-install UID.
- Health responded with the expected app/server and capture availability.
  There was one capture/encoder process, zero stale captures, no dark-panel
  lease and idle code/reauth/recovery state. The session was `starting`, with
  active capture and zero clients; this was not a quiet-state pass.
- Dropbear and Tailscale processes were present and TCP 2222 was listening.
  This does not establish a working SSH handshake. The task-owned health
  forward was removed and original ADB bindings preserved.

The existing signed-in Brave profile then reached `LIVE_FRESH`, with Arrow
mounted and the deployed `20261004T121807Z` app assets. Before action,
independent native SQL proved fresh `unactivated_detail`, ready true and
busy false. No active action, code or reauthentication command was found.
No account switch or sign-in was needed.

A native registration keypress at 14:10:35 UTC scrolled the page into its
details view and did not submit. At 14:12:26 UTC, independent SQL found zero
new action rows, queued intents and activation-history rows; the unchanged
unused-ticket readiness remained fresh. With that conclusive no-effect
proof, the visible registration button was clicked once at 14:12:50 UTC.
At 14:13:01 UTC, exactly one new command and its matching history row proved:
`register_current`, `succeeded`, `activation_proven`, `activated_current`;
history `menu_activate`, admitted, succeeded, completed, occurrence count 1.
The page returned to a fresh live picture with registration disabled and
the code control enabled. No activation effect was replayed.

One eight-digit inspection-code request was submitted at 14:13:59 UTC.
At 14:14:30 UTC, its uniquely discovered exact request row proved success,
capture acknowledgement, capture not required, cleanup not pending, positive
result frame markers, exact captured/result epoch and sequence equality, and
the matching optional marker revision. At 14:14:43 UTC the page reported
`exact_result_presented`. The result was explicitly dismissed once at
14:15:04 UTC. By 14:15:49 UTC the frozen result was absent, code stage idle,
fresh live video restored and the code control enabled. The helper page
reported no browser warnings or errors and was closed at 14:17:02 UTC.
Private ticket/code values, IDs and phone pictures are excluded from this
report. An incorrectly cropped task screenshot was removed rather than
retained as evidence.

At 14:18:06 UTC, independent saved relay state confirmed zero video clients
and one legitimate retained page-opening warmth lease expiring at
14:39:34.827782 UTC. Desired activity remained true under that lease. The
existing 30-minute warmth, 60-second server release and device cleanup
timers are unchanged. Final quiet remains pending; no cold stop, lifecycle
action, forced cleanup or timer change was used.

A separate passive reliability observation at 14:21:08–14:21:10 UTC found
one root-owned Dropbear listener on wildcard TCP 2222, one root-owned
Tailscale process with its Unix socket, and a successful existing VPN health
check. Established Dropbear connections: zero. Native metadata did not
provide a reliable unauthenticated-connection count, so that value is unknown.
Native `ssh -G` with the existing Mac transport arguments resolved the
canonical Pixel host/port/user, with strict pins, batch mode and identity-only
authentication; there was no proxy or host-key-alias redirection. No SSH
connection was attempted in this observation. Existing ADB bindings were
preserved and temporary files removed. These current facts rule out service
absence, a loopback-only listener and observed Mac configuration redirection;
they do not explain historical banner failures or establish a working cloud
handshake. No access configuration was changed.

The public `/api/v1/livez` check at 14:24:28 UTC returned HTTP 200, `ok=true`,
server `ticket-remote-2026-10-03-relay-statistics-v235` and the matching
`20261004T121807Z` assets. A later independent readiness read retained a
phone observation from 14:24:20 UTC: registered-ticket view, ready true,
busy false, after code dismissal. Its three-second lease had expired by
the 14:25:33 read, so this is timestamped post-cleanup readiness evidence,
not a claim of current action admission or final quiet.

Later read-only observations at 14:34:28 and 14:37:10 UTC found an active
video client. The retained warmth leases increased from one to two, then
three; the latest expiry became 15:07:11.871360 UTC. The phone remained
desired and streaming, with fresh relay and phone reports. Mac's task helper
has remained closed since 14:17:02 UTC, and the existing Brave tab inventory
contained no Ticket page at the later check. The source of the other viewing
activity was not established. No other browser session, viewer, warm lease or
phone process was closed or cleared. Natural final quiet remains unverified;
these are current demand observations, not a cleanup failure or quiet pass.

The supported app thread inventory still contained the existing old Codex
ops task and no newly launched ops task at 14:38 UTC. The already requested
fresh task must select the latest published private `ops` environment and
shared `main`; an ordinary Work chat or follow-up in the old prepared task
does not prove fresh vault, setup or network delivery. The offered creation
tool does not select that managed environment, and native app control remains
denied. No alternative app transport or database edit was used.
