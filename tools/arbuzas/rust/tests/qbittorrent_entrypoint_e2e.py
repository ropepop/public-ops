#!/usr/bin/env python3
"""Real exec/marker comparisons inside an explicitly disposable container only."""
import hashlib
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile


def main():
    assert os.environ.get('QB_RUNTIME_DISPOSABLE_CONTAINER') == '1'
    assert Path('/.dockerenv').is_file(), 'must run in a disposable Docker namespace'
    native = Path(os.environ['QB_RUNTIME_NATIVE'])
    oracle = Path(os.environ['QB_RUNTIME_ENTRY_ORACLE'])
    assert hashlib.sha256(oracle.read_bytes()).hexdigest() == '8766f92b50d357e0d2909cd7c3ec38e16dfa6155cb19b2615b3b0d7bf83e64ee'
    downloads = Path('/downloads')
    downloads.mkdir(exist_ok=True)
    marker = downloads / '.arbuzas-qbittorrent-volume'
    init = Path('/init')
    # Never run the upstream daemon: every successful admission executes this stub.
    stub = b'#!/bin/sh\nprintf "INIT\\n"\nfor arg do printf "ARG:%s\\n" "$arg"; done\ncat\nexit 23\n'
    with tempfile.TemporaryDirectory(prefix='qbit-native-entry-') as tmp:
        launcher = Path(tmp) / 'native-launcher'
        launcher.write_text('#!/bin/sh\nset -eu\n"' + str(native) + '" entrypoint-guard\nexec /init "$@"\n')
        count = 0

        def remove(path):
            if path.is_dir() and not path.is_symlink():
                shutil.rmtree(path)
            elif path.exists() or path.is_symlink():
                path.unlink()

        def case(label, marker_kind='regular', init_kind='executable'):
            nonlocal count
            remove(marker)
            remove(init)
            init.write_bytes(stub)
            init.chmod(0o755)
            sock = None
            if marker_kind == 'regular':
                marker.write_bytes(b'owned-volume\n')
            elif marker_kind == 'readonly':
                marker.write_bytes(b'owned-volume\n')
                marker.chmod(0o400)
            elif marker_kind == 'directory':
                marker.mkdir()
            elif marker_kind == 'fifo':
                os.mkfifo(marker)
            elif marker_kind == 'socket':
                sock = socket.socket(socket.AF_UNIX)
                sock.bind(str(marker))
            elif marker_kind in ('symlink', 'broken'):
                target = Path(tmp) / 'marker-target'
                target.write_bytes(b'owned-volume\n')
                marker.symlink_to(target if marker_kind == 'symlink' else Path(tmp) / 'absent')
            elif marker_kind != 'missing':
                raise AssertionError(marker_kind)
            if init_kind == 'nonexecutable':
                init.chmod(0o644)
            elif init_kind == 'missing':
                init.unlink()
            elif init_kind == 'symlink':
                target = Path(tmp) / 'init-target'
                target.write_bytes(stub)
                target.chmod(0o755)
                init.unlink()
                init.symlink_to(target)
            elif init_kind != 'executable':
                raise AssertionError(init_kind)
            before = (marker.lstat().st_mode if marker.exists() or marker.is_symlink() else None,
                      init.lstat().st_mode if init.exists() or init.is_symlink() else None)
            args = ['space argument', '', 'line\nbreak', 'literal$()']
            old = subprocess.run(['sh', oracle, *args], input=b'INPUT\n', capture_output=True, timeout=5)
            new = subprocess.run(['sh', launcher, *args], input=b'INPUT\n', capture_output=True, timeout=5)
            assert (old.returncode, old.stdout, old.stderr) == (new.returncode, new.stdout, new.stderr), (label, old, new)
            if marker_kind in ('regular', 'readonly') and init_kind in ('executable', 'symlink'):
                assert new.returncode == 23 and b'INIT\n' in new.stdout and new.stdout.endswith(b'INPUT\n')
            elif marker_kind not in ('regular', 'readonly'):
                assert new.returncode == 78 and b'INIT\n' not in new.stdout
            else:
                assert new.returncode == 70 and b'INIT\n' not in new.stdout
            after = (marker.lstat().st_mode if marker.exists() or marker.is_symlink() else None,
                     init.lstat().st_mode if init.exists() or init.is_symlink() else None)
            assert before == after, label
            if sock:
                sock.close()
            count += 1
            print('PASS', label)

        for kind in ('missing', 'directory', 'fifo', 'socket', 'symlink', 'broken'):
            case('marker ' + kind, marker_kind=kind)
        case('valid marker preserves init argv stdin and exit')
        case('readonly regular marker accepted', marker_kind='readonly')
        case('valid marker nonexecutable init', init_kind='nonexecutable')
        case('valid marker missing init', init_kind='missing')
        case('executable init symlink preserves real exec', init_kind='symlink')
        case('marker denial precedes init denial', marker_kind='missing', init_kind='missing')
        print(f'QB_RUNTIME_ENTRYPOINT_PARITY_OK cases={count}')


if __name__ == '__main__':
    main()
