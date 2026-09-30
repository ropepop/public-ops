# Native MeshCentral certificate renewal

Status: the native helper is installed and accepted. The actual canonical
scoped installer, ordinary pinned Certbot renewal, exact old-helper rollback
and native restoration all passed, including standard validation and the
existing verified HTTPS page. No certificate issuance was forced.

The owner keeps the pinned Certbot Cloudflare image, domain/certificate name,
credential normalization, private state paths, RSA issuance settings, renew
selection, Compose project/config identity and conditional MeshCentral restart.
Cryptography, DNS and ACME stay in upstream Certbot/Docker. A run-owned cid file
binds interrupted/failing container cleanup to the exact container created by
that attempt; a conflicting container name never authorizes its removal.

Both certificate files are fully staged before publication. If the private-file
rename fails after the public-file rename, the prior public bytes and metadata
are restored, and MeshCentral is not restarted. SIGTERM stops the owned Docker
command, removes only the run-owned container ID, and releases the lock.
SIGKILL can still leave the existing directory lock behind, as it does for the
old owner; the candidate makes no automatic stale-lock recovery claim.

## Actual proof, 2026-09-30

- Local locked release build and Clippy with warnings denied pass. Selected-bin
  Linux release builds use the normal host user and existing 1 CPU / 1 GiB cap
  with Rust 1.94-bookworm and -j 1. Initial build took 2.07s; final cached repair
  took 1.45s. The regular-user-owned stage is /tmp/netdata-native-fixture.HVxS2S.
- tests/meshcentral_cert_e2e.py invokes the frozen af78e96f owner and the actual
  ELF at fixed production paths inside private Linux mount namespaces. Only
  Docker is doubled; actual kernel mounts, FIFO behavior, GNU install,
  permissions, file writes and process interruption are exercised. All 24 CLI
  cases pass, with no real DNS/ACME/container/service effects.
- Normal issuance and renewal use the exact pinned image and policy; credentials
  are CR/LF-normalized into root 0:0:600 and never enter argv. Public/private
  outputs are root 0:0:644/600. Existing directory ownership is preserved while
  modes become 700, matching actual GNU install behavior; newly created private
  directories are root owned. Unconfigured/failed Compose discovery skips
  restart, and a held lock causes a no-effect return.
- Actual RLIMIT_FSIZE short writes demonstrate the old owner leaves a changed
  public certificate, while the candidate preserves the complete previous pair
  and cleans staged files. A real private-file bind-mount rename failure
  independently proves second-publication rollback and zero restart.
- A missing credential leaves the old directory lock behind; native cleanup
  releases it. The initial native implementation hung on a FIFO credential
  where the frozen -s guard rejected it. The negative control reproduced that
  failure before adding the regular/nonempty-file gate; the repaired FIFO
  invocation fails before Docker and leaves the prior pair intact.
- During an interrupted Docker adapter, the old shell still waited at 1.5s and
  required fixture cleanup. The candidate exited in 0.143s with no running owned
  child, no lock or cid stage, and its exact previous certificate pair.
- All fixture mounts/processes and disposable containers are gone. Synthetic
  root-owned files are restored to normal-user ownership before cleanup.
  The retained stage and local source/logs remain user accessible.

The separate tests/meshcentral_deploy_e2e.py fixture invokes the actual frozen
and proposed deployment functions at their fixed paths in private namespaces.
Its 19 caller journeys pass: full frozen/native selected installation, frozen
unrelated overwrite negative control, native unrelated no-op, generic eight
helper publication and actual ELF help/byte receipts, failed build/ELF/unit
preflight, busy renewal/unsupported timer state, real tmpfs ENOSPC and unit
bind-mount EBUSY publication failure, failed Certbot and late service result,
and explicit active/inactive/previously absent owner rollback. An unexpected
helper symlink is rejected without changing its target. A held open file
retains its previous owner bytes during atomic publication. Timer state,
previous certificate bytes and root metadata are restored; unchanged units and
certificates are preserved. The old-helper rollback intentionally changes only
its nonsecret mode from 0750 to 0755, making it accessible to the normal user.

An additional actual tmpfs ENOSPC failure during restoration reproduced a
draft Bash error: conditional invocation suppressed errexit, allowing a failed
copy to publish an empty helper. The negative control is recorded in
output/rust-migration/meshcentral-restore-enospc-negative-control.log. Explicit
write/rename/status guards now stop restoration before publication and retain
the complete native helper plus private backup. The fixture frees only its
owned fill file, then restores the exact prior owner/certificate pair and timer
state. When restoration cannot complete, the installer reports the retained
backup path for attention; it does not claim a successful automatic rollback.

The candidate native command is root 0:0:0755 and actual ropepop can read/run
its help command. Current private MeshCentral validators constrain the secret
and state objects, not this nonsecret helper, so no new ACL/package dependency
is required. Root-owned private rollback snapshots are mode 0700 because they
contain the private certificate. Fixture-created root files are returned to the
normal user before cleanup. Owned test mounts/processes and per-invocation temp
stages are gone; the regular-user build stage remains available.

