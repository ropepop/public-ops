# Deployment Timing Log

Deployment timing now writes to the canonical private operational logging
module under `workloads/operational-logging`. The production target is
`operational-logging-prod`, and all timing rows live in the single private
`operationallog_event` table alongside other bounded operational domains.

For current Mac/provider capability and timing comparisons, see
[Cloud acceptance and timings](CLOUD_UNIFIED_TRIAL.md).

For module publication, reporter enrollment, privacy checks, migration, and
legacy-database retirement, follow
[`OPERATIONAL_LOGGING.md`](./OPERATIONAL_LOGGING.md).

## Reporter

Use:

```bash
workloads/operational-logging/scripts/report-deployment.sh run-start \
  --run-id "ops-20260722T010203Z" --source ops --action deploy \
  --release-id "20260722T010203Z" --profile fast --target example.invalid

workloads/operational-logging/scripts/report-deployment.sh run-complete \
  --run-id "ops-20260722T010203Z" --source ops --action deploy \
  --status ok --total-duration-ms 3214 \
  --release-id "20260722T010203Z" --profile fast --target example.invalid \
  --phase-bundle "upload_release=ok=812=1654@health=ok=1560=3214"
```

The phase bundle contains at most 64 entries in this format:

```text
phase=status=durationMillis=totalDurationMillis@...
```

Use `--phase-bundle -` when no phase completed. The completion reducer validates
the full bundle, then atomically appends every phase row and the finished run.

The repo deployment script prepares the native reporter once, then measures
phases through its monotonic `clock-millis` command and launches detached
reporting through the same executable. If a later clock read fails, Bash elapsed
time preserves the clock origin at one-second precision. Reporter failures never change deployment success or failure.
The reporter never receives terminal output, command errors, credentials,
control codes, or customer data.

Normal completion records the finished run and all completed phases together.
An interrupt or termination records `cancelled` when the process can still run
its exit handler, while preserving the original signal exit code. A sudden
machine or process loss can therefore leave only the bounded `started` row;
that is an honest incomplete-run marker, not a successful deployment.

## Configuration

- `OPERATIONAL_LOGGING_DATABASE` defaults to `operational-logging-prod`.
- `OPERATIONAL_LOGGING_HOST` defaults to Maincloud.
- `OPERATIONAL_LOGGING_SPACETIME_BIN` defaults to `spacetime`.
- `OPERATIONAL_LOGGING_SPACETIME_ROOT` selects an optional isolated CLI root.
- `OPERATIONAL_LOGGING_RETRY_ATTEMPTS` defaults to 7 and is bounded to 1–10.
- `OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS` defaults to 1 and is bounded to
  0–30.

Use `--wait --strict` only for reporter diagnostics. Normal deployment remains
best-effort and detached.

## Query deployment rows

The database owner can query the unified table:

```bash
spacetime sql --server https://maincloud.spacetimedb.com operational-logging-prod \
  "SELECT * FROM operationallog_event WHERE domain = 'deployment';"
```

Deployment rows use:

- `recordType = 'run'` with `event = 'started'` or `event = 'finished'`.
- `recordType = 'phase'` with the phase name in `event`.
- `correlationId` for the run ID.
- `scopeId` for the release ID.
- `component` for the target.
- `operation` for `deploy`, `validate`, `deploy-config`, or `rollback`.
- `durationMillis` and `totalDurationMillis` for timing measurements.

All deployment rows use retention class `deployment_30d`. Indexed cleanup runs
every five minutes and removes up to 1,000 expired rows per run. With no
backlog, final deletion can lag the 30-day timestamp by up to five minutes;
larger backlogs drain over subsequent runs.
