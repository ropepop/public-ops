# Native private upload finalization

Status: the repaired canonical caller and installed Linux helper passed actual
SSH upload, cancellation, cleanup and retry proof at clean checkpoint
`302eb188cd15a6dc70ff3804927e970bf123bfeb`. Actual SSH testing first found a
partial-publication defect in both the frozen Python owner and the initial
three-argument native owner. The five-argument repair prevents that publication.
This review lane has made no production configuration or helper changes; root
owns canonical installation and shared-helper rollback/restoration.

`deployment_upload.rs` SHA256
`3327bf6f8b638e46db325d3bfc39476611a4ec427b6028e864ded64e81b122ce`
is a selector in the existing deployment validator. Its independent oracle is
the actual Python body in `b4b1aff2:tools/example.invalid/deploy.sh`.

Both owners require a non-symlink directory with exactly 0700 permissions, a
regular non-symlink payload with exactly 0600 permissions, and an absent or
regular non-symlink destination. They replace by rename, apply 0600, and verify
the resulting regular private file. The existing SSH caller creates staging in
the destination directory, waits for `cat` to finish, and owns EXIT/HUP/INT/TERM
cleanup. The repaired native command additionally verifies the original source
length and SHA256 before rename. It uses the same SSH transport and streaming
SHA256 dependency already installed in this package. No power-loss durability
guarantee is claimed. A cancellation after successful rename can have a complete
published file even if acknowledgement is lost; a failed acknowledgement alone
does not prove that publication failed.

The current caller checks the finalizer's regular/nonlink executable identity
and `upload-finalize STAGING_DIR SOURCE DESTINATION LENGTH SHA256` help ABI before umask,
mkdir or any staging/payload write. Full deployments move their existing
conditional generic helper installation before release upload. That installer
bootstraps via its existing raw source-tar stream, independently of this upload
function. Fast paths which reuse installed helpers fail closed before upload
filesystem effects when the command ABI is missing. The local caller first
builds the existing helper from current source and uses its `upload-receipt FILE`
command to read the complete regular source. A failed build or malformed receipt
fails before SSH and any remote write. There is no Python fallback.

Standalone Netdata already builds a private finite native stage. Its upload
passes that stage's validator as the optional third argument; the uploader
quotes and preflights it through the same gate. This executes as the normal SSH
user and does not publish generic helpers or prematurely replace the scoped
Netdata owner. The stage root comes from mktemp0700 and a regex-fenced canonical
builder result; the artifact is built by the same user and checked as a regular
nonlink executable. The default finalizer remains the installed root-owned
validator. This addresses the concrete first-use Netdata ordering dependency
without an extra build or cache.

## Executed proof

`tests/deployment_upload_e2e.py` passed 24 frozen/native filesystem cases and 19
actual shell-expanded caller cases with a local SSH adapter. These include:

- Complete binary and empty payload publication, existing-file replacement,
  private permissions, Unicode names, malformed types/modes and link denials.
- Real 16-byte RLIMIT_FSIZE failure in the caller's `cat`: old file bytes and
  mode preserved, staging removed, and a subsequent complete retry succeeds.
- Ordinary process-group SIGTERM through the local SSH adapter during partial staging receipt, for
  absent and existing destinations: no partial final publication, staging
  cleanup and a successful complete retry for both frozen and native callers.
- Truncation and same-length corruption: the frozen owner publishes the changed
  bytes, while the repaired native owner rejects them and preserves the previous
  destination. Invalid length/hash and obsolete three-argument calls also deny.
- Compiler failure and three malformed receipt outputs before remote writes.
- Missing/wrong help ABI before any destination-directory creation, and a
  finite staged helper whose path contains spaces, an apostrophe and a newline,
  with the default installed path absent.

The wrong-help and malformed-receipt executables are negative preflight adapters.
SSH execution and Cargo invocation are adapters in these local caller cases;
successful receipt generation and finalization execute the real compiled helper.
These cases do not prove SSH-channel cancellation.

The actual current upload function was then loaded with its actual
`run_ssh`, `remote_target`, `remote_shell` and `shell_quote` functions and the
explicit `user@example.invalid` target. The installed d78 helper lacks the new
ABI. Upload to a previously absent finite path beneath
`/tmp/upload-native-abi-review-<owned suffix>/never-created/file` failed with the
expected prerequisite message. A separate actual SSH check proved the entire
remote parent path still absent. No remote file/directory was created.

Procedure: load only those canonical functions; assert a unique owned target's
parent absent; prove the installed help lacks the signature; invoke actual
`upload_remote_file` with a small owned regular local payload; assert nonzero;
recheck the parent absent. The local payload directory was removed. Receipt:
`output/rust-migration/deployment-upload-real-ssh-abi-denial.log`.

