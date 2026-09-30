# MeshCentral native deployment validation

Status: both native MeshCentral validation callers are installed and accepted.
The canonical standard validation passed before scoped certificate installation
and after native installation, exact old-helper restoration and final native
restoration. The existing verified HTTPS page passed after each transition.

`arbuzas-deployment-validate meshcentral-state` checks the existing fixed private
files, recursive root-owned state and account settings. `meshcentral-inspect
FILE HOSTPORT` checks the existing pinned image, root user, permission-mask
entrypoint, root filesystem, capabilities, process and log limits, temporary
filesystem, mounts, private network and published HTTPS port. It reuses the
accepted deployment validator's JSON, numeric equality and mount helpers. There
is no dependency, separate binary, configurable production path or test-only
production adapter.

The outside `/tmp/meshcentral-validation-activation.patch` replaces only the two
MeshCentral Python heredocs. Docker inspection, the actual PID1 `0077` check,
container readiness, existing HTTPS retry and remote/root execution stay with
their current adapters. The certificate candidate and its separate activation
patch remain unchanged.

`tests/meshcentral_validate_e2e.py` captures and runs the actual full probe
commands from frozen Git `af78e96f` and the outside candidate. Its independently
specified containers exercise wrong identity, image, entrypoint, filesystem,
privileges, capabilities, logging, temporary mounts, every bind access/source,
network, published ports and PID1 mask. Compatibility cases retain Python's
numeric equality, strict identity booleans, last duplicate mount, old string
membership and existing temporary-file options. They do not strengthen policy
as part of changing its implementation.

Completed evidence:

- 50 frozen/native container-boundary comparisons passed, including malformed
  input and denial cases, on macOS and actual Linux.
- 59 frozen/native private-file and policy comparisons passed in actual Linux
  root mount namespaces. Every fixture file's contents, metadata and inode were
  preserved by both checks.
- The existing 285 sibling deployment-validator comparisons passed after the
  dispatcher addition.
- Selected release build and Clippy with warnings denied passed.
- The selected Linux build used the existing 1 CPU / 1 GiB limit and completed
  in 12.85 seconds; its heavy build slot was then released.
- Shell syntax, outside patch application check and Git whitespace checks passed.

The Linux root fixture requires a private mount namespace different from PID1's
namespace before binding owned directories over the fixed production paths.
It tests private file ownership/modes, links, missing and special files,
recursive state, byte filenames, account/password/session/MFA policy and
malformed input. Both old and native probes must preserve inode, mode,
ownership, link count, size, contents and modification time of every fixture
object. Actual configured read-only native `meshcentral-state` and
`meshcentral-inspect - 28443` both passed, as did the real PID1 `0077` check.
Private-file digests/metadata, all state metadata digests and the active old
certificate helper digest were byte-identical before and after this proof.
The subsequent canonical installed acceptance is recorded below.

Read-only actual-host baseline is in
`output/rust-migration/meshcentral-validation-live-baseline.txt`. It records
only private-file metadata/digests and state metadata digests; private values,
database contents and user records are not output.
The corresponding after-proof file matches it exactly. Linux fixture JSON,
configured native result and build log are under that same output directory;
stderr was empty. Owned fixture mounts and temporary files are gone. The
retained selected ELF is regular-user owned `1001:1001:0755` under
`/tmp/netdata-native-fixture.HVxS2S`; local source, tests and outputs are
`501:20:0644`.

Candidate identities:

- Mesh validation module:
  `10be5e0af5254074701027e42ca6fda20112e9abeafe1261a12cf7bf802e1529`.
- Outside validation activation patch:
  `09b3284943faacd52e2875539a70d4438e90ceda22aa6d3b41f8e1790bb8b452`.
- Actual Linux fixture validator ELF:
  `1156f3c28a99fd4a21ed78c06a9c7df2bda73863109813208769d9041ee9b666`.
- Preserved certificate source:
  `f75cf72ef2406620d15922595bd5f4d7594496229db651927e3df126a7d5a523`.
- Preserved certificate activation patch:
  `2399330e6b3a699c2b77ad15d66304f8f58fe4455a232dd9b86a5e84bcb556a7`.

Canonical install-config-tools used clean checkpoint 2cb5a137, through the
public owner's serialized installation. Actual installed validator SHA is
437a9bf408944e5a1bd31331f87ff63157a10f5b05544d8674d6785ee3f7fa41, root0:0:0755.
The current native state/container/PID1 checks passed before certificate
mutation. Repaired caller checkpoint d3f3195a then ran the standard targeted
Mesh validation before and after each ordinary native/old/native renewal;
all four complete standard validations passed. This exercises the actual
installed helper and current full caller, not a substituted probe.

Mesh certificate source/ELF identity, ordinary not-due behavior, exact old and
native rollback receipts and complete peer/route/release/private digest
preservation are recorded in MESHCENTRAL_CERT_VERIFICATION.md. Root's actual
Brave page at https://mesh.jolkins.id.lv:28443/ rendered the verified HTTPS login
form after all three transitions. No signed-in management session was available
in that task tab, and no authenticated management action is claimed. All output
receipts are regular-user readable; private rollback certificates stay root700.
The replaced two Python validation bodies are absent from the current caller;
frozen Git af78e96f remains the independent compatibility oracle.
