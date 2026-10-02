#!/usr/bin/env python3
"""Source-handoff contracts against real local Git remotes and synthetic files."""
import fcntl
import os
from pathlib import Path
import subprocess
import sys
import tempfile

SCRIPT = Path(__file__).with_name('sync.py').resolve()


def command(root, *args):
    return subprocess.run(args, cwd=root, capture_output=True, text=True)


def git(root, *args):
    result = command(root, 'git', *args)
    assert not result.returncode, (args, result.stderr)
    return result.stdout.strip()


def fixture(parent, name):
    root = parent / name
    root.mkdir()
    remote, work = root / 'origin.git', root / 'work'
    git(root, 'init', '--bare', str(remote))
    git(root, 'clone', str(remote), str(work))
    git(work, 'checkout', '-b', 'main')
    git(work, 'config', 'user.name', 'Synthetic Test')
    git(work, 'config', 'user.email', 'user@example.invalid')
    (work / 'base.txt').write_text('base\n')
    git(work, 'add', 'base.txt')
    git(work, 'commit', '-m', 'base')
    git(work, 'push', '-u', 'origin', 'main')
    return root, work, remote


def sync(work, remote, action, *extra, success=True):
    result = command(work, sys.executable, str(SCRIPT), action, '--repository', str(remote), *extra)
    assert (result.returncode == 0) == success, (action, result.stdout, result.stderr)
    return result


def advance(root, remote):
    other = root / 'other'
    git(root, 'clone', '-b', 'main', str(remote), str(other))
    git(other, 'config', 'user.name', 'Other')
    git(other, 'config', 'user.email', 'user@example.invalid')
    (other / 'remote.txt').write_text('remote work\n')
    git(other, 'add', 'remote.txt'); git(other, 'commit', '-m', 'remote change')
    git(other, 'push', 'origin', 'main')
    return git(other, 'rev-parse', 'HEAD')


