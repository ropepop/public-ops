# Ticket Health Monitor

`tools/observability/ticket_health_monitor.py` is the repository-owned, read-only Ticket health contract. It checks the public protection boundary, example.invalid containers and local endpoints, narrow public Spacetime state, Pixel-local health, rooted H.264 readiness, stream freshness, and portrait lock. It distinguishes healthy idle from healthy live state instead of treating an intentionally stopped no-viewer stream as an outage.

The checked-in configuration is deliberately paused and has repair mode disabled. The existing Codex heartbeat is also paused; this file does not change or enable that automation. Validate the prepared configuration without touching production:

```bash
python3 tools/observability/ticket_health_monitor.py \
  --config tools/observability/ticket_health_monitor.config.json \
  --check-config
```

After an approved scheduler change sets `enabled` to `true`, one read-only run is:

```bash
python3 tools/observability/ticket_health_monitor.py \
  --config tools/observability/ticket_health_monitor.config.json
```

The monitor atomically updates `state/ticket-health-monitor/latest.json`. It saves a timestamped compact summary under `ops/evidence/ticket-health-monitor/` only for degraded or blocked runs. It never reads env files, tokens, cookies, databases, broad logs, or browser profiles, and it contains no deployment, container restart, ADB reconnect, or stream-recovery action. A repair workflow must remain separate, explicitly approved, narrowly scoped to a confirmed failing layer, and followed by a second read-only run.

`standby_devices` is currently empty. That is a deliberate warning: the monitor can verify the primary Pixel, but failover cannot be proven until a second physical device exists and has its own reviewed configuration.
