#!/usr/bin/env python3
"""Verify private settings survive a release-env update and guarded failure."""
import os
from pathlib import Path
import stat
import subprocess
import tempfile


def main():
    repo = Path(__file__).resolve().parents[3]
    binary = os.environ.get('RELEASE_ENV_BIN', repo / 'tools/example.invalid/go/bin/arbuzas-release-env-native')
    with tempfile.TemporaryDirectory(prefix='release-env-') as directory:
        root = Path(directory)
        target = root / 'release.env'
        original = b'PRIVATE=SYNTHETIC_ONLY\nKEEP=a=b\n'
        target.write_bytes(original)
        target.chmod(0o640)
        owner = target.stat()

        def run(expected=True):
            result = subprocess.run([binary, target, '00555', '00666'], capture_output=True, timeout=10)
            assert (result.returncode == 0) == expected, result.stderr
            assert b'SYNTHETIC_ONLY' not in result.stdout + result.stderr

        run()
        updated = target.read_bytes()
        expected = original + b''.join(
            f'ARBUZAS_{service}_{name}={value}\n'.encode()
            for service in ('QBITTORRENT', 'JELLYFIN') for name, value in (('PUID', '00555'), ('PGID', '00666'))
        )
        assert updated == expected
        assert stat.S_IMODE(target.stat().st_mode) == 0o640
        assert (target.stat().st_uid, target.stat().st_gid) == (owner.st_uid, owner.st_gid)
        run()
        assert target.read_bytes() == updated

        target.write_bytes(b'\xff')
        run(False)
        assert target.read_bytes() == b'\xff'
        external = root / 'other.env'
        target.rename(external)
        external.write_bytes(original)
        target.symlink_to(external)
        run(False)
        assert target.is_symlink() and external.read_bytes() == original
    print('PASS: private settings and permissions survive updates, retries and failed input checks')


if __name__ == '__main__':
    main()
