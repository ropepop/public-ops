# Train native runtime verification

Status: the native runtime is deployed and accepted. Exact release, browser,
durable-state, Telegram and measurement evidence is recorded in
[`rust/LIVE_VERIFICATION.md`](../rust/LIVE_VERIFICATION.md). After that acceptance,
the replaced Go server and temporary image fallback were removed. Previous
release images remain available for rollback; comparison tests materialize the
accepted Go source from Git revision `95a32f5d46060c5e6020879ea708d283197369b9`
only in disposable directories.

## Retained behavior

- Existing SQLite migration files and table identities are reused for the local
  schedule cache. User state remains in its existing SpacetimeDB database.
- The same signed service identity, API procedure/reducer names, chunked schedule
  import, and public incident IDs are retained. No database module is published.
- Report/vote/comment rejection and private-area redaction behavior match the
  original service in executable comparisons.
- Operator commands outside the accepted server scope retain their required Go
  packages. Shared browser assets, the HTML shell and all 13 SQLite migrations
  remain in their existing paths.

## Checks at the initial runtime checkpoint

Checks ran locally on 2026-09-29 against the retained Go source. Disposable
inputs and comparison executables are under `/tmp/train-runtime-migration`.
No live reducers, bot polling, or Telegram messages were used for these checks.

- 44 configuration cases: parsed values and validation match Go, including
  defaults, path edge cases, integer boundaries, and malformed values.
- The production baseline schedule (334 trains, 134 stations, 5,633 stops) has
  matching imported rows and all 134 station departure/destination journeys.
  Opening either implementation's SQLite file with the other gives identical
  query results. Fresh imports retain Go's unspecified ordering among equal SQL
  sort keys; the comparison normalizes only those ties.
- Service JWT signatures were independently verified by OpenSSL; key IDs,
  JWKS, and deterministic claims match. Eleven HTTP response cases and all
  eleven schedule import calls match, including decoded chunk contents.
- Forty-nine state/report cases compare both returned results and outbound
  database calls: existing/new riders, settings, rides, favorites, routes,
  status, timelines, incidents, vote/comment writes, private-area output, and
  duplicate/cooldown/rate-limit failures. Concurrent independent incident reads
  are compared without enforcing HTTP arrival order. Random IDs and real clock
  fields are normalized; supplied event times are retained.
- Go JSON finite-number spelling matches 100,000 f64 and 100,000 f32 values,
  including threshold neighbors, subnormals, negative zero, and real station
  coordinates. The durable boundary fixture protects immutable hashes and
  struct field order. This helper does not promise Go's rejection of non-finite
  Rust inputs; runtime inputs must remain valid finite JSON numbers.
- `cargo test --locked`: SQLite import → station search → departures → restart
  and old-cache repair passes; Go JSON compatibility fixture passes.

## Evidence boundaries

Full native HTTP, Telegram, scheduling, cancellation, and release integration
pass the disposable checks below. Deployed checks are recorded separately in
the linked live report. Local comparisons alone do not establish deployed E2E.

## HTTP and scheduler checkpoint

The native implementation includes the scheduler, owned child process
cancellation, bundle reading, cache version persistence, HTTP handlers, asset
serving, session/login integration, and browser token issuance. These paths are
not deployed or accepted merely because they compile.

Eight existing page variants match Go byte for byte after normalizing only the
random CSP nonce: root, mini-app, stations, incidents, events, map, feed, and
departures. The route catalog and complete immutable bundle input from the
334-train baseline also match Go. Both servers embed one unchanged shell
from `internal/web/shell.html`; browser JavaScript/CSS remains unchanged.

## Whole runtime checkpoint

The `train-bot` native executable wires the active web, scheduler, Telegram
polling and notification owners. Docker and normal Make entrypoints now build
all three native executables with the existing source/release metadata.

- `python3 rust/tests/http_compat.py`: 265 Go/native handler comparisons pass,
  including outbound database calls, methods, authorization, malformed and
  duplicate JSON fields, invalid UTF-8, lone and paired Unicode escapes, body
  limits, redirects, asset ranges and conditionals.
  Four actual signed Telegram OIDC cases also pass: fresh and 299-second login
  tokens succeed; 300- and 301-second tokens fail, preserving fractional-second
  expiry behavior. JWKS is a disposable local provider.
- `python3 rust/tests/runtime_journey.py`: 113 checks pass over the real unchanged
  TypeScript SpacetimeDB module on an isolated local server. The sole Go source
  overlay changes Telegram's upstream URL; the native test executable substitutes
  that same client via its test-only constructor. No live credentials are used.
- Go imports an actual local GTFS archive through its accepted Rust helper,
  writes the real database and immutable bundle, and serves station search →
  departures → train stops. Rust then completes another confirmed database
  import from that actual feed, reads the same state and cookie, retains route
  watches and private incident data, writes settings/votes/comments, and deletes
  a route watch. Go then reads those native writes after rollback.
- Separate users retain separate settings and route watches. Anonymous mutations
  fail. Public area output omits the private description. Actual bot polling
  creates a persisted rider, sends a reply to the local Telegram provider, and
  advances the acknowledged offset.
- Go and Rust both recover when a real stations chunk has committed but the
  next trips chunk fails: the staged import is aborted, no schedule commit is
  attempted, and served stops and all committed bundle bytes remain unchanged.
  This check caught a scheduler result-field capitalization mismatch before
  deployment; requiring an observed successful import also fails that old code.
- Both executables reject a second owner of the same lock. Malformed feeds keep
  the committed bundle. Interrupting a real scraper HTTP request reaps the child
  before the parent exits; polling stops and the final state is quiet.
- A proxy drops one acknowledgement after a real database commit: the native
  request fails once, does not retry the mutation, and the next read observes
  committed state. A second proxy case delays the acknowledgement across
  SIGTERM: Go and Rust both return success while draining the request.
  Restoring the old global cancellation produced a 500 after commit and failed
  that exact assertion; the scoped cancellation fix restores success.
- Actual TCP checks pass for HEAD, ranges, connection reuse and the existing
  10-second incomplete-header deadline. Strict all-target Clippy passes.

The latest local run measured Go processes at about 28–30 MiB RSS and the native
debug test process at about 23 MiB; ten warm station searches had median times
around 0.5 ms and 0.6 ms respectively. These are development-host observations,
with different startup state and build modes, not production performance claims.

Optimized local release builds pass for all three executables. `make test build`
passes the native fixtures, all retained Go tests, and 213 unchanged browser
tests. The optimized executable also rejects an already held ownership lock
without changing its contents. The same provenance script supplies both old and
new builds. Docker cleans the two owned Cargo packages before compiling to
prevent stale cache artifacts from carrying a previous source or release version. The first
accepted image included a temporary Go rollback executable; subsequent images
contain only the native runtime and helpers. Previous release images are retained.
Linux image construction is verified during the parent deployment.

Remaining proof boundaries: no incident was manufactured to exercise actual
notification fan-out, automatic reconnect timing was not observed, and the short
production observation is not a long-duration soak. The TypeScript database
module remains unchanged because its Rust procedure error contract cannot yet
match the existing public interface; see the separate database blocker report.
