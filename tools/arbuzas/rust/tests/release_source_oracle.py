"""Independent release-manifest oracle, retained from the original Python owner."""
import hashlib
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
included_roots = [
    pathlib.Path("infra/example.invalid/docker"),
    pathlib.Path("infra/example.invalid/qbittorrent"),
    pathlib.Path("infra/example.invalid/jellyfin"),
    pathlib.Path("infra/example.invalid/tiny-vless"),
    pathlib.Path("tools/example.invalid"),
    pathlib.Path("workloads/shared-go"),
    pathlib.Path("workloads/shared-rust"),
    pathlib.Path("workloads/shared-web"),
    pathlib.Path("workloads/train-bot"),
    pathlib.Path("workloads/satiksme-bot"),
    pathlib.Path("workloads/ticket-remote"),
    pathlib.Path("workloads/qbittorrent-housekeeper"),
    pathlib.Path("workloads/tuvuma"),
]
entries = []
for included in included_roots:
    base = root / included
    for path in base.rglob("*"):
        if path.is_file():
            rel = path.relative_to(root).as_posix()
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            entries.append((rel, digest))

manifest = hashlib.sha256()
manifest.update(b"arbuzas-release-source-v1\n")
for rel, digest in sorted(entries):
    manifest.update(digest.encode("ascii"))
    manifest.update(b"  ")
    manifest.update(rel.encode("utf-8"))
    manifest.update(b"\n")

print(manifest.hexdigest())
