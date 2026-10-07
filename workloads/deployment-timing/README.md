# Deployment timing compatibility

The standalone database was retired on July 22, 2026. Current deployment timing
belongs to [operational logging](../operational-logging/) and the single private
`operational-logging-prod.operationallog_event` table. See the
[operator guide](../../docs/runbooks/DEPLOYMENT_TIMING_LOG.md).

## Compatibility reporter

[`scripts/report.sh`](./scripts/report.sh) remains only so an older caller
cannot silently target the retired database. `run-start` and `run-complete`
delegate to the canonical operational-logging reporter and are locked to
`operational-logging-prod`. The old `phase` and `run-finish` commands, the old
database environment override, and any non-canonical `--database` value are
rejected.

New callers should use the canonical path directly:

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

## Checks and recovery

Run `make test` here to check the compatibility reporter and deployment integration.
The retired module source is recoverable from Git:

```bash
git restore --source=bd67348a75e4985997a332889ccc12c9b003e45b -- workloads/deployment-timing/spacetimedb workloads/deployment-timing/spacetime.json
```

Recovery is for historical inspection, not permission to recreate the retired
production database. Current migration fixtures and retention checks belong to
the canonical operational logging workload.
