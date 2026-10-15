# Train runtime verification

Use the workload [README](../README.md) for the normal check and deployment
path. The current Go owners have focused source, HTTP, database, operator and
Telegram checks; old language comparisons remain historical acceptance evidence.
Their success is not current production/browser proof.

From `workloads/train-bot`:

```sh
make test vet build
make runtime-test
make operator-test
make bot-test
```

The existing primary Python owners under `rust/tests/` retain their filenames
but run the current Go programs. They accept explicit prepared program/probe
paths and a regular, non-linked, non-empty `--bundle`; ordinary checks never
materialize historical source or compile Rust. Current package probes use
private compiler overlays only, never production flags, legacy SQLite state or
an inline notification sender. Build probes with the existing fixed
`http`, `bot`, `runtime` preparation kinds; Make owns their pinned inputs.

`runtime-test` covers independent HTTP/auth/session/current asset contracts and
real GTFS→database→cache→bundle→served behavior. Current Go stop/restart retains
cookies, settings, routes and separate users. Partial import abort, mutation
acknowledgement uncertainty, committed-write drain, held publisher lock,
malformed feed, owned child interruption and final quiet remain explicit.
`operator-test` covers actual sync/profile/ticket flags, private files, populated
storage, exact effects and failure/retry contracts. Its existing disposable
database also retains synthetic rows in every current table through canonical
TypeScript publication, server restart and fixture restoration with deletion
disabled, and checks every table's anonymous SQL boundary. The seed includes
nested optional records, arrays, Unicode, maximum u32 and a large u64; its
scheduled job is one day ahead and must never execute during this bounded check.
A killed operator's pending
import may require explicit abort; automatic cleanup is not assumed.
`bot-test` asserts current menu/check-in/report/settings/provider/cancellation
outcomes; bare old-language equality is not an ordinary gate.

All primary runtime providers are loopback-only, with disposable keys/state and
explicit private CLI configuration. They do not authorize real Telegram
messages. Shared Go package checks own auth/SSO lifetimes; source freshness,
durable synthetic acceptance, deployment and signed-in browser behavior are
separate layers.

The notification journey admits the prepared canonical TypeScript bundle and
builds one disposable current module with its existing fixture procedures. It
publishes with deletion disabled and checks atomic enqueue, rollback, recipients,
acceptance-time preferences, restart, current opt-outs, original-report warning
deadlines, history catch-up, report latency, Telegram cooldown and receipt-write
failures. Its additional database inspection/time controls are appended only
to disposable module copies, never to the canonical module. The prior-module
upgrade comparison remains frozen migration evidence.

The importer clock test uses explicit Riga timestamps for both daylight-saving
changes and trips above 24:00 on and before those dates. GTFS counts elapsed
time from noon on the original service date minus twelve hours; it does not
advance the calendar date before choosing that origin.

## Runtime and acceptance boundaries

- Keep the existing SQLite migrations, database identities, service signing,
  cookie format, public redaction and single-instance lock. The current Go executable owns these contracts; old language snapshots
  are historical evidence only.
- The importer writes a validated snapshot before the one runtime owner commits
  the schedule and publishes bundles. Check `trainbot_service_day.importedAt`,
  its embedded stations and stored trips; the retired station projection and
  deleted staging chunks are not import-success evidence.
- Identical feed content retains the bundle hash and first generated timestamp.
  Verify the actual stored schedule, public manifest/slices and station search →
  departures → itinerary/map journey before calling a changed publication path
  accepted. Public output must exclude private provenance.
- A lost mutation acknowledgement is an uncertain result, not permission to
  replay. Observe the durable outcome. Shutdown must drain committed HTTP writes,
  stop/reap the importer or publisher and release ownership only afterward.
- `spacetime-sync -dry-run` still writes configuration. The ticket command
  does not enable a native test-login endpoint.
- Real incident notification fan-out, automatic reconnect timing and a long
  production soak were not established by the old migration run. Saved-session
  continuity is separate from a fresh provider login.
- The September 30 shutdown-classification repair was locally verified, but its
  candidate receipt did not record separate deployed acceptance. Verify release
  ancestry and the affected behavior before treating that historical gap as
  closed; do not infer deployment from a local test.
- The active database remains TypeScript. The retired Rust investigation and
  its String procedure error blocker remain recoverable from Git; current real
  notification transactions retain the HTTP 500 domain-error contract.

Dated migration logs, measurements and exact old release identities are
recoverable from Git; they are not requirements to repeat every historical test
for an unrelated change.
