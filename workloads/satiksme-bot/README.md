# Kontrole

Web-first Riga Satiksme control map and incident feed workload for the example.invalid production stack.

For agent-specific context, tests, deploy checks, and live-map pitfalls, start with [AGENTS.md](./AGENTS.md).

## Local Development

```bash
cp .env.example .env
make test
make build
make spacetime-build
make docker-image-build
make run
```

## Active Deployment

The active production runtime is Docker on example.invalid. Local workload commands stop at build and image preparation; deployment happens through the shared operator script:

```bash
../../tools/example.invalid/deploy.sh deploy --ssh-host example.invalid --ssh-user "$USER"
../../tools/example.invalid/deploy.sh validate --release-id "<release-id>" --ssh-host example.invalid --ssh-user "$USER"
```

## Important Runtime Paths

- Catalog source mirror: `/srv/example.invalid/satiksme-bot/data/catalog/source`
- Generated catalog: `/srv/example.invalid/satiksme-bot/data/catalog/generated/catalog.json`
- Public bundles: `/srv/example.invalid/satiksme-bot/data/public-bundles`
- State: `/srv/example.invalid/satiksme-bot/state`

## Native public runtime and acceptance gate

`cargo build --locked --manifest-path rust/Cargo.toml --features server --bin satiksme-server -j1`
builds the complete public runtime. Its HTTP/authentication, catalog/live jobs,
report storage, Telegram bot and durable report sender use the existing public
contracts and database identity. Docker and the public Compose wrapper select
Rust. Release `rust-satiksme-server-20260929`, source `78aaefa5`, passed full
rollout validation on September 29. Saved-session map, stop, incident and reload
checks passed. On September 30 a real 07:19 source report completed native
ingestion, model classification, stored public incident, saved-profile map/detail
reload and Telegram report delivery at 07:20. Never start two owners against the
same live bot/state.

The separate private analyzer now runs `satiksme-analyzer`, with the narrow Go
adapter retaining the existing encrypted Telegram transport/session format.
Release `rust-satiksme-worker-20260930-r2`, clean source `2bb58075`, passed full
validation, same-lock/session handoff, native restart and real transport
timeout/reconnect on September 30. The unchanged 05:30–01:00 Riga processing
window remains unchanged. That natural positive gate has passed; historical
immutable working images remain available for explicit rollback. Configuration,
database, HTTP, TLS-provider, filesystem and subprocess evidence, remaining
acceptance, and reproducible commands are in
[server-verification.md](rust/tests/server-verification.md). Local paired process
measurements and the measured startup tradeoff are in
[SERVER_MEASUREMENTS.md](rust/SERVER_MEASUREMENTS.md).

## Rust catalog importer

`satiksme-catalog` builds the stop/route catalog from the existing live source
files and optional GTFS ZIP. It preserves live stop IDs, source route identity,
name/coordinate fallback, nearby GTFS associations and the existing JSON fields.
The native public server now owns downloads, cache age, refresh scheduling,
fallback state, public APIs and bundle publication. Historical Go comparisons
reconstruct their complete modules from frozen Git commits. Catalog files are replaced atomically after
a successful import, so an interrupted write cannot truncate the last snapshot.

`make build` builds and copies the native public/private runtimes and catalog/live
helpers to `bin`, alongside the narrow gotd transport and interactive session
helper. `make run` starts the native public server. The Docker image packages
these same owners; replaced Go business commands are no longer built or shipped.
The retired one-off catalog/download and SQLite-import commands remain reproducible
only from historical Git source; normal catalog publication belongs to the native
public runtime. `make test-go` now covers only the retained SDK boundary, while
`make test-rust` and the process comparisons cover the native owners.

The migration compares the original Go executable with Rust over disposable
CSV/ZIP cases and the captured production sources. All 2,324 stops and 323 routes
match field-for-field, excluding the generated timestamp and the Go map's
undefined ordering of same-label route directions. Rust gives those directions
a stable name order. Process tests cover malformed/truncated input, live IDs,
fallback names and coordinates, route merging, HTTP mirror caching, a failed
refresh followed by restart, and cancellation of the real Rust process while
it is blocked reading a source file. Production rollout verification remains
required separately; these local checks do not start a Telegram or database writer.

Local verification on 2026-09-29 passed all 28 importer cases, the full Go suite,
163 browser tests, and race-enabled Manager lifecycle checks. The actual
`catalogsync` command also produced the captured production catalog in disposable
storage with mode 0644. In 12 fresh-process runs per implementation on this Mac,
Go/Rust initial times were 151.9/248.0 ms, warm medians 143.0/147.5 ms, and maxima
151.9/248.0 ms. The slower Rust first invocation followed a fresh build; subsequent
processes returned to the previous 147–154 ms range. Production cold-start timing
still needs separate measurement. Peak resident-memory samples were
99,074,048/46,563,328 bytes. These are local importer measurements with cached source files, not a
production server or network benchmark.

