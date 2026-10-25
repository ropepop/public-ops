# Operational Logging

This is the canonical private SpacetimeDB module for short-lived operational
logging across deployments, the Pixel orchestrator, and Ticket Remote. It
replaces separate active logging destinations without joining or copying their
application state.

## Data layout

There is one canonical operational log-data table:

- `operationallog_event`: private, append-only operational events.

The explicitly approved prototype exception is `multimusic_test_event`, a
separate private table in this same database for Multimusic test builds. It
stores only bounded diagnostic categories, measurements and opaque build/run
correlation IDs, with five-day retention. It contains no account details,
tokens, URLs, page content, song names or listening history.

Two private metadata tables support it:

- `operationallog_reporter`: domain-scoped writer authorization.
- `operationallog_retention_schedule`: one internal five-minute cleanup schedule.

The event table has fixed columns for domain, record type, source, operation,
event, level, status, result, scope, correlation, component, bounded metrics,
and timestamps. `detailJson` is limited to a 1 KiB JSON object with bounded
nesting, field count, arrays, and strings. Sensitive field names are rejected.
Email, user/session/chat identifiers, credentials, OCR/result text, URLs,
addresses, long opaque values, private paths, and other private-looking string
values are rejected by the central reducer as a final safety boundary.
The table does not store the authenticated writer identity; it stores only the
generic label assigned during reporter enrollment.

The column order is deliberate: row identity and schema first; domain and
classification next; safe scope/correlation/component references after that;
bounded detail and numeric measurements next; and retention plus occurrence,
recording, and expiry timestamps last. This keeps routine scans predictable
for the canonical operational domains. The Multimusic test exception does not
change that table or its existing retention.

The table and metadata are private. There are no public subscriptions and no
generic live append reducer.

## Retention

- Ticket operational events: 6 hours.
- Pixel operational events: 24 hours.
- Deployment run and phase events: 30 days.
- Explicitly selected, sanitized legacy archive rows: no automatic expiry.
- Multimusic test diagnostics: exactly five days from server receipt.

Cleanup runs every five minutes and deletes at most 1,000 expired rows in one
transaction by the `expiresAt` index. With no backlog, normal deletion can lag
expiry by up to five minutes; a backlog drains at up to 12,000 rows per hour.
Ticket browser admission is globally capped at 60 messages per minute, has a
fixed vocabulary of at most 66 names, and every informational browser name is
sampled into one shared minute bucket. Cleanup capacity is therefore more than
three times that browser bound. Typed Ticket latency proof is separately capped
at 30 new phase rows per minute and eight rows per trace. Together, the maximum
sampled browser and latency-proof rates use less than half of cleanup capacity,
leaving headroom for warnings and other domains. Archive rows use a far-future
expiry and stay outside the normal cleanup range.

Multimusic cleanup has an independent 1,000-row allowance in each scheduled
transaction. Its global admission cap is 180 new rows in a rolling minute,
below its own 200-row/minute cleanup capacity; retries do not consume admission.
Expiry excludes rows from agent reads immediately. Physical deletion can lag
by five minutes without a backlog. Client clocks cannot extend the server TTL.

## Writer contracts

The owner enrolls each dedicated non-owner identity for exactly one live
domain: `deployment`, `pixel`, `ticket`, or `multimusic_test`. Trying to enable
a second domain for the same identity is rejected; disable the old assignment before enabling the
new one. The database owner may write all domains; production deployment
reporting currently uses that owner path.

Live reducers are domain-specific:

- `operationallog_append_deployment_run`
- `operationallog_append_deployment_completed_run`
- `operationallog_append_pixel_event`
- `operationallog_append_ticket_event`
- `operationallog_append_ticket_latency_phase`
- `operationallog_append_multimusic_test_events`

Deployment completion accepts the existing bounded phase-bundle format and
inserts all phases plus the finished run in one transaction. Pixel uses the
same fixed 11-value vocabulary as the previous observability module. Ticket
accepts only its safe event shape and preserves minute-bucket sampling for
known high-volume informational events.

