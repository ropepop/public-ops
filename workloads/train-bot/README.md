# Train app

Vilciens serves the public web app and Telegram entrypoints from example.invalid.
The Go `train-scrape` importer reads ViVi's official GTFS, `train-bundle`
writes versioned public schedule files, and `train-bot` owns the service,
schedule jobs, database update, bot polling and notifications. PDF timetables
are not merged into live journeys. Persistent state is under
`/srv/example.invalid/train-bot`; the TypeScript SpacetimeDB module remains canonical.

## Development and checks

Run from this workload:

```sh
make test
make build
make run
```

These targets build the pinned Go executables on the active machine; they do not rebuild unchanged browser/database sources. Use `make scrape` when
checking the official feed/importer; it downloads data and writes a local
snapshot. `make docker-image-build` packages already built Linux programs for local development.
Normal deployment binds the verified schema1 program/CA bundle into the pinned Alpine runtime; the server never compiles. Rebuild changed
Arrow sources with `(cd web-client && npm run build:arrow)`.
Prepare only dependencies needed by the task; docs/read-only work needs no
runtime setup.

For runtime changes, the repo-level gate is `bash tools/cloud/check.sh train`.
[Runtime verification](docs/rust-runtime-verification.md) maps focused process,
database, bot and operator checks. `make runtime-test` uses disposable real
SpacetimeDB/HTTP owners; `make operator-test` covers native commands.
Old language comparisons are retained migration evidence, not fresh-cloud bootstrap.
These need pinned Go, Python, SpacetimeDB and the affected npm dependencies;
they use explicit disposable loopback state and private CLI configuration.

The importer retains `-date`, `-out-dir`, `-min-trains`, `-timeout-sec`,
`-vivi-gtfs-url`, `SCRAPER_*` and `TZ` settings.
`SCRAPER_EXECUTABLE` and `TRAIN_BUNDLE_EXECUTABLE` override the installed
helper paths; `make run` supplies the local binaries.

## Runtime configuration

Both transit sites share [appearance, navigation and preferences](../shared-web/README.md)
while keeping separate domains and Leaflet map owners. Dark is the default;
Light and System remain available. The map uses the same dark treatment as Tuvumā.
LV/EN and appearance choices are saved on each origin.

Cross-site Telegram sign-in uses the existing shared contract through
`workloads/shared-go/telegramweb`; remaining shared Rust consumers retain their owner.
Enable `TRAIN_WEB_SSO_ENABLED` together with `SATIKSME_WEB_SSO_ENABLED`.
Existing sessions continue locally; one fresh Telegram sign-in establishes the
protected cookie needed for cross-site handoff.

```sh
SCHEDULE_DIR=/srv/example.invalid/train-bot/data/schedules
TRAIN_RUNTIME_CACHE_PATH=/srv/example.invalid/train-bot/state/train-runtime-cache.db
SCRAPER_OUTPUT_DIR=/srv/example.invalid/train-bot/data/schedules
TRAIN_WEB_ENABLED=true
TRAIN_WEB_PUBLIC_BASE_URL=https://vilciens.kontrole.info
TRAIN_WEB_BUNDLE_DIR=/srv/example.invalid/train-bot/data/public-bundles
TRAIN_WEB_PUBLIC_EDGE_CACHE_STATE_FILE=/srv/example.invalid/train-bot/state/public-edge-cache.json
SINGLE_INSTANCE_LOCK_PATH=/srv/example.invalid/train-bot/run/train-bot.lock
```

The native `train-bot spacetime-sync` and `spacetime-profile` commands retain
their flags. **`spacetime-sync -dry-run` writes runtime configuration** but
does not replace the schedule; use a disposable database for no-production-write
checks. Never run a parallel synchronization writer against the live runtime.

Use the existing signed-in Brave session or normal Telegram login. The legacy
`make test-login-link` command still mints its compatibility URL, but the
native server returns 404 for its route. Do not enable or require that route
for current browser testing. SQL migrations, static assets and the HTML shell
remain at their existing paths because native builds consume them.

## Release and recovery

### Notification ownership

Accepted train reports and platform sightings commit a private notification
event in the same database transaction. The event freezes only the schedule,
watch and preference inputs required by the existing recipient matcher. The
single native notifier expands it into uniquely keyed deliveries, then clears
the larger snapshot. These two private tables are application state, not an
additional logging destination. Normal report responses do not wait for Telegram.

Passenger warnings expire 15 minutes after the original train report or 30
minutes after the original station sighting, also respecting the original watch
end. Current opt-outs, mutes, removed favorites and ended/replaced watches are
checked again before sending. Later opt-ins cannot add recipients. Report-history
deliveries remain pending until success or a confirmed permanent rejection;
they have no age or attempt limit. Pending events and deliveries survive ordinary
report/schedule retention. Completed receipts use the configured report-retention
cutoff.

The notifier honors Telegram's retry delay across the queue and restarts. Failed
receipt writes retry the receipt without immediately sending again. Telegram
does not provide an idempotency key: a lost provider acknowledgement, or a crash
between sending and saving the receipt, can still duplicate a notice. Native
reports wake the notifier immediately; direct database events are discovered
within the idle polling interval of 30 seconds.

Publishing this schema requires a controlled cutover: stop the old inline sender,
publish additively with deletion disabled, then activate the queue-compatible
runtime. Do not automatically roll back to a pre-queue sender after publishing.
Keep a queue-compatible rollback image, or leave the failed owner stopped while
repairing it. The runtime publishes its private history destination before
accepting requests; events accepted during first-time configuration wait for
that destination instead of treating it as deliberately disabled.

For authorized runtime changes, run the relevant checks, then from the repo root:

```sh
./tools/example.invalid/deploy.sh deploy --services train_bot --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh validate --services train_bot --release-id "<release-id>" --ssh-host example.invalid --ssh-user ropepop
```

Verify the affected public/authenticated journey at
`https://vilciens.kontrole.info` and the stored schedule/bundle when those
owners change. Startup already imports and publishes; do not add a live writer
for acceptance. Root guidance owns mirror reconciliation and source handover.

### October 10, 2026 shared transit design acceptance

Release `20261010T004657Z` runs clean source
`c9ce47e359dace26d942957e71a01b284f88676d`. The Train source gate,
214 app checks, native SSO journeys and standard selected-service deployment
validation passed. The HTTP oracle retained exact CSP checks and passed
265 compatibility cases, 14 shared-asset cases and four OIDC age cases.

Brave verified current shared/app CSS hashes, Arrow rendering, retained
signed-in sessions, LV/EN and Light/Dark preferences, real Rīga station search
and today's departures, plus map and menu behavior. Phone maps fill the area
between header and navigation; local checks covered 320 through 1440 px and
landscape. Both live SSO start routes issue protected flow cookies. Fresh
Telegram handoff, real-account both-site logout, physical-phone gestures and
native Telegram client behavior remain unverified. The shared core/native
fixtures cover those authentication exchanges without touching live accounts.

- [Release checklist](docs/release-checklist.md)
- [Rollback checklist](docs/rollback-checklist.md)
- [Daily freshness](docs/daily-freshness-check.md)
- [Missing schedule recovery](docs/missing-schedule-recovery.md)
- [Historical Rust database compatibility investigation](spacetimedb-rust/README.md); the active database remains TypeScript.
