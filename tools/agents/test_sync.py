#!/usr/bin/env python3
"""Real Git handover checks; all repositories and files are temporary and synthetic."""
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile

SCRIPT = Path(__file__).with_name('sync.py').resolve()


def command(root, *args, env=None):
    return subprocess.run(args, cwd=root, capture_output=True, text=True, env=env)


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
    (work / '.gitignore').write_text('ignored/\n')
    git(work, 'add', 'base.txt', 'unrelated.txt', '.gitignore')
    git(work, 'commit', '-m', 'base')
    git(work, 'push', '-u', 'origin', 'main')
    return root, work, remote


def sync(work, remote, action, *extra, success=True, env=None):
    result = command(work, sys.executable, str(SCRIPT), action, '--repository', str(remote), *extra, env=env)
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
        # A real Git hook witnesses which inputs reach the commit.
        hook = work / '.git/hooks/pre-commit'
        hook.write_text('#!/bin/sh\nset -eu\n'
                        'test -z "${OPS_FIXTURE_SECRET+x}${ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN+x}"\n'
                        'test "$HANDOVER_FIXTURE" = visible\n')
        hook.chmod(0o755)
        fixture_env = os.environ | {'OPS_FIXTURE_SECRET': 'synthetic', 'HANDOVER_FIXTURE': 'visible',
                                    'ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN': 'synthetic'}
        sync(work, remote, 'finish', '--message', 'scoped task', '--',
             'task with spaces.txt', 'literal[*.txt]', env=fixture_env)
        hook.unlink()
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

        root, work, remote = fixture(parent, 'incoming')
        (work / 'unrelated.txt').write_text('staged retained\n')
        git(work, 'add', 'unrelated.txt')
        staged = git(work, 'diff', '--cached', '--binary')
        _, expected = advance(root, remote)
        received = sync(work, remote, 'start')
        assert expected in received.stdout, 'Startup must identify the exact received source version.'
        sync(work, remote, 'start')
        assert git(work, 'rev-parse', 'HEAD') == expected
        assert git(work, 'diff', '--cached', '--binary') == staged

        root, work, remote = fixture(parent, 'overlap')
        (work / 'base.txt').write_text('local retained\n')
        before = git(work, 'rev-parse', 'HEAD')
        advance(root, remote, 'base.txt')
        sync(work, remote, 'start', success=False)
        assert git(work, 'rev-parse', 'HEAD') == before
        assert (work / 'base.txt').read_text() == 'local retained\n'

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

        root, work, remote = fixture(parent, 'validation')
        (work / 'directory').mkdir()
        (work / 'directory/file.txt').write_text('retain\n')
        (work / 'ignored').mkdir()
        (work / 'ignored/private.txt').write_text('synthetic ignored private data\n')
        before = git(work, 'rev-parse', 'HEAD')
        for path in ['directory', '..', 'missing.txt', 'ignored/private.txt']:
            sync(work, remote, 'finish', '--message', 'invalid', '--', path, success=False)
        assert git(work, 'rev-parse', 'HEAD') == before
        assert not git(work, 'ls-files', 'ignored/private.txt')
        assert (work / 'ignored/private.txt').read_text() == 'synthetic ignored private data\n'
        git(work, 'config', 'remote.origin.pushurl', str(root / 'wrong.git'))
        sync(work, remote, 'start', success=False)
        git(work, 'config', '--unset', 'remote.origin.pushurl')
        sync(work, remote, 'status')

    print('PASS: scoped Git handover, conflict refusal, credential isolation and recovery after a lost acknowledgement')


if __name__ == '__main__':
    main()
