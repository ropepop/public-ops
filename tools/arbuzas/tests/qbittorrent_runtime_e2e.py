#!/usr/bin/env python3
"""Run the memory guard against synthetic cgroup files and check it cannot change them."""
import os
from pathlib import Path
import subprocess
import tempfile


def main():
    repo = Path(os.environ.get('QB_RUNTIME_REPO', Path(__file__).resolve().parents[3]))
    binary = os.environ.get('QB_RUNTIME_NATIVE', repo / 'tools/example.invalid/go/bin/arbuzas-qbittorrent-runtime-native')
    healthy = {'memory.max': '805306368\n', 'memory.swap.max': '0\n', 'memory.events': 'oom 0\noom_kill 0\n'}
    with tempfile.TemporaryDirectory(prefix='qbit-cgroup-') as directory:
        root = Path(directory)
        def exercise(changes, allowed):
            expected = healthy | changes
            for name, value in expected.items():
                target = root / name
                if value is None:
                    target.unlink(missing_ok=True)
                else:
                    target.write_text(value)
            result = subprocess.run([binary, 'memory-health', root], capture_output=True, timeout=5)
            assert result.returncode == (0 if allowed else 1), result.stderr
            assert not result.stdout
            assert {p.name: p.read_text() for p in root.iterdir()} == {k: v for k, v in expected.items() if v is not None}

        exercise({}, True)
        exercise({'memory.max': '999\n'}, False)
        exercise({'memory.swap.max': '1\n'}, False)
        exercise({'memory.events': 'oom 0\noom_kill 1\n'}, False)
        exercise({'memory.events': None}, False)
    print('PASS: memory health accepts the declared limits and rejects missing records, swap or OOM')


if __name__ == '__main__':
    main()
