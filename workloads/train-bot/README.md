# Train App

Train bot, public web app, and Telegram entrypoints for the example.invalid production stack.

For agent-specific context, test-login rules, and public verification pitfalls, start with [AGENTS.md](./AGENTS.md).

## Runtime Shape

The runtime is packaged for Docker on example.invalid. Native deployment evidence
is recorded in [live verification](rust/LIVE_VERIFICATION.md):

1. The Rust `train-scrape` importer writes validated schedule snapshots from ViVi's official GTFS feed. Startup and daily jobs call the same executable. PDF timetables are not merged into live journeys.
2. Rust `train-bundle` derives and publishes the versioned public schedule files. The runtime job remains the only owner of the active-version database update.
3. Rust `train-bot` serves the web app and Telegram bot and owns scheduling, state access and notifications. Replaced Go runtime files and the temporary in-image fallback are removed after deployed acceptance; previous release images remain the rollback path.
4. Persistent state and snapshots live under `/srv/example.invalid/train-bot`.

## Local Development

```bash
make test
make scrape
make run
make build
make docker-image-build
```

These targets build the three native executables with Cargo. `make legacy-test`
materializes the complete frozen old Go module and runs its tests, including
the importer through its real native process and HTTP boundaries.
Use `rust/target/release/train-scrape` for the existing `-date`, `-out-dir`,
`-min-trains`, `-timeout-sec`, and `-vivi-gtfs-url` options. `SCRAPER_*` and `TZ`
defaults are unchanged. The replaced Go launcher and wrappers are removed; use
the native executable or `make scrape`. The installed runtime executable defaults to
`/usr/local/bin/train-scrape`; `SCRAPER_EXECUTABLE` overrides that path for local runs.
The bundle publisher is installed beside `train-bot`; `TRAIN_BUNDLE_EXECUTABLE`
overrides its path, and `make run` sets both native paths for local development.

`make runtime-test` materializes the pinned previous Go release from Git into a
temporary directory, then runs the Go/native HTTP comparison and isolated
real-database Go → Rust → Go journey. It requires Git history, the existing
SpacetimeDB CLI, Go, Cargo, Python and module npm dependencies; it never uses
production state or installs the old runtime.
See [native runtime verification](docs/rust-runtime-verification.md) for the
local checks and [live verification](rust/LIVE_VERIFICATION.md) for deployed proof.

The native runtime also provides the bounded operator commands
`train-bot spacetime-sync`, `train-bot spacetime-profile`, and
`train-bot test-login-link`. Sync and profile retain their existing flags and
environment variables. `make test-login-link` builds and invokes that same
native runtime. See [operator verification](rust/OPERATOR_VERIFICATION.md)
for the frozen Go comparison and actual disposable database/HTTP proof.
The replaced Go operator source and dependencies have been removed after that
comparison. `make legacy-test` recovers their exact original module from Git;
runtime/HTTP comparison fixtures keep their separate accepted old revision.
SQL migrations, browser assets, and the HTML shell remain at their existing
paths because the native runtime consumes them.

`spacetime-sync -dry-run` retains its previous effect: it publishes the runtime
configuration, but does not replace the schedule. Use a disposable database for
checks requiring no production writes.

## Important Runtime Config

```bash
SCHEDULE_DIR=/srv/example.invalid/train-bot/data/schedules
TRAIN_RUNTIME_CACHE_PATH=/srv/example.invalid/train-bot/state/train-runtime-cache.db
SCRAPER_OUTPUT_DIR=/srv/example.invalid/train-bot/data/schedules
TRAIN_WEB_ENABLED=true
TRAIN_WEB_PUBLIC_BASE_URL=https://vilciens.kontrole.info
TRAIN_WEB_BUNDLE_DIR=/srv/example.invalid/train-bot/data/public-bundles
TRAIN_WEB_PUBLIC_EDGE_CACHE_STATE_FILE=/srv/example.invalid/train-bot/state/public-edge-cache.json
SINGLE_INSTANCE_LOCK_PATH=/srv/example.invalid/train-bot/run/train-bot.lock
```

## Agent Testing Login

Use the existing signed-in Brave session or normal Telegram login. The native
server returns 404 for the legacy fixed-user test-login route, as the Go server
already did in production. `make test-login-link` remains an operator command
for legacy environments; it does not enable that route in the native service.
Its original instructions remain in [Agent test login](./docs/agent-test-login.md).

## Canonical Release Flow

1. Run `make test`.
2. Run `make scrape`.
3. Run `make build` or `make docker-image-build`.
4. Deploy with `../../tools/example.invalid/deploy.sh deploy --ssh-host example.invalid --ssh-user "$USER"`.
5. Validate with `../../tools/example.invalid/deploy.sh validate --release-id "<release-id>" --ssh-host example.invalid --ssh-user "$USER"`.
6. Confirm the public incidents homepage renders real content instead of the live-data outage screen.

## Runbooks

- [Release checklist](./docs/release-checklist.md)
- [Rollback checklist](./docs/rollback-checklist.md)
- [Daily freshness check](./docs/daily-freshness-check.md)
- [Missing schedule recovery](./docs/missing-schedule-recovery.md)
- [Agent test login](./docs/agent-test-login.md)
- [Rust importer verification](./docs/rust-importer-verification.md)
- [Rust bundle verification](./docs/rust-bundle-verification.md)

## Notes

- Public TrainBot URLs are served from `https://vilciens.kontrole.info`.
- Browser sign-in uses Telegram's current Login library (`telegram-login.js?3`) and server-verified Telegram `id_token` values; Mini App sessions still use Telegram Web App init data.
- Interactive browser UI uses ArrowJS for changing public incident, route, status, and mini app surfaces. Keep static or no-JS pages simple until they need browser-side interactivity.
- For UI changes that touch the Arrow runtime, run `(cd web-client && npm run build:arrow)` before the normal tests.
- The old rooted Pixel deploy flow is rollback-only legacy material now.
- If train-bot loses outbound name resolution in Docker, fix the train-bot stack first before changing host-wide DNS.
