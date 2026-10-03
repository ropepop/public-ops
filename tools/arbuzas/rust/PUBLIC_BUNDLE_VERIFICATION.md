# Public bundle publication and cleanup verification

Updated 2026-09-30 16:38 UTC: **canonical publishers, native cleanup and generated
deployment caller PASS; the native caller is active**. Train and Satiksme's
cooperative publishers passed their scoped deployments and saved-browser checks.
The final real SSH acceptance removed only owned disposable targets; no production
bundle deletion was forced. Earlier local-only receipts remain labelled below.

The earlier Linux ordinary-process evidence below was recorded at 07:10 UTC.
The tested source
checkpoint is `e8380843e0782f4f67a4db19b7affc5f7174f5bd`; the unchanged legacy
comparison checkpoint is `58223dbd4952ff2c96610f222a4174fee364ccef`.

The checkpoint gives each actual publisher and native cleaner the same existing
OS publication guard. Train's helper keeps the guard through filesystem and
active-bundle database publication; its runtime kills and reaps that helper on
ordinary cancellation. Satiksme uses a nonblocking guard in its async runtime
and releases it before its existing database publication boundary. Train's
public file route excludes the guard. No session, activity or live database
state was replaced in these fixtures.

## Source and Linux package identity

Linux packages were built on `user@example.invalid` using the existing canonical
Dockerfiles and BuildKit cache. Mac executed the local fixtures; it did not build
Linux packages. These task-only images were retained and were not deployed:

| Canonical image | Image ID |
| --- | --- |
| `example.invalid/train-bot:public-bundle-normal-QHzEfq` | `sha256:8aedb5098db42ffadd2ef7473e9dd518643f4ff2a321e100e5e7cf8c656cf0d2` |
| `example.invalid/satiksme-bot:public-bundle-normal-QHzEfq` | `sha256:271fd45ac101a72bb73be19484ba88d47a36ee0ffafcfcea3d96b46e01c80256` |

[Canonical Train build](../../../output/rust-migration/public-bundle-normal-canonical-train-build.log)
and [canonical Satiksme build](../../../output/rust-migration/public-bundle-normal-canonical-satiksme-build.log)
passed. [Extracted binary/source hashes](../../../output/rust-migration/public-bundle-normal-linux-identities.log)
record Train runtime `c3a57d559d995df22cee76a193499033b2eda3b6ed018e5fc8e67a424a837744`,
Train helper `df0b9d062a11bbf8c02671477568c0e870f4a2357d0b46232b63281f92078a9e`,
Satiksme publisher probe `1409c2f75c8277b853566b41c1d8d4e2369b9c1e3391cb611e2c9afbe8a5ca52`,
and native dispatcher `c20a3427a093eebac477c7db3ea0ed1f099c77deacfd454ab5b9e60094b6a421`.
The Satiksme probe is a disposable example calling the actual `bundle::publish`
implementation; it is not the full runtime binary.

## Ordinary process and HTTP receipts

| Executed check | Result and receipt |
| --- | --- |
| Full Mac Train runtime journey, real held publication guard | [137 checks PASS](../../../output/rust-migration/public-bundle-normal-train-runtime-mac.log). Real helper observed with the guard open; runtime exits normally within its existing seven-second bound and reaps it. No successful active-bundle write occurs while held. Release/restart produces a successful upstream database acknowledgement and preserves served stops and bundle JSON. Existing cookie reuse, private users, writes, import abort, drain, quiet shutdown and Go rollback gates remain. |
| Actual Train/Satiksme publishers and native cleaner on Linux UID 1001 | [PASS](../../../output/rust-migration/public-bundle-normal-linux-locks.log): lost publisher stdout acknowledgement with identical-input retry, held guard, normal interruption, restart, preserved active data and final process/file cleanup. |
| Actual publishers and cleaner on Mac | [PASS](../../../output/rust-migration/public-bundle-normal-locks-mac.log), including the same ordinary guard/restart/cancellation cases. |
| Existing root-created guard, mode 0644, runtime UID 1001 | [Train and Satiksme PASS](../../../output/rust-migration/public-bundle-normal-linux-root-guard.log). Publishers and cleaner share it; active bytes and guard inode, UID 0, empty bytes and mode remain unchanged. The regular user removes the owned fixture afterwards. |
| Native/frozen cleanup CLI comparison | [Linux 52 PASS](../../../output/rust-migration/public-bundle-normal-linux-cleanup.log) and [Mac 52 PASS](../../../output/rust-migration/public-bundle-normal-cleanup-mac.log), including actual interrupted partial deletion and real permission-denied partial deletion followed by residual retry. |
| Actual full canonical Linux Train runtime HTTP | [PASS](../../../output/rust-migration/public-bundle-normal-linux-http.log): eight GET/HEAD/encoded guard requests per version; old runtime 200 with the empty file, candidate 404; active pointer stays 200. All runtime/database/proxy endpoints are owned loopback fixtures. |

