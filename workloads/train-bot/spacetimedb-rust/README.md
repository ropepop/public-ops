# Train database Rust compatibility proof

The TypeScript database remains canonical. Rust replacement is blocked by a
verified public error-response incompatibility in SpacetimeDB 2.6.0 with Rust SDK
2.6.1. This directory contains test fixtures, not a deployable application module.
Normal build/publication entrypoints and `spacetime.json` are unchanged.

Run:

```sh
python3 tests/schema_upgrade.py
python3 tests/procedure_error_contract.py
```

The first test creates a temporary TypeScript fixture from the actual source,
populates every table with synthetic data, upgrades to the Rust schema fixture
with deletion forbidden, checks all table visibility rules, restarts, and rolls
back to TypeScript. Its scheduled callback rejects execution; synthetic schedules
are set one day ahead. This proves storage layout only. It does not verify the
eight live views, real scheduled execution, browser sessions, or user journeys.

The second test demonstrates why the current protocol cannot be preserved:

- TypeScript and Rust String procedure success responses match.
- TypeScript failures return HTTP 500 with the domain error message.
- Rust String procedure panics return HTTP 500 with a Wasm backtrace and lose the
  domain error message.
- Returning `Result<String, String>` yields HTTP 200 for both success and failure,
  wrapping values as `[0, value]` or `[1, error]`. That changes the existing API.

The supported Rust procedure interface has no separate error channel for the
existing String return type. Existing callers must not be silently changed to
accept another protocol. The unfinished business port was removed after this
blocker was reproduced. Revisit when a supported SDK/host combination preserves
the current response contract, or when an explicit API migration is authorized.

The storage fixture omits historical backfill defaults on
`trainbot_incident_summary`: the supported retained schema already has those
fields, and every row supplies them. The populated upgrade and rollback checks
verify this metadata difference.

See [verification.md](verification.md) for exact evidence and limitations.
