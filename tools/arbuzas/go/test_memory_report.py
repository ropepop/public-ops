#!/usr/bin/env python3
"""Real memory reporter CLI and owned snapshots; no production inputs."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('program', type=Path)
    parser.add_argument('--validator', type=Path)
    args = parser.parse_args()
    program = args.program.resolve()
    validator = args.validator.resolve() if args.validator else None
    with tempfile.TemporaryDirectory(prefix='arbuzas-memory-report-test-') as temporary:
        root = Path(temporary)
        meminfo, reports = root / 'meminfo', root / 'reports'
        sample = ('MemTotal: 4015944 kB\nMemFree: 598348 kB\nMemAvailable: 2913588 kB\n'
                  'Buffers: 178464 kB\nCached: 2133912 kB\nSReclaimable: 314036 kB\n'
                  'AnonPages: 627172 kB\nSwapTotal: 0 kB\n')
        meminfo.write_text(sample)

        def run(*options):
            return subprocess.run([program, '--meminfo', meminfo, '--source-label', 'fixture', *options],
                                  capture_output=True, timeout=10)

        result = run('--json', '--write-dir', reports)
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        assert report['real_pressure_kb'] == 1102356
        assert report['source'] == 'fixture'
        snapshot = reports / 'latest.json'
        assert snapshot.read_bytes() == result.stdout
        if validator:
            subprocess.run([validator, 'memory-report', snapshot], check=True, timeout=10)

        meminfo.write_text('MemTotal: 0 kB\nMemFree: 0 kB\n')
        failed = run('--write-dir', reports)
        assert failed.returncode == 1 and not failed.stdout
        assert snapshot.read_bytes() == result.stdout
    print('PASS: memory-pressure calculation and snapshot preservation on invalid input')


if __name__ == '__main__':
    main()
