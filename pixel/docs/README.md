# Pixel documentation

Use [the context map](CONTEXT.md) to select the owning document. Both server and
phone work use the ops checkout and shared cloud recipes. Read-only and
documentation tasks need no dependency setup.

- [Architecture](architecture/PIXEL_STACK_ARCHITECTURE.md)
- [Ticket capture and streaming](architecture/TICKET_STREAMING_ARCHITECTURE.md)
- [Touch and brightness](architecture/TOUCH_BRIGHTNESS_ARCHITECTURE.md)
- [Private access](../access/README.md)
- [Ticket health monitoring](runbooks/TICKET_HEALTH_MONITOR.md)
- [Current VPN/SSH ownership](runbooks/MODULE_VPN_ACCESS.md)
- [Runtime references](reference/orchestrator/README.md)
- [Cloud workflow and deployment](../../docs/runbooks/CLOUD_DEVELOPMENT.md)

Live Ticket page work starts at
[CURRENT.md](../../workloads/ticket-remote/CURRENT.md).
Historical phone workloads, provisioning instructions and dated reports are
recoverable through [the history index](../../docs/archive/README.md). New private mirrors, state and raw
evidence belong in ignored `pixel/.artifacts/` locations. Save only sanitized
trial results in the shared documentation.
