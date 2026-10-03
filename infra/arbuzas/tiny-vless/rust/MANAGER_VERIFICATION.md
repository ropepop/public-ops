# Native manager verification — 2026-09-30

The `tiny-vless-manager` replaces the complete six-action Python manager
contract and is active on example.invalid in `rust-native-tiny-20260930-r2`.
Actual scoped deployment, historical rollback and exact native restoration
passed full validation and all five real matching-Xray tunnels. The normal
100-Mbit policy, five-profile topology,
ports, subscription identity, certificates and resource caps are unchanged.

Finishing criteria are: actual old/native CLI parity; populated SQLite backup,
profile-floor preservation and rollback; the existing single lock; secret-free
output and child cleanup; exact release artifacts with failure-safe cache;
real host validation; then a scoped native deployment, full validation and
rollback/peer/cleanup proof. Historical releases without a Rust manifest retain
only their frozen Python manager until those releases are retired.

## Completed process and storage proof

`tests/manager_e2e.py` runs both the frozen manager from clean ops checkpoint
`2bb58075c1b537676b9ee3c1d71831ce68d08937` and the actual rebuilt Linux native
program. It refuses to run outside a marked disposable container. All fixed
production paths refer to that container's private filesystem/network; no root
path overrides or testing hooks were added to the production manager.

The working Python owner and its superseded internal-mock upgrade test were
removed after real deployment/rollback acceptance and caller tracing. The
baseline remains independently recoverable from fixed Git history, rather than
from a mutable current-source copy:

```sh
tiny_oracle=$(mktemp -d)
git archive 2bb58075c1b537676b9ee3c1d71831ce68d08937 \
  infra/example.invalid/tiny-vless | tar -xf - -C "$tiny_oracle"
```

Pass `$tiny_oracle/infra/example.invalid/tiny-vless/manage.py` and its parent directory
as the fixture's third and fourth arguments, after the actual Linux manager
and policy binaries. Run only inside its marked disposable Linux root. The
62 CLI journeys retain the former upgrade test's floor, schema, counter,
WAL/SHM and restore-order coverage with actual populated SQLite and process
effects. Current-source deploy/config/validation callers choose the native
artifact; retained historical releases keep their own frozen Python owner.
The same 62 journeys passed again after current-owner removal, using that
byte-exact Git oracle (SHA256
`c75379e2053e9a7a3fa986d2f3f125bfd1c5c3c5fa5c91efd1a1661e3b281394`).
The owned Linux container mounts the fixture's `veth-fixture/ifindex` containing
42 read-only at `/sys/class/net`, matching the controlled Docker iflink receipt;
it does not bind the host's runtime/config/database paths. Its process child
tracing capability applies only to this disposable test container.

The 62 current journeys passed. SQLite databases, backup API, transactions,
files, ownership, modes, links, locks, curl and loopback HTTP are real. The
Docker/systemd/iptables/tc/Tailscale command executables supply controlled
platform receipts; the separate `kernel_e2e.sh` owns actual Linux network
policy effects. This process proof does not substitute a mock VPN for deployed
client acceptance.

The journeys cover healthy fast/standard/full validation and distinct denials;
all five populated profiles and a shared subscription; schema growth and live
traffic counters; unchanged existing Reality floors/private keys; preserving
26.7.11's implicit floor before upgrading; semantic profile changes triggering
actual database/file/container rollback; deferred failure and explicit rollback;
WAL/SHM cleanup before database replacement; old/native rollback-record
cross-use; adopt failure restoring displaced secrets/links/files; the nine-file
native policy transaction restoring both launchers and its binary; real lock
exclusion; protected HTTP byte parity (including binary bodies and Latin-1
headers), concealment and privacy headers; private URL absence from curl argv;
parent termination stopping curl; and invalid pending records failing before
platform effects. Review found that a symlink record without an explicit payload
encoding was accepted by native before effects; the old/native actual CLI proved
the difference, the guard was repaired, and both now reject it without stopping
the container or replacing the database. Missing CLI option values were proved to differ from the
baseline, fixed and checked again at the process boundary.

The pending record remains version 1. Its reader accepts only the exact original
eight managed paths or the exact new nine paths, with the native policy binary
as the ninth. This allows a current native release to safely finish a pending
transaction written by the old manager. The policy binary is snapshotted and
restored with its launchers. A historical source bundle keeps its original
eight-path contract.

## Live timer safety at actual staging boundaries

The managed-file metadata order remains unchanged. Installation stably places
its native policy artifact first, ahead of either thin launcher. Captured
snapshots reverse this installation order on failure, so the former launchers
are restored before the binary is removed or reverted. Loaded pending records
retain sorted ordering; their reverse restore also puts `/usr/local/sbin`
launchers ahead of the `/usr/local/libexec` artifact.

