#!/usr/bin/env python3
"""Real memory reporter CLI and owned snapshots; no production inputs."""
import argparse
import json
import os
from pathlib import Path
import random
import stat
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('program', type=Path)
    parser.add_argument('--oracle', type=Path)
    parser.add_argument('--validator', type=Path)
    args = parser.parse_args()
    program = args.program.resolve()
    oracle = args.oracle.resolve() if args.oracle else None
    validator = args.validator.resolve() if args.validator else None
    checks = 0
    with tempfile.TemporaryDirectory(prefix='arbuzas-memory-report-test-') as temporary:
        root = Path(temporary)
        meminfo, reports = root / 'meminfo', root / 'reports'
        sample = ('MemTotal: 4015944 kB\nMemFree: 598348 kB\nMemAvailable: 2913588 kB\n'
                  'Buffers: 178464 kB\nCached: 2133912 kB\nSReclaimable: 314036 kB\n'
                  'AnonPages: 627172 kB\nSwapTotal: 0 kB\n')
        meminfo.write_text(sample)

        def run(*options, label='example.invalid sample', compare=True):
            nonlocal checks
            command = ['--meminfo', str(meminfo), '--source-label', label, *options]
            result = subprocess.run([program, *command], capture_output=True, timeout=10)
            if oracle and compare:
                old = subprocess.run([oracle, *command], capture_output=True, timeout=10)
                assert (result.returncode, result.stdout, result.stderr) == (old.returncode, old.stdout, old.stderr), (command, result, old)
            checks += 1
            return result

        result = run('--json', '--write-dir', str(reports))
        assert result.returncode == 0 and not result.stderr, result.stderr
        report = json.loads(result.stdout)
        assert report['source'] == 'example.invalid sample'
        assert report['real_pressure_kb'] == 1102356
        assert report['provider_like_kb'] == 3239132
        assert report['reclaimable_cache_kb'] == 2626412
        assert report['available_source'] == 'MemAvailable'
        assert report['formulas']['real_pressure'] == '(MemTotal - MemAvailable) / MemTotal'
        assert round(report['real_pressure_pct'] * 10) == 274
        assert (reports / 'latest.json').read_bytes() == result.stdout
        text = run()
        assert text.returncode == 0 and (reports / 'latest.txt').read_bytes() == text.stdout
        assert b'27.4% real pressure (1,077 MiB of 3,922 MiB)' in text.stdout
        assert b'Provider-style cached-inclusive line: 80.7% (3,163 MiB)' in text.stdout
        assert b'Cached/reclaimable shown separately: 65.4% (2,565 MiB)' in text.stdout
        prometheus = run('--format=prometheus')
        assert prometheus.returncode == 0 and (reports / 'latest.prom').read_bytes() == prometheus.stdout
        assert b'arbuzas_memory_total_bytes 4112326656\n' in prometheus.stdout
        assert {p.name for p in reports.iterdir()} == {'latest.json', 'latest.txt', 'latest.prom'}
        for path in reports.iterdir():
            assert stat.S_IMODE(path.stat().st_mode) == 0o644
        if validator:
            subprocess.run([validator, 'memory-report', reports / 'latest.json'], check=True, timeout=10)

        meminfo.write_text('MemTotal: 4096 kB\nMemFree: 512 kB\nBuffers: 256 kB\nCached: 1024 kB\n'
                           'SReclaimable: 256 kB\nActive(anon): 100 kB\nInactive(anon): 200 kB\n'
                           'SwapTotal: 2048 kB\nSwapFree: 1024 kB\n')
        fallback = run('--format', 'prometheus', '--json', '--write-dir', str(reports))
        assert fallback.returncode == 0
        report = json.loads(fallback.stdout)
        assert report['available_kb'] == 2048 and report['real_pressure_pct'] == 50.0
        assert report['anon_kb'] == 300 and report['swap_used_pct'] == 50.0
        assert report['available_source'] == 'MemFree + Buffers + Cached + SReclaimable fallback'
        assert b'Swap used: 1 MiB (50.0%)' in run().stdout
        assert (reports / 'latest.json').read_bytes() == fallback.stdout
        before = {p.name: (p.read_bytes(), stat.S_IMODE(p.stat().st_mode)) for p in reports.iterdir()}
        invalid = [
            (b'MemTotal: garbage kB\nMemFree: 4 kB\n', b'missing required key: MemTotal'),
            (b'MemTotal: 0 kB\nMemFree: 0 kB\n', b'MemTotal must be greater than zero'),
            (b'MemTotal: 1024 kB\nMemFree: -1 kB\n', b'missing required key: MemFree'),
            (b'MemTotal: 18446744073709551616 kB\nMemFree: 0 kB\n', b'missing required key: MemTotal'),
            (b'MemTotal: 1 kB\nMemFree: 0 kB\nBuffers: 18446744073709551615 kB\nCached: 1 kB\n', b'exceeds supported range'),
            (b'MemTotal: 1 kB\nMemFree: 1 kB\nCached: 18446744073709551615 kB\n', b'exceeds supported range'),
            (b'MemTotal: 1 kB\nMemFree: 0 kB\nActive(anon): 18446744073709551615 kB\nInactive(anon): 1 kB\n', b'exceeds supported range'),
            (b'MemTotal: 1 kB\nMemFree: 0 kB\n\xff', b'stream did not contain valid UTF-8'),
        ]
        for data, message in invalid:
            meminfo.write_bytes(data)
            failed = run('--write-dir', str(reports))
            assert failed.returncode == 1 and not failed.stdout and message in failed.stderr
            assert {p.name: (p.read_bytes(), stat.S_IMODE(p.stat().st_mode)) for p in reports.iterdir()} == before
        for options in [('--format', 'invalid'), ('--unknown',), ('--source-label',),
                        ('--source-label', '--json'), ('--json=false',), ('--json', '--format=invalid')]:
            assert run(*options).returncode == 2
        assert run('--help').returncode == 0 and b'--write-dir PATH' in run('-h').stdout
        meminfo.unlink()
        assert run().returncode == 1

        meminfo.write_text(sample)
        unicode = run('--json', label='Tuvumā <&> \u2028 \U0001f642')
        assert unicode.stdout.isascii() and b'\\u0101' in unicode.stdout and b'\\ud83d\\ude42' in unicode.stdout
        assert b'<&>' in unicode.stdout and json.loads(unicode.stdout)['source'] == 'Tuvumā <&> \u2028 \U0001f642'
        meminfo.write_text('MemTotal: 18446744073709551615 kB\nMemFree: 0 kB\n')
        huge = run('--format', 'prometheus')
        assert b'arbuzas_memory_total_bytes 18889465931478580853760\n' in huge.stdout
        meminfo.write_text('MemTotal: 1 kB\nMemFree: 3 kB\nMemAvailable: 4 kB\nBuffers: 2 kB\nSwapTotal: 1 kB\nSwapFree: 3 kB\n')
        clamped = json.loads(run('--json').stdout)
        assert clamped['real_pressure_kb'] == clamped['provider_like_kb'] == clamped['swap_used_kb'] == 0
        meminfo.write_text('MemTotal: 1 kB\nMemFree: 0 kB\nMemAvailable: 18446744073709551615 kB\n')
        assert run('--json').returncode == 0
        meminfo.write_text('MemTotal: 1 kB\nMemFree: 0 kB\nMemAvailable: 0 kB\nCached: 18446744073709551615 kB\n')
        assert run('--json').returncode == 0
        meminfo.write_text('MemTotal: 18446744073709551615 kB\nMemFree: 18446744073709551614 kB\nMemAvailable: 18446744073709551614 kB\n')
        assert run('--json').returncode == 0
        for total, cached in [(1, 10**13), (1, 10**14), (1, 10**15), (1, 10**18),
                              (10**7, 0), (10**8, 0), (10**9, 0)]:
            meminfo.write_text(f'MemTotal: {total} kB\nMemFree: 0 kB\nMemAvailable: {total-1} kB\nCached: {cached} kB\n')
            assert run('--json').returncode == 0

        # Ratios around decimal/exponent boundaries protect cross-language output.
        if oracle:
            generator = random.Random(264)
            totals = [1, 3, 7, 1024, 2**53 + 1, 2**64 - 1]
            for total in totals:
                for _ in range(5):
                    free = generator.randrange(total + 1)
                    meminfo.write_text(f'MemTotal: {total} kB\nMemFree: {free} kB\nMemAvailable: {free} kB\n')
                    for format in ['json', 'text', 'prometheus']:
                        assert run('--format', format).returncode == 0

        # A blocked first replacement preserves the other snapshots and leaves no temp file.
        meminfo.write_text(sample)
        blocked = root / 'blocked'
        blocked.mkdir()
        (blocked / 'latest.json').mkdir()
        (blocked / 'latest.txt').write_bytes(b'previous text\n')
        (blocked / 'latest.prom').write_bytes(b'previous metrics\n')
        failed = run('--write-dir', str(blocked))
        assert failed.returncode == 1 and not failed.stdout
        assert (blocked / 'latest.txt').read_bytes() == b'previous text\n'
        assert (blocked / 'latest.prom').read_bytes() == b'previous metrics\n'
        assert {p.name for p in blocked.iterdir()} == {'latest.json', 'latest.txt', 'latest.prom'}

        read_fd, write_fd = os.pipe()
        os.close(read_fd)
        try:
            command = ['--meminfo', str(meminfo), '--source-label', 'example.invalid sample']
            failed = subprocess.run([program, *command], stdout=write_fd, stderr=subprocess.PIPE, timeout=10)
            assert failed.returncode == 1 and b'Broken pipe' in failed.stderr
            if oracle:
                old = subprocess.run([oracle, *command], stdout=write_fd, stderr=subprocess.PIPE, timeout=10)
                assert (failed.returncode, failed.stderr) == (old.returncode, old.stderr)
        finally:
            os.close(write_fd)
    print(f'PASS: {checks} real CLI cases; formats, fallback, overflow, ASCII, atomic snapshots and failed-run preservation')


if __name__ == '__main__':
    main()
