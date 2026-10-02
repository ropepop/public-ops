#!/usr/bin/env python3
"""Task-scoped, private-origin Git handoff. Never stages credential paths."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import re
import subprocess
import sys


def run(*args):
    result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        raise RuntimeError(f'{args[0]} {args[1]} failed; work retained. Check network/auth/hooks locally without exposing credentials.')
    return result.stdout.decode().strip()


def git(*args):
    return run('git', *args)


def private_origin(repository):
    info = json.loads(run('gh', 'repo', 'view', repository, '--json', 'nameWithOwner,isPrivate,url'))
    if not info['isPrivate'] or info['nameWithOwner'].lower() != repository.lower():
        raise RuntimeError('Expected private repository could not be verified.')
    origin = git('remote', 'get-url', 'origin')
    # Exact GitHub identity; local URLs are accepted only when gh itself returns that URL.
    urls = {info['url'].removesuffix('.git'), f'https://github.com/{repository}',
            f'user@example.invalid:{repository}', f'ssh://user@example.invalid/{repository}'}
    if origin.removesuffix('.git') not in urls:
        raise RuntimeError('Origin does not match the verified private repository.')
    push = git('remote', 'get-url', '--push', '--all', 'origin').splitlines()
    if push != [origin]:
        raise RuntimeError('Separate or multiple push URLs are not supported.')


def safe_paths(paths):
    for path in paths:
        parts = Path(path).parts
        if (not parts or Path(path).is_absolute() or '..' in parts or
            any(p.lower() in {'host-mirror', 'secrets', 'access', 'state', 'evidence', '.ssh', '.android'} for p in parts) or
            re.search(r'(?i)(^|/)(\.env[^/]*|[^/]*\.(env|pem|key|p12|jks|keystore)|local\.properties)$|production|credential|adbkey', path)):
            raise RuntimeError('Credential/configuration/state path blocked; user-managed handoff required. No paths or values logged.')


def safe_diff(diff):
    # Redacted check only: never print matching lines or values.
    for line in diff.splitlines():
        if not line.startswith('+') or line.startswith('+++'):
            continue
        if re.search(r'-----' + r'BEGIN .*PRIVATE KEY|(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[A-Z0-9]{16})', line):
            raise RuntimeError('Potential credential content blocked; no matching content logged.')
        if re.search(r"(?i)(?:password|secret|token|api[_-]?key)\s*[:=]\s*['\"][A-Za-z0-9_+/=.-]{12,}['\"]", line):
            raise RuntimeError('Potential literal credential assignment blocked; no matching content logged.')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('action', choices=['start', 'finish', 'release'])
    p.add_argument('--repository', required=True, help='Expected owner/private-repository')
    p.add_argument('--task', required=True, help='Stable unique task name; one writer per checkout')
    p.add_argument('--message', help='Commit message for finish')
    p.add_argument('--local-only', action='store_true', help='Commit intended safe files but leave submission pending; never reports synchronized')
    p.add_argument('--base-branch', default='main', help='Remote base for an unpublished task branch')
    p.add_argument('paths', nargs='*', help='Exact intended files for finish; no directories or pathspecs')
    a = p.parse_args()
    root = Path(git('rev-parse', '--show-toplevel')).resolve()
    os.chdir(root)
    common = Path(git('rev-parse', '--git-common-dir')).resolve()
    receipt = common / 'agent-sync-owner.json'
    with (common / 'agent-sync.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        owner = json.loads(receipt.read_text()) if receipt.exists() else None
        if owner and (owner['task'] != a.task or owner['root'] != str(root)):
            raise RuntimeError('Another task owns this repository handoff. Preserve work and coordinate with its owner.')
        if a.action == 'release':
            if owner:
                receipt.unlink()
            print('Ownership released; files, commits and index unchanged. Unsubmitted work must be reported.')
            return
        branch = git('symbolic-ref', '--quiet', '--short', 'HEAD')
        private_origin(a.repository)
        heads = git('ls-remote', '--heads', 'origin', f'refs/heads/{branch}').split()
        remote_branch = branch if heads else a.base_branch
        if remote_branch != branch and branch == a.base_branch:
            raise RuntimeError('Required remote base branch is missing.')
        git('fetch', '--no-tags', 'origin', f'+refs/heads/{remote_branch}:refs/remotes/origin/{remote_branch}')
        remote = git('rev-parse', f'refs/remotes/origin/{remote_branch}')
        ahead, behind = map(int, git('rev-list', '--left-right', '--count', f'HEAD...{remote}').split())
        dirty = bool(git('status', '--porcelain'))
        if ahead and behind:
            raise RuntimeError('Local and remote histories diverged. No merge/reset/push performed; resolve explicitly.')
        if a.action == 'start':
            if behind and dirty:
                raise RuntimeError('Remote is ahead but local work is dirty. Preserve it; reconcile before continuing.')
            if behind:
                git('merge', '--ff-only', remote)
            if owner and (owner['branch'] != branch or owner['remote'] != remote or owner['remote_branch'] != remote_branch):
                raise RuntimeError('Existing task checkpoint differs; inspect and release ownership explicitly.')
            receipt.write_text(json.dumps({'task': a.task, 'root': str(root), 'branch': branch,
                                          'remote': remote, 'remote_branch': remote_branch, 'repository': a.repository}) + '\n')
            print(f'Start verified: local ahead {ahead}, remote ahead {behind}; dirty work preserved. One task owns handoff.')
            return
        if not owner or owner['branch'] != branch or owner['repository'] != a.repository:
            raise RuntimeError('Run start successfully on this branch with this task identity before finish.')
        if owner['remote'] != remote and remote_branch == branch and remote == git('rev-parse', 'HEAD') and not a.paths:
            receipt.unlink()
            print('Previously submitted task HEAD verified; ownership released. Local files untouched.')
            return
        if owner['remote'] != remote or owner['remote_branch'] != remote_branch or behind:
            raise RuntimeError('Remote changed during this task. No commit/push performed; reconcile and restart handoff.')
        if git('diff', '--cached', '--name-only'):
            raise RuntimeError('Index already contains staged work. Preserve it; finish requires an empty index.')
        if a.paths and not a.message:
            raise RuntimeError('--message is required when committing files.')
        safe_paths(a.paths)
        tracked = set(git('ls-files').splitlines())
        for path in a.paths:
            if any(c in path for c in '*?[') or Path(path).is_dir() or (not Path(path).is_file() and path not in tracked):
                raise RuntimeError('Use exact existing files or tracked deletions, not directories/pathspecs.')
        if a.paths:
            safe_diff(git('diff', '--', *a.paths))
            for path in a.paths:
                if path not in tracked:
                    safe_diff('\n'.join('+' + line for line in Path(path).read_text().splitlines()))
            git('add', '--', *a.paths)
            if git('diff', '--cached', '--name-only'):
                git('commit', '-m', a.message)  # Normal hooks; a failure retains index/work for review.
        if a.local_only:
            print('Intended files checkpointed locally; submission pending. Task ownership retained until explicit release.')
            return
        # Hooks may have altered the commit; re-audit the actual outbound history.
        if remote_branch != branch:
            # A new branch can cause historical objects to be transmitted; audit all reachable paths/content.
            safe_paths([x for x in git('log', '--format=', '--name-only', 'HEAD').splitlines() if x])
            safe_diff(git('log', '-p', '--format=', 'HEAD'))
        safe_paths([x for x in git('log', '--format=', '--name-only', f'{remote}..HEAD').splitlines() if x])
        safe_diff(git('log', '-p', '--format=', f'{remote}..HEAD'))
        git('push', 'origin', f'HEAD:refs/heads/{branch}')  # Normal push rejects a racing non-fast-forward.
        confirmed = git('ls-remote', 'origin', f'refs/heads/{branch}').split()[0]
        if confirmed != git('rev-parse', 'HEAD'):
            raise RuntimeError('Remote head differs after push; report incomplete synchronization.')
        receipt.unlink()
        print('Task commits submitted and remote HEAD verified. Unrelated local files remain untouched.')


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, OSError, ValueError, KeyError) as exc:
        print(f'Sync stopped: {exc}', file=sys.stderr)
        sys.exit(1)
