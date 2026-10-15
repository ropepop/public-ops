# qBittorrent over Tailscale

This runbook covers the private qBittorrent and VueTorrent setup on
example.invalid.

## Mobile access

While the phone is connected to the tailnet, open:

`https://example.invalid:24680/`

There is no qBittorrent login screen. Access control is provided by Tailscale,
so a device or user that should not see qBittorrent must be denied by the
tailnet policy. The Web interface is not published on the server's public IP.
Port `443` is not used: Tailscale terminates HTTPS on the deliberately uncommon
port `24680` and forwards it to a loopback-only listener on port `18080`.

VueTorrent is the installed interface and is intended to work well on a phone.
The public TCP and UDP peer port is `45123`; that port carries torrent peer
traffic, not the Web interface.

## Retention and space policy

The companion housekeeper applies these rules every 30 seconds:

- Under normal storage conditions, a completed torrent is kept for at least
  seven days.
- Normal automatic deletion also requires its local share ratio to be at least
  `1.0`. Both conditions must be true.
- Eligible torrents and their payloads are deleted oldest-completion-first.
- Adding a torrent first reserves its full selected size. If it would exceed
  the 24 GiB working limit, the torrent remains stopped while the minimum
  oldest-added set of admitted torrents is removed. Storage-pressure eviction
  may remove an incomplete or actively downloading torrent and its partial
  payload, bypassing completion, seven-day, and ratio requirements. Admission
  waits for a fresh disk measurement.
- Malformed, off-volume, rejected, unmanaged, waiting, or manually protected
  torrents are never selected for pressure eviction. If no safe admitted
  torrent can make enough room, the new torrent remains waiting.
- A torrent larger than the whole working limit is rejected.
- The `retention-keep` tag prevents both normal and pressure-driven deletion,
  but it does not exempt the data from the space calculation.

The entire qBittorrent storage area, including its configuration, lives inside
a fully allocated 25 GiB ext4 image. This is the hard boundary. The 24 GiB
housekeeper limit leaves room for filesystem and configuration overhead. The
first deployment therefore needs at least 25 GiB of real free host storage.

New torrents stop after metadata is received. The housekeeper starts them only
after their full selected size fits. A torrent stopped manually after admission
stays stopped.

qBittorrent uses simple `pread`/`pwrite` disk access rather than memory-mapped
files, with operating-system cache use disabled where libtorrent supports it.
This reduces cache pressure; the hard container limit contains any remaining
reclaimable Linux file cache during fast downloads. The main
container has a 768 MiB hard memory ceiling and no additional swap allowance;
with the housekeeper's 128 MiB ceiling, the complete torrent stack is capped at
896 MiB with no extra swap allowance. Peer connections, socket and send
buffers, disk queues, checking memory, and open files use an explicitly managed
low-memory profile. qBittorrent's own torrent queue is disabled so it cannot
override the housekeeper's admission and ratio policy. The tradeoff is lower
peak swarm performance in exchange for a stable footprint.

Resume state is saved every minute, so an unrelated interruption cannot roll
progress back by more than one resume interval. The health check also becomes
unhealthy if the cgroup limit is wrong or after any cgroup OOM event or kill,
instead of allowing the internal process supervisor to hide the failure.

## Deploy and verify

The active Mac or cloud machine builds the pinned VueTorrent frontend, the Go
helper and the two existing launch scripts. The deployment owner sends these
through its existing verified component package. The server pulls the pinned
upstream qBittorrent runtime, checks the package and runs it without compiling.
The frontend and three executables have separate read-only mounts; configuration
and downloads keep their existing writable capped-storage mounts.

The first file-package deployment must select `qbittorrent`; later unrelated
releases retain and recheck its package. Mac and cloud credential wrappers are
documented in [Cloud development](CLOUD_DEVELOPMENT.md). The same selection also
includes Housekeeper. Retained baked-image releases remain valid rollback targets;
the rollback owner admits the requested images and package before stopping either
service.

Deploy only this slice with standard validation:

```sh
./tools/example.invalid/deploy.sh deploy \
  --services qbittorrent \
  --validation-profile standard \
  --ssh-host example.invalid \
  --ssh-user ropepop
```

Validate an already deployed release:

```sh
./tools/example.invalid/deploy.sh validate \
  --services qbittorrent \
  --validation-profile standard \
  --release-id "<release-id>" \
  --ssh-host example.invalid \
  --ssh-user ropepop
```

Validation checks the capped mount, no-login private API, VueTorrent page,
loopback-only Web binding, public peer bindings, housekeeper status, Tailscale
route, and the existing Tailscale HTTPS service on port `10000`.

## Diagnosis

Use the normal Compose logs from the active release:

```sh
ssh example.invalid 'cd /etc/example.invalid/current && docker compose --project-name example.invalid --env-file release.env -f infra/example.invalid/docker/compose.yml logs --tail 200 qbittorrent qbittorrent_housekeeper'
```

Check the storage boundary without changing it:

```sh
ssh example.invalid 'sudo /etc/example.invalid/current/infra/example.invalid/qbittorrent/install-storage.sh check'
```

Check the enforced limit, current and peak use, and any internal qBittorrent OOM
restart that Docker's container restart counter can miss:

```sh
ssh example.invalid 'docker exec arbuzas-qbittorrent-1 sh -c "for file in memory.current memory.peak memory.max memory.swap.max memory.events; do echo \"\$file\"; cat \"/sys/fs/cgroup/\$file\"; done"'
```

`memory.max` must be `805306368`, `memory.swap.max` must be `0`, and both `oom`
and `oom_kill` must remain `0`. The Compose health check enforces these values
for the current container lifetime.

If a torrent is waiting, first check whether an older admitted torrent can be
reclaimed. Under storage pressure, completion, age, and ratio do not block that
oldest-added-first eviction: an active partial download can be removed.
Removing `retention-keep` allows pressure eviction immediately, while normal
deletion still requires completion, seven days, and ratio `1.0`.

Only download and share material you are permitted to distribute. Tailscale
protects the management page; it does not make torrent peer traffic private.
