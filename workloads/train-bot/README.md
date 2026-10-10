# Train app

Vilciens serves the public web app and Telegram entrypoints from example.invalid.
The Rust `train-scrape` importer reads ViVi's official GTFS, `train-bundle`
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

These targets build the locked native executables. Use `make scrape` when
checking the official feed/importer; it downloads data and writes a local
snapshot. `make docker-image-build` builds the runtime image. Rebuild changed
Arrow sources with `(cd web-client && npm run build:arrow)`.
Prepare only dependencies needed by the task; docs/read-only work needs no
runtime setup.

For runtime changes, the repo-level gate is `bash tools/cloud/check.sh train`.
[Runtime verification](docs/rust-runtime-verification.md) maps focused process,
database, bot and operator checks. `make runtime-test` uses disposable real
SpacetimeDB/HTTP owners; `make operator-test` covers native commands.
`make legacy-test` recovers the frozen Go module from Git only for comparison.
These need Git history, Go, Cargo, Python, SpacetimeDB and module npm dependencies;
they do not use production state.

The importer retains `-date`, `-out-dir`, `-min-trains`, `-timeout-sec`,
`-vivi-gtfs-url`, `SCRAPER_*` and `TZ` settings.
`SCRAPER_EXECUTABLE` and `TRAIN_BUNDLE_EXECUTABLE` override the installed
helper paths; `make run` supplies the local binaries.

## Runtime configuration

Both transit sites share [appearance, navigation and preferences](../shared-web/README.md)
while keeping separate domains and Leaflet map owners. Dark is the default;
Light and System remain available. The map uses the same dark treatment as Tuvumā.
LV/EN and appearance choices are saved on each origin.

Cross-site Telegram sign-in uses the [shared authentication contract](../shared-rust/telegramweb/README.md).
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
- [Database compatibility blocker](spacetimedb-rust/README.md)
