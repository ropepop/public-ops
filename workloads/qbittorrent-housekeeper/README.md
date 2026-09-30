# qBittorrent Housekeeper

This small companion keeps a private qBittorrent instance within a storage
budget and applies the requested retention rule. It talks only to the
qBittorrent Web API and reads filesystem usage; it never removes files itself.

## Policy

- New metadata-complete torrents are kept stopped until they fit the budget.
- Admission reserves the torrent's full selected size, including bytes not yet
  downloaded. The current filesystem usage is checked as a separate safety
  input, so concurrent downloads cannot overbook the soft cap.
- A torrent larger than the whole soft cap is stopped and tagged
  `retention-rejected`.
- A torrent whose save or temporary path is outside `DOWNLOAD_PATH` is stopped
  and rejected. Prefix lookalikes such as `/downloads2` are outside the mount.
- A torrent that does not yet fit is stopped and tagged `retention-waiting`.
- A torrent that fits is tagged `retention-admitted` and started once. If it is
  stopped later, the housekeeper treats that as a manual stop and does not
  restart it.
- Normal deletion requires a valid qBittorrent completion time, at least seven
  completed days, and a local ratio of at least 1.0. The whole torrent and its
  downloaded data are deleted.
- When a waiting torrent cannot fit, storage pressure may remove the oldest
  admitted torrent even while it is incomplete or actively downloading, and
  regardless of age or ratio. The whole torrent and any partial payload are
  removed. Only the minimum oldest-added set needed for admission is requested
  for deletion, and admission still waits for a fresh filesystem measurement.
- `retention-keep` prevents both normal and pressure-driven deletion but does
  not exempt the torrent from the storage budget.
- Normal deletions are submitted oldest-completion-first; pressure deletions
  are submitted oldest-added-first across complete and incomplete torrents.
  Admission waits for a later poll and a fresh filesystem measurement, so an
  asynchronous file deletion cannot create imaginary free space.

The qBittorrent add flow should use its **stop after metadata is received**
condition. The controller also re-stops metadata-complete waiting or rejected
torrents if they are started manually.

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `QBITTORRENT_URL` | `http://qbittorrent:8080` | Internal qBittorrent Web API URL |
| `QBITTORRENT_USERNAME` | empty | Optional API username |
| `QBITTORRENT_PASSWORD_FILE` | empty | Optional file containing the API password |
| `DOWNLOAD_PATH` | `/downloads` | Dedicated torrent filesystem mount |
| `SOFT_CAP_BYTES` | `25769803776` | Admission cap (24 GiB) |
| `MIN_COMPLETED_AGE` | `168h` | Minimum time since valid completion time |
| `MIN_RATIO` | `1.0` | Minimum local qBittorrent ratio |
| `POLL_INTERVAL` | `30s` | Reconciliation interval |
| `REQUEST_TIMEOUT` | `10s` | Timeout for one API operation |
| `HEALTH_ADDR` | `:9091` | Internal health/status listener |
| `HEALTH_MAX_AGE` | `2m` | Maximum age of a successful poll |

Authentication is deliberately optional. For the private Tailscale deployment,
leave both authentication variables empty. If either one is configured, both
are required; the password is read from the mounted file and is never logged.

`GET /healthz` reports whether the latest reconciliation succeeded and is
recent. `GET /status` returns the last policy snapshot, including counts and
storage figures. These endpoints contain no credentials or torrent names.

The intended deployment mounts the dedicated 25 GiB payload filesystem at
`/downloads`, while using the 24 GiB default above as the working limit. The
image runs as UID/GID `1000:1000`, needs read/traverse access to that mount, and
needs network access only to qBittorrent. Port `9091` is internal health traffic;
it should not be published to the internet or Tailscale.

## Local verification

```sh
make check
```

The service and container are built with Rust 1.94 and the checked-in Cargo lock.
`make check` runs the real executable against a disposable local qBittorrent API,
including retention and pressure deletion requests, admission recovery, protected
and off-volume torrents, authentication, failed/ambiguous requests, storage
failure, and health expiry. No real torrent or payload is changed by these checks.

