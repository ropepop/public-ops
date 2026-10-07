# Architecture index

| Contract | Owner |
| --- | --- |
| Server services and Compose boundaries | [Docker layout](../../infra/example.invalid/docker/README.md) |
| Ticket stream and commands | [Current map](../../workloads/ticket-remote/CURRENT.md) and [runtime contract](../../workloads/ticket-remote/README.md) |
| Pixel runtime | [Pixel architecture](../../pixel/docs/architecture/INDEX.md) |
| Existing external VPN | [Tiny-VLESS](../../infra/example.invalid/tiny-vless/README.md) |
| Private runtime history | [Operational logging](../../workloads/operational-logging/README.md) |
| Interactive browser UI | [Web UI guidance](WEB_UI_GUIDANCE.md) |
| Automation | [Task executor](../../automation/task-executor/README.md) |
| Event and health evidence shapes | [Event schema](../../standards/schemas/observability-event.v1.schema.json), [health schema](../../standards/schemas/observability-health.v1.schema.json) |
| Ticket recovery domains | [Disaster recovery](../runbooks/TICKET_REMOTE_DISASTER_RECOVERY.md) |

Server procedures live in [Docker operations](../runbooks/KITTY_GRATION_DOCKER.md).
Retired systems are described only in [archive recovery](../../archive/README.md).
