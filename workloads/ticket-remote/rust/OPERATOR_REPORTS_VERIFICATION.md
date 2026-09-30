# Native read-only Ticket reports

The existing `ticket-remote` executable now handles `activation-report` and
`trace-spacetime` before loading the server or starting its runtime. The two
existing script entrypoints build that binary through Cargo's cache, then exec
the corresponding command. `make activation-report` still invokes its original
script. No dependency, crate, database module, service or production writer was
added.

```bash
./scripts/report-activation-ledger.sh --help
make activation-report
./scripts/trace-spacetime.sh
make reports-test
```

Both reports keep the installed Spacetime CLI as the SQL and authentication
owner. They preserve the original host/database/ticket environment precedence,
SQL quoting and projections. Activation uses the trailing 30-day UTC default,
keeps fetched policy rows in memory and prints only grouped counts. Trace uses
the trailing 30-minute UTC default, the same digit-filtered limit, four Ticket
projections and the shared operational-logging database. Its timestamp-first
logging rows are sorted in descending byte order before applying the limit.
Neither command requests a reducer, starts a server or changes phone demand.

Help remains on stdout and contacts no database. Ordinary CLI errors retain
their status; the final logging query preserves the old shell's status-one
error contract. Missing or non-executable CLI programs fail with 127 or 126.
SIGTERM/SIGINT cancel and reap the command's private CLI process group before
returning 143/130, including a child created by the installed version launcher.

## Actual disposable proof

`rust/tests/operator_reports_e2e.py` freezes the two original scripts from
`d07a4763ca0531b29eaf78b3a1abd7c411eb05e3`:

- `workloads/ticket-remote/scripts/report-activation-ledger.sh`
- `workloads/ticket-remote/scripts/trace-spacetime.sh`

It copies six production private table declarations unchanged into one owned
module and adds only synthetic seeding. The real Spacetime database and CLI
perform publication, authentication, SQL and output formatting. A private CLI
root/config uses a generated loopback identity; only installed public binaries
are shared. The user's CLI login/config is neither opened nor copied. The
ordinary loopback proxy forwards requests and supplies response delay or
authorization failure; it supplies no SQL or report behavior.

The final run passed **96 checks**:

- Original shell → native → original shell SQL and stdout are identical over
  populated private tables, including quote escaping, grouped counts beyond
  one unsigned 32-bit value and Unicode policy text.
- Actual current launchers and the Make activation caller produce the same
  SQL/output. Empty results, UTC default windows, digit filtering and limits
  preserve the old behavior; aggregate output excludes IDs and raw rows.
- The real database refuses anonymous private SQL. Authorization refusal and
  actual private-config filesystem denial fail both owners without success
  output; help performs no SQL.
- SIGTERM during a held real SQL response returns the expected statuses.
  Every member of the native query's observed process group disappears. The
  fixture explicitly removes the old shell's child group after demonstrating
  its old termination behavior; automatic legacy cleanup is not claimed.
- Full six-table readbacks remain identical before and after all reports and
  failure controls. Private config remains mode 0600. All successful fixture
  processes, identities, state and sockets are removed.

The receipt is `output/rust-migration/ticket-reports-final-journey.log`.
Its tested native SHA-256 is
`7c85eba899602e8c8e6bbe04918e9fb60d311af241c0ab48913956163034653e`.
Strict Clippy passed in 3.06 seconds, recorded in
`ticket-reports-final-clippy.log`; `ticket-reports-source-identity.json` records
the seven source/caller hashes, both frozen shell hashes and ownership checks.
Seven earlier setup failures were diagnosed and their inactive private state
removed: readiness parsing, the version launcher's documented root/config
arguments, mutually exclusive CLI login options, and forwarded HTTP metadata.
No production data or credentials were used in those attempts.

## Actual production read-only gate

Root ran the existing production interfaces without service, browser or phone
effects. With aggregate since fixed to `2026-08-31T00:00:00Z`, original shell →
native thin launcher → original shell produced byte-identical **68-line**
output using the existing production identity. The warm native caller reused
Cargo's cache in 0.38 seconds.

With trace since fixed to `2026-09-30T10:14:00Z` and limit five, original shell
and native output were byte-identical **5,712 bytes**, with all five projections
succeeding. The later original-shell output was **5,672 bytes**, again with all
five sections succeeding. Live phone-report and operational-log values advanced
normally at 10:52:42/10:52:56 UTC while `desiredActive` remained false. Three-way
trace equality is therefore **not claimed**.

`output/rust-migration/ticket-reports-production-proof.json` records lengths,
hashes, sections and permissions. All three trace receipts remain mode 0600;
their private operational rows are not copied into this document. No Ticket
server or phone deployment was needed for these local operator commands.
