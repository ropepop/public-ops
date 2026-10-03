# Remaining configuration decisions

Status: root applied the reviewed activation in clean checkpoint `d78d2a96`.
Canonical native → exact previous owner → exact native Netdata/Jellyfin checks,
media delivery and saved-profile browser gates passed on 2026-09-30. The
first-use password creator also has the disposable pinned-server proof below.

The existing deployment validator owns the three Netdata route decisions and
tailnet DNS lookup. The existing dashboard helper selects prior asset names.
The existing Jellyfin helper creates the password; its validation reuses the
already accepted `jellyfin-password` deployment-validator command. No new binary,
dependency, protocol, framework, or transport was added.

## Frozen source and activation

The oracle is the actual shell-expanded caller from `2cb5a137:tools/example.invalid/deploy.sh`.
Netdata's complete setup/rollback fixture retains its independent `af78e96f`
caller and `01caa654` dashboard-owner baselines.

Current source SHA256:

| File | SHA256 |
| --- | --- |
| `deployment_platform_validate.rs` | `8987b6f7274b28d573320bdec53be00c97cb38cee10feefcde31a3b571fab635` |
| `netdata_dashboard.rs` | `e388424f66e3cd46ceef5534e7ca8f3909d0d520f499903a06c7be1f68adebef` |
| `jellyfin_bootstrap.rs` | `3ddd74c5382b3da38354957648ec26a7dfc54a822cc5e49a688a5a60aeb4ce21` |

Outside `/tmp/config-policy-native-activation.patch` SHA256
`4af679797a3b8aeada9c9647c0084ad57c54947ab965af5f9a2511b11345170f`
replaced only the five caller/helper-help hunks. It preserved the `e8380843`
dispatcher `bundle-cleanup` route. Bash syntax and `git apply --check` passed
before root applied it; it now forms part of `d78d2a96`.

Netdata setup and restoration preflight a regular, executable, non-symlink
validator with the required command ABI before changing files. Jellyfin checks
its native creator and validator before media/secret/runtime preparation.
Canonical acceptance must first install the updated generic helpers, then run
the affected scoped Netdata and Jellyfin callers with exact rollback evidence.
The generic installer still does not publish the scoped Netdata helper.

## Executed evidence

- Local release build and Clippy with warnings denied passed for the three
  affected binaries. The normal frozen/native command fixture passed 99 cases,
  including malformed/null maps, complete handlers and Funnel denial, raw peer
  preservation, missing DNS and command failures, manifest iteration, Unicode
  password rules, ownership, exclusive publication, short write and retry.
- `netdata_deploy_e2e.sh /tmp/config-policy-native-deploy.sh` invoked the actual
  shell-expanded frozen and candidate setup/rollback functions with real native
  policy executables. Build and missing/incompatible helper failures caused no
  changes; the old owner stayed intact through staging/snapshot; native check and
  explicit/late-restart rollback restored exact helper and HTML bytes. This is
  a macOS caller fixture with owned privilege/upstream adapters, not live proof.
- Actual root Linux Jellyfin caller proof passed 17 cases: frozen/native creation
  and retained retry, root-owned 0600 secret and 0700 parent, runtime 1001:1001/0750,
  one recorded mirror-pull invocation after successful first creation, malformed/mode/symlink/directory
  denial, late env failure followed by no-rotation retry, and preflight failures
  before any writes. UID lookup, remote transport, mirror synchronization and
  media preparation were adapters. This proves caller orchestration and real
  root filesystem outcomes, not live SSH/mirror/media/service acceptance. The
  real storage owner has its separately accepted namespace and canonical proof.
- The bounded Linux build used established SSH to example.invalid and Docker
  `rust:1.94-bookworm`, `--cpus=1 --memory=1g --memory-swap=1g`, UID/GID1001,
  `CARGO_HOME=/stage/cargo`, and `cargo build --locked --release -j1` in the owned
  `/tmp/netdata-native-fixture.HVxS2S` stage. It took 24.29 seconds for three bins.
  It is a remote Linux build; this Mac has no local Docker daemon.
