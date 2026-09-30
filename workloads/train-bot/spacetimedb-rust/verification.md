# Verified 2026-09-29

Source baseline: canonical Train TypeScript module at commit `008b7443`.
Host: SpacetimeDB CLI/server 2.6.0, commit
`31fd1c8c3346dfec38dfcc2e89c2ecf457cf26ff`. Rust SDK: 2.6.1.
All tests used owned loopback servers, synthetic data and disposable directories.
No production database or browser state was changed.

## Storage proof passed

All 35 actual persisted table layouts survived TypeScript → Rust, server restart,
and Rust → TypeScript rollback without deletion. Every public/private table
boundary matched. This included nested optional records, arrays, Unicode strings,
maximum u32 values, a large u64 identity, indexes, and a future scheduled job.
The test terminated its server and removed its disposable state.

The prototype additionally passed initial real database calls covering rider
settings, favorite/mute/subscription/ride state, route check-in read/write/delete,
and one-time login ticket insertion. It was not deployed and was removed after
the error protocol blocker below was demonstrated. These partial checks are not
end-to-end acceptance of a database replacement.

## Procedure error protocol is blocked

The minimal `procedure_error_contract.py` proof produced:

| Case | Observed response |
|---|---|
| TypeScript String success | HTTP 200, JSON string containing `{"ok":true}` |
| Rust String success | Identical response |
| TypeScript failure | HTTP 500, `The module instance encountered a fatal error: disposable procedure failure` |
| Rust String panic | HTTP 500, Wasm backtrace without the failure message |
| Rust Result success | HTTP 200, `[0,"{\"ok\":true}"]` |
| Rust Result failure | HTTP 200, `[1,"disposable procedure failure"]` |

This is supported by the installed SDK source: `rt.rs::IntoProcedureResult`
serializes the declared return value; `__call_procedure__` writes that result and
returns zero or traps. It has no reducer-style error sink. The
[official procedure documentation](https://spacetimedb.com/docs/functions/procedures/)
describes typed return values. A typed Result therefore changes the API instead
of preserving the existing String response.

Missing acceptance: full operation parity, live views, scheduled execution,
authenticated browser sessions, deployed user journeys and runtime measurements.
The working TypeScript implementation remains in place.

## Rechecked 2026-09-30 (Europe/Riga)

Restored access did not remove the SDK blocker. Both existing disposable probes
were rerun with CLI/server 2.6.0, commit
`31fd1c8c3346dfec38dfcc2e89c2ecf457cf26ff`, and Rust SDK 2.6.1.
All 35 populated tables, visibility, restart and TypeScript rollback passed
again. The independent error probe again matched String successes, lost the
failure reason with Rust panic, and returned HTTP 200 plus a typed envelope for
Rust Result. Both owned servers stopped and their temporary state was removed.
Installed `spacetimedb-2.6.1/src/rt.rs` was inspected directly:
`IntoProcedureResult` serializes the declared value and `__call_procedure__`
writes only that value before returning zero; it has no separate error sink.
No live module was published and no user rows were read.
