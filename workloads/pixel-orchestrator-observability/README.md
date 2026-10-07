# Retired Pixel observability module

The standalone production database was deleted on July 22, 2026 after retained
history was verified. Pixel now writes bounded operational events through
`operationallog_append_pixel_event` in the single private
`operational-logging-prod.operationallog_event` table.

Use [operational logging](../operational-logging/) and its
[operator guide](../../docs/runbooks/OPERATIONAL_LOGGING.md). The canonical
workload owns current tests and historical migration fixtures.

The old source is recoverable for historical inspection:

```bash
git restore --source=bd67348a75e4985997a332889ccc12c9b003e45b -- workloads/pixel-orchestrator-observability
```

Do not publish the retired module, enroll writers, or recreate the old database.
