#!/usr/bin/env python3
"""Pull before work; save exact task files and push to the shared branch afterward."""
import argparse
import fcntl
import os
from pathlib import Path
import re
import subprocess
import sys


def git(*args, check=True):
    env = {key: value for key, value in os.environ.items()
           if not key.startswith('OPS_') and key != 'ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN'}
    result = subprocess.run(['git', '--literal-pathspecs', *args], capture_output=True, text=True, env=env)
    if check and result.returncode:
        raise RuntimeError(f'Git {args[0]} failed; work retained. Inspect authentication, network or hooks locally without exposing credentials.')
    return result.stdout.rstrip('\n') if check else result


def verify_origin(repository):
    origin = git('remote', 'get-url', '--all', 'origin').splitlines()
    expected = {f'https://github.com/{repository}', f'user@example.invalid:{repository}',
                f'ssh://user@example.invalid/{repository}'}
    if Path(repository).is_absolute():
        expected = {repository}

    def matches(url):
        # Providers may inject authentication via insteadOf; retain it for Git, never log it.
        if not Path(repository).is_absolute():
            url = re.sub(r'^https://[^/@?#\\\s]+@github\.com/', 'https://github.com/', url)
        return url.removesuffix('.git') in {value.removesuffix('.git') for value in expected}

    if len(origin) != 1 or not matches(origin[0]):
        raise RuntimeError('Origin differs from the expected canonical repository.')
    push = git('remote', 'get-url', '--push', '--all', 'origin').splitlines()
    if len(push) != 1 or not matches(push[0]):
        raise RuntimeError('Separate or multiple push destinations need explicit review.')


def exact_paths(names):
    paths = []
    for name in names:
        path = Path(name)
        if path.is_absolute() or '..' in path.parts or (path.is_dir() and not path.is_symlink()) or not path.parts:
            raise RuntimeError('Use exact repository-relative files or tracked deletions, never directories.')
        name = str(path)
        tracked = name in git('ls-files', '-z', '--', name).split('\0')
        if not tracked and not (path.is_file() or path.is_symlink()):
            if name not in git('ls-tree', '-r', '--full-tree', '--name-only', '-z', 'HEAD', '--', name).split('\0'):
                raise RuntimeError('An intended file is missing or is not a tracked deletion.')
        if name not in paths:
            paths.append(name)
    return paths


def task_changed(paths):
    return any(git('status', '--porcelain', '--untracked-files=all', '--', path) for path in paths)


def ancestor(older, newer):
    result = git('merge-base', '--is-ancestor', older, newer, check=False)
    if result.returncode not in (0, 1):
        raise RuntimeError('Could not verify saved source history; work retained.')
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, epilog="Example: sync.py finish --message 'WIP: task; remaining checks' -- exact/file.py")
    parser.add_argument('action', choices=['start', 'finish', 'status'])
    parser.add_argument('--repository', default='exampleowner/ops', help='Expected GitHub owner/repository, or absolute local bare path')
    parser.add_argument('--branch', default='main', help='Canonical shared destination, independent of the checkout branch')
    parser.add_argument('--message', help='Commit message; describe remaining work for unfinished tasks')
    parser.add_argument('paths', nargs='*', help='Exact intended files relative to repository root; use -- before paths')
    args = parser.parse_intermixed_args()
    os.chdir(Path(git('rev-parse', '--show-toplevel')).resolve())
    verify_origin(args.repository)
    git('check-ref-format', f'refs/heads/{args.branch}')
    if args.paths and args.action != 'finish':
        raise RuntimeError('File arguments are only accepted by finish.')
    if args.paths and not args.message:
        raise RuntimeError('--message is required when saving intended files.')
    # ponytail: one writer per checkout command; use separate worktrees if concurrent editing is needed.
    with Path(git('rev-parse', '--git-path', 'agent-sync-command.lock')).open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if git('ls-files', '--unmerged') or any(Path(git('rev-parse', '--git-path', state)).exists() for state in
                ('MERGE_HEAD', 'CHERRY_PICK_HEAD', 'REVERT_HEAD', 'rebase-merge', 'rebase-apply', 'sequencer')):
            raise RuntimeError('A merge, rebase or other Git operation is unfinished; resolve it first. Work retained.')
        ref = f'refs/remotes/origin/{args.branch}'
        git('fetch', '--no-tags', 'origin', f'+refs/heads/{args.branch}:{ref}')
        remote = git('rev-parse', ref)
        head = git('rev-parse', 'HEAD')
        ahead, behind = map(int, git('rev-list', '--left-right', '--count', f'HEAD...{remote}').split())
        if args.action == 'status':
            dirty = bool(git('status', '--porcelain'))
            print(f'Shared {args.branch}: local ahead {ahead}, incoming {behind}, uncommitted work {"present" if dirty else "absent"}.')
            return
        if ahead and behind:
            raise RuntimeError('Histories diverged; work retained. Reconcile explicitly before retrying.')
        if args.action == 'start':
            if behind:
                git('merge', '--ff-only', '--no-edit', remote)
            print(f'Source start verified for shared {args.branch} at {git("rev-parse", "HEAD")}: local ahead {ahead}; incoming {behind}' + (' applied.' if behind else '.'))
            return
        paths = exact_paths(args.paths)
        if behind and task_changed(paths):
            raise RuntimeError('Shared source advanced; work retained. Run start and reconcile before saving new changes.')
        if not behind and paths:
            if git('rev-parse', 'HEAD') != head:
                raise RuntimeError('Local HEAD changed concurrently; work retained. Inspect before retrying.')
            indexed = set(git('ls-files', '-z').split('\0'))
            update_paths = [path for path in paths if path in indexed]
            new_paths = [path for path in paths if path not in indexed and (Path(path).is_file() or Path(path).is_symlink())]
            if update_paths:
                git('add', '--update', '--', *update_paths)
            if new_paths:
                git('add', '--', *new_paths)
            if git('diff', '--cached', '--name-only', '-z', '--', *paths):
                # Native --only retains unrelated staged files and runs normal commit hooks.
                git('commit', '--only', '-m', args.message, '--', *paths)
                changed = set(git('diff-tree', '--no-commit-id', '--no-renames', '--name-only', '-z', '-r', 'HEAD').split('\0')) - {''}
                if not changed <= set(paths):
                    raise RuntimeError('A hook added files outside the task to the saved commit; review before submission. Work retained.')
        submitted = git('rev-parse', 'HEAD')
        if not ancestor(submitted, remote):
            git('push', 'origin', f'{submitted}:refs/heads/{args.branch}')
            git('fetch', '--no-tags', 'origin', f'+refs/heads/{args.branch}:{ref}')
            remote = git('rev-parse', ref)
        if not ancestor(submitted, remote):
            raise RuntimeError('Remote does not contain the saved version; work retained. Do not report synchronized.')
        newer = ' Shared source has newer work; run start before further editing.' if submitted != remote else ''
        print(f'Source {submitted} is saved on shared {args.branch} and remote verified.{newer}')


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, OSError, ValueError) as exc:
        print(f'Sync stopped: {exc}', file=sys.stderr)
        sys.exit(1)
