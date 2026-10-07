# Pixel command map

Run host commands from the shared ops root. Choose the existing owner for the
requested task; source defaults and a list of discovered flags do not establish
a command's current behavior. [Root operations](../runbooks/ROOT_OPERATIONS.md)
owns deployment order, access checks and installed acceptance.

| Task | Existing entry point |
| --- | --- |
| Source handover | `python3 tools/agents/sync.py start` and scoped `finish` under root guidance |
| Dependencies when needed | `bash tools/cloud/setup.sh <profile>` |
| Affected checks | `bash tools/cloud/check.sh <profile>` |
| SSH readiness | `bash pixel/tools/check_ssh_ready.sh --ssh-host <verified-host> --ssh-port 2222` |
| Ticket update | `bash pixel/tools/redeploy.sh --scope ticket_screen --profile standard --mode auto --transport ssh --ssh-host <verified-host> --ssh-port 2222` |
| Current device configuration | `pixel/tools/redeploy.sh mirror-pull`, `mirror-audit`, `mirror-push` or `deploy-config` with the explicit transport |
| Read-only Ticket observation | [Ticket health monitor](../runbooks/TICKET_HEALTH_MONITOR.md) |
| Local output cleanup | [Workspace cleanup contract](../../tools/WORKSPACE_CLEANUP_VERIFICATION.md) |
| Private access and host pins | [Access reference](../../access/README.md) |

Select `pixel-android`, `pixel-runtime`, `pixel-access` or `pixel-tools` for
the affected implementation. Read-only and documentation work needs no setup.
Documentation changes need documentation checks. Product changes need the
corresponding installed acceptance; do not turn a read into a repair or deploy.

Use `redeploy_component` for an update and `restart_component` for lifecycle
control only. Bootstrap is for explicitly requested provisioning/platform
recovery. `health` and `health_component` do not install an APK; full health
can resume an already-running persisted supervisor. On-device cleanup is a
separate owner from local workspace cleanup. Preserve physical-action and
configuration locks, exact access identity, installed app data and rollback.

The scripts and native owners define accepted arguments. The command-reference
generator is only an inventory of usage strings and option-shaped source text;
Cargo/compiler/internal options in that output are not wrapper arguments.
Historical inventories are recoverable through
[the history index](../../../docs/archive/README.md).