Independent comparison caught and repaired embedded lazy quotes, duplicate ZIP
members and co-located helper discovery before deployment. The executable checks
preserve Go's first-entry archive choice, stored/deflated members, streamed data
descriptors, checksum failures and optional unset checksums. A further 500 seeded
quote/delimiter/newline variations matched the retained Go executable. The image
build clears only this Rust package's cached release output before recompiling.

Production acceptance passed on September 29 with release
`rust-satiksme-catalog-20260929`, clean source `e7c31339`, image
`sha256:d712c456f5bb5703c14007cf2b4fa3866a68d5b98fd7ca251bbe53c40fd4d1af`.
The native helper hash was
`0a6affc856446846329534246d3c32dc4ad7a985de7478c07a1f313bf3ea2ac3`.
The 671.099-second deployment included a long unchanged Go dependency build.
The new process started at 10:33:28 UTC and rebuilt its catalog at 10:33:30;
health confirmed no fallback or refresh error. Every field of all 2,324 stops
and 323 route directions matched the previous snapshot, apart from timestamp
and same-label direction ordering. The generated file remained user-readable,
0644 and owned by ropepop.

The existing database publisher stored new version `2b89ba2f540d` at 10:33:33,
with 2,324 stops and its normal 87 normalized route identities. The live vehicle
pointer advanced from 10:34:58 to 10:36:23. In the existing signed-in Brave
session, the map rendered vehicles and Autoosta stop `1251a` with its exact ten
route labels; the incident page rendered its current empty state. One transient
HTML-as-JSON error occurred during container recreation; a normal reload restored
the session and map, with no later browser errors. No incident or Telegram
message was submitted by the importer check. The verification tab was closed.

The warmed container had zero restarts, 19.61 MiB memory and 0.30% CPU at the
recorded point sample; these are not controlled whole-service performance claims.
The previous working image `20260917T013105Z` remains for rollback; a live rollback
was not exercised. Sanitized rollout evidence is in `output/rust-migration/`
at the repository root.

## Private Telegram Analyzer Operations

Authorize or replace the personal-account session with the interactive helper. It writes to a private staging file and only replaces the current session after Telegram confirms authorization:

```bash
go run ./cmd/chat-analyzer-session -list-dialogs=false
```

Validate the current session without starting login or writing anything back to the session file:

```bash
go run ./cmd/chat-analyzer-session -validate-only -list-dialogs=false
```

The native equivalent is `satiksme-analyzer session`, using the same flags and
the existing `satiksme-mtproto` SDK child. Local builds can use:

```bash
make session-native SESSION_ARGS='-validate-only -list-dialogs=false'
```

The operator owns private-file admission, interactive prompts, atomic session
replacement and dialog display. Validation keeps SDK session refreshes in
memory. Never open the running worker's Telegram session concurrently: validation
or login against that session requires a controlled worker stop and sole session
ownership. `make session-native-test` compares the frozen original command and
SDK failures against disposable files, and separately checks local prompt and
replacement policy. Fresh native Telegram enrollment has not been proved with
a separately authorized account and verification code; keep the original
enrollment command and packaged helper until that proof succeeds. No production
session validation or credentials were used in those local checks. See
[session operator verification](rust/tests/session-operator-verification.md).

Analyzer credentials are loaded by local tools and the restricted worker from private files with `SATIKSME_CHAT_ANALYZER_API_ID_FILE`, `SATIKSME_CHAT_ANALYZER_API_HASH_FILE`, and `SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY_FILE`. For the managed Google provider, that Google key also supplies the model client. A direct environment value takes precedence when both forms are present.

The public production container deliberately requires `SATIKSME_CHAT_ANALYZER_ENABLED=false`. It receives neither the personal-account credentials nor the analyzer session. The separate `satiksme_analyzer` container runs the native `satiksme-analyzer` executable, using private `/etc/example.invalid/env/satiksme-chat-analyzer.env` and the preserved root-only session at `/srv/example.invalid/satiksme-chat-analyzer/state/chat-analyzer.session`. Its narrow `satiksme-mtproto` child owns only encrypted Telegram RPCs. The worker reads the canonical catalog without writing it, resumes the existing database checkpoint, and enqueues reports into the existing durable outbox. The public server remains the sole bot poller and report sender. The worker has a separate network, no published ports, and only its session/lock directory is writable. Do not mount private credentials or that session into the public map process.

The worker exposes sanitized status at container-loopback `http://127.0.0.1:9319/health`. A successful health response proves session authorization and absence of recorded consecutive failures; verify collection/checkpoint and processing timestamps separately to prove progress. The processing window and message-age limit still apply. Canonical `deploy --services satiksme_bot` deploys and validates the worker with the public service. Rolling back to a release predating the worker removes that container but preserves its private session and database state.

The loopback-only `/api/v1/internal/health` response includes a sanitized `chatAnalyzer` section with session state, collection and processing timestamps, the selected model, circuit state, and interrupted-batch recovery count. It never includes chat text or credentials.

Google auto-selection defaults to the `gemma_parameter` policy. It selects compatible Gemma text models by capability and size but does not label them free-tier models; `verified_free` policies require explicit eligibility metadata from the model endpoint.

