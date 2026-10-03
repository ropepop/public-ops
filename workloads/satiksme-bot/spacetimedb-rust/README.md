# Satiksme native database schema — behavior migration blocked

This package is not selected by any production build or publication entrypoint.
The existing TypeScript module remains canonical until active reducer/procedure
compatibility, populated disposable upgrade/rollback, and deployed journeys pass.
Table names, field order, indexes, visibility and nested types are preserved.
Retained analyzer tables protect stored data. The private analyzer is in scope
following the user's request to restore Rizhskie Zaycy processing; its operations
must pass the same compatibility and deployed-journey gates before replacement.

Run `python3 tests/schema_upgrade.py` with the existing TypeScript dependencies,
SpacetimeDB 2.6 CLI, and Rust `wasm32-unknown-unknown` target installed. The test
starts an isolated local database, populates all 26 actual table layouts from
the TypeScript source, upgrades with deletion forbidden, checks every row and
public/private boundary, restarts, and rolls back to TypeScript. All temporary
database state is removed. Test seeding code is never compiled into this package.

The old `public_incident.area` default was migration metadata for adding that
column to a historical schema. The supported retained schema already contains
it; all inserted rows supply it explicitly. Rust omits that historical backfill
default because SDK 2.6 cannot express its allocated string value as a constant.
The populated upgrade and rollback checks cover this metadata difference.

The real procedure boundary check found an SDK/host error-response incompatibility.
See [BLOCKER.md](BLOCKER.md) for exact observed results and upstream source.
Run `python3 tests/procedure_error_compat.py` to reproduce the String response
comparison and safe rollback. The behavior port is not active; unsupported
error propagation is not accepted as a completed migration.
