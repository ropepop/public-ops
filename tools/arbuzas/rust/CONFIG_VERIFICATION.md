# Native configuration migration — 2026-09-30

The two configuration binaries, release.env materializer and route helper are
installed on example.invalid and verified against actual configured inputs. The
release owner accepted their Linux process, installer and actual deployment
evidence. Clean checkpoint `f8b4e89d` selected these native callers in two
successful actual Jellyfin-scoped releases and a canonical rollback. The old
cloudflared Python runtime is removed; its oracle is frozen Git source. The
qBittorrent stop/apply/restart journey subsequently passed in the actual
`rust-native-qbit-20260930-r1` rollout, exact old-image recovery and native
restoration, with saved-profile browser proof on all three images.
Its obsolete current Python source is removed. Current callers and the root
contract use the native owner; policy oracle `8589d879` and historical caller
oracle `dc6b96ff` both retain the exact old source SHA256
`a761437e0604fbc62bfccac5f1e9e804289d49e45fa59a373287c3c0839d5280`.
The historical caller fixture now reads that oracle from Git rather than the
working source. Actual policy and deployment fixtures pass with the current
Python file absent. Immutable historical release contents are retained.
The qBittorrent reconciler is checked before either container is stopped.

- `arbuzas-qbittorrent-config` keeps `--path`, required positive `--uid`/`--gid`,
  and `--check`. It owns the existing managed values, preserves unrelated INI
  values and ordering, checks inherited defaults, merges repeated keys/sections,
  and handles multiline, Unicode whitespace and CRLF input. Every parent must
  be a real directory. Existing final symlinks are rejected; a dangling final
  symlink is replaced as before. Main and `_new` files remain individually
  atomic; a bad second file does not roll back a completed first file.
- `arbuzas-cloudflared-config` keeps the four existing flags and ordinary output
  bytes. Credentials and output paths expand the home directory and resolve
  symlinks, including a dangling output link to a new target. Existing output
  mode/uid/gid and actual write-permission denial are retained; new output mode
  honors the caller's umask. The final symlink remains in place.
- Both consumers use the same small `atomic_file` helper: private same-parent
  staging, complete write, final ownership/permissions, file sync, atomic rename.
  Normal errors remove staging. Termination may leave an ignored staged sibling;
  it cannot expose a partial destination. No power-loss or cross-file transaction
  guarantee is claimed. Atomic replacement requires a writable parent directory.

`python3 tools/example.invalid/rust/tests/config_e2e.py` invokes the actual Python sources
from commit `8589d879` and both actual native executables against separate
disposable filesystems: 52 comparisons passed. It compares exit status, stdout, whether stderr exists,
complete file bytes, symlink targets, modes and uid/gid. Standard-library error
wording is intentionally not treated as an interface. Cases include parser
behavior, configuration drift, invalid input, credentials variants, readonly
outputs, denied ownership, unsafe parents, fallback files, links, umask and
repeated application/checks. Real file-size limits reproduce the old renderer's
32-byte truncation on failure and prove complete-file preservation by both
native consumers. A real staged-write process is stopped and terminated, then
retried; the old resolved target stays complete, and retry preserves its link
and metadata. Build, formatting, whitespace and warning-denying Clippy checks
also pass.

The initial fixtures use synthetic inputs. The later installed-helper checks
use private disposable copies of actual configuration and only the public
TunnelID present in generated YAML. No tunnel credential material was copied.

`deploy.sh install-config-tools` uses the existing host-native tar/locked Cargo
Docker runner (`rust:1.94-bookworm`) and its existing limits. It installs only
the four accepted configuration/env/route binaries, by complete staging then
atomic rename. No image build, release
bundle upload, env/config rewrite, or service restart is added to the standalone
installer. Normal deploy installs these helpers before selected native
configuration calls. `deploy-config` remains unchanged. There is no runtime fallback or
feature flag: each configuration operation has one explicit current owner.

The accepted narrow caller switch was recorded in
`output/rust-migration/config-env-source-activation-review.patch`. It adds the
normal-deploy installation phase before configuration calls, switches
qBittorrent apply/check and validation plus all three renderers and both env
materializers, and checks installed native programs before external effects.
The Jellyfin bootstrap candidate was outside these accepted deployments.

`bash tools/example.invalid/rust/tests/config_deploy_e2e.sh` executes the real staging,
installation and configuration functions against disposable files. It verifies
old-program preservation under an actual file-size limit, open-file identity
across replacement, unsafe destination refusal, staging cleanup, all three
renderer deliveries, qBittorrent apply/check, the existing release
env materializer, failure restart and unchanged config-only scope. It reproduces
the old premature container stops with a missing required program, then proves
missing/unusable required programs cause zero Docker effects. The default
fixture proves native operations work with both Python generators absent. The
frozen Python baseline was separately verified with native binaries absent.
Actual CLI action
recognition replaces one fragile exact-source action-list assertion. The local
transport doubles supply already-built native binaries and map root ownership
into the user-owned fixture; Linux compilation and root ownership remain host
acceptance evidence. The retained Python sources can be removed only after the
release owner verifies actual invocations and rollback behavior.

## Restored-permission host proof — 2026-09-30