Collection accepts only messages no older than `SATIKSME_CHAT_ANALYZER_MAX_MESSAGE_AGE` (24 hours by default). Older messages are skipped before storage or model processing, while the Telegram checkpoint still advances. Pending messages that have aged beyond the same limit are expired without model processing. The sanitized internal health response reports both skipped collection and expired pending counts. Model calls are paced by `SATIKSME_CHAT_ANALYZER_MODEL_CALL_DELAY` (5 seconds by default).

Telegram-derived report and vote writes are retry-safe across service restarts. Before a public write, every source message receives the same private action claim. After an interrupted finalization, the next pass reconciles that claim against the already committed event before any fresh model analysis, so regrouping or reclassification cannot publish the action again.

Retry delays use the private `processingAttempt` value stored with each analysis outcome. This is the logical model/application attempt count; the storage-level `attempts` column counts durable message-state writes, including the separate safety claim and final outcome writes.

Telegram history is read forward from the saved checkpoint so a burst larger than one API page is not silently skipped. Collection uses `SATIKSME_CHAT_ANALYZER_COLLECTION_PAGE_SIZE` (25 messages by default), independently of `SATIKSME_CHAT_ANALYZER_BATCH_LIMIT` (5 messages by default) used for each model request. Source chat text remains private analyzer input; public area incidents use only a derived location label, never the source message text.

## Notes

- Anonymous visitors can browse the map and incidents; Telegram login unlocks reporting, voting, and commenting.
- The website uses Telegram's current Login library (`telegram-login.js?3`): the page fetches `/api/v1/auth/telegram/config`, receives an `id_token` from Telegram, and finishes the site session through `/api/v1/auth/telegram/complete`.
- Browser pages no longer talk to Spacetime directly; the site uses its own JSON API while the backend keeps Spacetime as the live data store.
- Interactive browser UI uses ArrowJS for changing map, incident list, detail, and status areas. Keep static or no-JS pages simple until they need browser-side interactivity.
- For UI changes that touch the Arrow runtime, run `(cd web-client && npm run build:arrow)` before the normal tests.
- The old Pixel deploy helpers are rollback-only legacy material.


## Rust live-feed processing

`satiksme-live` now owns feed parsing, stop aliases, stable public vehicle IDs,
coordinate rounding, private identity removal, sighting/incident matching, content
hashes, immutable snapshot files, active-pointer replacement and retention. The
native public server now owns HTTP downloads, request cancellation, polling,
viewer demand, backoff and publication of snapshot state to SpacetimeDB. The
public HTTP paths, JSON fields, snapshot format version and database remain the
same. Private Telegram processing runs in the separate accepted native worker.

Historical Go comparison/rollback callers used one bounded helper JSON request on
stdin and response on stdout, locating it beside the executable or through
`SATIKSME_LIVE_EXECUTABLE`. `make run`, `make build` and the existing Docker image
package it automatically. Helper errors propagate through the existing error and
backoff path; there is no silent empty-feed success or alternate Go parser.
Cancellation stops and reaps the child process. Snapshot publication still writes
the immutable payload first, replaces `active.json` by rename second, then performs
retention; the owning runtime publishes the resulting pointer to its state store last.

Local acceptance on 2026-09-29: `make test-go test-js` passed the full existing Go
suite, 28 catalog process cases and all 163 browser tests. The final parser change
passed 295 Go/Rust process comparisons against original source `e8c59de8`, strict
Clippy, and the affected Go live/web suites. `go test -race ./internal/live` passed.
The Go tests now call the actual packaged helper: a missing or malformed helper
fails visibly, and cancellation while the real process is blocked between payload
and active-pointer commit retains the old pointer; a subsequent process recovers.
Disposable differential checks cover private identity removal, moving markers,
incidents, malformed and numeric boundary inputs, exact content hashes, retention,
restart, corrupt pointers, failed rename and interrupted input. Generated original
Go fixtures live only under ignored `rust/target`, reconstructed from Git.

For a synthetic 1,000-vehicle / 2,324-stop request on this Mac, 16 fresh process
runs per implementation had Go/Rust first times 7.511/7.778 ms, warm medians
6.989/7.536 ms, maxima 7.745/7.784 ms and mean child CPU 6.132/6.120 ms. Separate
peak RSS samples were 13,746,176/12,009,472 bytes. The Rust binary was 1,657,232
bytes versus the disposable Go probe's 5,696,962 bytes. The small process-bridge
cost is expected and is not a claimed server speedup; production end-to-end
latency and resource behavior still need measurement. Local Rust executable SHA256:
`aa37a7f3bf1114d239c40cd5f32156e3b4b0e3b4fe8dbb1c062a44c0d94a6446`.

The earlier standalone live helper was deployed and accepted in
`rust-satiksme-live-analyzer-20260929-r4`: advancing snapshots, private-safe
stable IDs, and signed-in map/stop/incident rendering passed. The newer complete
public runtime calls the existing native owners directly; its separate remaining
acceptance and current access blockers are recorded in
[server-verification.md](rust/tests/server-verification.md) and the
[migration ledger](../../docs/plans/active/rust-migration.md). Keep those versioned
proof layers distinct. The unchanged database module must not be republished as
part of the runtime rollout.
