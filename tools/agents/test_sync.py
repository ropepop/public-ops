#!/usr/bin/env python3
"""Real Git boundary checks with fake data and local remotes; no network/hardware."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

SCRIPT = Path(__file__).with_name('sync.py').resolve()


def cmd(root, *args, ok=True, env=None):
    r = subprocess.run(args, cwd=root, env=env, capture_output=True, text=True)
    if ok:
        assert r.returncode == 0, (args, r.stderr)
    return r


def git(root, *args):
    return cmd(root, 'git', *args).stdout.strip()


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
    bin_dir = root / 'bin'
    bin_dir.mkdir()
    gh = bin_dir / 'gh'
    gh.write_text('#!/usr/bin/env python3\nimport os,json,sys\n'
                  'if os.getenv("FAKE_AUTH_FAIL"): sys.exit(1)\n'
                  'print(json.dumps({"nameWithOwner":"fake/private", "isPrivate":not bool(os.getenv("FAKE_PUBLIC")), "url":os.environ["FAKE_REMOTE"]}))\n')
    gh.chmod(0o755)
    env = dict(os.environ, PATH=str(bin_dir) + os.pathsep + os.environ['PATH'], FAKE_REMOTE=str(remote))
    return root, work, remote, env


def sync(work, env, action, *extra, task='one', success=True):
    r = cmd(work, sys.executable, str(SCRIPT), action, '--repository', 'fake/private', '--task', task, *extra, env=env, ok=False)
    assert (r.returncode == 0) == success, (action, extra, r.stdout, r.stderr)
    return r


def remote_change(root, remote):
    other = root / 'other'
    git(root, 'clone', '-b', 'main', str(remote), str(other))
    git(other, 'config', 'user.name', 'Other')
    git(other, 'config', 'user.email', 'user@example.invalid')
    (other / 'remote.txt').write_text('remote work\n')
    git(other, 'add', 'remote.txt')
    git(other, 'commit', '-m', 'remote change')
    git(other, 'push', 'origin', 'main')
    return git(other, 'rev-parse', 'HEAD')


def main():
    with tempfile.TemporaryDirectory(prefix='agent-sync-test-') as tmp:
        parent = Path(tmp)
        root, work, remote, env = fixture(parent, 'finish')
        (work / 'unrelated.txt').write_text('keep local\n')
        sync(work, env, 'start')
        sync(work, env, 'start', task='two', success=False)
        (work / 'intended.txt').write_text('intended\n')
        sync(work, env, 'finish', '--message', 'intended', '--', 'intended.txt')
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main').split()[0] == git(work, 'rev-parse', 'HEAD')
        assert git(work, 'status', '--porcelain') == '?? unrelated.txt'
        assert not (work / '.git/agent-sync-owner.json').exists()

        root, work, remote, env = fixture(parent, 'new-branch')
        git(work, 'checkout', '-b', 'task/synthetic')
        sync(work, env, 'start')
        (work / 'task.txt').write_text('task branch work\n')
        sync(work, env, 'finish', '--message', 'task branch', '--', 'task.txt')
        assert git(work, 'ls-remote', 'origin', 'refs/heads/task/synthetic').split()[0] == git(work, 'rev-parse', 'HEAD')

        root, work, remote, env = fixture(parent, 'checkpoint')
        sync(work, env, 'start')
        original_remote = git(work, 'ls-remote', 'origin', 'refs/heads/main')
        (work / 'task.txt').write_text('local checkpoint\n')
        sync(work, env, 'finish', '--local-only', '--message', 'checkpoint', '--', 'task.txt')
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main') == original_remote
        assert (work / '.git/agent-sync-owner.json').exists()
        assert not git(work, 'status', '--porcelain')
        sync(work, env, 'finish')
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main').split()[0] == git(work, 'rev-parse', 'HEAD')

        root, work, remote, env = fixture(parent, 'ff')
        expected = remote_change(root, remote)
        sync(work, env, 'start')
        assert git(work, 'rev-parse', 'HEAD') == expected
        sync(work, env, 'release')

        root, work, remote, env = fixture(parent, 'dirty')
        old = git(work, 'rev-parse', 'HEAD')
        (work / 'base.txt').write_text('dirty retained\n')
        remote_change(root, remote)
        sync(work, env, 'start', success=False)
        assert git(work, 'rev-parse', 'HEAD') == old
        assert (work / 'base.txt').read_text() == 'dirty retained\n'

        root, work, remote, env = fixture(parent, 'diverged')
        (work / 'local.txt').write_text('local\n')
        git(work, 'add', 'local.txt'); git(work, 'commit', '-m', 'local')
        old = git(work, 'rev-parse', 'HEAD')
        remote_change(root, remote)
        sync(work, env, 'start', success=False)
        assert git(work, 'rev-parse', 'HEAD') == old

        root, work, remote, env = fixture(parent, 'race')
        sync(work, env, 'start')
        (work / 'task.txt').write_text('task\n')
        remote_change(root, remote)
        old = git(work, 'rev-parse', 'HEAD')
        sync(work, env, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        assert git(work, 'rev-parse', 'HEAD') == old and not git(work, 'diff', '--cached', '--name-only')

        root, work, remote, env = fixture(parent, 'secrets')
        sync(work, env, 'start')
        (work / 'host-mirror').mkdir(); (work / 'host-mirror/fake.env').write_text('FAKE_ONLY=placeholder\n')
        sync(work, env, 'finish', '--message', 'blocked', '--', 'host-mirror/fake.env', success=False)
        assert not git(work, 'diff', '--cached', '--name-only')
        (work / 'source.py').write_text('to' + 'ken = ' + '"syntheticcredential12345"\n')
        r = sync(work, env, 'finish', '--message', 'blocked', '--', 'source.py', success=False)
        assert 'syntheticcredential12345' not in r.stderr + r.stdout
        git(work, 'add', 'host-mirror/fake.env'); git(work, 'commit', '-m', 'fake protected history')
        before = git(work, 'ls-remote', 'origin', 'refs/heads/main')
        sync(work, env, 'finish', success=False)
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main') == before

        root, work, remote, env = fixture(parent, 'hooks')
        sync(work, env, 'start')
        (work / 'task.txt').write_text('task\n')
        hook = work / '.git/hooks/pre-commit'
        hook.write_text('#!/bin/sh\nexit 1\n'); hook.chmod(0o755)
        old = git(work, 'rev-parse', 'HEAD')
        sync(work, env, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        assert git(work, 'rev-parse', 'HEAD') == old
        assert git(work, 'diff', '--cached', '--name-only') == 'task.txt'
        sync(work, env, 'release')
        assert git(work, 'diff', '--cached', '--name-only') == 'task.txt'

        root, work, remote, env = fixture(parent, 'verification')
        for changed in [dict(env, FAKE_PUBLIC='1'), dict(env, FAKE_AUTH_FAIL='1')]:
            sync(work, changed, 'start', success=False)
            assert not (work / '.git/agent-sync-owner.json').exists()
        git(work, 'config', 'remote.origin.pushurl', '/tmp/other-fake-origin.git')
        sync(work, env, 'start', success=False)
        git(work, 'config', '--unset', 'remote.origin.pushurl')
        remote.rename(root / 'unavailable.git')
        sync(work, env, 'start', success=False)
        assert not (work / '.git/agent-sync-owner.json').exists()
    print('PASS: submission, unrelated/dirty preservation, fast-forward, divergence, ownership/race, credential/history guards, hooks, private/auth/push-url/offline failures')


if __name__ == '__main__':
    main()
