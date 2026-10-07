# Root operations

Use [Docker operations](KITTY_GRATION_DOCKER.md) for server deployment,
configuration, validation and rollback. This page is the host map; it does not
repeat those procedures.

## Host and state

- Production: `example.invalid`, `192.0.2.1`, operator `ropepop`.
- Main applications use Compose project `example.invalid`; the VPN keeps its existing
  separate `tiny-vless` project. Preserve both names; Docker Swarm stays inactive.
- Persistent application state: `/srv/example.invalid/`.
- Configuration: `/etc/example.invalid/env/`, `/etc/example.invalid/secrets/` and
  `/etc/example.invalid/cloudflared/`, managed through the existing host mirror except
  the documented host-only analyzer credentials.
- Release bundles: `/etc/example.invalid/releases/<release-id>`;
  active release: `/etc/example.invalid/current`.
- VPN live database: `/opt/tiny-vless/db`; consistent backups:
  `/srv/example.invalid/tiny-vless/backups`. These are state, not configuration-mirror files.
- Device source and operations: [Pixel](../../pixel/AGENTS.md).

## Service guides

| Service | Current owner |
| --- | --- |
| Compose, host configuration, cleanup, memory, Netdata | [Docker operations](KITTY_GRATION_DOCKER.md) |
| Ticket bridge, relay, sidecar and tunnel | [Ticket operations](MODULE_TICKET_REMOTE.md) |
| Ticket host/device loss | [Disaster recovery](TICKET_REMOTE_DISASTER_RECOVERY.md) |
| Train / Vilciens and tunnel | [Train operations](MODULE_TRAIN_BOT.md) |
| Satiksme / Kontrole, analyzer and tunnel | [Kontrole operations](MODULE_SATIKSME_BOT.md) |
| 3X-UI/Xray | [Tiny-VLESS](../../infra/example.invalid/tiny-vless/README.md) |
| Torrent client and storage | [qBittorrent](QBITTORRENT_TAILSCALE.md) |
| Torrent retention | [Housekeeper](../../workloads/qbittorrent-housekeeper/README.md) |
| Private media library | [Jellyfin](JELLYFIN_TAILSCALE.md) |
| Runtime history | [Operational logging](OPERATIONAL_LOGGING.md) |

Private Tailscale interfaces:

- [Operations dashboard](https://example.invalid:19999/example.invalid/)
  and [full Netdata console](https://example.invalid:19999/).
- [qBittorrent](https://example.invalid:24680/) and
  [Jellyfin](https://example.invalid:29096/).

## Retired components

Portainer, public DNS, the subscription bot, old phone broker and ChatGPT bot
are retired. Routine deployment or rollback must not reactivate them. Recovery
pointers live in [archive recovery](../../archive/README.md); private state
archives remain restricted and are not ordinary cleanup targets.

Historical ThinkPad fan/CPU helpers do not apply to the current Xeon VM.
Their presence in source is not a reason to install them. See
[host hardware notes](KITTY_GRATION_DOCKER.md#historical-hardware).
