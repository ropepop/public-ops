# Pixel filesystem and state

The current runtime root is `/data/local/pixel-stack`. Ownership and retention
are defined in [stack architecture](../../architecture/PIXEL_STACK_ARCHITECTURE.md).

| Location | Owner and purpose |
| --- | --- |
| `bin/` | Current component entrypoints; historical files are not active services merely because present |
| `templates/` | Bundled runtime templates |
| `conf/` | Mirrored configuration, credentials and runtime manifests |
| `conf/runtime/artifacts/sha256/<hash>` | Verified content-addressed artifacts; retain active plus one rollback manifest |
| `run/` | PID/lock state and bounded action results |
| `run/runtime-maintenance-latest.json` | One path-free current maintenance result |
| `logs/` | Allowlisted service logs with per-file and aggregate bounds |
| `ssh/` | Dropbear binaries, restricted credentials/host keys, PID and log state |
| `vpn/` | Existing Tailscale binaries, sockets and private state |
| `conf/vpn/tailscale.env` | Installed VPN configuration |
| `conf/vpn/tailscale-authkey` | Restricted provisioning credential when present |

App-private `files/stack-store/` holds typed configuration and supervisor state.
Phone automation preferences, action journals, activation checkpoints and
private identity material remain owned by their existing Android adapters.
Do not mirror live state, databases, browser sessions, raw captures or logs.

Support sharing uses one redacted ZIP in the app's internal cache and a restricted
read-only FileProvider grant. It contains no raw runtime logs and expires on
share close, later launch or TTL. The old external Download/log-dump layout is
not the current contract.

Retired DNS chroots and server-workload directories are not active phone owners.
Their historical paths are recoverable through
[the history index](../../../../docs/archive/README.md), not cleanup authority.
Before deleting anything, prove current process/mount/reference state and keep
the cleanup owner's protected roots, data-loss checks and user accessibility.
