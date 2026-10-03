# Pixel operations

The private `ropepop/ops` repository owns server and phone source together.
Run commands below from its root. The phone owns Ticket capture/input, SSH,
existing Tailscale access, management health and runtime cleanup. Server workloads
run on example.invalid. Historical provisioning and retired workload instructions
are retained in [the archived manual](../../../archive/pixel/docs/runbooks/ROOT_OPERATIONS.md).

## Prepare and save

Read [Pixel guidance](../../AGENTS.md), [current architecture](../architecture/PIXEL_STACK_ARCHITECTURE.md)
and [the shared cloud runbook](../../../docs/runbooks/CLOUD_DEVELOPMENT.md).

```sh
python3 tools/agents/sync.py start
bash tools/cloud/setup.sh all
source tools/cloud/env.sh
bash tools/cloud/check.sh pixel
```

Save only intended task files through `tools/agents/sync.py finish`, then verify
GitHub received the combined source version before deploying. In a combined
release, deploy and validate the Ticket server first, then the Pixel component.
Source synchronization and setup alone do not deploy.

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
