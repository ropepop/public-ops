#!/usr/bin/env python3
"""Bounded owner-only Multimusic test trace; never loads or prints a credential."""
import argparse
import datetime
import os
from pathlib import Path
import re
import stat
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--config-path', type=Path, required=True,
                        help='Verified private temporary operator CLI config from the runbook')
    parser.add_argument('--build', required=True)
    parser.add_argument('--run', help='Optional 24-character lowercase hexadecimal launch ID')
    parser.add_argument('--minutes', type=int, default=60, help='Look back 1-7200 minutes; default 60')
    parser.add_argument('--limit', type=int, default=500, help='Return at most 1-1000 rows; default 500')
    parser.add_argument('--server', default='https://maincloud.spacetimedb.com')
    parser.add_argument('--database', default='operational-logging-prod')
    args = parser.parse_args()
    if not re.fullmatch(r'[A-Za-z0-9._-]{1,80}', args.build):
        parser.error('build must contain 1-80 letters, digits, dots, underscores or hyphens')
    if args.run and not re.fullmatch(r'[0-9a-f]{24}', args.run):
        parser.error('run must contain exactly 24 lowercase hexadecimal characters')
    if not 1 <= args.minutes <= 7200 or not 1 <= args.limit <= 1000:
        parser.error('minutes or row limit is out of range')
    path = args.config_path
    try:
        info = path.stat()
        if path.is_symlink() or not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o600:
            raise ValueError()
    except (OSError, ValueError):
        parser.error('operator config must be an owned private 0600 regular file')
    now = datetime.datetime.now(datetime.timezone.utc)
    since = (now - datetime.timedelta(minutes=args.minutes)).isoformat(timespec='microseconds')
    until = now.isoformat(timespec='microseconds')
    predicates = [f"buildId = '{args.build}'", f"recordedAt >= '{since}'", f"expiresAt > '{until}'"]
    if args.run:
        predicates.append(f"runId = '{args.run}'")
    query = ('SELECT buildId, runId, sequence, elapsedMillis, event, fieldsJson, recordedAt '
             'FROM multimusic_test_event WHERE ' + ' AND '.join(predicates) + f' LIMIT {args.limit}')
    environment = {key: value for key, value in os.environ.items()
                   if not key.startswith('OPS_') and key != 'ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN'}
    try:
        result = subprocess.run(['spacetime', '--config-path', str(path), 'sql', '--server', args.server,
                                 '--no-config', '--yes', args.database, query],
                                capture_output=True, text=True, env=environment, timeout=20)
        if result.returncode:
            raise RuntimeError()
    except (OSError, RuntimeError, subprocess.TimeoutExpired):
        print('Multimusic trace query failed; check operator access and the exact build.', file=sys.stderr)
        return 1
    print(result.stdout, end='')
    return 0


if __name__ == '__main__':
    sys.exit(main())
