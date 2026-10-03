# Native Netdata dashboard policy

The Rust dashboard helper is installed at the existing command identity
`/usr/local/libexec/arbuzas-netdata-native-dashboard.py`. The existing root
oneshot, arguments, upstream Netdata package and dashboard assets stay the same.
The replaced Python source and its private-function tests were removed after
canonical acceptance. The independent full CLI reference remains frozen in Git.

The owner manages the responsive viewport and two manifest-selected assets in
four upstream HTML entrypoints. It plans every entrypoint before publishing,
preserves an upstream responsive viewport, refreshes only its bounded managed
block and replaces each changed file atomically. Retry and removal use the same
owner. A terminated multi-file call can leave completed entrypoints alongside
unchanged ones; a retry completes the call without publishing partial HTML.

## Current proof, 2026-09-30

- Local locked release build and Clippy with warnings denied pass. Actual Linux
  release build passes under the existing 1 CPU / 1 GiB cap, running as the
  normal host user, in 66 seconds. This is a disposable build measurement, not
  an installed-helper or dashboard performance claim.
- `tests/netdata_e2e.py` runs both public CLIs against separate real files.
  All 67 cases pass on macOS and actual Linux: apply/check/remove/retry, exact
  managed bytes, upstream viewport preservation, malformed/unsafe manifests,
  Unicode boundaries, universal newlines, symlinks/FIFOs/hardlinks, metadata,
  all-entrypoint planning, best-effort behavior, CLI parsing and actual
  `RLIMIT_FSIZE` short writes with destination preservation and cleanup.
- `tests/netdata_linux_e2e.py` adds seven root fixture groups. The actual
  configured Netdata v2.11.0 HTML and manifest/assets recover exact bytes after
  remove/apply for both owners. Root/group and kernel special-mode behavior
  match. Real unprivileged chown, parent-write and final-read denial preserve
  every destination. Real SIGTERM after observing a staged file leaves only
  complete original or updated destinations; apply/check/retry/remove recover
  exact original bytes for both owners.
- The candidate's read-only `check` against all four actual
  `/usr/share/netdata/web` entrypoints reports `managed-responsive`.
- An owned transient oneshot with the existing `ProtectSystem=strict`,
  `ReadWritePaths`, `ProtectHome`, `PrivateTmp` and `NoNewPrivileges` properties
  successfully applies and checks the candidate. Its HTML returns exact
  configured bytes with `0:0:644` metadata. Both disposable runtime directories
  are removed. The retained build stage is `1001:1001:700`, and its executable
  is `1001:1001:755`, accessible to the normal host user.
- `tests/netdata_deploy_e2e.sh` executes the frozen and native setup/restore
  callers on owned files. Native build failure leaves the old owner and HTML
  intact; staging precedes the rollback snapshot. Installation publishes the
  native bytes at the existing `.py` command path, preserving a held-open old
  inode. Explicit rollback and a late upstream restart failure both restore
  exact old helper/HTML bytes. The unit and single-file backup identity stay
  unchanged; unrelated route mutation is rejected by the fixture adapter.
- The real generic-installer fixture explicitly proves that successful and
  failed unrelated helper installations preserve the active Netdata `.py`
  owner byte for byte. The package stages eight artifacts; only seven generic
  helpers are published by that path.
  Netdata publication is confined to its scoped rollback transaction.

The frozen reference is the existing Python owner at Git `01caa654`. The pinned,
already cached `unicode-general-category = 0.6.0` table plus Unicode 15.1's CJK
extension keeps deployed Python 3.13's letter/number/underscore boundaries.
Rust regex boundaries would also treat combining marks and connectors as word
characters and can miss an existing viewport; the executable fixtures cover
that concrete mismatch and Python's additional whitespace/case behavior.

Ignored proof outputs under `output/rust-migration/` include
`netdata-native-local-parity.json`, `netdata-native-linux-parity.json`,
`netdata-native-linux-owned.json`, `netdata-native-configured-read.log`,
`netdata-native-oneshot-sandbox.log`, `netdata-native-deploy-fixture.log`,
`netdata-native-sixth-installer-fixture.log` and the build/Clippy logs.

## Canonical acceptance

The parent installed and restored the exact scoped native helper, digest
`e86ee1ad7c789e0f1bf32d56db82d5fd84f61abcde91172f273655f75dd96c3b`.
Its real Python rollback and native restoration both passed full standard
validation, preserving the unit, four HTML files, build assets, routes, current
release pointer and all sixteen Compose container identities. All four managed
entrypoints returned HTTP200 with one script and one stylesheet. The actual
existing-profile Brave console displayed current CPU, memory, network and disk
charts. At a verified 390-pixel viewport, the normal anonymous console rendered
live charts, opened its mobile metric navigation, and filtered 382 charts to32
CPU results. The managed assets were active, console warnings/errors were empty,
and the latest chart timestamp advanced through05:42:03 Riga. The temporary
viewport was reset and the task-owned mobile tab closed. A local screenshot is
`output/rust-migration/browser/netdata-native-mobile.jpg`.

The real working-Python rollback and native restoration were exercised before
removing the current Python owner. The canonical restore consumes its input
snapshot. Two subsequently retained snapshots are
`/var/backups/arbuzas-netdata-working-python-20260930` and
`/var/backups/arbuzas-netdata-working-rust-20260930`; their surrounding configured
state is identical to the proven round trip. Copy a snapshot before restoring
it. The working Python helper digest is
`a0fd68c444e0859a41758b214f20216d894880d0aafe06c5cc6524d905eb016d`.
Backup roots remain0700 and the installed helper is root-owned0755.

Twenty-five alternating actual full CLI read-only checks measured native first
call13.715ms, warm median8.993ms/p9510.502ms, maximum RSS11,796KiB; the former
owner measured158.097ms, warm median116.974ms/p95151.619ms, maximum RSS16,556KiB.
Median CPU was8.55ms versus115.776ms. These measure the helper only. Cold scoped
installation took approximately147s between the recorded command boundaries;
no whole-dashboard performance claim is made. Retained live logs include
`netdata-native-install.log`, `netdata-native-real-rollback.log`,
`netdata-native-real-restoration.log`, `netdata-native-retained-rollback.log`,
`netdata-native-readonly-timing.json` and `netdata-native-http-final.log`.
