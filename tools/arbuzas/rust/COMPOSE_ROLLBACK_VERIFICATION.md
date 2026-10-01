# Exact Compose recovery

The canonical deployment owner captures each selected running service's exact
image, full resolved configuration and retained source before stopping it.
Recovery uses that saved image without building or pulling, preserves fixed
live state paths, and freezes release-owned bind paths to their actual retained
source. Each service keeps its own origin; a newer global release pointer is
not proof of a running service's source.

On September 30, actual read-only capture found that the running qBittorrent
image `sha256:93b99af2707337dc21ec8c41deaf215448eea76308f4eab30d9f35e027e185d2`
retained its original tag `example.invalid/qbittorrent:20260904T025801Z`, but that
original release directory had been removed. Its two mounts are fixed live
storage. The retained current release `rust-native-tiny-20260930-r2`, with the
original image reference substituted only in memory, produced the exact running
Compose hash `893cc7742a9bf1bcb0adbe642a1e8048404f4812fdd6a6506655c424d3d2e5c0`.
The former native owner rejected this case before writing its private snapshot.

Capture now admits that current model only when the original owned-image release
directory is absent, every mount is proved and any bind resolves outside release
storage, the current environment/Compose files are regular, the recorded project
directory is valid, and the full running configuration hash matches after restoring
the original image reference. Existing partial or symlinked original source,
SSH failure, malformed mounts, release binds and configuration drift fail before
effects. It does not search image aliases or retry failed source preparation.
Filesystem predicates explicitly join with `&&`; refusal does not depend on
the supplied transport enabling shell errexit. GNU `readlink -f` alone can
accept an absent final path component.

The receipt's `image` remains the exact running SHA. `originalImage` preserves
Docker's original reference, while `origin` names the retained configuration
source; those two origins can differ in this narrowly proved case. Recovery
still removes build settings, pins the saved image, and records the existing
configuration-origin label for later capture. Historical version-one receipts
remain readable without the optional `originalImage` field.

Verification commands from the repository root:

```sh
python3 tools/example.invalid/test_compose_rollback.py
python3 tools/example.invalid/test_compose_rollback_live.py
python3 tools/example.invalid/rust/tests/docker_gc_e2e.py
```

The local fixture passed the existing mixed-release, missing-image, drift,
dependency-selection and privacy cases, then exact expired-image capture,
rollback and recapture with an unchanged fixed payload. Ten malformed, source,
project and drift controls rejected before any recreation or removal. An explicit
run with the retained pre-fix native binary reproduced the original failure.
Two direct no-errexit transport controls rejected missing fixed source and
environment files before configuration/hash requests. The pre-guard candidate
admitted the missing environment in that same supplied transport.

The actual example.invalid fixture used four uniquely named sleeping containers,
retained images, no network or ports, synthetic files and one owned image alias.
Exact image/configuration recovery, fixed payload, receipt provenance and second
capture passed. Direct and symlinked release binds were rejected while preserving
container IDs, the pointer and peers. The actual GNU/Linux missing-source control
kept a deleted host file visible through its existing container bind inode:
the pre-guard candidate admitted a capture over a transport without errexit,
while the final candidate rejected before any configuration/hash request and
preserved the container. All owned containers, private snapshots,
remote files and the temporary alias were removed; the retained underlying image
was checked afterward. No production service or torrent was changed.

The cleanup regression fixture also passed all 43 former/native comparisons,
short writes, interruption/retry, lost acknowledgement, three retained-release
regressions and 21 inspection failures with zero effects. Actual read-only
production capture then succeeded for the existing qBittorrent and housekeeper,
with a user-owned 0600 private receipt. The subsequent actual
`rust-native-qbit-20260930-r1` scoped rollout exercised this same owner to restore
the exact old `93b99af…` qBittorrent image and then the exact new `68cc7aa…`
image. Both canonical standard validations and saved-profile browser checks
passed; all 14 peers, payload identity, image UUID, mount/units, permissions and
routes stayed exact. See `QBITTORRENT_RUNTIME_VERIFICATION.md` for the complete
live recovery and cleanup receipt. Old/native private receipts remain retained.

Sanitized proof logs live under `output/rust-migration/`:
`qbit-native-exact-rollback-capture.log`,
`qbit-retained-current-model-proof.log`,
`qbit-native-exact-rollback-capture-fixed.log`,
`qbit-compose-rollback-fallback-local.log`,
`qbit-compose-rollback-fallback-live.log`, and
`qbit-compose-rollback-gc-regression.log`.

## Immutable upstream image repair

The Train publisher acceptance exposed a real rollback failure: exact restoration
changed cloudflared's `Config.Image` from its required immutable registry pin to
its image ID, so canonical security validation denied the otherwise correct
restored container. The old validation failed solely that pin check.

The existing rollback owner now preserves a syntactically immutable `@sha256:`
reference only after Docker resolves it to the exact saved image ID. Mutable
tags still restore by ID. The same proof repairs historical version-one receipts
with `originalImage` before any pointer or container change, and actual restored
images are checked again afterward. The public security validator is unchanged.

The unchanged local rollback matrix passes. The actual SSH/Docker fixture also
passes its retained mixed-release, mount, private-state and source-denial checks,
plus an official already-cached immutable Rust image: the frozen owner reproduced
the lost registry pin, the new owner restored both the exact ID and registry pin,
and recapture passed. A receipt pointing to another actually cached immutable
image was refused before pointer/service/peer effects. All owned fixtures were
removed. No image was pulled. Strict Clippy passed.

Actual Train old-image restoration through that repaired owner then passed
canonical standard validation in 22.153 seconds, including the original pin
check, saved session and public bundle files. Source/build and the final native
restore are recorded in the publisher acceptance receipt. Proof logs:
`compose-rollback-immutable-local.log`, `compose-rollback-immutable-live.log`,
`publishers-train-old-fixed-restore.log`, and
`publishers-train-old-fixed-standard.log` under `output/rust-migration/`.
