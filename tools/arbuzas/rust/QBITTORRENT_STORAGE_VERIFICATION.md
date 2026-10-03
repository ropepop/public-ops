# Capped storage owner — 2026-09-30

The native owner is installed on example.invalid. The actual canonical
`rust-native-qbit-20260930-r1` deployment exercised the thin storage launcher,
existing-image installation, managed configuration and standard validation.
Exact old-image recovery and native restoration preserved image UUID,
allocation, payload/config paths, inode metadata, ownership, mount options,
systemd units, all 14 peer containers and Tailscale routes. The installed
root-owned 0755 binary SHA256 is
`b4edba2f4818a1f6d1557e79e18a2abac863ec850fcc36149228b141061e8abb`.
Complete actual rollout, browser, resource and cleanup receipts are in
`QBITTORRENT_RUNTIME_VERIFICATION.md`.

`arbuzas-qbittorrent-storage` owns existing-image admission, mount source and
safety options, installed policy equality, lock serialization, safe Media ignore
creation, config permissions without symlink dereferencing, mount installation
and conditional Docker no-swap stabilization. Production paths, ext4 label and
fully allocated 25 GiB geometry stay fixed. `--release-dir` supplies the actual
release-owned mount/module policy files. Existing platform commands remain small
adapters; no filesystem/storage framework was added.

New-image creation remains the former shell owner, narrowed into
`infra/example.invalid/qbittorrent/create-image.sh`. Its no-clobber hard-link installation,
owned transaction/restart and cleanup rules are preserved. It requires the same
inherited native storage lock and calls native `verify-image` for admission.
Remove this retained creator only after independent successful creation of a
fully allocated 25 GiB image. Actual host free disk was 18 GiB, so another full
image cannot currently be verified safely. No smaller production geometry or
test-only size/path flag was introduced.

Proof actually run:

- Local release build, warning-denying Clippy, shell syntax and whitespace
  checks passed. Actual Linux build used the existing Rust 1.94 image, a
  regular-user-owned stage, 1 CPU / 1 GiB and no swap; it completed in 4.04 s.
- `tests/qbittorrent_storage_e2e.py` passed 25 independent old/native comparisons
  at real process boundaries against the pinned former shell from `f8b4e89d`.
  A private mount namespace keeps real deployed image/ext4/loop/systemd metadata
  as read-only input and overlays only owned payload, config, lock and policy
  files. Covers check, Media preparation, exact ownership/modes, repeated
  application, `.ignore` links/nonempty files/directories, bad/linked volume
  markers, all five required kernel mount flags and an actual wrong filesystem.
  Negative controls assert the intended error, so a failed namespace setup
  cannot satisfy a policy refusal case.
- Actual fully allocated 32 MiB ext4, sparse 25 GiB ext4, symlink, missing and
  directory inputs are rejected independently by both image validators.
  New-image attempts execute real `fallocate -l 26843545600` inside an owned
  32 MiB tmpfs and fail before formatting. An observing adapter records that
  exact platform invocation then executes real fallocate; both owners preserve
  unknown transactions and remove their owned failed/incomplete transactions.
  This proves failure/cleanup and inherited lock delivery, not successful
  canonical-size creation.
- Actual existing-storage install used one owned Docker container, 0.2 CPU /
  64 MiB / no swap, no network, read-only root, user 1001 and no capabilities.
  Its real transient systemd scope was set to infinity as a negative control.
  Both owners changed the actual kernel `memory.swap.max` and systemd property
  to zero, retained config bytes, avoided dereferencing config links and passed
  a warm install without another reload. Transparent platform adapters scoped
  Docker enumeration to that container, suppressed global daemon-reload and
  mapped only canonical base/mount-directory permission calls to owned
  stand-ins. They did not provide a fake successful kernel receipt or policy
  result. Global reload/base-directory effects remain canonical acceptance.

All owned namespace state and the Docker container were removed; an independent
check found no leftovers. Canonical image size/allocation/ownership, mount and
marker metadata stayed unchanged. The inactive Linux build stage and repository
source are regular-user accessible. No production media or config bytes were
copied or exported.

The final marker predicate was corrected after an independent negative control:
the former `grep -Fx` refuses CRLF marker lines, while Rust `lines()` had removed
the carriage return and admitted them. The executable fixture failed on that
intended difference before the fix. The shared byte-exact line predicate now
preserves carriage returns and accepts unrelated invalid UTF-8 alongside valid
ASCII marker lines, matching the former owner. The final actual Linux run passed
27 policy comparisons, including both CRLF fields and the invalid-UTF-8 case.

The same fixture then ran nine cases through the actual thin release launcher,
for 36 comparisons in that final run. An owned private-namespace libexec adapter
records arguments and executes the actual native binary; it never supplies a
storage result. Default/explicit check, actual Media preparation with UID/GID,
warm retry and help passed. The release path contains spaces and reaches the
native owner byte-for-byte. Missing published native fails with exit127;
relative release paths, malformed UID, missing GID and unknown action fail for
their intended errors before acquiring a lock or changing payload. All owned
namespace state was removed and canonical managed metadata stayed unchanged.
The earlier actual Docker/kernel swap proof remains separate from this final
launcher run.

Final source SHA256:
`e32b9db9c09bcaefa00a2b018f286f7db2e8d1112499b43b0ec3bfc24fe07f06`.
Actual Linux fixture binary SHA256:
`68a1aace893930f1949f9eecc7e301b5c2e7ce87ae7553f42ba0d254fe3a653f`.
Actual launcher SHA256:
`0bb2518c25b2cb1697bdad11516d8127b1fbfdc2d199f4b5c7959d63b6076ba9`.
Final log: `output/rust-migration/storage-launcher-linux-proof.log`.
