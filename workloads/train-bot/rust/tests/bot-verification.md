# Native Telegram bot verification

Status: local compatibility checks and deployed native acceptance passed on
2026-09-29. See [live verification](../LIVE_VERIFICATION.md). The removed Go
runtime is materialized from its pinned Git release only for comparison tests.

## Changed scope and ownership

The native bot reuses the existing Rust schedule cache, state/report owners and
HTTP client. It preserves one polling owner, offset advancement before dispatch,
legacy callbacks, English/Latvian catalogs, route watching, check-in search and
paging, favorites, ride/report/settings actions, recipient priorities and the
bounded report-channel queue. No new bot framework or live poller was introduced.
The same `Arc<Notifier>` serves accepted web and bot reports. The full runtime
owner supplies cancellation and retains the existing single-instance lock.

## Executed comparisons

`bot_http_journeys.py` passed **120 scenarios**, each running the real retained
Go handlers and the native handlers against disposable HTTP Telegram and state
peers, with an imported SQLite schedule. The comparison checks outgoing messages,
keyboards, mutation requests and resulting state, rather than internal read
counts. The 435 English and 435 Latvian catalog entries also match Go.

- Commands, onboarding, settings/language changes, invalid callbacks, station
  search, diacritics, paging, route search and favorite add/remove.
- Route choice and watches: default duration, minimum and maximum clamps,
  displayed expiry verified against the actual stored expiry.
- Train/station check-in, arrival plus ten minutes, checkout and undo; missing
  train/station/session and disabled/unavailable schedule paths.
- Active report confirmation, wrong-ride rejection, duplicate/cooldown/backend
  rejection, and a failed settings write without a partial persisted change.
- Notification priority across exact train, corridor, saved route and route
  watch; reporter exclusion, muted users, disabled alerts, discreet Latvian
  notices, unmatched platform sightings and no-web behavior.
- Lost notification/channel acknowledgements produce one send attempt; failed
  recipients do not prevent subsequent recipients. Channel messages batch with
  the original byte limits, including split Latvian/emoji sequences.
- Provider rejection, malformed JSON, wrong response type, null/empty updates,
  unknown fields, bounded 503 error body, redacted transport errors and parsing
  the first complete JSON object before a delayed response tail.
- The actual poll loop sends offset 43 after updates 40 and 42. Cancellation
  ends the pending poll; the native run returns within one second (the old Go
  error backoff can keep shutdown waiting about two seconds).

The fixtures caught and corrected the ten-minute check-out grace, legacy Go
extra-format-argument output, and byte-boundary Unicode chunking. They also
check no duplicate send after a lost acknowledgement. Existing Go bot tests and
`cargo check --lib` pass. Bot-owned code passes clippy; the combined crate's
remaining diagnostics at this checkpoint were in the runtime owner's new file.

Normalization is limited to generated IDs/current-clock fields, generated route
expiry represented by its exact duration after independently verifying displayed
clock, and optional Telegram `reply_markup:null` versus an absent field. Equal
SQL sort keys have no specified relative order; the fixture avoids such ties.

Comparison executables for this run:

- Go SHA-256: `127ecc9702a8a566265bd240de4dd601655b48302bf324f4a0d84ae40d48c051`
- Native SHA-256: `bab10b3653aa5261ade56676fda87c8cabcf1b5e2cb73031d3e13c4c3eee241b`

## Repeating the comparison

Generate a disposable RSA key. Materialize the old workload with
`python3 rust/tests/legacy_go.py /path/to/disposable-oracle`; its printed path is
the Go working directory. Build the Go test probe there by mapping the added
`internal/bot/native_probe_test.go` path to `rust/tests/support/go_bot_probe.txt`
with Go's `-overlay` JSON option and run `go test -c ./internal/bot`. Build the
native lib test executable with `cargo test --lib --no-run -j1`. Then run:

```sh
python3 rust/tests/bot_http_journeys.py \
  --go /path/to/go-bot-test \
  --rust /path/to/train_scrape-lib-test \
  --key /path/to/disposable-key.pem
```

Each run owns temporary inputs/cache files and local HTTP peers. The helpers
reject non-loopback endpoints. The Go probe is supplied through the overlay and
does not change production source. No live credentials, Telegram updates, external
messages or production database mutations were used. Files remain user-owned.

## Remaining acceptance

The [deployed proof](../LIVE_VERIFICATION.md) records actual import/database,
browser/session/settings, controlled restart, and Telegram/Mini App journeys.
Real incident notification fan-out was not manufactured. The local state peer
above verifies service API calls; it is separate from the whole runtime's real
disposable database proof and the documented production checks.
