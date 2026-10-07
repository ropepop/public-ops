# Pixel Ticket runtime

Active device source in private `ropepop/ops`. The phone runs Ticket, required device support and housekeeping, and ADB/SSH access over its existing Tailscale connection. Server workloads remain owned by `workloads/` in the same repository.

## Start here

Follow [AGENTS.md](AGENTS.md) and use the [context map](docs/CONTEXT.md) to select
the owner. Shared source commands run from the ops root. Ticket work starts at
[CURRENT.md](../workloads/ticket-remote/CURRENT.md).

## Layout

- `android/`: Gradle project, Android modules, native Rust crates, runtime assets and tests.
- `runtime/`: active component registry, schema, declarations, configuration and access boot templates.
- `access/`: existing private access identity and host pins; preserve permissions.
- `tools/`: supported build, deploy, transport, cleanup and checking commands.
- `docs/`: architecture and runbooks.

Historical source, imports and reports are recoverable through
[the history index](../docs/archive/README.md). They do not authorize restoring
retired phone services.

## Checks and deployment

For the affected implementation, from the ops root:

```bash
bash tools/cloud/setup.sh '<profile>'
bash tools/cloud/check.sh '<profile>'
```

Choose `pixel-android`, `pixel-runtime`, `pixel-access` or `pixel-tools`. Setup is
needed only when dependencies are required; read-only/docs tasks need no setup.
Use `pixel/tools/redeploy.sh --scope ticket_screen --profile standard` with the
explicit verified transport for an authorized deployment. Follow
[ROOT_OPERATIONS](docs/runbooks/ROOT_OPERATIONS.md). Build/deploy success, browser
behavior, durable completion and cleanup are separate proof layers; test quiet
when requested.

Private configuration, state, captures and generated output live under ignored `.artifacts/` folders. Cleanup may remove only approved output/build/temp paths; mirror, state and evidence are protected. Runtime journals and application data remain on the device.
