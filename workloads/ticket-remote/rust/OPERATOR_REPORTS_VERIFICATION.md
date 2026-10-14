# Read-only Ticket report contracts

The existing `ticket-remote` executable handles `activation-report` and
`trace-spacetime` before loading server runtime. Existing script entrypoints
build it through the existing pinned Go native owner, then exec that subcommand:

```sh
./scripts/report-activation-ledger.sh --help
make activation-report
./scripts/trace-spacetime.sh
make reports-test
```

Run from `workloads/ticket-remote/`. The installed Spacetime CLI owns SQL and
authentication. Keep host/database/ticket environment precedence, SQL quoting
and private projections. Activation defaults to 30 UTC days and prints grouped
counts. Trace defaults to 30 UTC minutes, applies the digit-filtered limit to
four Ticket projections and central operational logging, and sorts timestamp-first
logging rows locally in descending byte order. Results stay in memory.
Neither report calls a reducer, starts a server or changes phone demand.

Help writes stdout without database access. CLI errors preserve status; the
last logging query retains its status-one error contract. Missing/non-executable
CLI programs fail with 127/126. SIGTERM/SIGINT cancel and reap the private CLI
process group, including a version-launcher child, before returning 143/130.
Keep production output private.

`rust/tests/operator_reports_e2e.py` compares actual reports/callers against the
original scripts frozen at `d07a4763ca0531b29eaf78b3a1abd7c411eb05e3`, using a
populated disposable database, isolated identity/config and real CLI.
It covers SQL/output parity, permissions, cancellation, unchanged durable rows
and cleanup. The user's CLI login/config must not be copied into fixtures.
Historical pass counts and production read-only receipts are recoverable via
[the history index](../../../docs/archive/README.md); they are not current test results.
