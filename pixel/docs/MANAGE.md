# Manage Pixel

The active component registry is `pixel/runtime/modules.yaml`. Its declarations
are under `pixel/runtime/modules/`. The Android project owns bundled runtime
templates and device lifecycle; shared ops tooling owns host-mirror operations.

Use [current operations](runbooks/ROOT_OPERATIONS.md) for scoped Ticket updates
and private configuration. Keep SSH/VPN access, device ownership locks, strict
identity checks and installed app data. Bootstrap requires an explicit first
installation or platform recovery task.

Pixel workspace cleanup must stay inside `pixel/` and preserve mirrors, state,
evidence and server outputs. Private runtime artifacts belong in ignored
`pixel/.artifacts/` locations. Sanitized measurements may be saved under the
shared `ops/reports/` or the cloud trial runbook; credentials and ticket/code
contents never belong in handover reports.
