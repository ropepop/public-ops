# Deployment reporter Rust acceptance

Accepted through the canonical local command on 2026-09-29. The deployed
SpacetimeDB schema, authentication, owner identity, private table, deterministic
IDs and retention are unchanged. The existing ops deploy script, retired timing
shim and Pixel APK deploy caller all continue using `scripts/report-deployment.sh`.
The launcher builds this locked workload-local package and executes it. The old
shell implementation is removed from the active path; its Git blob
`3beff75066537afc37fa4ab6043560e265481900` is the independent compatibility oracle
and rollback source.

## Behavior and process proof

The unchanged original reporter and deployment-wrapper tests passed before
replacement. The same reporter test passed against the direct optimized Rust
binary and the new canonical launcher. `make test` then passed all 19 database
unit tests, reporter tests, actual deployment-wrapper fixtures, retained-history
migration fixtures and private-source inventory fixtures. `cargo clippy --locked
--all-targets -- -D warnings` and formatting passed.

The executable old/new matrix compares 143 cases: command arguments and output,
all missing option values, unsafe identifiers, numeric bounds, status values,
phase bundle parsing and limits, strict one-attempt failure, bounded retries,
unavailable or non-executable CLI, and lost acknowledgement with identical
arguments/ID on retry. Legacy shell phase parsing, including trailing delimiters
and first-line validation, is preserved; the complete original argument still
reaches the existing CLI/database validation boundary.

Real child processes prove detached calls return promptly, survive SIGHUP and
make one call. Foreground process-group interruption terminates the fixture
without starting another attempt. Launcher compiler failures return zero in
best-effort mode and one with `--strict`. The deployment-wrapper fixtures prove
successful and failed operations, cancellation, and rollback retain their real
outcome regardless of reporting failure. No test contacts a phone.

The full fixture run observed an unrelated in-flight `tools/example.invalid/rust`
lock-file change during optional cleanup; that cleanup warning stayed isolated
and the validated operation retained success. No reporter test was waived.

## Actual private-log journey

Run `rust-reporter-verification-20260929T1242` used only explicitly synthetic
identifiers through the canonical launcher and actual existing
`operational-logging-prod` reducers:

1. A start event persisted.
2. A completion with one phase persisted; an owned temporary CLI wrapper then
   withheld its successful receipt and returned failure.
3. The reporter retried the identical completion, making two successful upstream
   calls but retaining exactly three rows: start, phase and completion.
4. A further strict replay preserved every selected stored column, including
   timestamps and expiry. Final-source start and completion replays passed too.
5. An anonymous query restricted to those same verification rows was denied.

The final optimized binary SHA-256 is
`dff7205943878fe2580dc184c1f0e65fef79daa392f4eef2b242274d2dd43ff6`.
No schema, reporter enrollment or authorization changed. No user activity was
read. The three labelled synthetic verification rows remain under normal
`deployment_30d` retention; no ad-hoc delete permission or cleanup reducer was
introduced. Temporary CLI wrappers, counters and synthetic process fixtures
were removed or terminated. Source, binaries and non-secret evidence are owned
and readable by the regular workspace user.

## Measured cost

Same local host, sequential old/new/launcher/old runs, actual `/usr/bin/true` CLI
invocation, one first sample and 30 warm samples per case; all 31 succeeded.
The first sample is a process start with an already installed toolchain and
compiled release, not a claim about a cold compiler or cold machine.

| Command | First sample | Warm median | Warm p95 | Warm p99 | Observed CPU total, 31 runs | Direct-process peak RSS median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Old shell | 15.083 ms | 13.402 ms | 16.488 ms | 20.168 ms | 281.983 ms | 2656 KiB |
| Rust binary | 3.440 ms | 3.196 ms | 3.946 ms | 4.013 ms | 67.582 ms | 1856 KiB |
| Canonical launcher | 94.207 ms | 90.807 ms | 101.722 ms | 121.092 ms | 189.891 ms | 1856 KiB |
| Old shell repeat | 14.265 ms | 13.910 ms | 14.782 ms | 15.956 ms | 291.290 ms | 2656 KiB |

The launcher adds roughly 77 ms versus the old shell because Cargo validates
source/dependency freshness on every invocation. This is deliberately retained
instead of executing a potentially stale artifact. Investigation confirmed this
is local setup, outside the deployment's existing detached reporting boundary;
real deployment outcome/cancellation tests and live event delivery pass. A first
build requires compilation and can take longer. Process resource values come
from `wait4`; they do not establish peak memory for the full compiler/helper tree.
These small samples do not imply a production network-latency improvement.

Raw user-owned evidence: `output/rust-migration/operational-reporter-live.json`,
`operational-reporter-compatibility.jsonl`, and
`operational-reporter-full-tests.txt` in that same directory. Tests never claim
that fixture successes substitute for the separate actual private-log journey.