def main():
    with tempfile.TemporaryDirectory(prefix='agent-sync-test-') as tmp:
        parent = Path(tmp)
        root, work, remote = fixture(parent, 'submission')
        (work / 'unrelated.txt').write_text('retained\n')
        sync(work, remote, 'start'); sync(work, remote, 'start')
        # Legitimate source/examples are not blocked by words such as credentials.
        (work / 'credentials.py').write_text('def load_credentials(): return None\n')
        (work / '.env.example').write_text('API_TOKEN=\n')
        sync(work, remote, 'finish', '--message', 'source', '--', 'credentials.py', '.env.example')
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main').split()[0] == git(work, 'rev-parse', 'HEAD')
        assert git(work, 'status', '--porcelain') == '?? unrelated.txt'
        sync(work, remote, 'finish')  # Idempotent retry; no empty commit.
        (work / 'base.txt').unlink()
        sync(work, remote, 'finish', '--message', 'delete intended file', '--', 'base.txt')
        assert not git(work, 'ls-files', 'base.txt')
        # Existing ignored plaintext is preserved by source start/finish.
        (work / '.git/info/exclude').write_text('host-mirror/\n')
        (work / 'host-mirror').mkdir(); (work / 'host-mirror/fake.env').write_text('FAKE_ONLY=placeholder\n')
        sync(work, remote, 'start'); sync(work, remote, 'finish')
        assert (work / 'host-mirror/fake.env').read_text() == 'FAKE_ONLY=placeholder\n'

        root, work, remote = fixture(parent, 'update')
        expected = advance(root, remote)
        sync(work, remote, 'start'); sync(work, remote, 'start')
        assert git(work, 'rev-parse', 'HEAD') == expected

        for scenario in ['dirty-behind', 'diverged', 'finish-race']:
            root, work, remote = fixture(parent, scenario)
            sync(work, remote, 'start')
            if scenario == 'diverged':
                (work / 'local.txt').write_text('local\n')
                git(work, 'add', 'local.txt'); git(work, 'commit', '-m', 'local')
            else:
                (work / 'base.txt').write_text('dirty retained\n')
            old = git(work, 'rev-parse', 'HEAD')
            advance(root, remote)
            sync(work, remote, 'finish' if scenario == 'finish-race' else 'start', success=False)
            assert git(work, 'rev-parse', 'HEAD') == old
            assert not git(work, 'diff', '--cached', '--name-only')
            if scenario != 'diverged':
                assert (work / 'base.txt').read_text() == 'dirty retained\n'

        root, work, remote = fixture(parent, 'worktrees')
        git(work, 'branch', 'independent'); git(work, 'push', 'origin', 'independent')
        linked = root / 'linked'
        git(work, 'worktree', 'add', str(linked), 'independent')
        lock = (work / '.git/agent-sync-command.lock').open('a')
        fcntl.flock(lock, fcntl.LOCK_EX)
        sync(work, remote, 'start', success=False)
        sync(linked, remote, 'start')  # Different checkout is not leased/blocked.
        lock.close()
        sync(work, remote, 'start')

        root, work, remote = fixture(parent, 'checkpoint')
        before = git(work, 'ls-remote', 'origin', 'refs/heads/main')
        (work / 'task.txt').write_text('nonsecret checkpoint\n')
        sync(work, remote, 'finish', '--user-submit', '--message', 'checkpoint', '--', 'task.txt')
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main') == before
        sync(work, remote, 'finish')

        root, work, remote = fixture(parent, 'boundary')
        (work / 'host-mirror').mkdir(); (work / 'host-mirror/fake.env').write_text('FAKE_ONLY=placeholder\n')
        sync(work, remote, 'finish', '--message', 'blocked', '--', 'host-mirror/fake.env', success=False)
        assert not git(work, 'diff', '--cached', '--name-only')
        (work / 'source.py').write_text('to' + 'ken = ' + '"syntheticcredential12345"\n')
        result = sync(work, remote, 'finish', '--message', 'blocked', '--', 'source.py', success=False)
        assert 'syntheticcredential12345' not in result.stderr + result.stdout
        git(work, 'add', 'host-mirror/fake.env'); git(work, 'commit', '-m', 'user-managed fake mirror')
        (work / 'source.py').write_text('print("safe")\n')
        before = git(work, 'ls-remote', 'origin', 'refs/heads/main')
        sync(work, remote, 'finish', '--user-submit', '--message', 'safe task', '--', 'source.py')
        sync(work, remote, 'finish', success=False)
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main') == before

        root, work, remote = fixture(parent, 'index-hooks')
        (work / 'task.txt').write_text('task\n')
        git(work, 'add', 'task.txt')
        sync(work, remote, 'finish', success=False)
        git(work, 'restore', '--staged', 'task.txt')
        hook = work / '.git/hooks/pre-commit'
        hook.write_text('#!/bin/sh\nexit 1\n'); hook.chmod(0o755)
        old = git(work, 'rev-parse', 'HEAD')
        sync(work, remote, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        assert git(work, 'rev-parse', 'HEAD') == old
        assert git(work, 'diff', '--cached', '--name-only') == 'task.txt'

        root, work, remote = fixture(parent, 'push-race')
        other = root / 'other'
        git(root, 'clone', '-b', 'main', str(remote), str(other))
        git(other, 'config', 'user.name', 'Other')
        git(other, 'config', 'user.email', 'user@example.invalid')
        (other / 'remote.txt').write_text('concurrent remote commit\n')
        git(other, 'add', 'remote.txt'); git(other, 'commit', '-m', 'concurrent')
        hook = work / '.git/hooks/pre-push'
        hook.write_text('#!/bin/sh\ngit -C ' + __import__('shlex').quote(str(other)) + ' push origin main >/dev/null 2>&1\n')
        hook.chmod(0o755)
        (work / 'task.txt').write_text('retained task\n')
        sync(work, remote, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main').split()[0] == git(other, 'rev-parse', 'HEAD')
        assert git(work, 'show', 'HEAD:task.txt') == 'retained task'

        root, work, remote = fixture(parent, 'identity-offline')
        git(work, 'config', 'remote.origin.pushurl', '/tmp/other-synthetic-origin.git')
        sync(work, remote, 'start', success=False)
        git(work, 'config', '--unset', 'remote.origin.pushurl')
        git(work, 'checkout', '-b', 'unpublished')
        sync(work, remote, 'start', success=False)
        git(work, 'checkout', 'main'); git(work, 'checkout', '--detach')
        sync(work, remote, 'start', success=False)
        git(work, 'checkout', 'main')
        remote.rename(root / 'offline.git')
        sync(work, remote, 'start', success=False)
    print('PASS: real Git submission/retry, dirty/divergent/racing state, independent worktrees, hooks/index, ignored plaintext and user-submission boundaries')


if __name__ == '__main__':
    main()
