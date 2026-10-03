# Native release.env materializer candidate

`arbuzas-release-env PATH UID GID` is the accepted shared owner for the two
identical embedded Python materializers in `deploy.sh`:
`prepare_remote_qbittorrent_runtime` and `prepare_remote_jellyfin_runtime`.
The native tool is installed on example.invalid; clean deployment source now
uses it at both callsites. Two actual Jellyfin-scoped deployments and canonical
rollback passed. The separate actual qBittorrent preparation is coordinated
with its storage migration. Storage, secrets, service
stops/restarts, Compose selection and rollback behavior stay with their
existing shell owners.

The shell resolves positive runtime UID/GID values before invoking either owner.
The materializer treats these arguments as literal environment values, removes
all lines whose exact key before the first `=` is one of these names, then
appends these lines in order:

```text
ARBUZAS_QBITTORRENT_PUID=<UID>
ARBUZAS_QBITTORRENT_PGID=<GID>
ARBUZAS_JELLYFIN_PUID=<UID>
ARBUZAS_JELLYFIN_PGID=<GID>
```

It preserves unrelated UTF-8 text, case, whitespace and `export` prefixes, and
matches Python universal-newline reads plus all `splitlines` separators. Output
ends with LF. Bare exact managed names are removed too. Arguments do not set
file ownership: the original release file UID/GID and permissions are retained,
including the platform's special-bit result after Python's chmod-then-chown.

The final path must already be a regular file; final symlinks, directories,
FIFOs and missing paths fail before staging. Parent symlinks remain allowed as
in the old code. Existing `atomic_file` performs private same-directory staging,
complete writes, file sync, ownership/permission preservation and atomic rename.
It removes staging on caught errors. Neither implementation syncs the parent
directory or eliminates concurrent path-substitution races. SIGTERM can leave
a private uncommitted staging file while the destination remains unchanged;
there is no new crash-cleanup or power-loss durability claim.

## Local verification

```sh
cargo build --locked --offline --release --manifest-path tools/example.invalid/rust/Cargo.toml --bin arbuzas-release-env -j 1
python3 tools/example.invalid/rust/tests/release_env_e2e.py
cargo clippy --locked --offline --manifest-path tools/example.invalid/rust/Cargo.toml --bin arbuzas-release-env -- -D warnings
```

The fixture runs one frozen actual Python owner from immutable `7d8d7f8e` and
the actual native executable, using only disposable synthetic files. It remains
valid when the live Python blocks are later removed. Independent expected byte,
ownership and mode assertions accompany old/new filesystem comparisons. The
existing config deployment fixture owns separate qBittorrent delivery behavior;
this candidate fixture does not duplicate identical owners or inspect live
callsites for equality.

On Mac, 26 file cases passed: empty/no-final-newline text, duplicate/bare/prefixed
managed keys, every Python newline form, strict UTF-8 failure, readonly/ordinary
and special modes, supplementary-group ownership, final type/link refusal,
parent-link acceptance, hardlink isolation and actual partial-write failure.
The existing hardlink case repeats a completed materialization as a lost-result
retry: bytes, owner, mode and one copy of each managed key remain exact, while
an open handle and hardlink to the old file retain its complete original bytes.
An independently verified `sandbox-exec` ownership denial made real chown calls
fail with EPERM; both owners retained the destination and cleaned staging.
The probe must emit a flushed child-entry marker and report `PermissionError`
with EPERM from its actual chown call. A nested sandbox failing to start with the
exact `sandbox-exec: sandbox_apply: Operation not permitted` diagnostic before
the marker marks ownership-denial proof unverified in JSON; it cannot count as
an owner rejection. Other probe failures remain errors, and ordinary file
outcomes and ownership preservation checks still run strictly.
Both actual processes also passed SIGTERM interruption after staging existed
and before rename, retaining the complete destination and private staging.

The first native executable failed the partial-write comparison: a 4096-byte
file-size limit killed it with SIGXFSZ and left a 4096-byte staging file, while
Python returned an I/O error and cleaned staging. The candidate now preserves
Python's ignored SIGXFSZ behavior. The same real limit then produced a caught
error, unchanged destination and staging cleanup in both commands. No test-only
production flag, export, callback or dependency was added. Locked offline build
and strict targeted Clippy passed.

## Local owner resource observations

The same fixture uses existing `/usr/bin/time` and stdlib clocks to measure the
actual old and native commands on a synthetic ordinary env (128 entries, 5,504
bytes) and an exactly 16 MiB synthetic env. Each owner/file pair uses one initial
timed process followed by five subsequent processes against the same destination.
All six commits must retain exact bytes, ownership and permissions, so warm
samples also exercise successful-result retries.

One actual Mac series in the subagent execution environment produced these
observations:

| Input / owner | Initial elapsed ms | Subsequent elapsed median / max ms | CPU initial / subsequent median / max ms | Peak RSS initial / subsequent median / max KiB |
| --- | ---: | ---: | ---: | ---: |
| 5,504 bytes / Python | 28.162 | 27.982 / 28.597 | 10 / 10 / 10 | 17,248 / 17,216 / 17,248 |
| 5,504 bytes / native | 10.766 | 7.919 / 7.991 | 0 / 0 / 0 | 1,888 / 1,904 / 1,904 |
| 16 MiB / Python | 44.721 | 42.254 / 43.027 | 30 / 30 / 30 | 66,416 / 66,448 / 66,464 |
| 16 MiB / native | 32.520 | 29.495 / 30.512 | 10 / 10 / 10 | 34,672 / 34,688 / 34,688 |

