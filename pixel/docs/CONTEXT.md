# Pixel Phone Context Guide

Use this file to pick a small Markdown context set for the active Pixel subtree and ticket/phone orchestration material.

Current phone scope is Ticket and its required support, plus ADB/SSH access.
Server workloads share the canonical `ops` repository on the VPS.
Historical phone workload directories, imported templates and old runbook
examples must not be treated as active deployment or migration instructions.
Start with the active scope in `../AGENTS.md` and the current architecture map.

## Entry points

Root and [Pixel guidance](../AGENTS.md) contain the required rules. This file is
a routing map, not an additional required reading list. Open only the owning
document needed for the task.

## Durable docs

- `architecture/`: stable component boundaries, runtime paths, endpoints, health fields, cleanup behavior, and safety policies.
- `runbooks/`: repeatable operator procedures.
- `reference/`: exhaustive command/config details.

## Heavy docs to avoid by default

- `../../archive/pixel/reports/`: dated measurements and historical analysis. Read only the narrow report needed for the task.
- `../.artifacts/evidence/` if present: generated proof, screenshots, logs, and browser captures.
- Large reference docs such as orchestrator config/command references should be used as lookup material, not always-read context.

## Task routing

- Ticket stream/browser/public behavior: start at [CURRENT.md](../../workloads/ticket-remote/CURRENT.md), then its owning contract.
- Root orchestrator or Pixel runtime behavior: start with `runbooks/ROOT_OPERATIONS.md`, then split into architecture/reference docs as needed.
- Config questions: use `reference/` docs directly.
- Historical performance or measurement questions: use the [history recovery index](../../docs/archive/README.md); historical proof does not establish current installed behavior.

## Placement rules for new Markdown

- Stable architecture: `architecture/`.
- Repeatable procedure: `runbooks/`.
- Exhaustive config/API/commands: `reference/`.
- Dated measurement or analysis: `../../ops/reports/YYYY-MM/`.
- Screenshots, raw logs, browser captures, or device proof: `../.artifacts/evidence/<topic>/<timestamp>/` with a short index.

Keep root Markdown limited to `README.md`, `AGENTS.md`, license/changelog/contributing files, and deliberately current top-level notes.
