# Docker cleanup Rust replacement — 2026-09-29

Accepted through the existing `deploy.sh cleanup-docker` entrypoint. Product
source `8a65b255` produced Linux binary SHA-256
`2370d0389187104956a812a0f63dddcbda3696b1f8b2023f69fd0a87c24a8705`.
No service, volume, database, or running container was replaced.

The command keeps the same current/rollback/container protection, seven-day
unused-image grace, release-family retention, cache policy and output. A state
write now stages and syncs a complete file before atomic replacement, preserving
existing mode and ownership and following an existing state-file symlink. An
interrupted or failed write leaves the old complete ledger available.

## Executable and real-host proof

- `bash test_arbuzas_docker_gc.sh` passed with the native executable.
- `python3 tools/example.invalid/rust/tests/docker_gc_e2e.py` passed 43 old/new executable
  comparisons, including corrupt/missing state, grace boundaries, protection,
  release families, deletion/pruning errors and symlinks. It additionally proves
  short-write preservation, real process-group interruption/retry, and lost
  deletion acknowledgement without a repeated effect.
- The full shared deployment contract, Rust formatting and warning-denying
  Clippy checks passed.
- Canonical host preview matched the retained Python executable byte for byte
  against the same actual Docker inventory, release directories and ledger.
- `tests/docker_gc_live.sh` passed against actual Docker with five labeled
  disposable images, one never-started container, and disposable release
  directories. It removed exactly the intended image and release, retained the
  current/rollback/stopped/fresh images, preserved mode 0640 and owner through
  sudo, and selected nothing on restart. Full before/after image inventories
  proved no other deletion. All test images, container and directories were
  removed afterward and independently checked absent.
- The real canonical `cleanup-docker --apply` completed at 11:02 UTC. It selected
  no production image or release for deletion. The ledger moved from 68 to 77
  tracked images: ten newly unused images gained an initial timestamp, one
  absent image disappeared, and every retained timestamp stayed unchanged.
  The resulting file remained user-readable 0644, root:root. Temporary build
  staging was absent afterward.

For the actual apply acceptance run only, cache age was set to `876000h`, so the
real prune command ran without selecting existing cache. The product default
remains `168h`; its arguments and failure behavior are covered by the executable
comparisons. Production deletion of unrelated historical releases was not part
of this test. Destructive branch proof used the disposable Docker targets.

The old Python source remains recoverable from Git at
`cdad49f8:tools/example.invalid/docker_gc.py` and archived releases. Its real-host preview
was executed successfully as rollback compatibility proof. The active duplicate
source was removed only after the above checks passed.

## Measurements

Twenty-two alternating complete dry-run processes per implementation inspected
the real host Docker inventory and ledger. Every run succeeded and all 44 output
hashes matched. Times include the Docker CLI children, but exclude SSH/build.

| Implementation | First run | Warm p50 | Warm p95 | Warm CPU p50 | Peak child RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Python | 264.1 ms | 278.5 ms | 328.5 ms | 229.5 ms | 31,500 KiB |
| Rust | 203.1 ms | 200.2 ms | 262.3 ms | 147.1 ms | 31,584 KiB |

Peak child RSS includes Docker and is not isolated collector memory. No memory
saving is claimed. One complete canonical preview including SSH and the cached
Docker build took 0.991 seconds. A fresh uncached build was not timed.

Detailed ignored artifacts are under `output/rust-migration/docker-gc-*`:
process comparisons, real Docker effects, ledger before/after, cleanup proof,
permission proof, raw measurement rows and canonical-entrypoint timing.

## Retained component source repair — accepted on the actual host

The preceding production acceptance predates this repair. A container can keep
using an older component bundle after more than ten newer shared bundles arrive;
protecting only the global current and rollback directories would delete it.

Cleanup now inspects every existing container completely before any effect.
Its original example.invalid image tag, restored rollback origin label, and proved
release-owned bind sources protect their retained bundles and associated images.
For a running bind through `/current`, Linux mount records identify the mounted
source even after the alias advances. The shared `release_binds` parser maps
filesystem-relative roots through the host mount table, including separate
filesystems, then cleanup verifies the expected suffix and matching device/inode
against `/proc/<pid>/root/<destination>`. A replaced or missing source fails.
A stopped container with an explicit retained source protects that release;
a stopped `/current` bind cannot be proved and aborts cleanup. Missing,
malformed, duplicate, incomplete, or failed inspection stops before release
deletion, image deletion, ledger replacement, and cache pruning.

Local candidate checks:

- The existing executable shell fixture passes.
- All 43 previous old/new process comparisons pass, including real short-write,
  interruption/retry, and lost-acknowledgement checks.
- Three executable regressions independently prove the old program deletes a
  still-owned bundle and image, while the repair retains them through repeated
  runs and removes the adjacent unowned bundle. They cover original image tags,
  restored origin labels, and stopped explicit release binds.
- Twenty-one malformed/failed/incomplete inspection cases leave every fixture file,
  release, image, ledger, permission, and mutation log unchanged.
  Relative CLI roots and equivalent parent path aliases are covered; even a
  removed `/current` symlink does not turn a stopped uncertain bind into an
  unowned source.
- Two owner-boundary tests use actual disposable filesystem identities to check
  root and separate-filesystem mapping, escaped paths, missing/ambiguous mount
  proof, wrong suffixes, replaced source inodes, and deleted source paths.
- Rust tests, formatting, warning-denying Clippy, and whitespace checks pass.

The candidate has not been deployed or used to delete production data by this
agent. Final Linux namespace, real Docker, and canonical host acceptance belongs
to the root release owner; these local checks do not imply those results.

`tests/docker_gc_retained_bind_live.sh NATIVE_BINARY EXISTING_EXTERNAL_IMAGE`
is a syntax-checked Linux fixture candidate for that owner. It creates one
isolated sleeping container using an existing shell image (no pull, build, tag,
or image removal), binds its own old `/current` file, advances that pointer, and
adds fourteen dated bundles. Preview must select exactly the three unused
older directories before apply is allowed. The empty owned ledger and seven-day
grace select no image; the cache age is set to 100 years. The fixture checks old
bind contents/device/inode, old/current bundle survival, retry, ledger mode/owner,
complete image/container inventory equality and exact cleanup. Only the fixture
container and three unused directories are removed. Execution is pending with
the release owner; local syntax checking is not host acceptance.

The root release owner subsequently ran the canonical `cleanup-docker` preview
on example.invalid using source `0c878df8`. Complete actual container/mount
inspection passed, with zero selected images or release directories. The
isolated retained-bind fixture then passed on the same host at 19:43:26 UTC,
using the already-present official `rust:1.94-bookworm` shell image. The proposed
Debian fixture image was absent, so that first attempt stopped before creating
a test container; no image was pulled.

Linux executable SHA-256:
`54ed32ba13226f5478ed6a4a44e2d1a0eb9bde7e614dc531aa84b33890d3a127`.
With fourteen disposable release folders and an unchanged container mounted
through its own old `/current`, moving that pointer preserved the old live inode.
Preview selected exactly three unused folders, apply removed only those three,
and retry selected none. Old mounted contents, current/rollback folders, ledger
mode 0640 and ownership all survived. Zero images were selected/deleted; complete
image and container inventories matched after cleanup. Independent inspection
found no fixture container or temporary staging/folders and confirmed the real
production pointer still `rust-ticket-runtime-20260929-r2`. No live workload,
database, secret or production release folder was changed.