These are cached-file observations: preparation writes the inputs before timing,
and earlier functional checks have already launched both executables. "Initial"
means the first measured process in this six-sample series, not a cold binary or
filesystem. Elapsed time includes the `/usr/bin/time` wrapper and process launch;
CPU is the owner's reported user+system time, with 10 ms reporting resolution.
A reported CPU value of zero means below that resolution. RSS is per-process
peak resident memory, with Darwin bytes converted to KiB. This modest sample is
neither production latency, a p95 estimate nor live host resource proof. Both
owners still load/render a complete file in memory; no new file-size policy was
introduced. Linux resource observations remain unrun.

The root execution sandbox separately returned
`time: sysctl kern.clockrate: Operation not permitted` from the collector after
its child ran. The fixture probes `/usr/bin/time` with `/usr/bin/true` first. Only
that exact Darwin capability error (plus any ordinary POSIX timing lines) marks
CPU/RSS unverified; it does not manufacture zero values or swallow owner errors.
In that case all six samples invoke the actual owners directly, require normal
success and exact file invariants, and still report stdlib elapsed observations.
The JSON explicitly records `cpuRssVerified: false`, the diagnostic and that
elapsed excludes the time wrapper. Other collector failures remain errors. The
table above is successful subagent-layer evidence and is not a root-sandbox
CPU/RSS verification claim.

Actual Linux file outcomes now pass on example.invalid. The normal host user
passed 26 file cases, and actual root passed 25 including a different-owner
file, ordinary/special modes, partial writes, SIGTERM and completed-result
retry. The root fixture drops a real child to UID/GID 65534, independently
proves chown returns EPERM, and then invokes each owner against a root-owned
file in that child's writable directory. Both owners fail at ownership
preservation without replacing the destination or leaking staging. No
production paths, env contents or secrets enter those fixtures.

Host /usr/bin/time is absent; env fixture CPU/RSS are explicitly unverified,
while direct stdlib elapsed samples and all complete-file checks remain real.
The ordinary host-user native median was 1.677 ms versus Python 42.714 ms;
16 MiB was 157.021 ms versus 187.734 ms. These cached observations do not prove
production latency. Their distinct qBittorrent stop/recovery
and Jellyfin preparation/capture behavior remains preserved in the prepared
activation. SSH and repository writes now work; access is no longer deferred.
The exact reports are output/rust-migration/ops-tools-host-platform-fixtures.log.

## Independent final check

The root agent independently passed all 26 file cases, partial-write cleanup,
pre-rename SIGTERM and committed-result retry from the actual executable.
Its report is `output/rust-migration/release-env-e2e-root-final.json`; tested
binary SHA-256 is
`2c174f6587df20dc67eb14f4f8005bef91cbeb55e547aa5b6ad915af3f3af2bc`.
Ordinary cached-file warm median/max elapsed was 26.836/28.377 ms for Python
and 6.938/7.073 ms for native; the 16 MiB case was 41.556/42.347 ms versus
28.194/30.329 ms. CPU/RSS could not be independently collected under root's
current sandbox, so that report records the capability error rather than zeros.
Its separately verified ownership-negative-control tool failed before the
probe child started: exact `sandbox_apply` EPERM, exit 71, no entered-child
marker. That negative chown check remains unverified in root's report rather
than passing for an unrelated denial. All-bin locked offline Clippy and package
formatting passed. The actual Linux and installer evidence below supersedes
the earlier unavailable host boundary; actual release/caller rollout passed
below.

## Canonical installation and caller preparation — 2026-09-30

The canonical four-helper installer built and installed release.env from
source graph SHA-256
`c33fe3b6a3c76e0ea61f15f5783027cf9ec57852b70848115d43b895c5c054bc`.
Its installed executable SHA-256 is
`9237c4ad8355c7580fda4f68f0e223d459c9e6c3766cfc884e6186cae2c2b22c`;
the file is regular root:root 0755 and executes as the normal host user.
An actual configured release.env private copy produced independently expected
unmanaged text and the four keys, retained its uid/gid/mode, and repeated
successfully. No live env was changed.

The actual candidate Jellyfin preparation shell was separately invoked on
Linux using disposable paths. Missing native env tool caused no storage,
runtime-directory or secret effect. Successful preparation retained env
root:root 0600, created runtime directories 1001:1001 0750 and synthetic
private secret root:root 0600; retry created no new secret or mirror notice.
This exercises the real env capture/delivery boundary without a live service.

Canonical helper rollback restored the former absent path and verified the
retained Python configured read. Restoring through the same atomic installer
retained exact native executable bytes and ownership/mode. The release owner
accepted this evidence and the clean caller switch; scoped actual
release/caller rollback also passed below. Evidence
is `config-native-installed-configured-outcomes.json`,
`jellyfin-env-caller-linux.log` and `config-native-canonical-rollback.log` under
`output/rust-migration/`.

## Actual canonical env caller acceptance

Two standard Jellyfin-only deployments from clean immutable `f8b4e89d` invoked
the native materializer through the real preparation/capture shell, and
canonical Jellyfin-only rollback invoked it against the preceding release.
Every call succeeded, preserving actual uploaded release.env ownership
1001:1001 and mode 0600, independently checked release identity and runtime
UID/GID values. The existing administrator secret, runtime data and read-only
media mount passed actual canonical validation and real Media library/playback
reads. No qBittorrent container, mount or configuration changed.

Current release is `rust-native-tools-20260930-r2`; actual standard validation
passed separately after both deployments and during rollback. Source identity
and peer/route preservation evidence are in
`output/rust-migration/utilities-native-canonical-acceptance.json`, the
`utilities-jellyfin-*` phase logs and `jellyfin-media-read-*` responses.
