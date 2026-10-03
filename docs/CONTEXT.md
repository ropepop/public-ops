# Ops Context Guide

Use this file to pick the smallest useful Markdown context for a example.invalid ops task. Avoid broad recursive doc reads unless the task is specifically historical or investigative.

## Always-read spine

- `../AGENTS.md`: repo-wide agent rules, browser/session policy, and shared deploy cautions.
- `../README.md`: active runtime map and shared operator/developer commands.
- This file: where to go next.

## Workload context

- `../workloads/satiksme-bot/README.md`: Kontrole public map and incident app overview.
- `../workloads/satiksme-bot/AGENTS.md`: service-specific tests, deploy checks, and live-map pitfalls.
- `../workloads/train-bot/README.md`: Vilciens/train app overview and test-login docs.
- `../workloads/train-bot/AGENTS.md`: train app verification and public-cache cautions.
- `../workloads/ticket-remote/CURRENT.md`: current Ticket product map. Read this first for Ticket work.
- `../workloads/ticket-remote/AGENTS.md`: Ticket proof rules after the current map.
- `../workloads/ticket-remote/README.md`: Ticket runtime model and production config.
- `../workloads/operational-logging/README.md`: the one-database private logging
  schema, writer boundaries, retention, and migration contract.
- `../pixel/AGENTS.md` and `../pixel/README.md`: Pixel device work in the same repository.
- For browser UI tasks, also read `architecture/WEB_UI_GUIDANCE.md`.

## Durable docs

- `architecture/`: stable system design, boundaries, endpoints, state ownership, and runtime paths.
- `architecture/WEB_UI_GUIDANCE.md`: required ArrowJS policy for active interactive browser UI.
- `runbooks/OPERATIONAL_LOGGING.md`: publication, writer enrollment, retained
  history migration, privacy checks, and legacy logging retirement.
- `runbooks/`: operator procedures that should remain valid across sessions.
- `runbooks/CLOUD_DEVELOPMENT.md`: shared GitHub start/finish workflow and Mac,
  Codex Cloud, and Cursor Cloud setup recipes.
- `reference/` if present: exhaustive command/config/API detail.
- `../infra/example.invalid/docker/README.md`: active Docker layout and Compose details.
- `../infra/example.invalid/tiny-vless/README.md`: 3X-UI/Xray source, existing external
  Compose ownership, local-first configuration, recovery, and VPN-specific
  validation. Read it for any VPN, subscription-publication, mobility-profile,
  Nginx, Tailscale, firewall, or traffic-limiter task.

## Historical / heavy docs

Do not load these by default:

- `../ops/evidence/`: screenshots, logs, browser snapshots, and generated proof.
- `../ops/reports/`: local dated measurements and analyses; usually ignored/generated.
- `archive/README.md`: compact recovery index for retired source kept in Git history.
- `../workloads/*/ops/evidence/`: workload-local historical proof.
- `../workloads/*/ops/monitoring/`: watch logs and dated monitoring writeups.
- `superpowers/plans/archive/` or old dated plan files: useful for archaeology, not normal implementation context.
- `../archive/pixel/ticket/`: leftover Ticket pictures and proof packs.
- `docs/archive/ticket/`: leftover Ticket plans and watch notes. Not the current product map.

When a task asks for evidence or historical debugging, read the narrow timestamp/topic folder only and summarize findings back into the active runbook or architecture doc if the lesson is durable.

## Placement rules for new Markdown

- Stable architecture change: `architecture/`.
- Repeatable operator procedure: `runbooks/`.
- Exhaustive config/API detail: `reference/`.
- Current implementation plan: `plans/active/`.
- Completed/old plan: `plans/archive/YYYY/`.
- Dated measurements or analysis: `../ops/reports/YYYY-MM/` when local/generated.
- Browser snapshots, logs, screenshots, raw API captures: `../ops/evidence/<service>/<timestamp-or-topic>/` with a short `README.md` index.

Keep root Markdown limited to `README.md`, `AGENTS.md`, license/changelog/contributing files, and maybe one deliberately current top-level plan.
