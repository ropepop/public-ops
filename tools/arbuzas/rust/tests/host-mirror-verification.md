# Native host mirror acceptance — 2026-09-29

`tools/example.invalid/host-mirror.sh` now builds the workload-local native command and
executes it. Existing ops deploy/mirror commands and Pixel's tiny Python forwarder
use it. The replaced 877-line Python implementation is removed. Its exact Git blob
`1c265e3f9e8deae5d11d66443c14580a800f1a7b` is retrieved into a private disposable
directory only by the compatibility tests; it is not a runtime fallback.

Rust owns profiles, exclusions, inventories, hashes, conflict classification,
service selection, manifest updates and command validation. SSH/tar remain system
interfaces. The remote adapter contains only generated, quoted shell file
operations; there is no remote Python implementation. Private staging remains
0700/0600. Changed paths and the baseline advance only after acknowledged apply.

## Verified journeys

- `test_arbuzas_host_mirror.sh`: 160 actual old/new disposable command journeys.
  Content/mode convergence and conflicts; deletion; independent local/remote
  changes; pull-only snapshots; private permissions; host and recovery profiles;
  Pixel exclusions; affected-service mapping; rollback; malformed manifests.
  File content, modes, manifest and output are compared. Only timestamps and
  fixture-root paths are normalized. Malformed-input diagnostics are compared by
  failure outcome and unchanged state rather than Python traceback wording.
- `rust/tests/host_mirror_ssh.py`: actual SSH to example.invalid, with a test-owned
  adapter confining commands to one disposable `rust:1.94-bookworm` container,
  without network or host mounts. Both commands passed pull, upload failure,
  successful push, permissions, lost acknowledgement after apply, failure after
  the first file write, recovery, deletion, rollback, and private staging cleanup.
  Explicit SSH port and known-hosts options are checked at the adapter boundary.
  This is real SSH and remote file handling, not a separate SSH daemon inside the
  container. Native SIGINT/SIGTERM/SIGHUP after upload reap the owned transfer,
  retain the prior baseline, and remove staging. Managed symlinks are refused
  before upload. All owned containers and private local fixtures were removed.
- Actual canonical `deploy.sh mirror-audit --ssh-host example.invalid --ssh-user
  ropepop` agreed with the old command: exit 3, solely the active release snapshot
  had advanced. All 37 original local mirror files retained exact content/modes.
  No credential content was printed and no live host configuration was written.
- Actual canonical `mirror-pull` using a private disposable copy of the local
  mirror plus an unpushed synthetic edit refused the pull. Every copied file,
  release snapshot and permission was unchanged; the private copy was removed.
- Actual Pixel Python entrypoint -> ops launcher -> native read-only audit agreed
  with the old command on disposable Pixel configuration. This does not claim a
  live phone read or write; device transport and application behavior were not
  changed by the forwarder edit.
- Secret-policy, Tuvuma deployment and full example.invalid deployment contract tests pass.
  Previous helper-import assertions now exercise the actual native CLI. The
  analyzer secret mapping follows the restored dedicated `satiksme_analyzer` owner.
- Locked debug/release build and clippy with warnings denied pass. New source,
  fixtures and launchers remain owned by the normal workspace user.

## Measurements and bounds

Local macOS ARM64 audit of 80 synthetic 1KiB configuration files, 17 successful
runs each (first process invocation, then 15 warm measurements and one RSS check):

| command | first process | warm median | warm p95 | mean CPU | peak RSS |
|---|---:|---:|---:|---:|---:|
| prior Python | 70ms | 73ms | 75ms | 70ms | 28.1MB |
| optimized native | 196ms | 29ms | 33ms | 23ms | 2.8MB |

The first sample is not a cold filesystem cache. Including the canonical launcher's
Cargo freshness check gives 133ms first / 148ms median / 151ms p95 over 16 successes.
That startup regression is explained by the repeated build freshness check; it is
retained so source edits cannot silently run an old binary. No performance claim
is made for the complete SSH journey or a cold compilation. The optimized binary
used for these checks had SHA256
`5e8aee0babc23e69066273a71a87e9313e68523ba46d0eecfff52875453dfd64`.

SSH retains the existing host, port, known-hosts and transport settings. An uncertain
acknowledgement is resolved by comparing actual state, never by blindly replaying
an operation. SIGKILL or complete loss of host access cannot guarantee immediate
remote staging cleanup. Private modes protect such staging; audit and scoped
cleanup are required before an uncertain retry. Local mirror writes keep the
existing in-place copy contract; they are not claimed to be crash-atomic.

The candidate fails closed on a managed SSH-upload symlink, including one in a
parent path. Previous Python could skip a symlink archive member yet advance its
baseline. No equivalent live symlink contract is required by the canonical mirrors.