An owned Linux child is paused by the fixture at each actual managed publication
syscall, without a production hook. Its active timer launcher runs against the
independent healthy limiter command fixture at every boundary. The former order
was proved to invoke a new launcher before its artifact existed (exit 127).
A failed later source read proves reverse restore safety. The fixture also
checks that atomic publication closes the fully synced, owned writable file
before rename; otherwise Linux can reject a concurrent executable with
`ETXTBSY`. These checks concern real files, syscalls and launcher execution;
network command receipts are controlled and the separate kernel proof owns
actual shaping effects.

## Completed release-cache proof

`tests/manager_cache_e2e.py` executes the actual canonical deployment cache helper
inside another marked disposable Linux container. It uses the already-built
real Linux ELF pair as its controlled compiler receipt; source hashes, exact
binary receipts, install, owner/mode checks, hardlinks, atomic replacement and
signal handling are real.

All 16 journeys passed: absent and corrupt artifacts; omitted receipt entry;
non-ELF artifact even with a matching receipt; unsafe mode; source change;
unchanged-source reuse; retained hardlink/inode preservation; compile failure; bad compiler ELF rejected before publication;
partial install failure; SIGTERM cleanup; and symlink source/cache rejection.
The source digest includes the exact builder identifier. The artifact receipt
must match a fresh digest of both named binaries, including their exact names.
All files are staged before replacement and the source receipt moves last.
All 16 journeys were rerun successfully against the integrated `deploy.sh`
before the immutable live checkpoint.

## Completed caller proof

`tests/manager_caller_e2e.py` runs the actual canonical deployment caller inside a
marked disposable Linux container. Its SSH adapter executes the real source
queries; owned native/historical executables record the actual arguments. All
21 journeys passed: each of the six actions through both source contracts;
current-link canonicalization; failures in either SSH query; failed native
preparation; symlink, dangling and directory manifests; and absent source or
artifact. Transport and preparation errors cannot choose the historical owner.
All 21 journeys were rerun successfully against the integrated caller before
the immutable live checkpoint.

## Completed real host read-only proof

The final rebuilt native candidate ran:

```sh
sudo /tmp/tiny-host-native.sIBW5N/target/release/tiny-vless-manager \
  validate --source-dir /etc/example.invalid/current/infra/example.invalid/tiny-vless --level full
```

It passed the real current historical eight-file bundle: SQLite integrity;
five enabled inbounds, five attached enabled clients and one subscription;
exact container/project/image/resources/mounts/listeners; current canonical
secrets, certificates and compatibility links; all managed hashes; actual
protected canonical/legacy HTTP body parity, headers and 404 denials; Nginx
limits; actual firewall rules; the current veth's bidirectional 100-Mbit shaping
and scheduled timer; and Tailscale target routes plus unrelated routes.

The production container remained `fb9966d0c5f0`, up for 29 hours. No backup,
pending transaction, config/secret change, recreation or live network policy
write was performed. The same manager lock remained root:root mode 0600.
Only fixed public labels and managed source hashes were printed; no private
configuration, profile links, subscription identity or protected response body
was logged. Build/test artifacts in the shared host stage are ropepop-owned
and user-readable; local logs and this source are regular-user owned.

## Actual scoped deployment and rollback

The immutable release source is clean ops checkpoint
`e51fae56f9adf2334c5ab4640970ecf6d8b1b670`, source SHA256
`7efd7ab5bb920dcbafcb87f928281bc8b9e212aedb00abaed524b458f418024f`.
It was built from a temporary detached clean clone with the current local-first
mirror; the immutable bundle was copied to the canonical user-owned release
directory. `rust-native-tiny-20260930-r1` is an inert earlier source bundle and
was not reused after source changed.

Two actual macOS Bash 3 failures were found before VPN recreation: empty Compose
scope expansion, then parsing a case pattern inside the literal remote helper.
Both were reproduced through the real local shell and narrowly repaired by
the deployment owner. Empty-scope zero-effect and exact literal-helper emission
checks passed before this fresh release.

| Actual operation (Riga, 2026-09-30) | Result |
| --- | --- |
| Scoped native deploy, 04:53:07–04:57:28 | Full validation and commit passed, 261.255s cold total. Both native programs built before installation in 2m34s under 1 CPU/1 GiB; the canonical accepted configuration tools also rebuilt in 1m14s. |
| Warm full validation, 04:58:05 | Passed in 3.484s using the verified release-local artifact cache. |
| Historical rollback to `rust-native-jellyfin-20260930-r1`, 04:58:54 | Passed in 13.919s; its frozen Python/eight-file manager and original full shell launchers were restored and validated. |
| Exact native-r2 restoration, 04:59:55 | Passed in 15.326s with cached binaries, full validation and cleared pending record. |

