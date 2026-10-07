# Context routing

Read root [AGENTS.md](../AGENTS.md), then only the guide for the task. The root
[README](../README.md) is a repository map; this index and the full runbook
collection are not required startup reading.

| Task | Entry point |
| --- | --- |
| Ticket product or stream | [Current map](../workloads/ticket-remote/CURRENT.md) |
| Pixel runtime or device | [Pixel guidance](../pixel/AGENTS.md) |
| Kontrole map/analyzer | [Satiksme guidance](../workloads/satiksme-bot/AGENTS.md) |
| Vilciens | [Train guidance](../workloads/train-bot/AGENTS.md) |
| Server deployment/config/recovery | [Docker operations](runbooks/KITTY_GRATION_DOCKER.md) |
| VPN | [Tiny-VLESS](../infra/example.invalid/tiny-vless/README.md) |
| Cloud setup/source handover | [Cloud development](runbooks/CLOUD_DEVELOPMENT.md) |
| Private runtime logging | [Contract](../workloads/operational-logging/README.md), [operations](runbooks/OPERATIONAL_LOGGING.md) |
| Interactive browser UI | [Web UI guidance](architecture/WEB_UI_GUIDANCE.md) |
| Browser controls/session policy | [Browser routing](../.agents/skills/browser-use/SKILL.md) |
| Other workload | Its local guidance and README |

Read detailed architecture or reference sections when the affected behavior
needs them. For performance work, use the [measurement guide](AGENT_RESOURCE_EFFICIENCY_GUIDE.md).

## Where documentation belongs

- Put current component behavior and commands in its existing README or runbook.
- Use `architecture/` for shared design and `runbooks/` for repeatable operations;
  link to the owner instead of copying its instructions.
- Keep only unresolved plans in `plans/active/`. When complete, fold durable
  decisions into current guidance and use Git history for the old plan.
- Store necessary dated evidence under `ops/evidence/<service>/<topic>/` or
  `ops/reports/`, with dates, scope and limitations. Keep account screenshots,
  credentials and raw private state out of source and provider artifacts.
- Remove superseded narratives instead of adding another archive copy. Record
  grouped recovery pointers in [documentation recovery](archive/README.md).

Historical reports, snapshots and `archive/` are not current instructions.
For historical investigations, read the narrow topic/date and recheck any
facts that could have changed before treating them as current.