The older Mac static-route harness uses the existing test-only HTTP example
with schedule bootstrap skipped. Linux HTTP proof instead uses extracted full
canonical Train runtime binaries. It is therefore separately recorded above.

The previous candidate's actual Satiksme runtime exposed a cancellation
regression: a blocking guard remained held past SIGTERM for three seconds, then
published after release and exited unsuccessfully. The
[original failure](../../../output/rust-migration/public-bundle-lock-sat-runtime-original-failure.log)
was retained. After the nonblocking fix, the
[real disposable database/runtime fixture](../../../output/rust-migration/public-bundle-lock-sat-runtime-repaired.log)
passed normal shutdown while held (0.001 seconds), the existing running catalog
retry after release (15.031 seconds), and restart. It checked complete bundle
files, populated database catalog and HTTP `/api/v1/public/catalog`. It did
**not** request each Satiksme bundle file directly over `/bundles/`; that direct
HTTP delivery layer remains a distinct live verification gate.

## Test corrections and limits

[The frozen three-test diff](../../../output/rust-migration/public-bundle-normal-tests.diff)
replaces Train's fake stalled publisher with its real helper and requires a
successful active-bundle acknowledgement after restart. Readiness uses `/proc`
file descriptors on Linux and a one-second bounded `lsof` on Mac; the existing
assertion deadlines remain. A real Linux `lsof` hang was observed and its owned
processes reaped before the successful rerun. The legacy cleanup oracle remains
unsorted: stale-link output now labels the observed partial deletion or denial
before deletion, while native no-mutation and outside-byte assertions stay
strict. Separate explicit partial-deletion/recovery tests remain mandatory.

**Low-level syscall-injection/race fixture UNVERIFIED and excluded.** Earlier
unfinished or rejected injection attempts are not counted as passes. This lane
used no interposition, ptrace, `LD_PRELOAD` or security-policy changes. Ordinary
process concurrency receipts do not prove those untested race cases.

Native cleanup is callable through the existing
`arbuzas-deployment-validate bundle-cleanup` route. The deployment caller now
uses that route; its frozen Python implementation remains executable from Git.
Old Train may serve its empty guard with HTTP 200. These fixtures do not claim
live browser, phone, session, database or production publication proof.

## Deployment caller acceptance

The reviewable patch is `/tmp/arbuzas-bundle-cleanup-activation.patch`
(SHA-256 `a7ed9bc29edd5cf71c4b90e986e64fb8fab52872f7d8d13c1d9c76dc2b099d36`).
It replaces only the 75-line `cleanup_remote_public_bundle_versions` function
with 13 lines. It retains `targeted_service_selected`, ordinary `remote_shell`
and the existing regular SSH user. The same installed validator receives
`bundle-cleanup train /srv/example.invalid/train-bot/data/public-bundles` and/or
`satiksme /srv/example.invalid/satiksme-bot/data/public-bundles`. There is no new command,
flag, transport, installer, fallback or privilege change. The existing caller
continues to run only after full validation; standard/fast profiles and rollback
skip this remote cleanup. The private Compose rollback owner is unchanged.

The original 52 cleanup scenarios run frozen/native executable processes; they
did **not** execute the generated deployment caller. The existing
`public_bundle_cleanup_e2e.py` now also accepts a candidate `--deploy` script.
It executes the actual selector, maintenance and `remote_shell`/`run_ssh`
functions using a local owned SSH executable adapter, real native cleanup and
disposable trees. [Current Mac receipt](../../../output/rust-migration/public-bundle-cleanup-caller-mac.log)
records all 52 comparisons plus eight frozen and ten native caller journeys:
unscoped, Train, Satiksme, both, unrelated selection, standard, fast, rollback,
and native malformed-pointer/missing-helper denials. The adapter checks the
actual target, strict host-key options, port and `bash -s` command, then executes
the emitted shell. It is local shell-expansion proof, **not actual SSH proof**.
Selected stale trees are removed, active/outside bytes remain, skipped targets
remain unchanged, and failures stop before subsequent Docker GC.