Ticket action latency proof uses the separate typed reducer but still writes
to the same `operationallog_event` table with six-hour retention. One opaque
24-hex trace ID joins at most eight fixed checkpoints: browser intent, reducer
commit, phone observation, executor start, action completion, captured frame,
relay send, and browser render. Action, phase, component, status, and proof are
fixed vocabularies. Phase and end-to-end latency use `durationMillis` and
`totalDurationMillis`; post-action frame phases carry a bounded frame sequence
in `count`.

The latency reducer accepts no free-form detail, screen content, account or
session identity, command payload, coordinates, device identifier, URL, or raw
revision. Exact phase retries are no-ops and changed retries collide. Producers
must write this diagnostic evidence asynchronously: logging failure must never
make a Ticket action or stream fail.

Every live ID is deterministically prefixed by its domain. An exact retry is a
no-op. Reusing an ID for a different payload fails the whole transaction,
except for a sampled Ticket minute bucket, where later details are deliberately
dropped.

The Multimusic reducer accepts one `events` array argument: HTTP body `[events]`,
at most 32 entries and 32 KiB. Entries are `{eventId, buildId, runId, sequence,
elapsedMillis, event, fieldsJson}`. Event IDs are 32 lowercase hex characters,
launch IDs 24; build IDs are bounded safe tokens. Sequence is at most one
billion and elapsed time at most seven days. `fieldsJson` is a maximum 1 KiB
object with event-specific fixed keys and enum values; numeric/boolean strings
are canonicalized. No free-form text is admitted. Optional command, selection,
document and snapshot correlations are opaque 32-hex IDs. Exact retries retain
their original receipt/expiry; changed payloads collide atomically. The SDK's
HTTP 530 admission-limit error is retryable. Other invalid payloads must be
dropped or repaired locally, without blocking browser gestures or playback.
`native.queue` alone may include optional `metadataOnlyCount`, an integer from
0 through 50. This counts queue entries matched from metadata alone; the field
does not change playback decisions. Existing queue events without it remain valid.
`native.stage` may include optional `domain` and signed 32-bit integer `code`
for bounded platform errors. Domains are limited to `MPErrorDomain`,
`MPMusicPlayerControllerErrorDomain`, `NSOSStatusErrorDomain`,
`NSURLErrorDomain`, or `other`; error messages and arbitrary domains are rejected.
`native.state` alone may add seven optional ownership measurements:
`rawNativeIndex` (integer -1 through 1,000), `savedCursor` and `nativeOffset`
(integers -1 through 50), `catalogMatchCount` (integer 0 through 50),
`catalogIDPresent` and `matchAtNativeIndex` (booleans), and `ownershipReason`.
The reason is limited to `no_checkpoint`, `inactive_checkpoint`, `missing_item`,
`missing_catalog_id`, `invalid_native_index`, `id_mismatch`, or `mapped`.
The four new integer fields accept typed integers or canonical integer strings;
decimal, signed-zero, plus-prefixed and leading-zero strings are rejected.
These fields record no catalog identifiers, titles or hashes and do not alter
playback policy. Existing state payloads and all other event contracts remain valid.
`native.state` may also include optional `rawPlaybackState`, a canonical integer
from 0 through 5 matching Apple's native playback-state value. It distinguishes
paused, interrupted and seeking observations without changing the existing
`state` vocabulary; it carries no song metadata.
`web.aggregate` also accepts optional `renderAtLeast4Count`, `adapterOver50Count`,
`progressRenders`, and `progressRowsScanned` integer counts from 0 to one billion,
plus finite fractional `adapterTaskMaxMs` from 0 to 604,800,000 milliseconds.
Threshold counts compare raw durations before rounding: renders at least 4 ms,
synchronous adapter callback tasks over 50 ms. Nested callbacks count once;
website handlers are excluded. Progress counts isolate paints without root,
metadata, intent or source-highlight changes. The existing 1 KiB/48-field limits,
event name, privacy boundary, retention and diagnostics switch remain unchanged.
At most one terminal command measurement may accompany each existing aggregate.
Its opaque `commandId`, finite document-relative `commandStartedMs` (0 through
604,800,000), and canonical integer `commandFrameOutcome` must appear together.
Optional `feedbackFrameMs` and `completedFrameMs` are finite durations from 0
through 60,000 milliseconds to a subsequent animation-frame opportunity;
they do not measure physical touch or screen presentation. Outcome codes are
1 completed native state with matching rendered controls, 2 rejected, 3 timed
out, 4 superseded, 5 unmeasured hidden/detached controls, and 6 unaccepted/stale
completion. Only outcome 1 includes—and requires—`completedFrameMs`. Feedback
may be absent when no visible control change was verified. Optional canonical
integer `commandTimingDroppedCount` (0 through one billion) reports the interval
drop count and may appear without a command sample. Legacy aggregates remain
valid; this adds no events, admission allowance, or retention extension.

