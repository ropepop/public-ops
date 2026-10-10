# Train runtime verification

Use the workload [README](../README.md) for the normal check and deployment
path. These focused fixtures exercise native owners against frozen Go sources
and disposable state. Their historical success is not current production proof.

From `workloads/train-bot`:

```sh
make runtime-test
make operator-test
make legacy-test
cargo clippy --locked --manifest-path rust/Cargo.toml --all-targets -j1 -- -D warnings
```

`runtime-test` runs `rust/tests/http_compat.py` and
`rust/tests/runtime_journey.py`, plus `rust/tests/notification_journey.py`. They cover HTTP/auth/session behavior,
SQLite and real SpacetimeDB handoff, Go → Rust → Go retained data, GTFS import,
bundle publication, authorization/privacy, partial-import abort, lost
acknowledgement without mutation replay, shutdown drain and owned child cleanup.
`operator_journey.py` covers sync/profile/ticket commands, flags, private files,
populated storage, real failures and rollback. A killed operator's pending
import may require an explicit abort before retry; automatic cleanup is not
assumed.

For the separate Telegram handler comparison, materialize the old workload
with `python3 rust/tests/legacy_go.py /path/to/disposable-oracle`. Its printed
directory is the Go working directory. Map added
`internal/bot/native_probe_test.go` to
`rust/tests/support/go_bot_probe.txt` through Go's `-overlay` option and
build with `go test -c ./internal/bot`. Build the native fixture with
`cargo test --manifest-path rust/Cargo.toml --lib --no-run -j1`, then use a
disposable RSA key:

```sh
python3 rust/tests/bot_http_journeys.py --go /path/to/go-bot-test --rust /path/to/native-lib-test --key /path/to/disposable-key.pem
```

These fixtures reject non-loopback peers. They do not authorize live Telegram
messages or prove real notification delivery. Independent build metadata checks
are in `workloads/satiksme-bot/rust/tests/build_metadata_e2e.py` (repo root).

The notification journey publishes the prior and candidate TypeScript modules
over the same populated disposable database with deletion disabled. It checks
the previously missing atomic enqueue, rollback, recipient/wording continuity,
acceptance-time preferences, restart, current opt-outs, original-report warning
deadlines, history catch-up, report latency, Telegram cooldown and receipt-write
failures. Its additional database inspection/time controls are appended only
to disposable module copies, never to the canonical module. The frozen Go
notification no-retry expectations are superseded by this real-owner contract.

The importer clock test uses explicit Riga timestamps for both daylight-saving
changes and trips above 24:00 on and before those dates. GTFS counts elapsed
time from noon on the original service date minus twelve hours; it does not
advance the calendar date before choosing that origin.

## Runtime and acceptance boundaries

- Keep the existing SQLite migrations, database identities, service signing,
  cookie format, public redaction and single-instance lock. Frozen Go source
  belongs only in temporary comparison directories or retained rollback releases.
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
- The [database fixture](../spacetimedb-rust/README.md) remains blocked on its
  String procedure error contract. Storage compatibility alone is insufficient.

Dated migration logs, measurements and exact old release identities are
recoverable from Git; they are not requirements to repeat every historical test
for an unrelated change.