- Final command-local SIGXFSZ repair compiled from exact `d78d2a96` Jellyfin
  source in 7.78 seconds. Actual root Linux normal 99 cases and all 17 caller cases
  passed with the final ELF SHA256
  `9bd8920e5aa0df39686200103f25fe110547f5507e15ff64e67328d655418fc8`,
  owned 1001:1001/0755. Its recorded deploy source SHA256 is
  `46c45d0199848f1a96450ba8f18c00b67aedfcb246ab19c6fa23df6987e6ef8a`.

Receipts: `output/rust-migration/config-policy-local-normal.json`,
`config-policy-netdata-current-caller.log`, `config-policy-linux-normal.json`,
`config-policy-linux-final-jellyfin-callers.json`,
`config-policy-linux-final-source-receipt.log`, and both Linux build logs. All
local source/tests/receipts are owned by
the regular workspace user. Root synthetic directories were removed by the
fixture; secrets were never printed. The inactive Linux cache remains readable
by its regular owner; it is outside all release/configuration trees.

The earlier Linux receipts used the candidate before moving SIGXFSZ handling
from global `main` to immediately before the creator's staged write. The final
local and Linux normal runs cover that repair. The heavy build slot was released
immediately after compilation.

## Canonical host acceptance

The clean detached source `/tmp/config-policy-canonical-d78` was exactly
`d78d2a9623fe84efae4ecebc2b6ba0f284363702`, with deployment source SHA256
`46c45d0199848f1a96450ba8f18c00b67aedfcb246ab19c6fa23df6987e6ef8a`.
The existing canonical `install-config-tools` published eight generic helpers;
it preserved the active scoped Netdata executable until canonical
`install-netdata` took its own rollback snapshot and published that helper.
Only the expected deployment validator, Jellyfin helper and scoped dashboard
executable changed. Actual final installed SHA256:

| Installed helper | SHA256 |
| --- | --- |
| `arbuzas-deployment-validate` | `03fd81f6610f4ec96bf8596d8442ae5fbc8c4bcee417f8c62ac680d78d708eaa` |
| `arbuzas-jellyfin-bootstrap` | `984d79fe36fc298e6ecc29471593ff456266f1edeba1facdc37aa2191be7a1bc` |
| `arbuzas-netdata-native-dashboard.py` (ELF) | `bf35aa5b3fa9495730dbcea12ab87cc12734a18edf8addbb6f411c99ef01331a` |

These canonical artifacts are root-owned 0755 and regular-user readable. Their
bytes differ from the earlier fixture build because the canonical build has a
different source path; both builds have the exact reviewed source identity.

All three canonical native/old/native phases passed Netdata and targeted standard
Jellyfin validation. Each preserved the full Tailscale Serve JSON, all sixteen
production container IDs/images/start times, qBittorrent configuration, mounted
image identity and ignore marker, existing Jellyfin password, account/settings,
library and task digests. Only upstream Netdata restarted. Its canonical daemon
reload recomputed the Mesh timer's randomized next-due timestamp; the timer stayed
active/enabled, its service stayed inactive/successful and certificates/helper/
configuration bytes stayed exact. This is an observed timing change, not an
unchanged-timer claim.

The existing env materializer moved the same four managed UID/GID=1001 lines to
the end of `release.env`. The unmanaged bytes and managed-line multiset stayed
exact. This changed the file SHA from `0df1f7a…` to `23ef855c…`; it was explicitly
recorded, rather than excluded from preservation. After each actual prep, the
original maintained-mirror bytes were restored atomically with digest, regular
single-link inode, owner/mode and current-release fences. The final file SHA is
`0df1f7aad343ddebb302c6fb53ef7dd5ef5ad69423259d180ddbff2cb927a69f` and the full
1139-file release tree returned to baseline
`f407c2bb1e079aa9a0bbcf4e36db03380e43c4b37e877f0b20a1ef33708d54ef`.
The maintained mirror already had those exact bytes and required no edit.

