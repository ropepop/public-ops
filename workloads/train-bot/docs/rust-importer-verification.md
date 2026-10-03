# Rust schedule importer verification

The native `train-scrape` executable owns GTFS downloading, parsing, validation,
schedule merging, and atomic debug snapshot publication. The existing Go job owns
the import into SpacetimeDB, cache refresh, public bundle publication, and cleanup.
The browser, authentication, Telegram bot, and database module are unchanged.

## Local acceptance

Run `make test` from the workload directory. It builds the locked Rust executable
before running the existing browser and Go suites. The Go importer test executes
that executable through the same process adapter used by the running service and
serves representative GTFS data over loopback HTTP.

The test verifies the public CLI, snapshot content and permissions, Unicode
station names, coordinates, service calendar exceptions, times after midnight,
and the existing elapsed-hour behavior on daylight-saving transitions. It also
verifies malformed ZIP and CSV input, duplicate stop sequences, too few trains,
HTTP errors, timeouts, and cancellation, including preservation of the previous
snapshot after failure. Job tests continue to cover retries, storage import, and
schedule availability.

`make scrape` exercises the official HTTPS source. `make build` prepares both
executables; the production image installs the importer at
`/usr/local/bin/train-scrape`. Local development can set `SCRAPER_EXECUTABLE` to
the built executable. The legacy `go run ./cmd/scrape` command only hands off to
Rust; it has no separate importer implementation.

## Migration comparison recorded on 2026-09-29

The previous Go importer was built from the pre-migration Train source at
`e9534a12c5f529cbb7a99b057e7b29bf25e04167`. Both executables consumed the same
captured official ZIP from a local HTTP server. Complete parsed snapshots and
CLI statistics matched for these service dates:

| Date | Trains |
| --- | ---: |
| 2026-09-28 | 332 |
| 2026-09-29 | 334 |
| 2026-09-30 | 334 |
| 2026-10-01 | 334 |
| 2026-10-04 | 311 |
| 2026-10-25 | 218 |

Ten additional synthetic comparisons covered duplicate normalized trip IDs,
malformed and unterminated CSV quoting, a removed service, duplicate sequences,
invalid time fields, extra time parts, times after midnight, and empty CSV data.
The expected old/new success or failure and successful content matched.

The full local suite passed: 213 browser tests and all Go packages. Rust Clippy
passed with warnings denied. The normal `make scrape` command downloaded the
official feed and published 334 trains for 2026-09-29.

For 21 successful local executions using that same captured feed, including
snapshot writing, the previous Go importer had a 20.32 ms warm median and
22.18 ms p95; Rust had a 14.48 ms median and 15.17 ms p95. First executions were
39.14 ms and 20.92 ms respectively. Measured peak resident memory was
24,526,848 bytes for Go and 25,739,264 bytes for Rust. These are importer-only
measurements with loopback input, not production network or whole-service results.

## Required deployment acceptance

Local acceptance does not establish production acceptance. Deploy only
`train_bot` through the shared operator entrypoint and retain its preceding
release for rollback. Do not launch a second bot or storage synchronization
process alongside the live owner.

The job always refreshes on startup, including when a populated snapshot and
cache already exist. The scoped deployment therefore exercises the real Rust
import without an extra writer. Record the release source identity, installed
importer identity, scenario, expected result, observed result, and any missing
proof:

1. Confirm the startup logs show `spacetime schedule import committed`, followed
   by `scrape_startup scrape succeeded`, after the new container starts.
2. Check the newly written date snapshot under
   `/srv/example.invalid/train-bot/data/schedules` and its ordinary-user accessibility.
   Compare its count, source version, and representative train stops and times.
3. Verify `trainbot_service_day.importedAt` advanced after startup and its source
   version matches the snapshot. Verify the same date's `trainbot_trip` count
   and representative embedded stops. Import staging records are deleted on
   success, and daily metric writes are currently no-ops in the Spacetime store;
   neither is suitable proof of the new import.
4. Compare `/api/v1/public/service-day-trains`, a representative
   `/api/v1/public/trains/{id}/stops`, and
   `/api/v1/public/stations/{id}/departures` with the new snapshot. The public
   bundle version can stay unchanged for identical feed content.
5. In the existing signed-in Brave profile, open the public map and station
   departures, select a train, and verify its itinerary, normal rendering, and
   session continuity. Check the browser for new errors and the service for
   failed imports or a second writer.

Deployed service, persisted state, browser, resource, and rollback evidence must
be recorded separately. This document records local parity; it does not claim
that these production steps have passed. The completed run is recorded below.

## Deployed acceptance, 2026-09-29

The first scoped release, `rust-train-importer-20260929`, imported and served
the same complete schedule as Go. Signed-in Brave then exposed a pre-existing
identity mismatch: local station search returned `rīga`, while canonical
departures required `riga`. The repair in `a44b6e69` reuses the canonical
normalization for new imports and atomically repairs the separate local cache
at startup. It does not change canonical database identities or user state.
The regression failed against the former sources and passed after repair;
all 213 browser tests, Go tests and the workload build passed.

The final release `rust-train-importer-20260929-r2` completed standard deployment
and validation in 65.968 seconds. Source `42e4f4319bb541b5aefb2478a0146c03fc8f282a`
was clean, with packaged source hash
`08b5490c6fcdcf6e752cf9c2fb364ab729a9796614033c4ed030d3168fe6fd6f`.
Image: `sha256:3c5d094bb084b82efd93d28fa0c19f74a8bc8fcc5fbe10b865aaf4e4adb78c76`.
Installed importer SHA-256:
`160d051e692cbd95475ebce144ae86cd723c1ee97bc2e3f8a263f55ad09b431e`.

- The single owner started at 10:02:47 UTC. Its normal startup imported
  134 stations, 334 trains and 5,633 stops, committed at 10:02:54, and reported
  scrape success at 10:02:55. The stored service-day import timestamp is
  `2026-09-29T10:02:53.878Z`, with the unchanged source version.
- The entire newly written snapshot equals the previous Go production
  snapshot after JSON parsing. All 334 served train rows also match. The first
  release additionally matched all 26 stops of train 811 and eight current
  Rīga departures against that snapshot.
- Existing signed-in Brave retained the same Telegram session. Rīga search
  returned `riga`; selecting it rendered past and upcoming departures. Following
  train 6230 rendered Rīga–Ogre, 13:09–13:50, and the map displayed all 14 stops
  and a connected live-location feed. Rēzekne II search returned `rezekne-ii`
  and rendered its real departures, including train 803 at 14:07.
- The map used the Arrow runtime and produced no browser console errors.
  Standard deployment also passed timetable, public feed, OIDC metadata,
  anonymous direct-data denial, TLS and HTTP hardening checks.
- A later point sample was 28.2 MiB Docker memory, 0.02% CPU and eight PIDs,
  with zero container restarts. This is not a controlled whole-service
  performance comparison. Importer cold/warm measurements above remain the
  bounded performance evidence.

The previous image and archived release remain available; a live rollback was
not exercised. Authentication, Telegram delivery and the database module were
not migrated in this slice. Their future migration needs its own acceptance.
Raw command evidence is under `output/rust-migration/train-*`; the read-only
Go baseline is `/tmp/rust-migration-baseline-20260929`.