Before deployment, after native deployment, after historical rollback and after
native restoration, all five actual profiles passed configuration checks and
HTTPS requests through their real matching Xray 26.9.9 tunnels: original
VLESS/REALITY, Hysteria2, WireGuard, VLESS XHTTP/H2 and the separate compatibility
profile. Native and restored runs took 0.5–0.6s per bounded tunnel probe; these
are acceptance observations, not throughput or tail-latency measurements.
An additional separately built official Karing modified-core probe already
failed its tunnel before migration while its configuration check and all five
Xray tunnels passed. No client format or profile was changed for this migration;
this result does not claim Karing application acceptance.

The actual populated SQLite integrity, five client/inbound/attachment counts,
all-column semantic profile fingerprint, environment/certificate/secret hashes,
Nginx limits, Tailscale route bytes, original lock inode/mode and all 15 unrelated
container IDs/images/states matched the baseline at every stage. Aggregate live
traffic counters did not decrease. Only the selected VPN container was recreated,
with the same image and resources and zero unexpected restarts. The native
release has all nine managed hashes, actual protected/legacy subscription body
and header parity, concealment, private panel routing, firewall and current-veth
bidirectional 100-Mbit shaping validated.

The restored launchers and installed policy binary exactly match their immutable
release artifacts. Manager SHA256 is
`62d16414186b48d50ad7cc5c9eb234b968ab58f292bf5fcbf0534a5a8c655819`;
policy SHA256 is
`0cf638c687a2039c2032727e227eef281d80234fc8bff54d0d42714bbb13e84d`.
Artifact directories and executables are root:root 0755 and user-readable;
receipts are 0644. Secrets and database backups retain their restricted modes.
No manager, pending transaction, native build/install temporary directory, local
tunnel child or private probe configuration was left running or staged. The
shared kernel-proof stage is retained for its owner's review.
After comparing every retained bundle file by hash, the task-owned clean clone
and optional public Karing source/binary stage were removed (746 MiB and 34 MiB).
Canonical immutable bundles and sanitized evidence remain user-owned and readable;
their private release environments remain 0600.

The automatic two-minute timer ran at 05:01:49 Riga after exact native restoration
and exited successfully. A subsequent native `rate-limit --check` confirmed both
directions remained correct on the recreated container's current veth. The
canonical mirror pull brought in the new release pointer and its audit was clean.

## Evidence

Current evidence is in `output/rust-migration/`:

- `tiny-manager-linux-build.log`: actual capped Docker build and final rebuild.
- `tiny-manager-linux-e2e-final.log`: all 62 current manager journeys.
- `tiny-manager-post-owner-removal-e2e.log`: all 62 journeys repeated after
  removing current Python business code, against the exact fixed Git oracle.
- `tiny-manager-pending-encoding-before.log` and `-after.log`: malformed pending
  record reproduction and repaired rejection before any effects.
- `tiny-manager-caller-e2e-canonical.log`: all 21 integrated caller journeys.
- `tiny-manager-stage-timer-before.log` and `-after.log`: actual staging-boundary
  timer failure control and repaired installation/reverse restore.
- `tiny-manager-cache-e2e-canonical.log`: all 16 integrated cache journeys.
- `tiny-manager-live-readonly.log`: actual full production read-only validation.
- `tiny-manager-artifacts.log`: final staged ELF sizes and hashes.
- `tiny-manager-caller-proposal.txt`: reviewed caller/cache helper proposal.
- `tiny-manager-deploy-r2.log`, `tiny-manager-validate-warm.log`,
  `tiny-manager-rollback-historical.log`, `tiny-manager-restore-native.log`:
  actual canonical operations and full validation.
- `tiny-manager-live-before.json`, `-native.json`, `-historical-rollback.json`,
  `-restored.json`: sanitized real identity/peer/route/counter snapshots.
- `tiny-manager-tunnels-baseline.log`, `-native.log`,
  `-historical-rollback.log`, `-restored.log`: all five real tunnels at each stage.
- `tiny-manager-native-artifacts-runtime.log`, `tiny-manager-native-cleanup.log`,
  `tiny-manager-scheduled-native-timer.log`: installed artifact ownership/hash,
  transaction/proxy cleanup and actual recurring timer checks.
- `tiny-manager-local-cleanup.log`, `tiny-manager-final-mirror-audit.log`:
  task-owned source/SDK cleanup and final canonical mirror alignment.

The original build took 1m51s under 1 CPU, 1 GiB and `-j1`; the final cached
manager staging guard rebuild took 18.43s. This is a build observation, not a VPN performance
claim. The final canonical caller and immutable native release have passed actual
deployment and rollback acceptance above. Retained historical source bundles
still require their explicitly selected frozen rollback owner.