`native.controls` measures the native transport separately. Each terminal sample
requires `command` (`play`, `pause`, `next`, `previous`, or `seek`), `commandId`,
run-relative `commandStartedMs`, and the same `commandFrameOutcome` vocabulary.
The same duration/drop bounds apply. Optional `nativeConfirmedMs` is stamped at
the successful playback call's return, before logging dispatch; outcome 1 requires
it and a `completedFrameMs` no earlier than that confirmation. Rejected/timed-out
samples cannot claim native confirmation. Native frames describe a verified
SwiftUI control update followed by a refresh opportunity, never physical pixels
or touch latency. Producers emit at most one queued sample per second, bound the
pending queue at 128, and cancel probes/pending samples when diagnostics turn off.
Events use the existing persistent buffer, writer authorization, global 180/minute
admission, five-day expiry and cleanup; no table or retention policy is added.

`operationallog_import_legacy_events` is owner-only, typed, and limited to 64
events and 64 KiB per call. Non-archive rows preserve supplied occurrence and
expiry timestamps. Only imported ChatGPT rows may select archive retention;
there is no active ChatGPT writer.

## Local checks

From this directory:

```bash
make test
make build
```

`make build` typechecks and builds the locked TypeScript module into
`spacetimedb/dist/bundle.js`; it does not publish. The accepted production
cutover and rollback are recorded in [Cloud timings](../../docs/runbooks/CLOUD_UNIFIED_TRIAL.md#logging-typescript-module-accepted-production-cutover).
Ordinary builds have one TypeScript owner. Prepare dependencies through scoped
`logging` setup.

`make test` owns the accepted module domain and genuine 1001→1→0 cleanup
journey once, plus the existing reporter, deployment integration, retained-
history and inventory journeys. `make module-test` runs the module boundary
alone without production credentials. It also republishes the current TypeScript
fixture over populated tables and checks exact retained rows and the wire schema.
This is source-local recovery proof; it does not identify a saved production
rollback artifact. The check exercises actual authorization, idempotence,
five-day expiry, admission limits, a bounded agent read, and the independent
1001→1→0 cleanup boundary. The retained schema snapshot is an independent wire
contract; the new private table and batch API have an explicit additive contract.
Matching SDK argument-type extras remain qualified.

First publish only a saved-source JS bundle through the existing Maincloud
publisher with explicit `--js-path`, `--no-config` and `--delete-data=never`.
Keep an exact, verified current-language bundle for production recovery; source
history and local republication do not replace that database artifact. Any
rollback must retain all current tables and fields. An older three-table bundle
cannot be restored with data preservation; never delete production data to
restore an old module. Completed cross-language cutover tests are retired.

## Private database inventory

Before a migration or whenever a new Spacetime database is introduced, run:

```bash
./scripts/inventory-private-log-sources.sh
```

The inventory uses the authenticated CLI database list and schema descriptions
only. It never reads rows. Every table whose name looks like a log, trace,
audit, event, attempt, history, batch, phase, run, telemetry, observability,
diagnostic, breadcrumb, metric, or activity surface must have an explicit
decision in `scripts/private-log-source-classification.json`: canonical log,
legacy logging source, application state, or the exact approved test exception.
New unclassified candidates and
unexpectedly public log tables fail the check so they cannot be silently left
outside the canonical design. `test_log_exception` is accepted only for private
`operational-logging-prod.multimusic_test_event`; it cannot waive another name,
database or public access. Exactly one private canonical log table is still
required.

Paused and otherwise uninspectable databases are named and make the default
result incomplete. `--allow-incomplete` is available only after those databases
have been deliberately reviewed; it does not waive unknown candidate tables or
the core contract that exactly one private canonical log-data table must exist.
The existing launcher builds the shared Go operator package and runs its
schema-only inventory mode. The former Python interpreter override is retired. The fixture-backed inventory contract is
included in `make test`. The October 14 authenticated inventory described seven
of ten databases: exactly one private canonical log table, zero unclassified
candidates and three existing paused databases. Those paused schemas remain
uninspected; rerun and classify the actual result before a migration. The focused
contract check is:

```sh
python3 -B tools/example.invalid/tests/private_log_inventory_e2e.py tools/example.invalid/go/bin/arbuzas-deployment-validate-native
```

Run this focused command from the repository root. It checks the current Go
owner against independent schema, privacy and process expectations. Ordinary child cancellation is covered;
SIGKILL and arbitrary grandchildren are not exhaustively proved.

## Deployment timing reporter

Use `scripts/report-deployment.sh`. It supports `run-start` and the preferred
atomic `run-complete` command. Its existing launcher builds the command in the
shared operations Go module with its pinned dependencies, then runs it at the
established workload-local path. The reporter defaults to a detached,
best-effort call and never receives deployment output. The default `spacetime`
CLI for `https://maincloud.spacetimedb.com` receives the repository publisher
file through one private config pipe, captured once and reused for retries.
An explicit program or CLI-root override, including a nonempty environment
override, keeps that CLI's existing login. Other servers do not receive the
repository publisher.

The repo deployment script prepares the source-fresh reporter once before the
run starts, then uses its native `clock-millis` command for every phase. It
starts reporting through `detach-report`, which launches the same executable
in a new session with `--wait`; bounded retries and network latency stay outside
the deployment path. The Go compiler is not invoked per phase or reporting event. Build,
clock, and logging failures remain best effort; the standalone reporter's
`--strict` option returns a failure. The established launcher validates sources
before execution, so a previous build cannot silently hide edits.

Run `make reporter-test` for executable command, retry and signal contracts.
`reporter/tests/clock_e2e.py` and `reporter/tests/detached_e2e.py` cover the native
clock, source-fresh build and detached lifetime. The old shell is recovered from
Git only for comparisons. A failed native read uses the existing coarse Bash
counter; its one-second precision and wall-clock basis are weaker than the
normal monotonic clock. Local timing samples do not prove network latency.

Configuration:

- `OPERATIONAL_LOGGING_DATABASE` (default `operational-logging-prod`)
- `OPERATIONAL_LOGGING_HOST` (default `https://maincloud.spacetimedb.com`)
- `OPERATIONAL_LOGGING_SPACETIME_BIN` (default `spacetime`)
- `OPERATIONAL_LOGGING_SPACETIME_ROOT` (optional isolated CLI/auth directory)
- `OPERATIONAL_LOGGING_RETRY_ATTEMPTS` (default `7`, range `1..10`)
- `OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS` (default `1`, range `0..30`)

## Production target

The active database is `operational-logging-prod`. On 2026-07-22, all eligible
history passed parity and the two standalone log-only databases were deleted.
Ticket and ChatGPT application databases remain, but their old log tables have
no active writer. Publishing, reporter enrollment, any later legacy import, and
database retirement remain explicit operator actions. Follow
[`docs/runbooks/OPERATIONAL_LOGGING.md`](../../docs/runbooks/OPERATIONAL_LOGGING.md).
