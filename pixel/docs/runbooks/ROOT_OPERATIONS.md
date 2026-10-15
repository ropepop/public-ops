# Pixel operations

The private `ropepop/ops` repository owns server and phone source together.
Run commands below from its root. The phone owns Ticket capture/input, SSH,
existing Tailscale access, management health and runtime cleanup. Server workloads
run on example.invalid. Historical provisioning and retired workload instructions
are recoverable through [the history index](../../../docs/archive/README.md).

## Prepare and save

Read [Pixel guidance](../../AGENTS.md), [current architecture](../architecture/PIXEL_STACK_ARCHITECTURE.md)
and [the shared cloud runbook](../../../docs/runbooks/CLOUD_DEVELOPMENT.md).

```sh
python3 tools/agents/sync.py start
```

For implementation, prepare dependencies only when needed and run the affected
`pixel-android`, `pixel-runtime`, `pixel-access` or `pixel-tools` check profile.
Use `tools/cloud/env.sh` when those checks require the shared toolchain.
Documentation needs documentation checks; read-only work needs no setup or push.
Save intended edits through `tools/agents/sync.py finish`. Choose combined
server/phone deployment order from the actual compatibility boundary in the
[Ticket runbook](../../../docs/runbooks/MODULE_TICKET_REMOTE.md), not a fixed
server-first rule. Source synchronization and setup do not deploy.

## Access and configuration

The existing Pixel private address is `192.0.2.1`, SSH port `2222`.
[Access guidance](../../access/README.md) owns key selection and verified host pins.
Do not disable identity checks or change production access to pass a probe.
In clouds, use the shared runtime credential/network runner after its private
provider vault and network grants are configured and verified.

The shared host-mirror tool owns Pixel configuration synchronization. Pull the
current device state before editing the ignored `pixel/.artifacts/host-mirror/`:

```sh
bash pixel/tools/redeploy.sh mirror-pull --transport ssh --ssh-host 192.0.2.1
bash pixel/tools/redeploy.sh mirror-audit --transport ssh --ssh-host 192.0.2.1
```

Resolve every reported conflict. Keep live databases, browser/session data,
logs and ticket/code contents out of source and reports. Use `mirror-push` or
`deploy-config` only for intended configuration changes.

## Scoped Ticket deployment

```sh
bash pixel/tools/check_ssh_ready.sh --ssh-host 192.0.2.1 --ssh-port 2222
bash pixel/tools/redeploy.sh --scope ticket_screen --profile standard --mode auto \
  --transport ssh --ssh-host 192.0.2.1 --ssh-port 2222
```

Ticket runtime assets are bundled with the APK; no separate component release is
needed. Retain the installed signing identity and application data. Confirm the
built and installed APK hash, source version and public signing certificate
separately from server release validation. Keep device ownership locks and
recovery safeguards. A failed or ambiguous physical action is not retried.

Bootstrap is reserved for explicit first installation or shared platform
recovery. A source move is not a reason to bootstrap, reboot, uninstall the app,
clear data, restore retired services or weaken access checks.

For SSH/Tailscale executable updates, first prove an independent existing USB or
local-Wi-Fi ADB path and keep it selected explicitly with `--transport adb
--device <verified-serial>`. Keep the existing signer, keys, host pins and VPN
identity. Package the existing pinned executables with `package_runtime_bundle.sh
--platform-only`, then `package_component_release.sh --component ssh|vpn`; deploy
SSH first and verify authenticated access before Tailscale. The direct installer
accepts `--skip-build --install-apk` for the independently verified APK; high-level
`redeploy.sh --skip-build` without `--apk` does not install it. Explicit `--profile fast` avoids
force-stop/log reset while SSH/VPN retain their full readiness checks. Do not use
bootstrap merely to exercise this migration, and do not intentionally break
production access to test rollback. Interruption, failed readiness and retention
belong in the disposable native fixtures first. Keep an access-layout-compatible
signed recovery APK before installation; an older APK is not a complete rollback.

Run `cleanup --dry-run` only after separately installing the compatible APK and
native runtime. Preview refuses mismatched/old owners rather than updating them.
It may produce bounded diagnostic reports and temporary command files, but must
leave candidate/protected data and pending history-recovery files unchanged.

## Verify and finish

Run existing Android/native and runtime checks, then validate affected installed
behavior. Signed-in browser, durable result, phone execution and natural quiet
are separate evidence layers. Follow
[Ticket health monitoring](TICKET_HEALTH_MONITOR.md) and
[Ticket's current entry point](../../../workloads/ticket-remote/CURRENT.md).
Use one bounded activation and one control-code journey only when requested.
Wait for ordinary cleanup and released ownership; do not force quiet by disabling
services. Keep private ticket/code values outside evidence.

Pixel workspace cleanup is confined to this subtree and must preserve server
outputs, mirrors, private state and evidence. Historical comparison commits and
limits remain unchanged. Save sanitized results and finish with the shared
synchronization helper before reporting.
