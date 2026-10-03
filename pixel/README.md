# Pixel Ticket runtime

Active device source in private `ropepop/ops`. The phone runs Ticket, required device support and housekeeping, and ADB/SSH access over its existing Tailscale connection. Server workloads remain owned by `workloads/` in the same repository.

## Start here

Read [AGENTS.md](AGENTS.md), then the shared [cloud workflow](../docs/runbooks/CLOUD_DEVELOPMENT.md). Run source start, setup, checks and finish from the ops root. For Ticket acceptance, start at [CURRENT.md](../workloads/ticket-remote/CURRENT.md).

## Layout

- `android/`: Gradle project, Android modules, native Rust crates, runtime assets and tests.
- `runtime/`: active component registry, schema, declarations, configuration and access boot templates.
- `access/`: existing private access identity and host pins; preserve permissions.
- `tools/`: supported build, deploy, transport, cleanup and checking commands.
- `docs/`: architecture and runbooks.

Historical source, imports and reports are in `../archive/pixel/`; they are excluded from active cloud recipes. They do not authorize restoring retired phone services.

## Checks and deployment

From the ops root:

```bash
bash tools/cloud/setup.sh pixel-android
bash tools/cloud/check.sh pixel-android
bash tools/cloud/check.sh pixel-runtime
bash tools/cloud/check.sh pixel-tools
```

Use `pixel/tools/redeploy.sh --scope ticket_screen --profile standard` with the explicit verified device transport. Read [ROOT_OPERATIONS](docs/runbooks/ROOT_OPERATIONS.md) first. Build/deploy success, browser behavior, durable completion and final device quiet are separate proof layers.

Private configuration, state, captures and generated output live under ignored `.artifacts/` folders. Cleanup may remove only approved output/build/temp paths; mirror, state and evidence are protected. Runtime journals and application data remain on the device.