The former Go implementation was removed after deployed end-to-end acceptance.
The original executable comparison is preserved in Git at `0525d9b0`.

For real container acceptance on the Docker host, run:

```sh
python3 tests/container_e2e.py --housekeeper-image <candidate-image> --qbit-image <existing-qbittorrent-image>
```

This creates an isolated internal network and disposable storage, checks a small
trackerless torrent through admission, manual stop/restart and payload deletion,
then removes its own containers and network. It never uses production mounts.
The internal health listener bounds headers to five seconds and stalled I/O to
ten seconds; idle keepalive connections also expire after five seconds.

## Rust migration verification — 2026-09-29

- The original Go tests and vet checks passed. The Rust release build, formatting,
  and Clippy checks passed. Both real daemon executables produced the same policy
  results and API mutations across 52 disposable scenarios, including protected
  torrents, retention/pressure ordering, full reservations, path confinement,
  lost acknowledgements, restart recovery, authentication and storage/API failure.
- Additional process checks passed invalid configuration rejection, recovery on a
  later poll, HTTP keepalive and the five-second slow-header deadline.
- On kitty-gration, the Rust image ran against an isolated qBittorrent 5.2.3
  container using a private, trackerless, hash-checked test torrent. Admission and
  start passed; a manual stop survived subsequent polls and restart; temporarily
  lowered retention thresholds in the disposable instance caused the whole
  torrent and its actual payload to be deleted. An unrelated file remained intact.
  No production mounts or published ports were used. Test containers, network and
  staging were removed, and the original live services remained healthy.
- Tested image: `arbuzas/qbittorrent-housekeeper:rust-e2e-colyet`,
  `sha256:ff1737cbed6785d0aaf622d7dcba24483e76541179eff8f6050cea005fed2903`.
  The image was 13,114,175 bytes. One idle test-container sample was 672 KiB of its
  unchanged 128 MiB limit, 0.33% CPU and two processes; this small test is not a
  production workload benchmark.
- Production release `rust-housekeeper-20260929-r2` passed the canonical scoped
  standard deployment and all its qBittorrent validations. Its source revision
  was `c553d12c`, with image
  `sha256:27decb499dab78b005342a3a8cc2a3bf2f2cbcd95c1b7ca5683f548bc1c46366`.
  From 09:29:43 to 09:32:43 UTC, startup plus six native 30-second polls remained
  healthy: one admitted torrent, no waiting/rejected torrents, no new admissions
  or deletion requests, 7,980,083,113 reserved bytes and 7,990,870,016 used bytes.
  These counts and byte totals matched the old Go snapshot at 09:23:40 UTC.
  qBittorrent retained container `bfd15cb587ec`, image and 09:22:39 UTC start time.
  Both containers had zero restarts. Rust used 4.098 MiB of its 128 MiB limit in
  one live sample, with 0.00% CPU and one process.
- The real torrent inventory fingerprint stayed unchanged throughout those
  Rust polls. A per-torrent fingerprint was not captured before rollout, so
  before/after equivalence is proved only for aggregate counts and byte totals.
  No production torrent was created, started, stopped or deleted for testing.
  The earlier aborted deployment had stopped the original pair; both original
  containers were recovered before the corrected scoped rollout above.

### Retained rollback

On 2026-09-29, the old Go image
`arbuzas/qbittorrent-housekeeper:20260904T025801Z` was still present as
`sha256:187be2352dabb299b31a52f3f3694ba290c05f354e9026a1e431a60e4d337e42`.
Release `security-vpn-20260928-r2` retained its complete Go source, Dockerfile,
release variables and valid Compose configuration. The explicit scoped recovery
command, run from the current checkout with its corrected service selection, is:

```sh
./tools/arbuzas/deploy.sh rollback --release-id security-vpn-20260928-r2 --services qbittorrent_housekeeper --validation-profile standard --ssh-host kitty-gration --ssh-user ropepop
```

This command rebuilds the archived Go source; the release-named image alias was
not present during inspection. Recovery material was checked read-only, but the
rollback command was not executed against production. The automatic cleanup
report identified the aborted `rust-housekeeper-20260929` staging release as its
newest rollback candidate; use the explicit known-good release above instead.
