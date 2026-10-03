# Release content hash candidate

`arbuzas-release-source RELEASE_DIRECTORY` is the canonical local hash owner in
the existing `arbuzas-tools` package. No installer, runtime flag or fallback was added. The existing sha2 dependency
enables its maintained asm feature only on aarch64, adding its assembly/build
transitive dependencies to the locked package. `deploy.sh` builds
the locked native binary and invokes it for full and selected local staging.
Clean checkpoint `f8b4e89d` passed two actual scoped deployments and canonical
rollback; published identity matched complete uploaded bytes and the frozen
Python oracle. The frozen Python oracle stays in the fixture.

## Preserved owner boundary

The twelve existing included roots contribute regular files from the staged
local release tree. Each file's SHA-256 is associated with its relative POSIX
path, sorted, and added as `digest + "  " + path + "\n"` after
`arbuzas-release-source-v1\n`. One lowercase digest and newline are printed only
after the calculation succeeds. Native file reads stream through a fixed
64 KiB buffer. Modes, ownership, timestamps and empty directories do not enter
the identity. Arbitrary files under included roots do enter it; upstream bundle
copying owns exclusions.

Regular-file links contribute target bytes under the link's relative name.
Nested directory links, dangling links, link loops and non-file entries are
skipped. An included root that is itself a directory link is scanned. Missing,
non-directory and unreadable directory roots are skipped like the existing
Python glob. An unreadable file fails without printing a successful digest.
Invalid UTF-8 relative paths fail rather than being silently normalized.

Both full staging and selected-service fast staging call metadata preparation
after copying source and `tools/example.invalid`, before writing `release.env`. Fast
identity continues to describe its local selected overlay; the later remote
seed-and-overlay operation is unchanged and is not relabeled as a full-tree
hash. Generated configuration, release.env, host-security and MeshCentral roots
remain outside the existing twelve-root hash contract.

## Local verification

Run without Git, host or network access:

```sh
cargo build --offline --locked --release --manifest-path tools/example.invalid/rust/Cargo.toml -j1 --bin arbuzas-release-source
python3 tools/example.invalid/rust/tests/release_source_e2e.py
```

The single executable fixture owns hash parity. Its independent frozen Python
oracle retains the old calculation even after a future production switch.
Both old and native owners run inside the actual deployment copying,
full/fast staging, metadata validation and release.env publication functions.
External UID/GID and Git identity reads use harmless fixture values; no
deployment env is sourced. The fixture omits the macOS-only tar metadata flag
on Linux, where that metadata is absent. Current source passes through the real
full-copy boundary once, then that disposable tree freezes both comparisons.
No host mirror, credentials, web edits or production files are modified.

The fixture passes 37 process comparisons and five actual local artifact
journeys: a full staged bundle plus Satiksme, Ticket, qBittorrent and tunnel-only
overlays. Complete file bytes, links, modes and uid/gid match, including the
published source identity. Tar packing/unpacking preserves each identity.
Synthetic excluded env/state/generated/build/dependency inputs are absent from
the artifacts. Metadata-only changes, names, binary/Unicode contents, empty
trees, hardlinks, file links and denied scans/reads are covered.

Failed old/native metadata calculation preserves the previous complete
release.env. A real native process hashing a 512 MiB file is stopped and
terminated, emits no successful digest and leaves the source alone; retry
matches the old owner. The temporary tree is removed by its owning context.
macOS rejects the invalid UTF-8 filename before either owner can run; that
actual filename failure case remains unexercised here. Python 3.14.3 was the
local baseline. Other local builders need their own interpreter/filesystem
parity; the portable Linux fixture can exercise the invalid filename case.
There is no host hash installation in this candidate.

The earlier agent run successfully bound a real Unix socket and matched its
non-file behavior. Root's current sandbox denies AF_UNIX bind with `EPERM`.
The fixture now reports that socket case as unverified when permission is
denied, and still runs the real FIFO/link cases and complete artifact journeys.
It does not substitute a simulated socket or another transport.

Root's current sandbox also rejects `/usr/bin/time -l` with
`time: sysctl kern.clockrate: Operation not permitted`. Only this exact macOS
collector denial is conditional: JSON marks CPU/RSS as unverified, records the
error and leaves those numeric fields null. The six directly executed hash
processes still must succeed, and their standard-library elapsed measurements
remain available. Other collector or command failures still fail the fixture.
Earlier agent CPU/RSS observations below are actual measurements from its
successful collector run; they do not prove this currently denied capability.
No alternative collector or sandbox bypass was added.

A disposable 160-directory probe exposed an initial candidate stack overflow:
the 64 KiB buffer was allocated in each recursive stack frame. The old owner
succeeded, while the initial native process aborted before printing a digest.
The buffer now lives on the heap; the same depth case passes in the primary
fixture without a special production hook.

