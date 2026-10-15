# Ticket source and comparison boundary

The accepted public server is Go in `cmd/ticket-remote/` and `internal/`.
`make build` writes `bin/ticket-remote`; `make test` exercises current Go process,
authentication, HTTP, browser, database-module and private SDK owners. The
existing deployment owner builds the Linux program locally and ships its checked
program, public CA trust and small manifest to the pinned Alpine runtime.

The inactive public Rust package, its comparison helpers and Rust Docker recipe
were retired after source, production, signed-in browser and exact rollback
acceptance. They remain recoverable at shared revision
`4282c59fd0722dd07ba257bc63c4e1a3a2ea1b76` under their original
`workloads/ticket-remote/rust/` paths. The earlier accepted Go comparison module
remains at `645ca9031b4a89ad3848591127fbae060bac72d5`.
These exact Git references preserve meaningful historical authorities without
keeping a second normal build route. Do not substitute current source when
reconstructing an old comparison.

The current TypeScript database package in `spacetimedb/`, private SDK sources
and generated bindings, browser source/assets and all durable application data
retain their separate owners. Current behavioral Python journeys live in
`tests/`; read-only report proof remains in `rust/tests/operator_reports_e2e.py`.
The former `rust/tests/executable_contract.rs` process assertions now belong to
the current auth and admin HTTP journeys in `tests/`. Its historical comparison
source remains recoverable from the exact Git revision above; no obsolete Cargo
or comparison route is kept to run it.

Read-only operator reports use the current Go executable;
see [report contracts](OPERATOR_REPORTS_VERIFICATION.md).
Source retirement deletes no immutable release, image, deployment history or
rollback admission. Those retain their exact verified identities and existing
owner. Current limits are in [CURRENT.md](../CURRENT.md); dated proof is
recoverable through the [history index](../../../docs/archive/README.md).
