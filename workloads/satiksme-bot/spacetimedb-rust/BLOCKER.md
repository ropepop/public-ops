# Database language migration compatibility blocker

Status: **blocked; the TypeScript database remains canonical and deployed**.
No Rust database replacement has been published to production. The schema-only
Rust package is retained for the verified storage migration boundary; it does
not implement the 59 active procedures/reducers.

On 2026-09-29, the unchanged TypeScript module and a minimal Rust module were
published sequentially to one disposable local SpacetimeDB 2.6.0 instance.
Rust used SDK 2.6.1, rustc 1.94.0 and `wasm32-unknown-unknown`. The tested
anonymous request was the existing `satiksmebot_bootstrap_me` endpoint; its
rejection is `telegram auth required` before any write. The Rust probe uses
the existing JWT-presence and Telegram-subject rejection checks and the documented `String` procedure + panic
error pattern. It is a boundary test, not a substitute implementation.

| Case | HTTP result | Observed body |
| --- | --- | --- |
| Existing TypeScript String success (`schema_info`) | 200 | Existing JSON encoded as a String |
| Rust String success | 200 | Same bytes |
| Existing TypeScript rejected `bootstrap_me` | 500 | `The module instance encountered a fatal error: telegram auth required` |
| Rust String rejected `bootstrap_me` | 500 | Wasm backtrace; the authentication reason is absent |
| Rust typed `Result<String, String>` rejection | 200 | `[1,"telegram auth required"]` |
| Rollback to unchanged TypeScript | 500 | Exact original authentication error restored |

Returning a typed Result would change the public return type and transport
status. It cannot preserve the existing clients. The accepted native server also
includes failed procedure response bodies in its errors
(`rust/src/spacetime.rs`, `procedure_with_token`). The retired Go client had the
same contract. Hiding or
rewriting this failed comparison would not establish compatibility.

The installed SDK documents panic messages as reaching callers, but actual
host behavior differs. Source inspection confirms the underlying limitation:

- [SDK procedure ABI](https://github.com/clockworklabs/SpacetimeDB/blob/v2.6.0/crates/bindings/src/rt.rs): the procedure export writes only the declared return value, then returns zero; no reducer-style error sink exists.
- [Wasmtime procedure host](https://github.com/clockworklabs/SpacetimeDB/blob/v2.6.0/crates/core/src/host/wasmtime/wasmtime_module.rs): `call_procedure` forwards the Wasmtime trap; nonzero procedure return values are reserved.
- [Common procedure host](https://github.com/clockworklabs/SpacetimeDB/blob/v2.6.0/crates/core/src/host/wasm_common/module_host_actor.rs): `call_procedure` turns that trap text into the caller's internal error.
- [Runtime logger](https://github.com/clockworklabs/SpacetimeDB/blob/v2.6.0/crates/core/src/host/instance_env.rs): the panic message is logged but is not attached to that caller error.

Reproduce with `python3 tests/procedure_error_compat.py`. The test requires the
existing TypeScript dependencies, local SpacetimeDB CLI, Cargo and the WASM
target. It owns a loopback process and temporary database, uses no credentials,
checks normal String output, demonstrates both incompatible error alternatives,
and verifies TypeScript rollback. It never publishes to production. The test
passes when this explicitly recorded blocker is reproduced; a future corrected
SDK/host will fail that expectation and require revisiting the acceptance gate.

The independent `python3 tests/schema_upgrade.py` test verifies all 26 populated
tables, every public/private boundary, restart, and TypeScript rollback with
`--delete-data=never`. Passing storage compatibility does not establish the
missing behavior compatibility or deployed journeys.

Unintegrated helper prototypes were removed from the active tree rather than
retaining an unused alternate implementation. They remain recoverable in Git
commits `f41cfb64` and `79114928`. The private analyzer remains in scope as an
active service; its database operations share this blocker. Resume a full port
only after a supported host/SDK path preserves the existing String error
contract, or an explicitly planned client/protocol transition is accepted and
verified. No framework, proxy error translation, or production database change
was introduced to bypass the issue.

## Rechecked 2026-09-30 (Europe/Riga)

With access restored, `procedure_error_compat.py` and `schema_upgrade.py` both
passed again on an owned loopback CLI/server 2.6.0 instance and Rust SDK 2.6.1.
All 26 populated tables, public/private boundaries, restart and TypeScript
rollback survived. The actual anonymous rejection still loses its reason with
Rust String panic; typed Result still returns HTTP 200 and changes the return
shape. TypeScript rollback restored the exact original HTTP 500/authentication
error. Direct inspection of the installed SDK confirms the single declared
return-value sink and zero-or-trap procedure export. Both owned processes and
disposable state were cleaned. No production publication or live user-row
inspection was performed; the existing TypeScript module remains canonical.