The fixture prints first-process elapsed time, median and maximum of five warm
samples, plus one `/usr/bin/time` user/system CPU and peak RSS observation.
Files are already staged and cached: the first process is not a cold filesystem
or production cold measurement, and the five-sample maximum is not a p95.
Final full-bundle observations were approximately 105 ms Python versus
199 ms native warm median, with 88.3 MiB versus 2.52 MiB peak RSS. A 512 MiB file
took approximately 267 ms versus 998 ms, with 530 MiB versus 1.92 MiB peak RSS.
The existing sha2 0.10.9 dependency selects its software implementation on
aarch64 unless its `asm` feature adds another dependency. That earlier
software-only measurement is superseded by the maintained aarch64 feature and
restored-permission measurements below. Both versions preserve results and
bound memory.
Exact final measurements are retained under
`output/rust-migration/release-source-e2e.json`.

## Remaining acceptance

SSH, repository writes and disposable host builds are now available. Native
hash activation passed the actual canonical local bundle upload/build,
matching published identity, configured service validation and rollback below.
The separate native release.env writer owns env publication; its accepted
working caller switch is recorded in its own verification document.

## Independent final check

The root agent's actual binary rerun passed 37 comparisons and all five local
bundle journeys. Its exact report is
`output/rust-migration/release-source-e2e-root-final.json`. The tested executable
SHA-256 is `74b75ddad0b5df51abbdfb59bc7610eeeb862516e54d9599d48f83e647e7a585`.
Root cached-file warm median/max elapsed was 106.568/106.788 ms for Python and
201.404/202.599 ms for native on the full staged tree. Socket and CPU/RSS
collector denial remain explicitly unverified in that report. All-bin locked
offline Clippy and package formatting passed. This check is local disposable
acceptance, not an activated canonical release or host rollback proof.

## Restored-permission verification — 2026-09-30

The Linux fixture built all native package binaries through the existing
rust:1.94-bookworm runner under its existing 1 CPU/1 GiB limits. On actual
example.invalid, 38 process comparisons and all five full/overlay artifact
journeys passed, including the real invalid UTF-8 name, AF_UNIX socket,
interruption and retry. The frozen Python baseline was transferred as actual
Git objects, alongside the sanitized release copy; no production env or
credentials entered the fixture. The reported source identity matched after
packing and unpacking each bundle.

The original Mac latency regression was the installed sha2 0.10.9 software
backend on aarch64. Its documented asm feature selects its maintained hardware
implementation. With that feature, the complete Mac fixture again passed all
37 comparisons and five artifact journeys. Full-tree warm median/max was
66.768/67.414 ms native versus 104.505/105.260 ms Python; the 512 MiB file was
246.590/246.809 ms versus 264.140/264.530 ms. Native peak RSS was 2.42 MiB for
the full tree and 1.92 MiB for the large file, versus 88.17 and 530.14 MiB.
These are cached-file process observations, not cold filesystem or p95 claims.

The actual Xeon Gold 6142 host has AVX2 but no SHA CPU flag. Its default sha2
backend therefore remains software. A separate real x86 asm-feature build
preserved both identities and improved its fallback somewhat, but still took
2797 ms warm median for 512 MiB versus Python/OpenSSL 1787 ms; full-tree
525 ms versus 449 ms. That x86 feature is not activated: the canonical source
hash owner runs on this Mac, where the aarch64 feature addresses the measured
regression. Future Linux builders retain the explicitly measured CPU tradeoff.

/usr/bin/time is absent on the host. The fixture first attempts that actual
collector, then uses a fresh single-child standard-library wrapper on Linux.
Kernel child accounting supplies CPU; /proc VmHWM is sampled every 2 ms only
after the expected executable appears, avoiding the inherited Python-launcher
RSS floor. The 512 MiB native assembly candidate used 2.78 s user CPU and a
sampled 2.13 MiB peak, versus 1.49 s and 527.66 MiB for Python. Exact reports
are output/rust-migration/release-source-aarch64-asm.json and
output/rust-migration/release-source-linux-asm-resources.json. No packages were
installed on the host. The release owner reviewed these results without a
blocking finding. The accepted caller switch is committed and its actual
canonical artifact publication and rollback passed below.

## Actual canonical artifact acceptance

Immutable clean source `f8b4e89d228d1ca1db6199963b2a250b786b3235` produced the
first and warmed complete release archives through the canonical native owner.
Both actual deployments published source SHA-256
`1ce5413b1e22607c2b7ce8ea8e921cd8c73a9a974646fcf2a468e706bcbc8235`.
The actual native local command, frozen Python local command and frozen Python
against each uploaded host tree all returned that digest. Published metadata
retained the exact clean commit, release ID and digest. The full staged trees
remain unchanged by generated configuration or env publication, as required.

Both actual standard Jellyfin-only deployments and separate validation passed.
Canonical rollback to the preceding release passed, then the warmed native
release became current. Peer identities/images/start times/health/mounts,
entire Tailscale state and qBittorrent mount/config hash remained unchanged.
Actual Media reads and bounded HTTP 206 playback reads passed with logout.
Current release is `rust-native-tools-20260930-r2`. Whole first/warm journeys
were 123.189/121.967 seconds; package phase 1.066/0.703 seconds and upload
5.256/5.276 seconds. These two observations do not estimate p95 or a cold
filesystem. Evidence is `utilities-native-canonical-acceptance.json` and the
`utilities-jellyfin-*`, `utilities-r*-*-source.sha256` and Media response
files under `output/rust-migration/`.
