#!/usr/bin/env python3
"""Real Git handover checks; all repositories and files are temporary and synthetic."""
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile

SCRIPT = Path(__file__).with_name('sync.py').resolve()


def command(root, *args):
    return subprocess.run(args, cwd=root, capture_output=True, text=True)


def git(root, *args):
    result = command(root, 'git', *args)
    assert not result.returncode, (args, result.stderr)
    return result.stdout.rstrip('\n')


def fixture(parent, name):
    root = parent / name
    root.mkdir()
    remote, work = root / 'origin.git', root / 'work'
    git(root, 'init', '--bare', str(remote))
    git(root, 'clone', str(remote), str(work))
    (remote / 'hooks').mkdir(exist_ok=True)
    (work / '.git/hooks').mkdir(exist_ok=True)
    git(work, 'checkout', '-b', 'main')
    git(work, 'config', 'user.name', 'Synthetic Test')
    git(work, 'config', 'user.email', 'user@example.invalid')
    (work / 'base.txt').write_text('base\n')
    (work / 'unrelated.txt').write_text('unrelated\n')
    git(work, 'add', 'base.txt', 'unrelated.txt')
    git(work, 'commit', '-m', 'base')
    git(work, 'push', '-u', 'origin', 'main')
    return root, work, remote


def sync(work, remote, action, *extra, success=True):
    result = command(work, sys.executable, str(SCRIPT), action, '--repository', str(remote), *extra)
    assert (result.returncode == 0) == success, (action, result.stdout, result.stderr)
    return result


def advance(root, remote, filename='remote.txt'):
    other = root / 'other'
    git(root, 'clone', '-b', 'main', str(remote), str(other))
    git(other, 'config', 'user.name', 'Other')
    git(other, 'config', 'user.email', 'user@example.invalid')
    (other / filename).write_text('remote work\n')
    git(other, 'add', filename)
    git(other, 'commit', '-m', 'remote change')
    git(other, 'push', 'origin', 'main')
    return other, git(other, 'rev-parse', 'HEAD')


