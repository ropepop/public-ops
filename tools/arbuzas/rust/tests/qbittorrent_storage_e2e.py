"""Real Linux CLI/ext4/loop proof inside private mount namespaces.

The live capped image/mount and installed policies are read-only metadata input.
Only owned synthetic payload, lock, policy and creation paths are writable.
No production media, application configuration or file bytes are copied.
"""
import argparse
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile

BASE = Path('/srv/example.invalid/qbittorrent')
MOUNT = BASE / 'storage'
SIZE = 26843545600
UNIT = 'srv-arbuzas-qbittorrent-storage.mount'
MARKER = '.arbuzas-qbittorrent-volume'
NAMESPACE = r'''
set -euo pipefail
fixture=$1
kind=$2
shift 2
mount --make-rprivate /
mount --bind "$fixture/locks" /run/lock
if [[ -d "$fixture/libexec" ]]; then
  mount --bind "$fixture/libexec" /usr/local/libexec
fi
if [[ $kind == create ]]; then
  umount /srv/example.invalid/qbittorrent/storage
  mount -t tmpfs -o size=32m,mode=0755 tmpfs /srv/example.invalid/qbittorrent
  cp -a "$fixture/creation/." /srv/example.invalid/qbittorrent/
  mount --bind "$fixture/modules" /etc/modules-load.d
  mount --bind "$fixture/systemd" /etc/systemd/system
  export STORAGE_ALLOCATION_LOG="$fixture/allocation.log"
  export PATH="$fixture/bin:$PATH"
  set +e
  "$@"
  outcome=$?
  set -e
  cp -a /srv/example.invalid/qbittorrent/. "$fixture/result/"
  exit "$outcome"
fi
if [[ $kind == wrong-filesystem ]]; then
  umount /srv/example.invalid/qbittorrent/storage
  mount -t tmpfs -o size=1m tmpfs /srv/example.invalid/qbittorrent/storage
  mkdir /srv/example.invalid/qbittorrent/storage/payload
elif [[ $kind != normal && $kind != install-existing ]]; then
  mount --bind /srv/example.invalid/qbittorrent/storage "$fixture/view"
  umount /srv/example.invalid/qbittorrent/storage
  mount --move "$fixture/view" /srv/example.invalid/qbittorrent/storage
  mount -o "remount,bind,$kind" /srv/example.invalid/qbittorrent/storage
fi
mount --bind "$fixture/payload" /srv/example.invalid/qbittorrent/storage/payload
if [[ $kind == install-existing ]]; then
  mount --bind "$fixture/config" /srv/example.invalid/qbittorrent/storage/config
  mount --bind "$fixture/modules" /etc/modules-load.d
  mount --bind "$fixture/systemd" /etc/systemd/system
  export STORAGE_FIXTURE="$fixture"
  export STORAGE_OWNED_CONTAINER
  STORAGE_OWNED_CONTAINER=$(cat "$fixture/owned-id")
  export PATH="$fixture/bin:$PATH"
fi
exec "$@"
'''
INSTALL_ADAPTER = r'''#!/bin/bash
set -eu
if [[ "$*" == '-d -m 0750 /srv/example.invalid/qbittorrent /srv/example.invalid/qbittorrent/storage' ]]; then
  exec /usr/bin/install -d -m 0750 "$STORAGE_FIXTURE/base-shadow" "$STORAGE_FIXTURE/mount-shadow"
fi
exec /usr/bin/install "$@"
'''
DOCKER_ADAPTER = r'''#!/bin/bash
set -eu
printf 'docker %s\n' "$*" >> "$STORAGE_FIXTURE/effects"
if [[ "$*" == 'ps -q --no-trunc' ]]; then
  exec /usr/bin/docker ps -q --no-trunc --filter "id=$STORAGE_OWNED_CONTAINER"
fi
[[ ${!#} == "$STORAGE_OWNED_CONTAINER" ]] || { echo 'fixture refused unowned Docker effect' >&2; exit 1; }
exec /usr/bin/docker "$@"
'''
SYSTEMCTL_ADAPTER = r'''#!/bin/bash
set -eu
printf 'systemctl %s\n' "$*" >> "$STORAGE_FIXTURE/effects"
if [[ "$*" == daemon-reload ]]; then exit 0; fi
if [[ "$*" == "is-enabled --quiet srv-arbuzas-qbittorrent-storage.mount" || "$*" == "is-active --quiet srv-arbuzas-qbittorrent-storage.mount" || "$*" == *"docker-${STORAGE_OWNED_CONTAINER}.scope"* ]]; then
  exec /usr/bin/systemctl "$@"
fi
echo 'fixture refused unowned systemd effect' >&2
exit 1
'''