The current installer stages ten package artifacts while the generic installer
publishes eight selected helpers; Netdata and MeshCentral publication remain
scoped. After the public validator addition, all 19 current/frozen caller
journeys passed again with actual eight-helper byte, root ownership, mode and
ELF help receipts. Generic publication preserves the Mesh helper's inode and
bytes and creates no Mesh rollback snapshot or service effect. The frozen
certificate activation patch remains
/tmp/meshcentral-native-activation.patch, with an inspectable complete candidate
at /tmp/meshcentral-native-deploy.sh; its SHA remains
2399330e6b3a699c2b77ad15d66304f8f58fe4455a232dd9b86a5e84bcb556a7.
The latest caller fixture uses the current deployment source by default and
retains the frozen af78e96f old owner. Native macOS Bash syntax passes.
The Linux caller fixture strips only the macOS tar metadata option while
preserving real source/archive transport, root install/rename and CLI behavior;
Docker build/Certbot, systemd and SSH are owned adapters, not live host effects.

Tested native source SHA is
f75cf72ef2406620d15922595bd5f4d7594496229db651927e3df126a7d5a523; the actual
Linux fixture ELF SHA is
e55cf9a3e63f003a426953be4472f4315a69bfd3a17b4e7fe852e58619823f00. The same tested
source and exact ELF were subsequently accepted in the canonical installation
recorded below.

Read-only live baseline and after-proof checks retain helper SHA
22075a4ef69a520aba87cd2164be491ed39bb4924c497d596f9618faf41816ca and public
certificate SHA 773fbd807c215af16cfc03ff89381d7e692c70fa0a6fbc13585b183b7f9e8983,
with original helper/public/private metadata 0:0:750/644/600. The actual timer is
active and its previous service result succeeded; the certificate is valid from
2026-08-10 through 2026-11-08. These are read-only current-state observations,
the baseline preceding the canonical acceptance below.

## Canonical installed acceptance, 2026-09-30

The source package was the clean immutable 2cb5a13795c8acd1e01564b223c17ec5ea23f7b9
checkpoint. The ten-artifact canonical build used 1 CPU / 1 GiB / -j1 and took
107 seconds (111.13 seconds for staging plus the failed caller assembly). It
completed before a macOS Bash3 caller defect stopped snapshot assembly without
stopping the timer or publishing the helper. A quoted command-substitution
heredoc containing case-pattern closing parentheses expanded remote variables
locally. The exact negative control produced `path: unbound variable`.

Checkpoint d3f3195ad78f7256e9fdda36fd24b811baf863cf replaces only the two timer
case guards with explicit variables and equivalent allowed-state comparisons.
The persisted `meshcentral_deploy_e2e.py --assembly` invokes the actual eleven
functions: frozen Bash3 fails, repaired Bash3 produces five scripts, and the
snapshot bytes match actual Linux assembly. All 19 actual Linux caller/failure/
rollback cases passed with the repaired source, including unsupported timer,
busy renewal, ENOSPC, publication failure and exact restoration. The frozen
2399330e certificate activation patch and f75cf72e native source stayed exact.

The one completed stage was resumed after verifying unchanged Mesh source,
its included atomic-file module, Cargo manifest/lock and units. Its actual ELF
SHA is e55cf9a3e63f003a426953be4472f4315a69bfd3a17b4e7fe852e58619823f00.
The actual repaired canonical preflight/snapshot/install/restore functions
published only Mesh; this finite continuation introduced no cache or alternate
transport. Resume and ordinary service completion took 9.74 seconds. The
installed command is root 0:0:0755 and ropepop can read and run its help.

Native, exact old and restored native owners each ran the ordinary existing
renewal once. The certificate remained more than 30 days from expiry; pinned
upstream Certbot reported `Certificate not yet due for renewal` and
`No renewals were attempted.` Every service result was success/0, the timer
remained enabled/active, and no lock, owned container/cid or staged artifact
remained. All three canonical standard Mesh validations passed. Root reloaded
https://mesh.jolkins.id.lv:28443/ after each and observed the username/password/
LogIn form over verified HTTPS without a security interstitial. No existing
signed-in session was available in that task tab; no credentials or
management actions were inspected or performed.

Each transition preserved all 16 container IDs/images and all 15 peer start
times, the complete Tailscale Serve document, current release
rust-native-phonebridge-20260930-r1 and its full content digest
f407c2bb1e079aa9a0bbcf4e36db03380e43c4b37e877f0b20a1ef33708d54ef.
Configuration, credentials, certificate bytes/SAN/validity, systemd units and
all eight generic helper bytes/modes stayed exact. Only the configured existing
Mesh container start time changed, as both owners restart it after ordinary
successful renewal even when the certificate is not due. Certificate
publication times/inodes are not claimed unchanged.

The canonical ready rollback copies remain private root 0700 at
/tmp/arbuzas-meshcentral-rollback.S2VKsE (old) and
/tmp/arbuzas-meshcentral-rollback.L6MTnn (native); they include a private key.
The old helper restores exact 22075a4e bytes, with intentional 0750->0755
nonsecret readability. Only the failed attempt's proven empty root700 backup
8RKptd was removed. Logs, digest-only receipts and source are regular-user
readable; no secret contents were logged. The production/heavy lanes were
released after final native validation/browser acceptance.

Evidence is output/rust-migration/meshcentral-canonical-* plus the Bash3
negative/control/repair and real Linux caller logs. Current source traces find
no production caller or direct CLI contract for renew-cert.sh: only frozen
Git af78e96f oracles and fixture-owned historical release construction remain.
The obsolete current source was deleted after these checks while retained Git,
historical releases and the exact private rollback copy keep old-owner proof.
