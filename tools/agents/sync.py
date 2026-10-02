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
import shlex
from urllib.parse import urlsplit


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


SAFE_METADATA = {
    'infra/example.invalid/host-mirror/.host-mirror-manifest.json',
    'infra/example.invalid/host-mirror/etc/example.invalid/current/release.env',
}
RELEASE_KEYS = set("""ARBUZAS_RELEASE_ID ARBUZAS_RELEASE_SOURCE_COMMIT ARBUZAS_RELEASE_SOURCE_DIRTY ARBUZAS_RELEASE_SOURCE_SHA256 ARBUZAS_TZ ARBUZAS_TRAIN_BOT_PORT ARBUZAS_SATIKSME_BOT_PORT ARBUZAS_TICKET_REMOTE_PORT ARBUZAS_QBITTORRENT_WEBUI_PORT ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT ARBUZAS_QBITTORRENT_PEER_PORT ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME ARBUZAS_QBITTORRENT_PUID ARBUZAS_QBITTORRENT_PGID ARBUZAS_JELLYFIN_HOST_PORT ARBUZAS_JELLYFIN_INTERNAL_PORT ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME ARBUZAS_JELLYFIN_PUID ARBUZAS_JELLYFIN_PGID ARBUZAS_TICKET_PHONE_ADB_TARGET ARBUZAS_TICKET_TUNNEL_UID ARBUZAS_TICKET_TUNNEL_GID ARBUZAS_MESHCENTRAL_HOST_PORT ARBUZAS_MESHCENTRAL_HOSTNAME ARBUZAS_MESHCENTRAL_IMAGE ARBUZAS_TRAIN_BOT_HOSTNAME ARBUZAS_SATIKSME_BOT_HOSTNAME ARBUZAS_TICKET_REMOTE_HOSTNAME ARBUZAS_TICKET_REMOTE_AUTH_MODE ARBUZAS_TICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN ARBUZAS_TICKET_REMOTE_CF_ACCESS_AUDIENCE ARBUZAS_TICKET_REMOTE_SPACETIME_AUTH_ISSUER ARBUZAS_TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN OPERATIONAL_LOGGING_HOST OPERATIONAL_LOGGING_DATABASE ARBUZAS_CLOUDFLARED_IMAGE ARBUZAS_TICKET_CLOUDFLARED_IMAGE""".split())


def validate_metadata(path, text):
    """Exact generated metadata schemas; never authorize a runtime secret file."""
    if path.endswith('.json'):
        data = json.loads(text)
        if set(data) != {'files', 'profile', 'updatedEpochSeconds'} or not isinstance(data['files'], dict):
            raise ValueError('Unexpected mirror metadata schema.')
        if not re.fullmatch(r'[A-Za-z0-9_.-]{1,100}', data['profile']) or type(data['updatedEpochSeconds']) is not int:
            raise ValueError('Invalid mirror metadata header.')
        for name, item in data['files'].items():
            if not re.fullmatch(r'[A-Za-z0-9_./-]+', name) or '..' in Path(name).parts:
                raise ValueError('Invalid metadata path.')
            if set(item) != {'mode', 'sha256', 'size'} or type(item['mode']) is not int or type(item['size']) is not int:
                raise ValueError('Unexpected metadata fields.')
            if not 0 <= item['mode'] <= 0o7777 or item['size'] < 0 or not re.fullmatch(r'[0-9a-f]{64}', item['sha256']):
                raise ValueError('Invalid metadata record.')
        return
    seen = set()
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith('#'):
            continue
        key, sep, raw = line.partition('=')
        if not sep or key not in RELEASE_KEYS or key in seen:
            raise ValueError('Unknown/duplicate release variable; user-managed review required.')
        seen.add(key)
        values = shlex.split(raw, comments=True)
        if len(values) > 1:
            raise ValueError('Release values must be scalar metadata.')
        value = values[0] if values else ''
        if key.endswith('_TOKEN'):
            valid = not value
        elif key.endswith('_SOURCE_COMMIT'):
            valid = bool(re.fullmatch(r'[0-9a-f]{40}', value))
        elif key.endswith('_SOURCE_SHA256'):
            valid = bool(re.fullmatch(r'[0-9a-f]{64}', value))
        elif key.endswith('_SOURCE_DIRTY'):
            valid = value in {'clean', 'dirty', 'unknown'}
        elif key.endswith(('_PORT', '_UID', '_GID', '_PUID', '_PGID')):
            valid = value.isdecimal() and 0 <= int(value) <= 65535
        elif key in {'OPERATIONAL_LOGGING_HOST', 'ARBUZAS_TICKET_REMOTE_SPACETIME_AUTH_ISSUER'}:
            url = urlsplit(value)
            valid = not value or (url.scheme in {'https', 'wss'} and bool(url.hostname) and
                                 not url.username and not url.password and not url.query and not url.fragment)
        else:
            valid = not value or bool(re.fullmatch(r'[A-Za-z0-9_./:@+-]{1,200}', value))
        if not valid:
            raise ValueError(f'Credential or unexpected release metadata field blocked: {key}; no values logged.')


def audit_history(remote, all_history=False):
    revision = 'HEAD' if all_history else f'{remote}..HEAD'
    for commit in git('rev-list', revision).splitlines():
        paths = [p for p in git('diff-tree', '--root', '--no-commit-id', '--name-only', '-r', commit).splitlines() if p]
        safe_paths(paths)
        for path in set(paths) & SAFE_METADATA:
            # Validate each transmitted historical blob, not merely the final tree or diff.
            exists = subprocess.run(['git', 'cat-file', '-e', f'{commit}:{path}'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            if not exists.returncode:
                validate_metadata(path, git('show', f'{commit}:{path}'))
    safe_diff(git('log', '-p', '--format=', revision))


def safe_paths(paths):
    for path in paths:
        if path in SAFE_METADATA:
            continue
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
            if path in SAFE_METADATA and Path(path).exists():
                validate_metadata(path, Path(path).read_text())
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
            audit_history(remote, all_history=True)
        audit_history(remote)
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
