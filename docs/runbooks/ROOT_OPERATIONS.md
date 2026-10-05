# Root Operations

This is the canonical operator manual for the active example.invalid runtime.

## Active Production Model

- Runtime host: example.invalid
- Runtime host address: `192.0.2.1`; the `example.invalid` alias must resolve to this host.
- Runtime shape: one host and one deployment umbrella. The main applications
  use the `example.invalid` Compose project; 3X-UI/Xray keeps its existing separate
  tiny-VLESS Compose project to preserve its identities and runtime behavior.
- Operations interface: `./tools/example.invalid/deploy.sh` for routine work, with SSH and Docker Compose for direct inspection or recovery
- Host observability: the shared operations dashboard is at `https://example.invalid:19999/example.invalid/` and the full Netdata console is at `https://example.invalid:19999/`, both over Tailscale; the corrected memory report is also available through the deployment script
- Torrent media UI: Jellyfin on `https://example.invalid:29096/` over Tailscale only
- Ticket phone backend: the physical Pixel through the private `ticket_phone_bridge`; SpacetimeDB owns durable stream intent and commands
- Active deploy entrypoint: `./tools/example.invalid/deploy.sh`
- Active Pixel device source: `/home/example/Documents/ops/pixel`

## Host Layout

- Persistent state: `/srv/example.invalid`
- Runtime env files: `/etc/example.invalid/env`
- Runtime secrets: `/etc/example.invalid/secrets`
- Cloudflare tunnel credentials: `/etc/example.invalid/cloudflared`
- Release bundles: `/etc/example.invalid/releases/<release-id>`; cleanup keeps the current bundle, the newest rollback bundle, and the newest 10 bundles per recognized family, with unknown historical names sharing one bounded `legacy` family
- Active release symlink: `/etc/example.invalid/current`
- Tiny-VLESS live database: `/opt/tiny-vless/db`
- Tiny-VLESS SQLite-safe recovery copies: `/srv/example.invalid/tiny-vless/backups`

For Train and Satiksme, keep app secrets and business settings in `/etc/example.invalid/env`, but do not define `*_WEB_BIND_ADDR` or `*_WEB_PORT` there. The Docker runtime owns those values.

## Local-First Variables And Secrets

The current Mac or cloud checkout owns editable mirrored configuration after
the first mirror pull. Shared GitHub `main` hands that configuration between
environments, with one source writer at a time.

Pull the current host copy:

```bash
./tools/example.invalid/deploy.sh mirror-pull --ssh-host example.invalid --ssh-user ropepop
```

Then edit the eligible files under `infra/example.invalid/host-mirror/`, preserving
existing private ignore rules. The mirror manages eligible arbuzas-profile
paths under `/etc/example.invalid/env/**`, `/etc/example.invalid/secrets/**` and
`/etc/example.invalid/cloudflared/**`. It also pulls
`/etc/example.invalid/current/release.env` as a migration snapshot so the active
resolved variables remain available locally. That snapshot is deliberately
pull-only and cannot be pushed over an existing release bundle.