Root's saved Brave checks passed baseline/native/old/final-native at the existing
private Netdata `:19999` page (382 charts, rendered CPU and fresh clock) and Jellyfin
`:29096` saved folder `057c0105bf04eab19f2cce107fbc215e` (17 visible items and 34
duplicate detail anchors). Independent passwordless Media API readback matched
that exact folder and delivered a 1024-byte HTTP206 range from an existing video
in every phase. No playback or browser state write was requested. The baseline
had no non-bootstrap API sessions; root's newly opened saved-profile tab added
one Jellyfin Web session. That owned session and all account/settings/library/
task digests survived both transitions. No credentials or cookies were inspected
or exported.

Prior and native eight-helper snapshots remain in finite regular-user-owned
0700 directories with recorded manifests. Prior/native Netdata snapshots remain
root-owned 0700 because their configuration archives can contain private values.
The actual canonical rollback functions consumed copies; both originals remain
available. Digest-only local receipts and all non-secret source/tests/logs are
regular-user owned and readable.

| Actual canonical operation | Wall seconds |
| --- | ---: |
| Cold generic helper installation | 117.41 |
| Cold scoped Netdata installation and validation | 134.04 |
| First native Jellyfin prep/check; standard validation | 3.40; 5.73 |
| Exact old helper publication; Netdata restoration | 0.78; 4.90 |
| Old Jellyfin prep/check; Netdata and Jellyfin validation | 3.14; 4.74; 4.30 |
| Exact native helper publication; Netdata restoration | 0.72; 9.02 |
| Final native Jellyfin prep/check; Netdata and Jellyfin validation | 3.55; 16.41; 4.74 |

The two cold canonical builds took 1m53s and 1m49s under the existing 1 CPU/1 GiB
cap. A compiler sample observed 101.51% Docker CPU and 354.9 MiB/1 GiB memory;
host available memory at that sample was 722552 KiB. Sparse host samples and Mac
caller CPU/RSS are recorded separately in `config-policy-canonical-host-samples.jsonl`
and `config-policy-live-timings.json`; caller RSS is not compiler RSS or a peak
measurement. The warm publications reused finite verified rollback artifacts,
not a second full installer build or a new cache. These are distinct single
operations, so no whole-journey p95/p99 is claimed. Whole-journey tail latency
remains unsampled; the 99-case CLI parity proof does not supply those percentiles.

Receipts include `config-policy-native1-env-order-proof.json`, the three fenced
env-restoration receipts, `config-policy-native1-preservation.json`,
`config-policy-old-preservation.json`, `config-policy-final-native-preservation.json`,
the canonical phase logs, the three media receipts, and root's saved native/
rollback/final-native Netdata/Jellyfin screenshots. All three live phase
validation pairs and all three exact-folder/range journeys succeeded.

## First-use pinned Jellyfin journey

The existing `tests/jellyfin_upstream_e2e.sh` now accepts the reviewed canonical
deploy source alongside the real executable and frozen Python baseline. It
loads the actual `prepare_remote_jellyfin_runtime` function. SSH/UID discovery,
mounted media preparation and mirror synchronization are explicit adapters;
the native password creator, password validator, release-env owner and runtime
filesystem operations execute for real in the owned fixture. This does not
claim a fresh production-host mirror/SSH bootstrap.

The actual installed d78 Jellyfin helper created the first root-owned 0600
password under a root-owned 0700 parent. The actual canonical prepare function
materialized the owned release env and 1001:1001 runtime directories. Direct
second creation was denied without replacement; repeated canonical preparation
kept exact password bytes and recorded only the first mirror-pull adapter call.

The already-present pinned image was
`jellyfin/jellyfin:12.1@sha256:78d3ea1207d1322471fcac39a614f004f2ccf7e878f95ab2977d752f07e4dd7e`.
Its own ffmpeg generated one tiny synthetic video before the application started.
The internal network exposed no host port and mounted no production files.
The actual application consumed the newly created secret through native
bootstrap; frozen old check, native bootstrap retry and native check passed.
Passwordless Media login listed the owned library/video and delivered a
256-byte HTTP206 range. After an explicit container restart, native check,
frozen old check/bootstrap and final native check passed, followed by the same
Media login/range readback. The password digest stayed exact throughout.