The first installed native owner at `1d765c8f` accepted full binary SSH uploads.
Actual cancellation testing then proved an EOF-completeness bug: terminating
the owned local SSH process after partial remote receipt allowed `cat` to see EOF
and publish those partial bytes. Paired frozen/native controls both replaced an
owned existing destination with 34 bytes, SHA256
`805c3350a9db75eb287abd024dae1f6b793df21dabc36fdaca79f9663ce72b88`.
The prior complete file SHA256 was
`31e9b4821cae4b8b9d4f01b0a929bba1be80ae63810d487815d55a1d002c12f8`.
Both resulting files were owned by the normal SSH user at 0600. Staging and the
observed owned cat/shell processes were gone. Readback established publication
before cleanup; no ambiguous upload was retried. The owned directory was removed.
Receipt: `output/rust-migration/deployment-upload-real-ssh-EOF-control.json`.

## Repaired actual SSH acceptance

Root installed the clean `302eb188` package through canonical
`install-config-tools` in 1m51s. The installed validator's real `upload-receipt`
reported 3,662,536 bytes and SHA256
`fab2ad4ab66cb639a83146ec98e66e0119e43ca1cb690a53ffa45888725337f7`.
The actual caller source SHA256 was
`1150f91e593f9ea97c4690ee7cc976df66c0b0b14f5e0128490afced33127540`.

The real SSH fixture loaded only canonical `require_cmd`, `remote_target`,
`run_ssh`, `shell_quote`, `remote_shell` and `upload_remote_file` from that clean
source. It used the existing SSH configuration and explicit
`user@example.invalid`, without a transport substitute or root operations.
The eight recorded scenarios passed:

- Binary upload: 94,208 bytes, exact SHA256, normal-user ownership and 0600;
  6.094s including the first source-fresh local helper build, then replacement
  0.309s. Empty-file upload passed in 0.319s.
- Two interrupted uploads used the same finite 128 MiB regular local source.
  Actual remote partial receipts of 14,221,312 and 12,451,840 bytes were observed
  before ordinary owned local process-group STOP/TERM/CONT. The absent target
  stayed absent; the existing target retained its exact previous bytes and 0644.
  Private staging disappeared and both observed cat/shell processes exited,
  checked with their process start times. Only then were complete retries made;
  they passed in 0.308s and 0.445s. Full cancellation/readback/retry scenarios
  took 2.183s and 2.282s.
- A private staged helper with spaces, an apostrophe and a newline in its path
  worked with the default install path absent, 0.359s.
- The retained three-argument native artifact failed the new ABI preflight
  before creation of an absent remote parent, 0.284s.
- The installed Linux helper also passed all 24 filesystem/receipt cases and
  19 shell-expanded caller cases in 2.359s. These nested caller cases have local
  SSH/Cargo adapters; their receipt/finalization ELF is the actual Linux helper.

Readback and quiet-process proof preceded every interrupted-upload retry. All
successful files had exact bytes, UID/GID 1001:1001 and 0600. The owned root
`/tmp/deployment-upload-receipt.qWB5iO` was checked as regular-user-owned 0700
and removed with a fenced cleanup. There was no leftover owned child or staging.
Receipt: `output/rust-migration/deployment-upload-real-ssh-receipt-acceptance.json`;
its stderr file is empty. These timings are individual journey samples, not
whole-journey p95/p99 estimates. Root records all-production peer and shared-helper
old/final restoration separately.

Source, tests, runner scripts and receipts are regular-workspace-user owned and
readable; local receipts are UID/GID 501:20, 0644. No precise syscall interception
or alternate transport was used. The live read/test lane is released.

## Shared installation and restoration

Root installed the exact clean `302eb188` source through the canonical
`install-config-tools` entrypoint; its established Linux builder completed in
111 seconds. The final validator is root-owned 0755. Seven other shared helper
ELFs remained byte-identical. Root then restored all eight exact retained old
helpers and restored all eight exact repaired native helpers using the existing
private staging, complete preflight and rename contract. Both snapshots remain
regular-user accessible as paired rollback artifacts.

The all-16 read-only receipts before installation, after installation and after
final restoration match after sorting Docker's unordered mount arrays. Container
and image IDs, restart counts, selected start time, resource/security settings,
mounts, routes, release pointer and secret metadata did not change. Receipts are
`upload-receipt-all16-installed.json`, `upload-receipt-all16-final-restored.json`,
`upload-receipt-paired-helper-hashes.log` and the two restored-helper logs in
`output/rust-migration/`. Saved Brave Train and Satiksme sessions reloaded, served
current Riga schedule cards and retained the existing incident detail.

The old standard validation passed in 42.245 seconds. Two final native standard
checks failed on separate Train OPTIONS transport reads (48.181 and 70.710
seconds); Satiksme checks passed. The public-validator ELF is unchanged across
these phases, and an independent curl probe also encountered a TLS EOF. This
transport failure is under investigation; the entire final standard check is
not claimed passed. It does not erase the actual upload/cancellation/rollback
proof above or prove that the service selector caused the failure.