The actual Linux build and all 52 complete-process configuration comparisons
passed on example.invalid, including real ownership denial, symlink behavior,
partial writes and staged-write interruption/retry. The native qBittorrent
--check against its actual live path with UID/GID 1001:1001 passed read-only.
All three configured native tunnel renderings reproduced their current complete
bytes and uid/gid/mode in disposable output, then passed retry. Those fixtures
used only the public TunnelID already present in generated YAML; no credential
material was read or copied, and no live configuration was written.

The exact installer ran against a disposable Linux destination as actual root.
An actual file-size limit preserved all four old executable files and cleaned
private staging; successful replacement retained an open handle to the old
complete inode, installed exact executable bytes with root:root mode 0755,
and allowed the normal user to execute every helper. The two config tools plus
release.env and route-policy helpers are explicit installer targets; the
Jellyfin bootstrap candidate remains outside installation until its own proof.
The disposable root-owned installation was removed after verification.

The original source archive exceeded OpenSSH's 256 KiB multiplex request limit
when encoded inside remote_inline_shell. The installer now uses the existing
remote_shell stdin stream. Its exact actual-host stage/build succeeded, and the
primary deployment fixture supplies a source payload over 400 KiB through the
actual stdin adapter. A bounded multiplex-argument negative control fails the
old inline implementation for that exact ceiling and passes the repaired owner.
SSH master/profile settings remain unchanged. The accepted caller switch is in
clean source and passed the actual scoped deployment and rollback below.
Exact evidence: output/rust-migration/config-host-installer-check.log,
config-host-live-qbit-check.log, config-host-configured-renderer-check.json,
config-deploy-inline-before.log and config-deploy-streamed-python.log.

## Canonical installed helpers and rollback

`install-config-tools --ssh-host example.invalid --ssh-user ropepop` completed
the capped actual Linux build and canonical installation. Package version is
`arbuzas-tools 0.1.0`; the exact selected source graph SHA-256 is
`c33fe3b6a3c76e0ea61f15f5783027cf9ec57852b70848115d43b895c5c054bc`.
The graph and individual input hashes are retained in
`output/rust-migration/config-native-install-source.json`.

| Installed helper | Executable SHA-256 |
| --- | --- |
| qBittorrent config | `4b4b7ff02f8cdba0b2a869f6808d31e51d5cbd0198585b0ad3fbf81e4b9fd27e` |
| Cloudflared config | `5e890660bc93f49d7f7d0a85595cc283d5e773932e3e2cd21fc429522320e8bc` |
| release.env | `9237c4ad8355c7580fda4f68f0e223d459c9e6c3766cfc884e6186cae2c2b22c` |
| Tailscale route | `a9ecf6810ae9696e23e15897831a3ac80144d15f1bbcb31ebb024302807eff72` |

Every helper is a regular root:root 0755 file and its help command succeeds
as the normal host user. Installed qBittorrent apply/check/retry matches the
current Python owner on an actual configured private copy; all three installed
renderers match complete current bytes and ownership/mode on disposable output.
The installed materializer preserves the actual release.env input's expected
unmanaged text and ownership/mode, then repeats without duplication. Live
qBittorrent check and the route owner's exact/validate commands pass read-only.
No live config was written. Actual production container identities, images and
start times were unchanged; a completed unrelated disposable Rust container
disappeared during the inventory interval.

Rollback restored the previous state, where all four helper paths were absent,
and the existing Python configured qBittorrent read still passed. The exact
accepted executable stage was then restored through the same canonical atomic
installer, retaining all four hashes and normal-user execution. Current helpers
remain installed. Canonical release/caller rollback also passed below. Exact evidence is
`config-native-canonical-install.log`, `config-native-installed-configured-outcomes.json`,
`config-native-installed-live-checks.log` and `config-native-canonical-rollback.log`
under `output/rust-migration/`.

## Actual canonical deployment and rollback acceptance

Both `rust-native-tools-20260930-r1` and the warmed `r2` deployed from immutable
`f8b4e89d228d1ca1db6199963b2a250b786b3235` through the existing standard
Jellyfin-only caller. Native local hashing, full archive upload, four-helper
installation, all three native renderings, native env publication and native
route publication/validation succeeded. Separate canonical standard validation
passed for each release. Current release is `rust-native-tools-20260930-r2`.

Canonical Jellyfin-only rollback restored the prior
`rust-satiksme-worker-20260930-r2` release and verified bootstrap, route and
service state. The warmed native deployment then restored accepted current
source. Every non-Jellyfin container retained its identity, image, start time,
health and mounts throughout; all Tailscale routes and qBittorrent mount and
configuration hash remained identical. Only Jellyfin was recreated. The normal
passwordless Media account read 17 actual items and 1,024 bytes of an existing
item with HTTP 206 before, after each deploy and after rollback; each session
was logged out. No phone or Ticket recovery was attempted.

Whole first/warm canonical journeys were 123.189/121.967 seconds; local
packaging was 1.066/0.703 seconds and upload 5.256/5.276 seconds. Each installer
still performs its explicit capped clean build, taking 70.033/71.624 seconds;
no cache framework was added.
These two complete journeys are acceptance observations, not cold-filesystem
or tail-latency estimates. Exact phase logs, source identity, preservation and
media responses are under `output/rust-migration/`; summary is
`utilities-native-canonical-acceptance.json`.
