# Architecture Index

## Control Domains

- Active runtime layout: `infra/example.invalid/docker`
- Managed workloads: `workloads/train-bot`, `workloads/satiksme-bot`, `workloads/ticket-remote`
- External automation driver: `automation/task-executor`
- Observability and evidence: `ops/evidence`, `standards/schemas`
- Archived Pixel phone material: `/home/example/Documents/pixel-phone`
- Retired source recovery: `archive/README.md`

## Key Contracts

- Docker Compose layout: `infra/example.invalid/docker/compose.yml`
- example.invalid environment template: `infra/example.invalid/docker/env/example.invalid.example.env`
- Observability event schema: `standards/schemas/observability-event.v1.schema.json`
- Observability health schema: `standards/schemas/observability-health.v1.schema.json`
- Private runtime logging: `operational-logging-prod.operationallog_event`,
  operated through `docs/runbooks/OPERATIONAL_LOGGING.md`
- Web UI guidance: `docs/architecture/WEB_UI_GUIDANCE.md`
- Ticket direct private bridge and Spacetime control contract: `workloads/ticket-remote/README.md`
- Retired ticket phone-broker source can be recovered through `archive/README.md`.
- The retired ChatGPT Telegram bot, broker, and Pixel worker are kept only in Git history and restricted host/device retirement archives.
- The retired subscription bot and Mini App are kept in Git history, with their final private state in a restricted host retirement archive.
- Ticket Remote recovery domains and standby requirements: `docs/runbooks/TICKET_REMOTE_DISASTER_RECOVERY.md`
- Ticket-only user incident trace schema: `standards/schemas/ticket-phone-incident-trace.v1.schema.json`

## Canonical Operations

- [KITTY_GRATION_DOCKER](../runbooks/KITTY_GRATION_DOCKER.md)
- [ROOT_OPERATIONS](../runbooks/ROOT_OPERATIONS.md)
- [OPERATIONAL_LOGGING](../runbooks/OPERATIONAL_LOGGING.md)
- `./tools/example.invalid/deploy.sh deploy` is the default release path
- `./tools/example.invalid/deploy.sh validate` is the default readiness check