The three Satiksme analyzer credentials are managed only on example.invalid,
under `/etc/example.invalid/secrets/satiksme-chat-analyzer/`, and excluded from mirror
transfer. Keep existing host files and private local recovery copies intact.
Use the same host-side operator command for rotation and the normal targeted
deployment for reload; follow the [private configuration rules](KITTY_GRATION_DOCKER.md#private-configuration-rules).

Before a full deploy, `deploy` safely pushes local mirror changes if the host has not drifted. For config-only changes, use:

```bash
./tools/example.invalid/deploy.sh deploy-config --ssh-host example.invalid --ssh-user ropepop
```

`deploy-config` does not build images or upload a release bundle. It syncs mirror changes and restarts/reloads only affected services. If the host changed since the last pull, mirror commands stop and print the paths that need reconciliation.

The VPN follows the same mirror contract. Its canonical environment file is
`/etc/example.invalid/env/tiny-vless.env`, and its certificates, clearnet capability,
and other private inputs are under `/etc/example.invalid/secrets/tiny-vless/`. Those
paths are mirrored locally with the existing commands. The live SQLite
database is application state, so it is deliberately excluded from the
plaintext config mirror and is backed up separately.

## Normal Release Flow

1. Run the relevant local workload tests.
2. Deploy the current repo state to example.invalid:

```bash
./tools/example.invalid/deploy.sh deploy --ssh-host example.invalid --ssh-user "$USER"
```

3. Re-run validation when you need a clean readiness report:

```bash
./tools/example.invalid/deploy.sh validate --release-id "<release-id>" --ssh-host example.invalid --ssh-user "$USER"
```

4. Inspect service state and recent logs directly over SSH when needed:

```bash
ssh example.invalid 'cd /etc/example.invalid/current && docker compose --project-name example.invalid --env-file release.env -f infra/example.invalid/docker/compose.yml ps'
ssh example.invalid 'cd /etc/example.invalid/current && docker compose --project-name example.invalid --env-file release.env -f infra/example.invalid/docker/compose.yml logs --tail 200 ticket_remote'
```

5. Replace `ticket_remote` with the service you are investigating. Use the deployment script for routine changes, restarts, validation, and rollback. If manual Compose recovery is unavoidable, keep the project name `example.invalid` and use the active release files under `/etc/example.invalid/current` so a second stack is not created.

Deploy or validate only the VPN component without restarting the main
application project:

```bash
./tools/example.invalid/deploy.sh deploy --services tiny_vless --validation-profile standard --ssh-host example.invalid --ssh-user "$USER"
./tools/example.invalid/deploy.sh validate --services tiny_vless --validation-profile standard --ssh-host example.invalid --ssh-user "$USER"
```

`tiny_vless` is an umbrella service selector, not a service in the main
Compose file. It owns the existing separate project through the same release,
mirror, validation, and rollback workflow. An unscoped deploy validates the
VPN but deliberately does not restart it. Only an explicit `tiny_vless`
selection may recreate that project.

## Tiny-VLESS / 3X-UI VPN

The reproducible source is under `infra/example.invalid/tiny-vless/`. The existing
separate project is retained because its database and private material define
the current subscriptions, clients, and cryptographic identities. Moving it
into the main Compose project is not part of routine deployment.

The host needs Docker with the Compose plugin, Python 3, SQLite tooling,
Tailscale, Nginx, the host firewall tooling, `iproute2` traffic-control tools,
and passwordless operator `sudo` for the guarded deployment actions. The
expected public and private listeners must also be available before a restore.

The umbrella owns these parts together:

- `/etc/example.invalid/env/tiny-vless.env` and
  `/etc/example.invalid/secrets/tiny-vless/` through the existing local-first mirror;
- the separate tiny-VLESS Compose source and pinned image through the normal
  release bundle;
- `/opt/tiny-vless/db` as live state, with consistent SQLite backups under
  `/srv/example.invalid/tiny-vless/backups` before a state-sensitive rollout;
- the private Tailscale panel route and HTTPS subscription publication, while
  preserving every unrelated Serve or Funnel route;
- the capability-addressed public Nginx subscription listener on TCP port 18081.
  It is plain HTTP and intentionally has no TLS, so it provides no protection
  against an on-path observer;
- the VPN abuse firewall policy and its boot persistence; and
- the recurring traffic limiter, including reattachment to the current
  container interface after a recreation.

The shared subscription contains five profiles. Hysteria2 is published only
on dedicated UDP `8447`, while the separate HTTP/2 recovery profile uses TCP
`18448`. The VPN project publishes neither TCP nor UDP `443`; unrelated
Tailscale HTTPS publication remains unchanged. Treat each database inbound and
its Docker publication as one matched recovery unit; do not restore or change
only one side.

For an environment or secret change, pull first, edit only the local mirror,
then audit and apply through the same umbrella:

```bash
./tools/example.invalid/deploy.sh mirror-pull --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh mirror-audit --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh deploy-config --ssh-host example.invalid --ssh-user ropepop
```

`mirror-push` is also available when a controlled sync without a restart is
required. `deploy-config` detects the VPN paths and selects only
`tiny_vless`; it does not rebuild the main application images.

### VPN recovery and migration rule

An identity-preserving restore is the default. Restore the matching SQLite
backup together with the mirrored environment and secret directory, then let
the umbrella restore the same project source, Nginx publication, Tailscale
routes, firewall policy, and limiter. Validate before handing the service back
to clients. Do not recreate clients, rotate keys, replace the subscription
identity, or generate a fresh database merely because the destination host is
new.

A fresh reroll is a separate, deliberate operation used only when the old VPN
identity is being abandoned. It changes client-facing material and therefore
requires explicit approval plus a client migration plan.

After a restore or targeted deploy, verification must show that:

- the separate container is healthy and has not entered a restart loop;
- the database passes SQLite integrity checks and has the expected enabled
  profile classes and counts without printing their identifiers;
- the existing private subscription publication and the public port-18081 alias
  return the same generated content when addressed with the private capability;
- unknown public paths and unsupported methods remain closed;
- all intended VPN TCP and UDP listeners are present, while the panel remains
  privately published;
- unrelated Tailscale routes are unchanged;
- the firewall chain is active and boot-persistent;
- the limiter is attached to the current container interface; and
- a real tunnel check passes for the original profile as well as the supported
  additional profiles.

## Host Observability

Netdata is installed on the live example.invalid host. Use the following commands to refresh or validate the host-native setup.

Install or refresh the host-native Netdata setup:

```bash
./tools/example.invalid/deploy.sh install-netdata --ssh-host example.invalid --ssh-user "$USER"
```

Re-run the Netdata health and access checks without reinstalling:

```bash
./tools/example.invalid/deploy.sh validate-netdata --ssh-host example.invalid --ssh-user "$USER"
```

Install or refresh the ThinkPad fan policy on the live host:

```bash
./tools/example.invalid/deploy.sh install-thinkpad-fan --ssh-host example.invalid --ssh-user "$USER"
```

Re-run the ThinkPad fan checks without reinstalling:

```bash
./tools/example.invalid/deploy.sh validate-thinkpad-fan --ssh-host example.invalid --ssh-user "$USER"
```

Netdata remains separate from the Docker Compose project:

- the dashboard binds only to `localhost:19999` on the host
- the shared, phone-friendly operations view is private over Tailscale at `https://example.invalid:19999/example.invalid/`
- the full Netdata console remains available at `https://example.invalid:19999/`; on phones its metric navigator collapses to a narrow rail, opens as an overlay, and multi-chart rows swipe one full-width chart at a time
- there is no Cloudflare route for Netdata
- there is no Netdata Cloud claim in the example.invalid baseline

The shared page and the native console's mobile layout are server-owned, so they have the same layout and live data on every signed-in Tailscale device. Their browser source is under `infra/example.invalid/netdata/web-client/`, and the built files are under `infra/example.invalid/netdata/web/example.invalid/`. Rebuild and test them with:

```bash
cd infra/example.invalid/netdata/web-client
npm ci
npm test
npm run build
```

The ThinkPad fan controller is also host-native and separate from the Docker Compose project:

- it keeps the fan at manual level `1` during normal temperatures
- it returns control to the ThinkPad firmware at `89°C` and above
- it waits until the CPU sensor falls back to `89°C` before forcing level `1` again

## Archived CPU Lock

The old CPU lock setup is preserved in the repo at `infra/example.invalid/cpu-lock/`.

That preserved setup contains:

- the live host boot script that waited for Docker and then locked the CPU to `2 GHz`
- the `@reboot` crontab entry that started it for the `ropepop` user
- the helper image recipe for `example.invalid/cpu-lock:latest`

Current live-host status:

- On April 15, 2026, the `@reboot` boot hook was removed from the live example.invalid host.
- The live host is no longer pinned to `2 GHz`.
- The live host is now allowed to scale dynamically again, with boost available up to `3.2 GHz`.

If you need to reapply that old behavior on purpose, use the preserved files in `infra/example.invalid/cpu-lock/` rather than rebuilding it from memory.

## Active Boost-Off Hook

The boost-off reboot hook is preserved in the repo at `infra/example.invalid/cpu-boost-off/`.
It is intended to be active on the live example.invalid host but is currently **not installed**.

That setup is intentionally narrower than the archived CPU lock:

- it disables turbo boost at boot
- it does not restore the old `2 GHz` fixed-frequency lock
- it keeps normal dynamic scaling below turbo range

What the live host actually has (as of June 15, 2026):

- The live host is an Intel Xeon Gold 6142 server (not a ThinkPad).
- The `crontab` binary is not installed, so the `@reboot` entry cannot be set.
- No script is installed at `/home/example/.local/bin/arbuzas-disable-boost.sh`.
- No log is written to `/home/example/.local/state/example.invalid/cpu-boost-off.log`.
- The kernel does not expose `/sys/devices/system/cpu/intel_pstate`, so the helper's `no_turbo` write is a no-op on this hardware even if the script were installed.
- Observed CPU clock stays at the 2.6 GHz base clock with no turbo visible in the corrected memory report output, regardless of the script.

To install the boost-off hook, follow the README in `infra/example.invalid/cpu-boost-off/`. Note that the script targets ThinkPad `intel_pstate` and will not have an observable effect on the current Xeon server.

## ThinkPad Fan Controller

The ThinkPad fan controller script is preserved in the repo at `infra/example.invalid/thinkpad-fan/`.
It is **not applicable to the live host** and is not installed.

The live host is an Intel Xeon Gold 6142 server, not a ThinkPad. The `thinkpad_acpi` module is not loaded, and the `install-thinkpad-fan` deploy action will not work on this hardware.

## Rollback

Redeploy a previous release bundle:

```bash
./tools/example.invalid/deploy.sh rollback --release-id "<previous-release-id>" --ssh-host example.invalid --ssh-user "$USER"
```

Then re-run validation:

```bash
./tools/example.invalid/deploy.sh validate --release-id "<previous-release-id>" --ssh-host example.invalid --ssh-user "$USER"
```

The VPN's guarded targeted deploy takes a consistent database backup and
captures the host integrations it may change before recreating the external
project. A failed targeted rollout restores those inputs and validates the
restored service. When manually recovering from a host loss, restore a matched
database/config/secret set first and then run the targeted `tiny_vless`
deployment and validation commands. A normal application rollback must not
silently replace or regenerate VPN state.

## Private Torrent Media Library

Jellyfin presents the completed qBittorrent payload as a small, private media library:

- Tailscale HTTPS address: `https://example.invalid:29096/`
- host listener: `127.0.0.1:18096` only
- container listener: `8096`
- media source: `/srv/example.invalid/qbittorrent/storage/payload`, mounted read-only at `/media`
- persistent Jellyfin state: `/srv/example.invalid/jellyfin/{config,cache,tmp,transcodes}`
- no Cloudflare route, Funnel, public listener, LAN discovery, or port `443`
- disk-backed temporary and transcode paths; no RAM-backed cache
- video transcoding disabled for the everyday profile; direct playback and lightweight remuxing are the supported paths

The visible `Media` profile has no password. A new Jellyfin client may require one profile tap, after which it remembers the session. The hidden `JellyfinAdmin` profile has a generated password stored at `/etc/example.invalid/secrets/jellyfin/admin-password.secret` and copied into the normal local-first host mirror. The host file must remain a root-owned regular file with mode `0600`; the secret is never mounted into the container or written into a release environment file. When first generated, the deployment refreshes the mirror so the secret does not become untracked host drift.

Deploy or validate only Jellyfin without stopping qBittorrent:

```bash
./tools/example.invalid/deploy.sh deploy --services jellyfin --validation-profile standard --ssh-host example.invalid --ssh-user "$USER"
./tools/example.invalid/deploy.sh validate --services jellyfin --validation-profile standard --ssh-host example.invalid --ssh-user "$USER"
```

The deploy flow verifies the capped qBittorrent filesystem in place, prepares Jellyfin's disk directories, creates or verifies the admin secret, starts Jellyfin, completes the initial profile and library setup over loopback, and only then adds Tailscale Serve on `29096`. Adding or removing that route compares the complete Serve configuration before and after; every non-Jellyfin route must remain unchanged. A failed first rollout restores the earlier Compose release and removes `29096` only when that rollout created it.

Jellyfin runs with a 512 MiB memory ceiling, a 128 MiB protected reservation, no swap beyond the ceiling, `0.75` CPU, and 256 processes. The ceiling was applied only after the initial library scan and representative phone playback stayed well below it.

## Service Inventory

- `train_bot`
- `satiksme_bot`
- `ticket_phone_bridge`
- `ticket_remote_spacetime_sidecar`
- `ticket_remote`
- `train_tunnel`
- `satiksme_tunnel`
- `ticket_remote_tunnel`
- `qbittorrent`
- `qbittorrent_housekeeper`
- `jellyfin`
- `tiny_vless` (first-class deployment selector for the existing external
  Compose project; not a service in the main Compose file)

## Retired Components

- `portainer` (retired 2026-07-20; there is no active container or listener on `9443`; a restricted rollback archive is retained temporarily as `/srv/example.invalid/portainer-backups/portainer-retired-<timestamp>.tar.gz`)
- `chatgpt_broker` and `chatgpt_bot` (retired 2026-07-20; the shared Ticket signing key and Ticket phone path remain active)
- `subscription_bot` and `subscription_tunnel` (retired 2026-07-26; see `archive/subscription-bot/README.md`; final private state is retained in a restricted archive under `/srv/example.invalid/subscription-bot-backups/`)
- `phone_broker` (retired 2026-07-10; see `archive/README.md` for history and recovery details)
- `dns_controlplane` (retired 2026-06-21; see `archive/dns-controlplane/` for re-enable)

## Validation Expectations

- Docker Swarm is inactive on the live host, and no Swarm services or stacks remain.
- Train and Satiksme public health endpoints respond; the retired Subscription containers and public app remain absent.
- The ticket bridge reaches the Pixel through the exact ADB forward, and `ticket_remote` reaches the bridge directly over the private Compose network.
- DNS public HTTPS exposes only DoH, DNS public DoT responds, and the DNS admin UI stays private on loopback, LAN, and Tailscale. (Retired 2026-06-21.)
- Cloudflare tunnel configs render from the release bundle and host credentials.
- Jellyfin is healthy, bound only to loopback, uses a read-only torrent-media mount, exposes the passwordless `Media` profile, forbids video transcoding for that profile, and has an exact Tailscale Serve route on `29096` while existing Serve routes remain intact.
- The external tiny-VLESS project is healthy; its SQLite state is intact; its
  expected protocol classes and listeners are present; private and plain-HTTP
  subscription publication agree; unrelated Tailscale routes are unchanged;
  its firewall policy is persistent; and the limiter targets the current
  container interface.

## Notes

- The active runtime keeps the existing hostnames, public ports, subscription
  identity, client identities, and certificate pins.
- Server operations use the shared server deploy command; active Pixel Ticket operations use `pixel/tools/redeploy.sh`.
- If you need the historical phone-era path for rollback research, use `archive/pixel/` and the preserved Pixel Git history.