That complete first-use journey passed in 67.16 seconds, with eight bootstrap/
check commands, two real media range reads, one persistent restart and one
direct no-clobber denial. The application was limited to 0.75 CPU/512 MiB with
no extra swap allowance. Samples observed 75.45% CPU/201 MiB during startup and
0.06% CPU/169.6 MiB at completion; OOM was false. These are samples, not peaks
or latency percentiles. The video generator ran beforehand under a separate
0.75 CPU/256 MiB limit, so it did not overlap application memory use.

The owned container, network and all runtime/product files were then proved
absent. A final independent host snapshot matched all sixteen production
containers, source, routes, passwords, qBittorrent state and accepted native
helpers/configuration exactly. Receipts:
`config-policy-jellyfin-first-create-upstream.log`,
`config-policy-final-permissions-and-upstream-cleanup.log`, and
`config-policy-canonical-after-upstream.json`. The actual source/test/logs and
inactive build stage are regular-user accessible; the synthetic secret was
removed with its fixture. Production and host resource lanes were explicitly
released after cleanup.

## Password failure behavior

The original exclusive-open creator leaves an invalid partial final password
after a real 16-byte `RLIMIT_FSIZE` write failure, then refuses a retry. The native
creator fully prepares 65 bytes in an existing `tempfile::NamedTempFile`, flushes
and syncs, and publishes with `persist_noclobber`. The ordinary limit test proves
failure removes staging, leaves the final absent, permits a valid retry, and
never replaces an existing regular file or symlink. SIGXFSZ is ignored only for
the password write, retaining the existing bootstrap/check process policy.

Precise interruption between staging and publication is source-reviewed, not
claimed by the normal recurring fixture. Default SIGTERM/SIGKILL may leave an
owned 0600 staging file, but cannot publish an invalid final secret. No recurring
syscall interposition or security-policy workaround is used.

## Retained bootstrap boundaries

At the accepted d78 configuration checkpoint, `upload_remote_file` still used
the small Python finalizer behind the existing SSH stdin upload. Netdata, full
release and fast overlay were its active callers, with full/fast upload preceding
generic helper installation. That concrete ordering boundary is now being
replaced by the same existing validator's `upload-finalize` selector: normal
deployment installation moves before upload, fast upload preflights the installed
ABI before writes, and standalone Netdata supplies its already-built private
staged helper. The raw config-tools bootstrap is independent of this finalizer.
See `DEPLOYMENT_UPLOAD_VERIFICATION.md` for actual frozen/local caller and SSH
proof. The first installed three-argument native helper and frozen Python both
published partial bytes after real SSH cancellation. The repaired native owner
requires the original length and SHA256 before rename. At clean `302eb188`,
the installed repaired Linux helper passed actual SSH binary/empty/replacement,
partial cancellation with destination preservation, quiet cleanup before retry,
quoted staged-helper and obsolete-ABI denial scenarios. Actual Linux 24+19
CLI/caller cases passed too, with their local adapters labelled. Root owns shared
helper rollback/restoration and production preservation separately; exact
receipts and timings are in the upload report.

The private `resolve_remote_public_ipv4` definition is unused. Independent full
checkout tracing found only that definition, this report and an unused historical
baseline definition. Commit `d645497b` removed its production callers with the
retired public DNS validator; the current deployment contract explicitly forbids
those retired probes. CLI parsing exposes no selector or supported source-only
API for the resolver. Its double-curl-failure urllib branch is reachable within
the otherwise unused function, so curl availability alone was not a valid reason
to remove it. The concrete no-caller/history proof is the reason. Outside
`/tmp/config-policy-unused-ipv4.patch` deleted only this private function; root
applied and checkpointed it as `61f39f9d`, together with the two independently
proven-unused local Go/Python prerequisite gates. Bash3 syntax and the actual
deployment-reporting behavior fixture passed. Shared IPv4 validation and
upstream/retained historical contracts remain; upload finalization is undergoing
the separately recorded native repair and acceptance.