[Refreshed existing publisher/cleaner lock fixture](../../../output/rust-migration/public-bundle-cleanup-activation-locks-current-mac.log)
passed actual Train/Satiksme publication, lost-ack same-input retry, held guard,
ordinary interruption/restart and the existing Train HTTP guard-file denials.
The retained debug Train helper contains the cooperative guard; its older
release executable does not. An initial run against that stale release artifact
failed its guard-presence assertion and is retained separately in
`public-bundle-cleanup-activation-locks-mac.log`; it is not a passing receipt.
No source or compiler change was needed. Native cleanup source is unchanged,
SHA-256 `0d3fc1edccb3b96c53bb0aa5d043afebdc6fcf33de27184998b4a23eeae3d15d`;
the executed current Mac validator is
`7fb2616529e45999d09c07a837dd3a30a153e14f785291ee711b2bcff3e9b5c5`.

The activation gate passed: Train release `rust-train-metadata-20260930-r3`,
image `8287eeac93e680b505a3ce781531d7c143e5f1c961650b49575883353dec944a`,
and Satiksme release `rust-satiksme-peer-20260930-r3`, image
`81026e96a393a5167a4026b0ccfeb8c019ace0ad4b99376fa744c2bd56e652a1`,
contain the same cooperative publication owner. Satiksme's fresh bundle
`648ed830445a` serves all three files exactly as stored, with 2,324 stops and
323 routes matching `/api/v1/public/catalog`; its saved login, live map and
stored stop0610 incident survived reload.12 unselected main-project containers,
routes and session-secret metadata were unchanged.

The actual installed root-owned0755 validator has SHA-256
`37d996baf5b7f31512461bce7ec1dae6c2336c47418593c16833ecafdcc84016`.
The reviewed canonical caller ran **26 real SSH cases** against fresh owned
trees, frozen old → native → frozen old. Train, Satiksme, both and unscoped
selections removed two stale trees per selected target. Active and outside
bytes, permissions and unselected trees remained exact. Standard/fast/rollback
and unrelated selections skipped cleanup; malformed pointers and missing helpers
stopped before GC. Only local cleanup and destructive Docker GC were explicit
event adapters; SSH, emitted remote shell, installed native helper and file effects
were real. The exact generated remote child was removed after inode/owner checks.
See [actual SSH proof](../../../output/rust-migration/public-bundle-caller-real-ssh-proof.json)
and [run](../../../output/rust-migration/public-bundle-caller-real-ssh.log).

The complete shared deployment contract passed after correcting two stale test
assumptions about the already-migrated pure policy. Its original cooldown cases
now load the real classifier and execute its timestamp decisions. The existing
219 frozen/native source-admission/cooldown/interruption comparisons also run
in that contract.52 cleanup and18 generated caller cases passed again. Failed
pre-correction receipts remain labelled; no production code was altered to make
those tests pass. [Final contract](../../../output/rust-migration/public-bundle-cleanup-final-deploy-contract.log).
The replaced75-line Python body is removed; the ordinary13-line SSH launcher
retains the same selectors and full-validation-only entrypoint. All source and
receipts are regular-user accessible. Whole live-maintenance tails remain
unmeasured; destructive production cleanup was not forced for acceptance.

## Resources, ownership and retained rollback artifacts

The fresh one-CPU/one-GiB dependency build failed twice with OOM while compiling
unchanged `chrono-tz`; [the actual cgroup receipt](../../../output/rust-migration/public-bundle-normal-linux-memory-ceiling.log)
is retained. That arbitrary build restriction was not applied to the successful
canonical cached build route after the user's instruction to keep the existing
build path. No daemon or global resource configuration changed. Disposable
Linux test runs did use verified one-CPU/one-GiB/UID-1001 limits and no external
network after setup; [limits](../../../output/rust-migration/public-bundle-normal-linux-test-limits.log)
and [network state](../../../output/rust-migration/public-bundle-normal-linux-test-networks.json)
are retained.

[Before-build host sample](../../../output/rust-migration/public-bundle-normal-canonical-host-before.log):
3921 MiB RAM total, 660 MiB available, 598 MiB swap used, load 0.36/0.62/0.64.
[Final host/ownership sample](../../../output/rust-migration/public-bundle-normal-linux-final-host.log):
716 MiB available, 890 MiB swap used, load 1.46/0.67/0.78; all sixteen production
containers are up and health-bearing containers healthy. A separate authorized
helper build was running at the final sample, so this is not an isolated
performance measurement. [Final owned process check](../../../output/rust-migration/public-bundle-normal-linux-final-processes.log)
showed no remaining runtime, publisher, cleaner or `lsof` processes. Both owned
task containers were stopped and removed; no production container was changed.

Candidate images, source, binaries and baseline rollback artifacts remain under
the regular SSH user's `/tmp/public-bundle-normal-linux.QHzEfq`. They are owned
by `ropepop`, with readable executable binaries; local receipts and this report
are regular workspace-user files. No OpsTools cache stage was modified. No
compiler remains in this lane. Python syntax and `git diff --check` passed for
the three frozen fixtures.
