# Jellyfin setup owner — 2026-09-30

The native owner is active in `rust-native-jellyfin-20260930-r1`, from clean
checkpoint `af78e96f2882d51e0d96a18b202cd2bb0954c5ef`. Actual deployment,
validation, passwordless Media reads and ranged playback passed. The replaced
Python source is removed; frozen Git and the retained release remain rollback
and comparison authorities.

`arbuzas-jellyfin-bootstrap` preserves the existing `bootstrap` and `check`
commands and settings: hidden administrator, passwordless Media profile, mixed
read-only media library, direct-play policy, network/encoding configuration and
scheduled tasks. Unowned settings survive reconciliation. Startup ordering,
HTTP failures and partial mutations retain the old helper's behavior. Curl is
the existing HTTP adapter; request bodies and session headers enter through its
stdin configuration, never its process arguments. Untrusted response/error
bodies are not printed. Linux transport children exit when their owner dies.
No new HTTP framework or alternate runtime owner was introduced.

The real password file gate checks absolute path, regular non-symlink file,
root ownership, no group/other permissions, bounded UTF-8 single-line contents
and 24–256 characters. Descriptor checks close the path/open race. Python's
deployed Unicode 15.1 username folding remains compatible: a whole-scalar digest
guard covers every scalar value and the CLI includes non-ASCII user names.

Proof actually run:

- Locked release builds on macOS and actual Linux, warning-denying Clippy,
  shell syntax and whitespace checks passed. Linux compilation used the existing
  Rust 1.94 image with 1 CPU / 1 GiB limits and a regular-user-owned stage.
- `tests/jellyfin_e2e.py` ran as actual root on Linux: 48 complete CLI journeys
  compared independently with Python from pinned Git source
  `7d8d7f8e007696c42d77d2ca70724cc61f4c76c9`. It compares HTTP ordering and
  persisted provider state, including startup, retry, restart, partial writes,
  Unicode names, configuration preservation, duplicates, wrong versions,
  missing tasks, authentication failures, malformed JSON, non-UTF-8 HTTP 401,
  unsafe secrets, timeouts, hostile curl profile and real owner termination.
  All owned API state and synthetic secret files were removed afterwards.
- `tests/jellyfin_upstream_e2e.sh` exercised the actual pinned Jellyfin 12.1
  image at digest
  `78d3ea1207d1322471fcac39a614f004f2ccf7e878f95ab2977d752f07e4dd7e`.
  Native setup, previous-helper verification, idempotent setup, persistent
  container restart, previous-helper setup rollback and native verification
  all passed. The separate container used an internal network, no published
  ports, synthetic accounts/password, empty read-only media, disk-backed owned
  storage, user 1001, 0.75 CPU and 512 MiB / no-swap limits. Observed final usage
  was 196 MiB, with no OOM. Container, network and all product state were removed;
  a separate check found no leftovers. No production account/state was read.

The upstream fixture exposed two platform constraints before setup: host `/tmp`
is a 2 GiB tmpfs and cannot satisfy Jellyfin's 2 GiB free-space gate, so fixture
state belongs on disk-backed `/var/tmp`; health becomes available before the
public API has its version, so fixture readiness checks both. Native operations
correctly rejected transient HTTP 503 and a missing version. Those failed owned
fixtures were cleaned and the final product proof passed with explicit readiness.

## Canonical installed-helper proof

The Linux source exactly matched checkpoint `f8b4e89d`, SHA256
`17b5e3bd4cee0cf625113ca6b162686fd32bd2027b34449d75d4746f483f82f8`.
The tested Linux binary SHA256 was
`b959f97963120e38baf8dbe659ac61d4a9ebe603d7a0480e22353ab1656cb25c`.
Atomic installation at `/usr/local/libexec/arbuzas-jellyfin-bootstrap` produced a
regular root:root file, mode 0755, executable by the regular user. Native check,
idempotent bootstrap/check and previous Python verification all passed with the
actual root:root 0600 password consumed only by the running helper.

Independent before/after checks retained only hashes and account count. Complete
users/policies, server/network/encoding configuration, libraries/tasks, peer
session IDs, all example.invalid container IDs and the entire Tailscale configuration
matched. No service was recreated and no credential/session material was
exported. Removal to the prior native absence allowed the previous Python check
to succeed; exact atomic restoration, native/Python checks and final preservation
digests all passed. No installer staging directory remained.

The reviewed deployment/bootstrap/check source now selects this installed native
helper and the existing installer builds/copies it as its fifth executable.
The installer/caller fixture, root deployment contract and shell syntax passed.
The canonical scoped deployment took 123.747 seconds, including 70.623 seconds
for its existing five-helper installer. Local native hash, frozen Python hash
and uploaded source all matched SHA256
`01dba99dd0acf01a5a829ada078651f3e1bea4586752b7816ebac684161f62e3`.
The passwordless Media profile served all 17 current items and a real 1024-byte
HTTP 206 stream. Only the selected Jellyfin container changed; 14 peers,
qBittorrent settings/state and the complete Tailscale configuration stayed exact.
The retained rollback `rust-native-tools-20260930-r2` still matches SHA256
`1ce5413b1e22607c2b7ce8ea8e921cd8c73a9a974646fcf2a468e706bcbc8235`.
A comparison import had created one task-owned Python cache in that retained
tree; exact inode, one-link, digest and size checks preceded removing only that
generated file and empty directory, restoring the full original source digest.
Future comparison imports disable bytecode generation.

Root independently reran the actual current→previous→current bootstrap/check
callers and separate standard Jellyfin validation; both passed. Those checks
changed no service, route or release pointer. Evidence is in ignored
`output/rust-migration/jellyfin-native-canonical-acceptance.json`,
`jellyfin-native-root-caller-acceptance.log` and
`jellyfin-native-root-standard-validation.log`.
