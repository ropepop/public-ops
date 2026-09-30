# Private analyzer effects candidate

The inactive Rust candidate uses the existing report transactions and private
message claims. Production remains Go until the worker's complete acceptance
and the separate rollout pass. Never start both workers against live state.

Verified locally on 2026-09-29:

- `python3 rust/tests/effects_compat.py`: 132 retained Go/Rust comparisons of
  observable outcomes and database requests. Covers explicit/key-derived IDs,
  hidden reports, original vote sources, receipt recovery after a failed reply,
  grouped claim failure before public writes, expiry after claims, confidence,
  report-reference grounding, rejection versus ambiguous failure and omitted
  signal fallback.
- `python3 rust/tests/effects_database.py`: 18 journeys against the unchanged
  TypeScript module on a populated disposable SpacetimeDB. Go claims and writes
  are reconciled by Rust; real source votes and vehicle/area aliases persist;
  a proxy commits an actual transaction and drops its reply; saved claims and
  receipts survive a database restart. All temporary servers and state are
  removed afterwards.
- `python3 rust/tests/database_e2e.py rust/target/debug/examples/database_probe`:
  116 existing public database HTTP and publication checks still pass.
- `cargo clippy --locked --manifest-path rust/Cargo.toml --features server
  --lib --example effects_probe -j1 -- -D warnings` passes.

The differential oracle is reconstructed from Git `1e5b09bd` into a temporary
checkout, with a package-local probe added only to that checkout. It calls the
original Go owners; production code has no added test exports. JSON objects in
procedure arguments are compared by content, and dropped-connection wording is
allowed to differ between net/http and reqwest while the affected procedure,
claim, outcome and retry behavior remain exact.

These checks do not prove live Telegram collection, model/provider behavior,
worker scheduling/finalization, production resource behavior or browser flows.
Those have separate owners and acceptance. The effect clock is checked after
every source claim, immediately before the public action, so a source that ages
out during analysis cannot publish merely because the batch started earlier.
