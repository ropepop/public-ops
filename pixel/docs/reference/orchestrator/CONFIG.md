# Orchestrator configuration reference

Current configuration sources, relative to the Pixel subtree:

- `runtime/config/orchestrator-config-v1.example.json`: provisioning example.
- `android/runtime-core/src/main/kotlin/lv/jolkins/pixelorchestrator/coreconfig/StackConfigV1.kt`: typed model and defaults.
- `runtime/modules.yaml` and `runtime/modules/`: active component ownership.
- The app-private `stack-store/`: persisted installed configuration.
- `.artifacts/host-mirror/`: ignored local deployment mirror; synchronize it with
  the device through the existing pull/audit/push owner before configuration edits.

Examples and source defaults do not prove installed settings. Historical DNS,
DDNS, server-app and remote-access fields can remain for decoding saved state;
they do not authorize installing or enabling those retired phone workloads.
Current scope is Ticket, required support, SSH and existing Tailscale access.

Use [Pixel operations](../../runbooks/ROOT_OPERATIONS.md) for configuration
changes and [filesystem/state](FILESYSTEM_AND_STATE.md) for ownership.
The config-reference generator can produce a source inventory, but its output
includes compatibility fields and is not a deployment plan. Historical generated
tables are recoverable through [the history index](../../../../docs/archive/README.md).
