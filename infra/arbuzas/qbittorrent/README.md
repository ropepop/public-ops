# qBittorrent host storage

This release directory owns the qBittorrent configuration reconciler and the
25 GiB capped ext4 storage mount used by the example.invalid Compose project.

The mount unit places the image at `/srv/example.invalid/qbittorrent/storage`. Its
`config` and `payload` directories are the only host paths mounted into the
qBittorrent services. Run `install-storage.sh check` as root to verify the
image, mount source, safety options, marker, installed unit, and service state.

The operator-facing access and retention instructions live in
[QBITTORRENT_TAILSCALE.md](../../../docs/runbooks/QBITTORRENT_TAILSCALE.md).

The retained `create-image.sh` remains the new-volume owner. A successful native
creation of the complete, fully allocated 25 GiB image was not established by
the migration checks: the test host lacked sufficient free disk. Existing-volume
installation and failure checks do not close that gap. Keep the creator until
that exact full-size success is verified; do not shrink the geometry or add a
test-only bypass. `tools/example.invalid/rust/tests/qbittorrent_storage_e2e.py` owns the
disposable Linux mount-namespace checks; never aim it at production storage.