def main():
    # Ignore machine-wide hooks, signing and templates only in helper-owned fixtures.
    with tempfile.TemporaryDirectory(prefix='agent-sync-test-') as tmp:
        parent = Path(tmp)
        global_config = parent / 'gitconfig'
        global_config.write_text('[commit]\n\tgpgsign = false\n[init]\n\ttemplateDir =\n')
        os.environ['GIT_CONFIG_GLOBAL'] = str(global_config)
        os.environ['GIT_CONFIG_NOSYSTEM'] = '1'
        root, work, remote = fixture(parent, 'submission')
        (work / 'unrelated.txt').write_text('staged unrelated\n')
        git(work, 'add', 'unrelated.txt')
        (work / 'unrelated.txt').write_text('unstaged unrelated\n')
        index = git(work, 'diff', '--cached', '--binary')
        (work / 'task with spaces.txt').write_text('unfinished task\n')
        (work / 'literal[*.txt]').write_text('literal filename\n')
        (work / 'loose.txt').write_text('untracked retained\n')
        sync(work, remote, 'start')
        sync(work, remote, 'finish', '--message', 'WIP: task; checks remain', '--', 'task with spaces.txt', 'literal[*.txt]')
        saved = git(work, 'rev-parse', 'HEAD')
        assert git(work, 'ls-remote', 'origin', 'refs/heads/main').split()[0] == saved
        assert git(work, 'show', 'HEAD:task with spaces.txt') == 'unfinished task'
        assert git(work, 'show', 'HEAD:literal[*.txt]') == 'literal filename'
        assert git(work, 'show', 'HEAD:unrelated.txt') == 'unrelated'
        assert git(work, 'diff', '--cached', '--binary') == index

        assert (work / 'unrelated.txt').read_text() == 'unstaged unrelated\n'
        assert (work / 'loose.txt').read_text() == 'untracked retained\n'
        sync(work, remote, 'finish', '--message', 'retry', '--', 'task with spaces.txt')
        assert git(work, 'rev-parse', 'HEAD') == saved
        (work / 'base.txt').unlink()
        sync(work, remote, 'finish', '--message', 'delete intended file', '--', 'base.txt')
        assert not git(work, 'ls-files', 'base.txt')
        assert git(work, 'diff', '--cached', '--binary') == index

        root, work, remote = fixture(parent, 'existing-history')
        (work / 'local.txt').write_text('pre-existing local commit\n')
        git(work, 'add', 'local.txt')
        git(work, 'commit', '-m', 'pre-existing local commit')
        existing = git(work, 'rev-parse', 'HEAD')
        (work / 'private-config.env').write_text('FAKE_ONLY=synthetic\n')
        sync(work, remote, 'start')
        sync(work, remote, 'finish', '--message', 'intended private configuration', '--', 'private-config.env')
        assert git(work, 'merge-base', '--is-ancestor', existing, 'HEAD') == ''
        assert git(remote, 'show', 'refs/heads/main:private-config.env') == 'FAKE_ONLY=synthetic'

        root, work, remote = fixture(parent, 'incoming')
        (work / 'unrelated.txt').write_text('staged retained\n')
        git(work, 'add', 'unrelated.txt')
        staged = git(work, 'diff', '--cached', '--binary')
        _, expected = advance(root, remote)
        sync(work, remote, 'start')
        sync(work, remote, 'start')
        assert git(work, 'rev-parse', 'HEAD') == expected
        assert git(work, 'diff', '--cached', '--binary') == staged

        for scenario in ['overlap', 'diverged', 'finish-advanced']:
            root, work, remote = fixture(parent, scenario)
            (work / 'base.txt').write_text('local retained\n')
            if scenario == 'diverged':
                git(work, 'add', 'base.txt')
                git(work, 'commit', '-m', 'local retained')
            before = git(work, 'rev-parse', 'HEAD')
            advance(root, remote, 'base.txt')
            if scenario == 'finish-advanced':
                sync(work, remote, 'finish', '--message', 'task', '--', 'base.txt', success=False)
            else:
                sync(work, remote, 'start', success=False)
            assert git(work, 'rev-parse', 'HEAD') == before
            assert (work / 'base.txt').read_text() == 'local retained\n'
            assert not git(work, 'ls-files', '--unmerged')

        for checkout in ['cloud-branch', 'detached']:
            root, work, remote = fixture(parent, checkout)
            git(work, 'checkout', '-b', 'cloud/task') if checkout == 'cloud-branch' else git(work, 'checkout', '--detach')
            _, expected = advance(root, remote)
            sync(work, remote, 'start')
            assert git(work, 'rev-parse', 'HEAD') == expected
            (work / 'task.txt').write_text('cloud result\n')
            sync(work, remote, 'finish', '--message', 'cloud task', '--', 'task.txt')
            assert git(work, 'ls-remote', 'origin', 'refs/heads/main').split()[0] == git(work, 'rev-parse', 'HEAD')
            assert not git(work, 'ls-remote', 'origin', 'refs/heads/cloud/task')

        root, work, remote = fixture(parent, 'hooks')
        (work / 'task.txt').write_text('retained task\n')
        (work / 'unrelated.txt').write_text('retained staging\n')
        git(work, 'add', 'unrelated.txt')
        staged = git(work, 'diff', '--cached', '--binary')
        hook = work / '.git/hooks/pre-commit'
        hook.write_text('#!/bin/sh\nexit 1\n')
        hook.chmod(0o755)
        before = git(work, 'rev-parse', 'HEAD')
        sync(work, remote, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        assert git(work, 'rev-parse', 'HEAD') == before
        assert git(work, 'diff', '--cached', '--binary', '--', 'unrelated.txt') == staged
        assert (work / 'task.txt').read_text() == 'retained task\n'
        hook.unlink()
        reject = remote / 'hooks/pre-receive'
        reject.write_text('#!/bin/sh\nexit 1\n')
        reject.chmod(0o755)
        sync(work, remote, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        checkpoint = git(work, 'rev-parse', 'HEAD')
        assert checkpoint != before
        assert git(work, 'show', 'HEAD:task.txt') == 'retained task'
        reject.unlink()
        sync(work, remote, 'finish', '--message', 'retry', '--', 'task.txt')
        assert git(work, 'rev-parse', 'HEAD') == checkpoint

        root, work, remote = fixture(parent, 'interrupted-verification')
        # A successful remote receive followed by a failed local verification fetch.
        hook = remote / 'hooks/post-receive'
        hook.write_text('#!/bin/sh\ntouch ' + shlex.quote(str(remote / 'block-fetch')) + '\n')
        hook.chmod(0o755)
        git(work, 'config', 'remote.origin.uploadpack', f'test ! -f {shlex.quote(str(remote / "block-fetch"))} && git-upload-pack')
        (work / 'task.txt').write_text('received before interruption\n')
        sync(work, remote, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        checkpoint = git(work, 'rev-parse', 'HEAD')
        assert git(remote, 'rev-parse', 'refs/heads/main') == checkpoint
        (remote / 'block-fetch').unlink()
        hook.unlink()
        git(work, 'config', '--unset', 'remote.origin.uploadpack')
        advance(root, remote)
        result = sync(work, remote, 'finish', '--message', 'retry', '--', 'task.txt')
        assert 'newer work' in result.stdout
        assert git(work, 'rev-parse', 'HEAD') == checkpoint
        sync(work, remote, 'start')
        assert git(work, 'rev-parse', 'HEAD') == git(remote, 'rev-parse', 'refs/heads/main')

        root, work, remote = fixture(parent, 'push-race')
        other, expected = advance(root, remote)
        git(remote, 'update-ref', 'refs/heads/main', git(work, 'rev-parse', 'HEAD'))
        hook = work / '.git/hooks/pre-push'
        hook.write_text('#!/bin/sh\ngit -C ' + shlex.quote(str(other)) + ' push origin main >/dev/null 2>&1\n')
        hook.chmod(0o755)
        (work / 'task.txt').write_text('retained racing task\n')
        sync(work, remote, 'finish', '--message', 'task', '--', 'task.txt', success=False)
        assert git(remote, 'rev-parse', 'refs/heads/main') == expected
        assert git(work, 'show', 'HEAD:task.txt') == 'retained racing task'

        root, work, remote = fixture(parent, 'validation')
        (work / 'directory').mkdir()
        (work / 'directory/file.txt').write_text('retain\n')
        for path in ['directory', '..', 'missing.txt']:
            sync(work, remote, 'finish', '--message', 'invalid', '--', path, success=False)
        git(work, 'config', 'remote.origin.pushurl', str(root / 'wrong.git'))
        sync(work, remote, 'start', success=False)
        git(work, 'config', '--unset', 'remote.origin.pushurl')
        sync(work, remote, 'status')
    print('PASS: real Git incoming handovers, scoped WIP/deletion commits, preserved staging/work, cloud/detached checkouts, conflicts, hooks, rejected/racing pushes and interrupted-delivery retry')


if __name__ == '__main__':
    main()
