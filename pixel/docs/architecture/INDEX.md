# Architecture Index

Choose the architecture document for the affected owner:

1. [Pixel Stack Architecture](PIXEL_STACK_ARCHITECTURE.md)
2. [Touch Brightness Architecture](TOUCH_BRIGHTNESS_ARCHITECTURE.md)
3. [Ticket Streaming Architecture](TICKET_STREAMING_ARCHITECTURE.md) — deep stream/capture note only. For live Ticket page work, start from the ops checkout `workloads/ticket-remote/CURRENT.md`.
4. [ROOT_OPERATIONS](../runbooks/ROOT_OPERATIONS.md)
5. Module runbook overlays in `docs/runbooks/`
6. [History recovery index](../../../docs/archive/README.md) for a specific past measurement

Architecture docs are canonical source material. Reports and evidence explain how a conclusion was measured, but they should not be the only place stable architecture is recorded.

## Ownership Map

- Pixel owns rooted input, visual proof, capture, physical-action checkpoints,
  and device cleanup.
- Ticket SpacetimeDB owns authenticated requests, durable command state and
  business timing; the server owns authentication and video relay.
- The browser owns local presentation. Browser display, server health, durable
  state and physical results remain separate verification layers.
- Device access belongs to the current SSH, ADB and Tailscale components.
- The retired RS Telegram pipeline and phone broker are historical material,
  not active Pixel owners. Recover their notes through the ops archive index.

## Control Domains

- Orchestrator control plane: `android`
- Runtime shell/control scripts: `tools/`
- Runtime templates/configs: Android runtime assets, plus `runtime/config/`
- Managed workloads: `runtime/modules/` for current Pixel components; server workloads under the ops root `workloads/`
- Server automation drivers: `automation/task-executor/` under the ops root
- Observability/evidence: `.artifacts/evidence/`, `runtime/schemas/`

## Key Contracts

- Module registry: `runtime/modules.yaml`
- Module manifest schema: `runtime/module-manifest.v1.schema.json`
- Component redeploy metadata lives in module manifests and the registry; every managed component declares whether it is an `artifact_release`, `asset_refresh`, `job`, or `derived` surface
- Observability event schema: `runtime/schemas/observability-event.v1.schema.json`
- Observability health schema: `runtime/schemas/observability-health.v1.schema.json`
- Private operational logging: the single `operationallog_event` data table in `operational-logging-prod`; Pixel general events use `operationallog_append_pixel_event` and Ticket diagnostics use `operationallog_append_ticket_event`

## Canonical Operations

- [ROOT_OPERATIONS](../runbooks/ROOT_OPERATIONS.md)
- `bootstrap` is for clean-room provisioning and shared-platform changes
- `redeploy_component` is the default single-service release path
- `restart_component` is lifecycle control only and does not publish a new release

## Agent Update Rule

When implementation changes component boundaries, runtime paths, deployment behavior, health fields, public/private endpoints, stream/input flow, tunnel behavior, or safety policy, update the relevant architecture doc in the same work. If the change is temporary or measurement-only, link the dated report but keep stable behavior in `docs/architecture/`.
