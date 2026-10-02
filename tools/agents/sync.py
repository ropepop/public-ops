#!/usr/bin/env python3
"""Git source handoff only; mirror/deployment/device owners remain separate."""
import argparse
import fcntl
import os
from pathlib import Path
import re
import subprocess
import sys


def git(*args):
    result = subprocess.run(['git', *args], capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(f'Git {args[0]} failed; work retained. Inspect auth/network/hooks locally without exposing credentials.')
    return result.stdout.strip()


def verify_origin(repository):
    origin = git('remote', 'get-url', 'origin')
    expected = {f'https://github.com/{repository}', f'user@example.invalid:{repository}',
                f'ssh://user@example.invalid/{repository}'}
    # Local bare remotes also support offline source handoffs and real Git tests.
    if Path(repository).is_absolute():
        expected = {repository}
    if origin.removesuffix('.git') not in {url.removesuffix('.git') for url in expected}:
        raise RuntimeError('Origin differs from the expected canonical repository.')
    if git('remote', 'get-url', '--push', '--all', 'origin').splitlines() != [origin]:
        raise RuntimeError('Separate/multiple push destinations need explicit review.')


def assistant_paths(paths):
    """Assistant submission boundary, not repository tracking/storage policy."""
    for name in paths:
        parts = Path(name).parts
        example = name.endswith(('.example', '.example.env'))
        if (any(part in {'host-mirror', 'secrets', 'access', '.ssh', '.android'} for part in parts)
            or (not example and re.search(r'(^|/)(\.env($|\.)|local\.properties$)|\.(env|pem|key|p12|jks|keystore)$|(^|/)adbkey', name))):
            raise RuntimeError('User submission required: credential-bearing or private configuration paths. Plaintext layout and tracking stay unchanged.')


def assistant_diff(diff):
    for line in diff.splitlines():
        if not line.startswith('+') or line.startswith('+++'):
            continue
        if re.search(r'-----' + r'BEGIN .*PRIVATE KEY|(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[A-Z0-9]{16})', line) or re.search(r"(?i)(?:password|secret|token|api[_-]?key)\s*[:=]\s*['\"][A-Za-z0-9_+/=.-]{12,}['\"]", line):
            raise RuntimeError('User submission required: possible literal credential. No matching values logged.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['start', 'finish'])
    parser.add_argument('--repository', required=True, help='Expected canonical owner/repository (or local bare path)')
    parser.add_argument('--message', help='Commit message for intended files')
    parser.add_argument('--user-submit', '--local-only', action='store_true', help='Checkpoint nonsecret files locally; user performs submission')
    parser.add_argument('paths', nargs='*', help='Exact intended files, relative to repository root')
    args = parser.parse_args()
    root = Path(git('rev-parse', '--show-toplevel')).resolve()
    os.chdir(root)
    verify_origin(args.repository)
    branch = git('symbolic-ref', '--quiet', '--short', 'HEAD')
    # Short per-checkout command lock, never a task lease or all-worktree owner.
    with Path(git('rev-parse', '--git-path', 'agent-sync-command.lock')).open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        git('fetch', '--no-tags', 'origin', f'+refs/heads/{branch}:refs/remotes/origin/{branch}')
        remote = git('rev-parse', f'refs/remotes/origin/{branch}')
        head = git('rev-parse', 'HEAD')
        ahead, behind = map(int, git('rev-list', '--left-right', '--count', f'HEAD...{remote}').split())
        if ahead and behind:
            raise RuntimeError('Histories diverged; preserve work and reconcile explicitly.')
        if args.action == 'start':
            if behind and git('status', '--porcelain'):
                raise RuntimeError('Remote is ahead and checkout is dirty; no update performed.')
            if behind:
                git('merge', '--ff-only', remote)
            print(f'Source start verified on {branch}: local ahead {ahead}; incoming {behind}' + (' applied.' if behind else '.'))
            return
        if behind:
            raise RuntimeError('Remote advanced; preserve work, reconcile and run start before finish.')
        if git('diff', '--cached', '--name-only'):
            raise RuntimeError('Existing staged work retained; review the index before finish.')
        if args.paths and not args.message:
            raise RuntimeError('--message is required for intended files.')
        for name in args.paths:
            if Path(name).is_absolute() or '..' in Path(name).parts or name.startswith(':') or any(c in name for c in '*?[') or Path(name).is_dir():
                raise RuntimeError('Use exact repository-relative files or tracked deletions.')
            if not Path(name).is_file() and not git('ls-files', '--', name):
                raise RuntimeError('Intended file is missing or untracked deletion.')
        assistant_paths(args.paths)
        if args.paths:
            assistant_diff(git('diff', '--', *args.paths))
            for name in args.paths:
                if not git('ls-files', '--', name):
                    assistant_diff('\n'.join('+' + line for line in Path(name).read_text().splitlines()))
            if git('rev-parse', 'HEAD') != head:
                raise RuntimeError('Local HEAD changed concurrently; inspect before retrying.')
            git('add', '--', *args.paths)
            if git('diff', '--cached', '--name-only'):
                git('commit', '-m', args.message)  # Normal hooks; failures retain the index.
                changed = set(git('diff-tree', '--no-commit-id', '--name-only', '-r', 'HEAD').splitlines())
                if not changed <= set(args.paths):
                    raise RuntimeError('Commit contains additional hook/concurrent paths; review before submission.')
        if args.user_submit:
            print('Local source checkpoint ready; user submission required. No push, mirror sync or deployment performed.')
            return
        # Names first: do not inspect credential-bearing mirror blob contents.
        submitted = git('rev-parse', 'HEAD')
        revision = f'{remote}..{submitted}'
        assistant_paths(git('log', '--format=', '--name-only', '--diff-merges=first-parent', revision).splitlines())
        assistant_diff(git('log', '-p', '--format=', '--diff-merges=first-parent', revision))
        if git('rev-parse', 'HEAD') != submitted:
            raise RuntimeError('Local HEAD changed during outgoing review; preserve and inspect before submission.')
        git('push', 'origin', f'{submitted}:refs/heads/{branch}')  # Ordinary non-forced push.
        if git('ls-remote', 'origin', f'refs/heads/{branch}').split()[0] != submitted:
            raise RuntimeError('Remote verification differs; do not report synchronized.')
        print(f'Source submitted and remote verified on {branch}. Runtime/mirror/device state unchanged.')


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, OSError, ValueError, IndexError) as exc:
        print(f'Sync stopped: {exc}', file=sys.stderr)
        sys.exit(1)
