#!/usr/bin/env python3
"""Preview and protected-history contracts at the actual native CLI boundary."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def snapshot(root):
    return {str(p.relative_to(root)): (p.stat().st_mode, p.stat().st_mtime_ns,
            hashlib.sha256(p.read_bytes()).hexdigest()) for p in root.rglob('*') if p.is_file()}


def main():
    native = str(Path(sys.argv[1]).resolve())
    for protected in (False, True):
        for missing in (False, True):
            for preview in ((True,) if not protected else (False, True)):
                with tempfile.TemporaryDirectory(prefix='pixel-cleanup-preview-') as directory:
                    root = Path(directory)
                    db = root / 'history'
                    for suffix in ('', '-wal', '-shm'):
                        if not missing:
                            Path(str(db) + suffix).write_bytes(b'current' + suffix.encode())
                        Path(str(db) + '.pixel-cleanup-backup' + suffix).write_bytes(b'backup' + suffix.encode())
                    protected_file = root / 'protected'
                    protected_file.write_text(str(db) + '\n' if protected else '\n')
                    for name in ('stack', 'cache', 'termux', 'tmp'):
                        (root / name).mkdir()
                    if preview:
                        log = root / 'stack/vpn/logs/tailscaled.log'
                        log.parent.mkdir(parents=True); log.write_bytes(b'x' * 64)
                    before = snapshot(root)
                    result = subprocess.run([native, '--frequent', '--protected-list', str(protected_file),
                        '--stack-base', str(root / 'stack'), '--orchestrator-cache', str(root / 'cache'),
                        '--termux-home', str(root / 'termux'), '--local-tmp', str(root / 'tmp'),
                        '--superuser-log-db', str(db), '--known-log-max-bytes', '8', '--root-recheck-command',
                        f'printf unexpected > {root / "root-recheck-called"}; exit 1',
                        *(['--dry-run'] if preview else [])], capture_output=True, text=True, timeout=10)
                    assert result.returncode == 0, result.stderr
                    assert snapshot(root) == before, (protected, missing, preview, result.stdout)
                    assert '\nDELETE\t' not in '\n' + result.stdout, result.stdout
                    print(f'PASS preview={preview} protected={protected} missing-current={missing}')


if __name__ == '__main__':
    main()
