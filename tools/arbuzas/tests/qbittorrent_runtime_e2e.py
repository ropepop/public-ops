#!/usr/bin/env python3
"""Current cgroup guard contracts; no live cgroup writes."""
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = (Path(os.environ['QB_RUNTIME_REPO']) if 'QB_RUNTIME_REPO' in os.environ
        else Path(__file__).resolve().parents[3])
NATIVE = Path(os.environ.get('QB_RUNTIME_NATIVE', ROOT / 'tools/example.invalid/go/bin/arbuzas-qbittorrent-runtime-native'))
BASE = {'memory.max': b'805306368\n', 'memory.swap.max': b'0\n',
        'memory.events': b'low 0\nhigh 0\nmax 0\noom 0\noom_kill 0\n'}


def main():
    count = 0
    with tempfile.TemporaryDirectory(prefix='qbit-native-guard-') as tmp:
        root = Path(tmp)

        def snapshot(target):
            result = {}
            for p in target.iterdir():
                if not p.is_file():
                    continue
                mode = p.stat().st_mode
                try:
                    data = p.read_bytes()
                except PermissionError:
                    try:
                        p.chmod(mode | 0o400)
                        data = p.read_bytes()
                    finally:
                        p.chmod(mode)
                result[p.name] = data, mode
            return result

        def case(label, changes=None, args=(), prepare=None, suffix='', allowed=True):
            nonlocal count
            target = root / f'case-{count}'
            target.mkdir()
            values = BASE | (changes or {})
            for name, data in values.items():
                if data is not None:
                    (target / name).write_bytes(data)
            if prepare:
                prepare(target)
            command_args = [os.fsencode(str(target) + suffix), *args]
            before = snapshot(target)
            b = subprocess.run([NATIVE, 'memory-health', *command_args], capture_output=True, timeout=5)
            assert b.returncode == (0 if allowed else 1) and not b.stdout, (label, b)
            assert bool(b.stderr) == (not allowed), (label, b.stderr)
            after = snapshot(target)
            assert before == after, (label, 'unexpected mutation')
            count += 1
            print('PASS', label)

        case('healthy')
        case('healthy without final newline', {k: v.rstrip(b'\n') for k, v in BASE.items()})
        case('healthy irrelevant and duplicate lines', {k: b'unrelated\n' + v + v for k, v in BASE.items()})
        case('raw invalid UTF8 with complete exact lines', {k: b'\xff\n' + v for k, v in BASE.items()})
        case('raw NUL with complete exact lines', {k: b'\x00\n' + v for k, v in BASE.items()})
        for file in BASE:
            case('missing ' + file, {file: None}, allowed=False)
            case('empty ' + file, {file: b''}, allowed=False)
            case('CRLF ' + file, {file: BASE[file].replace(b'\n', b'\r\n')}, allowed=False)
            case('unreadable ' + file, prepare=lambda r, f=file: (r / f).chmod(0), allowed=False)
            case('directory ' + file, {file: None}, prepare=lambda r, f=file: (r / f).mkdir(), allowed=False)
        case('all missing admission order', {k: None for k in BASE}, allowed=False)
        case('wrong maximum', {'memory.max': b'999\n'}, allowed=False)
        case('swap allowance present', {'memory.swap.max': b'1\n'}, allowed=False)
        case('actual OOM count present', {'memory.events': BASE['memory.events'].replace(b'oom 0', b'oom 1')}, allowed=False)
        case('actual OOM kill count present', {'memory.events': BASE['memory.events'].replace(b'oom_kill 0', b'oom_kill 1')}, allowed=False)
        case('OOM precedence', {'memory.events': b'oom 1\noom_kill 1\n'}, allowed=False)
        case('custom memory allowance', {'memory.max': b'134217728\n'}, args=(b'134217728',))
        case('empty second parameter retains default', args=(b'',))
        case('extra parameters remain ignored', args=(b'805306368', b'ignored'))
        case('newline separated pattern alternative', args=(b'wrong\n805306368',))
        case('trailing pattern LF raw GNU blank-line parity', {'memory.max': b'\n'}, args=(b'wrong\n',))
        case('leading empty pattern does admit blank file line', {'memory.max': b'\n'}, args=(b'\nwrong',))
        case('all newline pattern retains actual blank pattern', {'memory.max': b'\n'}, args=(b'\n',))
        case('trailing slash diagnostics', {'memory.max': b'wrong\n'}, suffix='/', allowed=False)
        case('double slash diagnostics', {'memory.max': b'wrong\n'}, suffix='//', allowed=False)
        case('valid followed symlink', prepare=lambda r: ((r / 'memory.max').rename(r / 'actual'), (r / 'memory.max').symlink_to('actual')))
        case('broken symlink', {'memory.max': None}, prepare=lambda r: (r / 'memory.max').symlink_to('absent'), allowed=False)
        print(f'QB_RUNTIME_HEALTH_OK cases={count}; current CLI and unchanged cgroup files')


if __name__ == '__main__':
    main()