def tree(root):
    result = []
    for path in [root] + sorted(root.rglob('*')):
        m = path.lstat()
        value = os.readlink(path) if path.is_symlink() else path.read_bytes() if path.is_file() else None
        result.append((str(path.relative_to(root)), stat.S_IFMT(m.st_mode), stat.S_IMODE(m.st_mode), m.st_uid, m.st_gid, value))
    return result

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--native', type=Path, required=True)
    parser.add_argument('--baseline', type=Path, required=True)
    parser.add_argument('--release-dir', type=Path, required=True)
    parser.add_argument('--launcher', type=Path, help='Actual release launcher for executable argument/failure delivery proof')
    parser.add_argument('--cgroup-container', help='Optional already-owned 64 MiB proof container; no production container is accepted')
    args = parser.parse_args()
    assert os.geteuid() == 0, 'Requires actual root on Linux with private mount namespaces'
    baseline = ['bash', str(args.baseline)]
    native = [str(args.native)]
    checks = 0
    protected = [BASE, MOUNT, BASE / 'downloads.ext4', MOUNT / 'payload' / MARKER,
                 MOUNT / 'payload/.incomplete/.ignore', Path('/etc/systemd/system') / UNIT]
    before = [(str(p), p.stat().st_uid, p.stat().st_gid, stat.S_IMODE(p.stat().st_mode), p.stat().st_size) for p in protected]
    with tempfile.TemporaryDirectory(prefix='qbittorrent-storage-cli-', dir='/var/tmp') as temporary:
        root = Path(temporary)
        def fixture(index, mode='healthy', creation=None):
            directory = root / str(index)
            directory.mkdir()
            for item in ['payload/.incomplete', 'locks', 'modules', 'systemd', 'creation', 'result', 'bin', 'view']:
                (directory / item).mkdir(parents=True, exist_ok=True)
            marker = directory / 'payload' / MARKER
            marker.write_text(f'format=arbuzas-qbittorrent-volume-v1\nsize_bytes={SIZE}\n')
            marker.chmod(0o444)
            ignore = directory / 'payload/.incomplete/.ignore'
            ignore.touch(); ignore.chmod(0o640)
            if mode == 'missing-ignore': ignore.unlink()
            if mode == 'wrong-permissions': ignore.chmod(0o777)
            if mode == 'nonempty-ignore': ignore.write_text('do not replace')
            if mode == 'directory-ignore': ignore.unlink(); ignore.mkdir()
            if mode == 'linked-ignore':
                outside = directory / 'outside'; outside.write_text('do not change')
                ignore.unlink(); ignore.symlink_to('../outside')
            if mode == 'linked-incomplete':
                shutil.rmtree(ignore.parent); ignore.parent.symlink_to('../outside')
            if mode == 'bad-marker': marker.write_text('unowned volume\n')
            if mode == 'crlf-format': marker.write_bytes(f'format=arbuzas-qbittorrent-volume-v1\r\nsize_bytes={SIZE}\n'.encode())
            if mode == 'crlf-size': marker.write_bytes(f'format=arbuzas-qbittorrent-volume-v1\nsize_bytes={SIZE}\r\n'.encode())
            if mode == 'invalid-utf8-unrelated': marker.write_bytes(b'\xff unrelated line\n' + f'format=arbuzas-qbittorrent-volume-v1\nsize_bytes={SIZE}\n'.encode())
            if mode == 'linked-marker':
                outside = directory / 'outside'; outside.write_text(marker.read_text())
                marker.unlink(); marker.symlink_to('../outside')
            if creation:
                allocation = directory / 'bin/fallocate'
                allocation.write_text('#!/bin/bash\nset -eu\nprintf "%s\\n" "$@" >> "$STORAGE_ALLOCATION_LOG"\nexec /usr/bin/fallocate "$@"\n')
                allocation.chmod(0o755)
                stage = directory / 'creation/.storage-creation'
                if creation != 'allocation-failure':
                    stage.mkdir()
                    (stage / 'owner').write_text('unowned transaction\n' if creation == 'unowned' else 'arbuzas-qbittorrent-storage-creation-v1\n')
                    (stage / 'state').write_text('incomplete\n')
                for source, destination in [(args.release_dir / '../host-security/modules-load/arbuzas-qbittorrent-loop.conf', directory / 'modules/arbuzas-qbittorrent-loop.conf'),
                     (args.release_dir / '../host-security/systemd' / (UNIT + '.d/10-loop-module-ordering.conf'), directory / 'systemd' / (UNIT + '.d/10-loop-module-ordering.conf'))]:
                    destination.parent.mkdir(parents=True, exist_ok=True); shutil.copyfile(source, destination)
            return directory
        def command(command, action):
            argv = command + [action]
            if command == native: argv += ['--release-dir', str(args.release_dir)]
            if action != 'check': argv += ['--uid', '1001', '--gid', '1001']
            return argv
        def compare(mode='healthy', action='prepare-media', kind='normal', success=True, retry=False, creation=None):
            nonlocal checks
            results = []
            for provider, cmd in enumerate([baseline, native]):
                directory = fixture(f'{checks}-{provider}', mode, creation)
                argv = ['unshare', '--mount', '--propagation', 'private', 'bash', '-c', NAMESPACE, 'storage-fixture', str(directory), kind] + command(cmd, action)
                result = subprocess.run(argv, capture_output=True, timeout=30)
                assert (result.returncode == 0) == success, (checks, provider, result.stderr.decode())
                assert not result.stdout
                reasons = {
                    'nonempty-ignore': 'Jellyfin ignore marker must be empty',
                    'directory-ignore': 'refusing unsafe Jellyfin ignore marker',
                    'linked-ignore': 'refusing unsafe Jellyfin ignore marker',
                    'linked-incomplete': 'refusing unsafe managed directory',
                    'bad-marker': 'mounted filesystem marker format is unknown',
                    'crlf-format': 'mounted filesystem marker format is unknown',
                    'crlf-size': 'mounted filesystem marker has the wrong size',
                    'linked-marker': 'mounted filesystem has no valid',
                }
                if mode in reasons: assert reasons[mode].encode() in result.stderr, result.stderr
                if kind == 'wrong-filesystem': assert b'has filesystem tmpfs, expected ext4' in result.stderr, result.stderr
                if kind not in ['normal', 'create', 'wrong-filesystem']:
                    missing = next(option for option in ['rw', 'nosuid', 'nodev', 'noexec', 'noatime'] if option not in kind.split(','))
                    assert ('required mount option: ' + missing).encode() in result.stderr, result.stderr
                if creation:
                    log = directory / 'allocation.log'
                    if creation == 'unowned': assert not log.exists(), 'Unowned transaction reached allocation'
                    else:
                        assert log.exists(), (provider, 'Expected allocation was not reached', result.stderr)
                        assert log.read_text().splitlines() == ['-l', str(SIZE), '/srv/example.invalid/qbittorrent/.storage-creation/downloads.ext4'], 'Expected actual capped allocation was not reached'
                        assert not (directory / 'result/.storage-creation').exists(), 'Owned failed transaction survived cleanup'
                if retry:
                    assert subprocess.run(argv, capture_output=True, timeout=30).returncode == 0
                    check = argv[:-len(command(cmd, action))] + command(cmd, 'check')
                    assert subprocess.run(check, capture_output=True, timeout=30).returncode == 0
                results.append((tree(directory / ('result' if creation else 'payload')), result.returncode == 0))
            assert results[0] == results[1], (checks, mode, action, results)
            checks += 1
        compare(action='check')
        for mode in ['healthy', 'missing-ignore', 'wrong-permissions']:
            compare(mode, retry=True)
        for mode in ['nonempty-ignore', 'directory-ignore', 'linked-ignore', 'linked-incomplete', 'bad-marker', 'linked-marker', 'crlf-format', 'crlf-size']:
            compare(mode, success=False)
        compare('invalid-utf8-unrelated', action='check')
        for kind in ['ro,nosuid,nodev,noexec,noatime', 'rw,suid,nodev,noexec,noatime',
                     'rw,nosuid,dev,noexec,noatime', 'rw,nosuid,nodev,exec,noatime',
                     'rw,nosuid,nodev,noexec,relatime', 'wrong-filesystem']:
            compare(action='check', kind=kind, success=False)
        for state in ['allocation-failure', 'unowned', 'owned-incomplete']:
            compare(action='install', kind='create', success=False, creation=state)
        # Execute the old image validator independently at the new creator's
        # public verify-image boundary, using real ext4 files and metadata.
        probe = root / 'old-image-probe.sh'
        source = args.baseline.read_text().rsplit('main "$@"', 1)[0]
        probe.write_text(source + '\nverify_image_path "$1"\n')
        short = root / 'short.ext4'
        subprocess.run(['fallocate', '-l', '32M', str(short)], check=True)
        subprocess.run(['mkfs.ext4', '-q', '-F', '-m', '0', '-L', 'ARBUZAS_QBT', str(short)], check=True)
        sparse = root / 'sparse.ext4'
        with sparse.open('wb') as f: f.truncate(SIZE)
        subprocess.run(['mkfs.ext4', '-q', '-F', '-m', '0', '-L', 'ARBUZAS_QBT', str(sparse)], check=True)
        link = root / 'image-link'; link.symlink_to(short)
        for path in [short, sparse, link, root / 'absent', root]:
            old = subprocess.run(['bash', str(probe), str(path)], capture_output=True)
            new = subprocess.run(native + ['verify-image', '--image-file', str(path)], capture_output=True)
            assert old.returncode != 0 and new.returncode != 0
            checks += 1
        if args.cgroup_container:
            metadata = __import__('json').loads(subprocess.check_output(['docker', 'inspect', args.cgroup_container]))[0]
            assert metadata['Name'].startswith('/qbittorrent-storage-proof-')
            assert metadata['Config']['Labels'].get('id.lv.jolkins.storage-fixture') == 'true'
            assert metadata['HostConfig']['Memory'] == metadata['HostConfig']['MemorySwap'] == 67108864
            owned_id = metadata['Id']
            scope = 'docker-' + owned_id + '.scope'
            group = subprocess.check_output(['systemctl', 'show', '--property=ControlGroup', '--value', scope]).decode().strip()
            swap = Path('/sys/fs/cgroup' + group + '/memory.swap.max')
            results = []
            for provider, cmd in enumerate([baseline, native]):
                directory = fixture(f'cgroup-{provider}', creation='allocation-failure')
                config = directory / 'config'; config.mkdir()
                (config / 'existing.conf').write_text('preserve config bytes\n')
                outside = directory / 'outside'; outside.write_text('do not dereference\n')
                (config / 'external-link').symlink_to('../outside')
                (directory / 'owned-id').write_text(owned_id)
                shutil.copyfile(args.release_dir / 'etc/systemd/system' / UNIT, directory / 'systemd' / UNIT)
                ordering = directory / 'systemd' / (UNIT + '.d/10-loop-module-ordering.conf')
                ordering.write_text(ordering.read_text() + '# owned stale policy to exercise repair\n')
                for name, source in [('install', INSTALL_ADAPTER), ('docker', DOCKER_ADAPTER), ('systemctl', SYSTEMCTL_ADAPTER)]:
                    executable = directory / 'bin' / name; executable.write_text(source); executable.chmod(0o755)
                subprocess.run(['systemctl', 'set-property', '--runtime', scope, 'MemorySwapMax=infinity'], check=True)
                assert swap.read_text().strip() == 'max', 'Owned negative control did not reach the real cgroup'
                argv = ['unshare', '--mount', '--propagation', 'private', 'bash', '-c', NAMESPACE, 'storage-fixture', str(directory), 'install-existing'] + command(cmd, 'install')
                run = subprocess.run(argv, capture_output=True, timeout=30)
                assert run.returncode == 0, (provider, run.stderr)
                assert swap.read_text().strip() == '0', 'Actual owned cgroup swap limit was not repaired'
                assert subprocess.check_output(['systemctl', 'show', '--property=MemorySwapMax', '--value', scope]).strip() == b'0'
                assert outside.stat().st_uid == 0 and outside.read_text() == 'do not dereference\n'
                effects = (directory / 'effects').read_text().splitlines()
                assert effects.index('systemctl daemon-reload') < effects.index('docker ps -q --no-trunc')
                assert effects.index('docker update --memory 67108864 --memory-swap 67108864 ' + owned_id) < effects.index('systemctl set-property --runtime ' + scope + ' MemorySwapMax=0')
                assert subprocess.run(argv, capture_output=True, timeout=30).returncode == 0
                assert (directory / 'effects').read_text().splitlines().count('systemctl daemon-reload') == 1, 'Warm install reloaded unchanged policy'
                results.append((tree(directory / 'payload'), tree(config), effects))
            assert results[0] == results[1], 'Existing storage/config/cgroup outcome differed between owners'
            checks += 1
        if args.launcher:
            # Observe the real argv, then execute the real native owner. This
            # guards the published launcher boundary separately from policy
            # parity; no adapter supplies a successful storage result.
            wrapper_cases = [
                ([], ['check'], True, None),
                (['check'], ['check'], True, None),
                (['prepare-media', '--uid', '1001', '--gid', '1001'],
                 ['prepare-media'], True, None),
                (['--help'], ['--help'], True, None),
                (['check'], ['check'], False, 'missing'),
                (['check', '--release-dir', 'relative path'], ['check'],
                 False, '--release-dir must be absolute'),
                (['prepare-media', '--uid', '01001', '--gid', '1001'],
                 ['prepare-media'], False, 'requires a positive --uid'),
                (['prepare-media', '--uid', '1001'], ['prepare-media'],
                 False, 'requires a positive --gid'),
                (['unknown'], ['unknown'], False,
                 'expected install, prepare-media, check or verify-image'),
            ]
            for invocation, prefix, success, reason in wrapper_cases:
                directory = fixture(f'wrapper-{checks}', 'missing-ignore' if prefix == ['prepare-media'] and success else 'healthy')
                release = directory / 'release with spaces' / 'qbittorrent'
                shutil.copytree(args.release_dir, release)
                shutil.copytree(args.release_dir.parent / 'host-security', release.parent / 'host-security')
                launcher = release / 'install-storage.sh'
                shutil.copyfile(args.launcher, launcher)
                libexec = directory / 'libexec'; libexec.mkdir()
                observer = libexec / 'arbuzas-qbittorrent-storage'
                if reason != 'missing':
                    import shlex
                    observer.write_text('#!/bin/bash\nset -eu\nprintf "%s\\0" "$@" > ' + shlex.quote(str(directory / 'argv')) + '\nexec ' + shlex.quote(str(args.native)) + ' "$@"\n')
                    observer.chmod(0o755)
                before_payload = tree(directory / 'payload')
                argv = ['unshare', '--mount', '--propagation', 'private',
                        'bash', '-c', NAMESPACE, 'storage-fixture', str(directory),
                        'normal', 'bash', str(launcher)] + invocation
                result = subprocess.run(argv, capture_output=True, timeout=30)
                assert (result.returncode == 0) == success, (invocation, result.stderr)
                if reason == 'missing':
                    assert result.returncode == 127 and b'/usr/local/libexec/arbuzas-qbittorrent-storage: No such file or directory' in result.stderr, result.stderr
                    assert not (directory / 'argv').exists()
                else:
                    delivered = (directory / 'argv').read_bytes().split(b'\0')[:-1]
                    expected = prefix + ['--release-dir', str(release)] + invocation[1:]
                    assert delivered == [item.encode() for item in expected], (invocation, delivered, expected)
                    if reason: assert reason.encode() in result.stderr, result.stderr
                if not success:
                    assert before_payload == tree(directory / 'payload'), 'Refused launcher invocation changed payload'
                    assert not any((directory / 'locks').iterdir()), 'Invalid argv acquired the storage lock'
                elif prefix == ['prepare-media']:
                    assert (directory / 'payload/.incomplete/.ignore').is_file()
                    assert (directory / 'payload/.incomplete/.ignore').stat().st_uid == 1001
                    assert subprocess.run(argv, capture_output=True, timeout=30).returncode == 0
                elif prefix == ['--help']:
                    assert b'arbuzas-qbittorrent-storage install|prepare-media|check' in result.stdout
                checks += 1
    after = [(str(p), p.stat().st_uid, p.stat().st_gid, stat.S_IMODE(p.stat().st_mode), p.stat().st_size) for p in protected]
    assert before == after, 'A canonical managed path changed during the isolated fixture'
    print(f'PASS {checks} actual Linux CLI/ext4/loop/ownership/refusal/creation-failure comparisons; canonical managed metadata unchanged; all owned state removed')

if __name__ == '__main__': main()
