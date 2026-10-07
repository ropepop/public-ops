# Task executor

Source for the external [ropepop/task-executor](https://github.com/ropepop/task-executor)
GitHub Actions jobs. The nested `.github/workflows/` files are deployed at that
repository's root; they do not schedule jobs from this ops checkout. Endpoint
implementations and application state belong to the private application.

## Jobs and contracts

| Workflow | Schedule | Endpoint |
| --- | --- | --- |
| `stalled-runner-cron.yml` | Every six minutes, starting at minute 2 | `POST /api/internal/pipeline/operations/actions/drain` |
| `cache-refresh-cron.yml` | Every ten minutes, starting at minute 4 | `POST /api/internal/cache/refresh` |

The drain runner handles operations stalled for more than 45 seconds and
requires `attemptedCount <= 1` and `succeededCount <= 1`. Contract violations
stop the run. Its strict-mode hints are `X-Cron-Processing-Mode: single-item-strict`,
`X-Cron-Max-Items: 1`, and `X-Cron-Backoff-Strategy: exponential-jitter`.
Trace headers identify the source, run, event, chain depth and runtime tier.

Rate-limit-only responses use exponential backoff with 25% jitter, a two-second
base, 300-second cap and seven-retry limit. A supplied `retryAfterSec` is a
minimum wait. Exhausted retry or time budgets stop without dispatching another
worker. Continuation requires remaining backlog and a successful single-item
transition; each run dispatches at most one successor, normally
`gen1 → gen2 → gen3 → gen4`. Per-ref concurrency prevents overlapping drain
workers. The workflow file owns optional inputs and their exact defaults:
100-minute run budget, 1,800-second maximum request timeout and 60 iterations.
The nested playground is manual-only and has a separate, larger dispatch cap.

These orchestration checks do not prove endpoint-side item leasing or retry
eligibility. Preserve the unresolved private-repository requirements in
[Strict drain follow-up](docs/LINKS-STRICT-DRAIN-FOLLOWUP.md).

## Setup and verification

Configure `STALLED_RUNNER_BASE_URL` as the HTTPS application origin and
`CRON_SECRET` in the external repository's Actions secrets. The deployment must
use the same private secret. Generate a new secret only when provisioning or
rotating it, for example with `openssl rand -hex 32`; never paste it into Git,
logs, screenshots or reports. Endpoints must require POST and validate the
bearer token before doing work.

Run the disposable local check from the ops root:

```sh
bash automation/task-executor/scripts/drain_runner_smoke_test.sh
```

When changes affect the deployed jobs, run the relevant workflow in the external
repository and verify its request result, queue/cache outcome, continuation
decision and subsequent scheduled execution. A green workflow alone does not
prove the private endpoint's single-item contract. Live activation and secret
configuration must be checked there; old migration snapshots are not current
status.

A 401 requires checking the private secret configuration; a timeout requires
checking origin/DNS/reachability; a 5xx requires application-side diagnosis.
Keep request and response content free of private data: workflow logs can be
public, and automatic secret masking is not a substitute for safe output.
Cache Refresh currently creates an empty keepalive commit after every run,
including failures; its workflow therefore needs `contents: write`.
Drain continuation uses the supplied `GITHUB_TOKEN` and `actions: write`.

For a repository handover, verify the new scheduler and endpoint outcomes before
retiring the old schedule, and confirm no duplicate writer remains. A rollback
must restore one scheduler owner. Do not run parallel writers unless endpoint
idempotency and leases have been proved. Rotate a compromised secret in both
GitHub and the deployment, verify authentication, and review unexpected runs.
