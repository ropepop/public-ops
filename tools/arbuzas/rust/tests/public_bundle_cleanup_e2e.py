#!/usr/bin/env python3
"""Actual frozen/native cleanup processes operate only on owned temporary trees."""
import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import shlex
import stat
import subprocess
import sys
import tempfile
import time

ROOT = next((p for p in Path(__file__).resolve().parents if (p / 'AGENTS.md').exists()), Path.cwd())


def oracle(frozen=None):
    source = frozen.read_text() if frozen else subprocess.check_output(
        ['git', 'show', 'e51fae56:tools/example.invalid/deploy.sh'], cwd=ROOT, text=True)
    source = source.split('cleanup_remote_public_bundle_versions() {', 1)[1]
    source = source.split("<<'PY'\n", 1)[1].split('\nPY\n', 1)[0]
    return source


def setup(root, workload, kind):
    root.mkdir()
    active = root / 'active.json'
    versions = root / 'bundles' if workload == 'satiksme' else root
    outside = root.parent / (root.name + '-outside'); outside.mkdir()
    (outside / 'unowned').write_bytes(b'outside must remain\x00\xff')
    if kind == 'missing-root':
        root.rmdir(); return versions, outside
    if kind == 'nonregular-root':
        root.rmdir(); root.write_text('not a directory'); return versions, outside
    if kind not in ('empty', 'missing-version-root'):
        versions.mkdir(exist_ok=True)
    if kind not in ('empty', 'missing-active', 'missing-version-root', 'empty-no-versions'):
        for name in ('active-v1', 'stale-v0', 'stale-v2'):
            (versions / name).mkdir()
            (versions / name / 'manifest.json').write_text(name)
            (versions / name / 'manifest.json').chmod(0o640)
        (versions / 'keep.txt').write_bytes(b'non-directory retained\xff')
    if kind == 'missing-active':
        (versions / 'stale-v0').mkdir(); return versions, outside
    if kind == 'empty': return versions, outside
    active.write_text(json.dumps({'version': 'active-v1', 'other': 'preserved'}))
    active.chmod(0o640)
    if kind in ('empty-active', 'empty-no-versions'): active.write_text('{"version":" "}')
    elif kind == 'missing-key': active.write_text('{}')
    elif kind == 'unknown': active.write_text('{"version":"unknown"}')
    elif kind == 'malformed': active.write_text('{')
    elif kind == 'invalid-utf8': active.write_bytes(b'\xff')
    elif kind == 'invalid-utf8-version':
        (versions / 'active-v1').rename(versions / '\ufffd')
        active.write_bytes(b'{"version":"\xff"}')
    elif kind == 'invalid-surrogate-version':
        (versions / 'active-v1').rename(versions / '\ufffd')
        active.write_bytes(b'{"version":"\\ud800"}')
    elif kind == 'array': active.write_text('[]')
    elif kind == 'whitespace': active.write_text('{"version":" active-v1 \\n"}')
    elif kind == 'scalar':
        (versions / 'active-v1').rename(versions / '123'); active.write_text('{"version":123}')
    elif kind == 'inner-link': (versions / 'stale-v0' / 'outside').symlink_to(outside, target_is_directory=True)
    elif kind == 'stale-link': (versions / 'linked').symlink_to(outside, target_is_directory=True)
    elif kind == 'dangling-link': (versions / 'linked').symlink_to(outside / 'absent')
    elif kind == 'pointer-link':
        active.rename(outside / 'pointer.json'); active.symlink_to(outside / 'pointer.json')
    elif kind == 'fifo': active.unlink(); os.mkfifo(active)
    elif kind == 'escaping-version': active.write_text('{"version":"' + ('../../' if workload == 'satiksme' else '../') + outside.name + '"}')
    elif kind == 'trailing-version': active.write_text('{"version":"active-v1/"}')
    elif kind == 'dot-version': active.write_text('{"version":"active-v1/."}')
    elif kind == 'version-root-link' and workload == 'satiksme':
        shutil.move(str(versions / 'active-v1'), outside / 'active-v1')
        shutil.move(str(versions / 'stale-v0'), outside / 'stale-v0')
        shutil.rmtree(versions); versions.symlink_to(outside, target_is_directory=True)
    elif kind == 'root-link':
        for entry in root.iterdir(): shutil.move(str(entry), outside / entry.name)
        root.rmdir(); root.symlink_to(outside, target_is_directory=True)
    return versions, outside


def snapshot(root):
    result = {}
    def walk(path, relative):
        if LOCKED and path == root / '.bundle-publication.lock':
            meta = path.lstat()
            assert stat.S_ISREG(meta.st_mode) and not path.is_symlink()
            assert stat.S_IMODE(meta.st_mode) == 0o644 and meta.st_uid == os.geteuid()
            assert path.read_bytes() == b''
            return  # Separately verified new persistent publication guard.
        if not path.exists() and not path.is_symlink(): return
        meta = path.lstat()
        value = (stat.S_IFMT(meta.st_mode), stat.S_IMODE(meta.st_mode), meta.st_uid, meta.st_gid)
        if path.is_symlink():
            target = os.readlink(path)
            value += (target.replace(str(root.parent), '<fixture>'),)
        elif stat.S_ISREG(meta.st_mode): value += (path.read_bytes(),)
        result[relative] = value
        if stat.S_ISDIR(meta.st_mode):
            for entry in path.iterdir(): walk(entry, relative + '/' + entry.name)
    walk(root, '.')
    walk(root.parent / (root.name + '-outside'), 'outside')
    return result


def command(binary, former, workload, root, source):
    if former:
        script = root.parent / ('former-' + workload + '.py')
        script.write_text(source.replace("Path('/srv/example.invalid/train-bot/data/public-bundles')", 'Path(' + repr(str(root)) + ')')
                          .replace("Path('/srv/example.invalid/satiksme-bot/data/public-bundles/bundles')", 'Path(' + repr(str(root / 'bundles')) + ')')
                          .replace("Path('/srv/example.invalid/satiksme-bot/data/public-bundles')", 'Path(' + repr(str(root)) + ')'))
        return [sys.executable, '-B', str(script)], os.environ | {
            'INCLUDE_TRAIN': str(workload == 'train'), 'INCLUDE_SATIKSME': str(workload == 'satiksme')}
    return [str(binary), 'bundle-cleanup', workload, str(root)], os.environ


def caller_checks(binary, deploy, parent, former=False):
    source = subprocess.check_output(['git', 'show', 'e51fae56:tools/example.invalid/deploy.sh'], cwd=ROOT, text=True) if former else deploy.read_text()
    def function(name):
        start = source.index(name + '() {\n')
        return source[start:source.index('\n}\n', start) + 3]
    functions = '\n'.join(function(name) for name in (
        'remote_target', 'run_ssh', 'remote_shell', 'targeted_service_selected',
        'cleanup_remote_public_bundle_versions', 'run_post_deploy_maintenance'))
    if not former: assert "bundle-cleanup${bundle_targets}" in function('cleanup_remote_public_bundle_versions')
    cases = [('unscoped', 0, [], 'full', 'deploy', {'train', 'satiksme'}),
             ('train', 1, ['train_bot'], 'full', 'deploy', {'train'}),
             ('satiksme', 1, ['satiksme_bot'], 'full', 'deploy', {'satiksme'}),
             ('both', 1, ['train_bot', 'satiksme_bot'], 'full', 'deploy', {'train', 'satiksme'}),
             ('unrelated', 1, ['ticket_remote'], 'full', 'deploy', set()),
             ('standard', 1, ['train_bot'], 'standard', 'deploy', set()),
             ('fast', 1, ['train_bot'], 'fast', 'deploy', set()),
             ('rollback', 0, [], 'full', 'rollback', set()),
             ('malformed', 0, [], 'full', 'deploy', {'train', 'satiksme'}),
             ('missing-helper', 0, [], 'full', 'deploy', {'train', 'satiksme'})]
    if former: cases = cases[:-2]
    for name, targeted, services, profile, action, selected in cases:
        case = parent / ('caller-' + ('former-' if former else 'native-') + name); case.mkdir()
        roots = {w: case / w for w in ('train', 'satiksme')}
        for workload, root in roots.items(): setup(root, workload, 'malformed' if name == 'malformed' and workload == 'train' else 'healthy')
        before = {w: snapshot(root) for w, root in roots.items()}
        rewritten = functions.replace('/srv/example.invalid/train-bot/data/public-bundles', str(roots['train'])).replace('/srv/example.invalid/satiksme-bot/data/public-bundles', str(roots['satiksme']))
        adapter = case / 'bin'; adapter.mkdir()
        (adapter / 'ssh').write_text('#!/bin/bash\nset -eu\n[[ $# == 8 && "$1" == -o && "$2" == StrictHostKeyChecking=yes && "$3" == -o && "$4" == ' + shlex.quote('UserKnownHostsFile=' + str(case / 'known-hosts')) + ' && "$5" == -p && "$6" == 2222 && "$7" == fixture-user@owned-fixture && "$8" == "bash -s" ]]\ncat > "$FIXTURE_SCRIPT"\nexec /bin/bash "$FIXTURE_SCRIPT"\n')
        (adapter / 'ssh').chmod(0o755)
        script = case / 'caller.sh'
        helper = case / 'missing' if name == 'missing-helper' else binary
        script.write_text('set -euo pipefail\n' + rewritten + '\n' +
            'run_local_release_cleanup() { printf "local\\n" >> "$FIXTURE_EVENTS"; }\n' +
            'run_automatic_remote_docker_gc() { printf "gc\\n" >> "$FIXTURE_EVENTS"; }\n' +
            'log() { :; }\n' +
            'ARBUZAS_USER=fixture-user; ARBUZAS_HOST=owned-fixture; ARBUZAS_SSH_PORT=2222\n' +
            'ARBUZAS_SSH_KNOWN_HOSTS_FILE=' + shlex.quote(str(case / 'known-hosts')) + '\n' +
            'DEPLOYMENT_VALIDATE_REMOTE_TOOL=' + shlex.quote(str(helper)) + '\n' +
            f'TARGETED_MODE={targeted}; COMPOSE_TARGET_SERVICES=(' + ' '.join(map(shlex.quote, services)) + ')\n' +
            f'VALIDATION_PROFILE={profile}; action={action}; ARBUZAS_RELEASE_ID=owned-release\n' +
            'run_post_deploy_maintenance owned-release\n')
        transcript, events = case / 'remote.sh', case / 'events'
        env = os.environ | {'PATH': str(adapter) + ':' + os.environ['PATH'], 'FIXTURE_SCRIPT': str(transcript), 'FIXTURE_EVENTS': str(events)}
        result = subprocess.run(['/bin/bash', str(script)], env=env, capture_output=True, timeout=8)
        denied = name in ('malformed', 'missing-helper')
        assert bool(result.returncode) == denied, (name, result.stderr)
        assert transcript.exists() == bool(selected), name
        if transcript.exists():
            remote = transcript.read_text()
            assert remote.startswith('set -euo pipefail\n') and ('python3' in remote) == former
            for workload in roots:
                if former: assert f"INCLUDE_{workload.upper()}='{workload in selected}'" in remote, (name, remote)
                else: assert (str(roots[workload]) in remote) == (workload in selected), (name, remote)
        assert events.read_text().splitlines() == (['local'] if action == 'rollback' or profile == 'fast' or denied else ['local', 'gc'])
        for workload, root in roots.items():
            if denied or workload not in selected: assert snapshot(root) == before[workload], (name, workload, 'unselected/denied tree changed')
            else:
                versions = root / 'bundles' if workload == 'satiksme' else root
                assert not (versions / 'stale-v0').exists() and not (versions / 'stale-v2').exists()
                assert (versions / 'active-v1' / 'manifest.json').read_text() == 'active-v1'
            assert (root.parent / (root.name + '-outside') / 'unowned').read_bytes() == b'outside must remain\x00\xff'
        print('PASS actual generated deployment maintenance caller:', 'former' if former else 'native', name)
    print(f'PASS {len(cases)} ' + ('former' if former else 'native') + ' generated deployment caller journeys; canonical SSH shell/options via owned local adapter, no VPS connection')


def main():
    parser = argparse.ArgumentParser(); parser.add_argument('binary', type=Path)
    parser.add_argument('--frozen-deploy', type=Path)
    parser.add_argument('--deploy', type=Path, help='exercise generated native deployment maintenance caller through owned local SSH adapter')
    parser.add_argument('--locked', action='store_true', help='verify the native persistent guard separately from the former file set')
    args = parser.parse_args(); binary = args.binary.resolve(); source = oracle(args.frozen_deploy)
    global LOCKED
    LOCKED = args.locked
    common = ['missing-root', 'empty', 'missing-active', 'empty-no-versions', 'empty-active', 'missing-key',
              'unknown', 'malformed', 'invalid-utf8', 'invalid-utf8-version', 'invalid-surrogate-version', 'array', 'healthy', 'whitespace', 'scalar', 'inner-link', 'stale-link', 'fifo']
    success = {'missing-root', 'empty', 'empty-no-versions', 'healthy', 'whitespace', 'scalar', 'inner-link'}
    differences = ['nonregular-root', 'pointer-link', 'root-link', 'escaping-version', 'trailing-version', 'dot-version', 'dangling-link']
    count = 0
    with tempfile.TemporaryDirectory(prefix='public-bundle-cleanup-') as raw:
        parent = Path(raw).resolve()
        for workload in ('train', 'satiksme'):
            for kind in common + (['missing-version-root'] if workload == 'satiksme' else []):
                results = []
                for former in (True, False):
                    case = parent / f'{workload}-{kind}-{former}'; case.mkdir()
                    root = case / 'root'; setup(root, workload, kind); before = snapshot(root)
                    argv, env = command(binary, former, workload, root, source)
                    result = subprocess.run(argv, env=env, capture_output=True, timeout=8)
                    accepted = kind in success or kind == 'missing-version-root'
                    assert (result.returncode == 0) == accepted, (workload, kind, former, result.stderr)
                    if not accepted and (kind != 'stale-link' or not former):
                        assert snapshot(root) == before, (workload, kind, 'denial changed files')
                    assert (root.parent / (root.name + '-outside') / 'unowned').read_bytes() == b'outside must remain\x00\xff'
                    results.append((result.stdout, snapshot(root)))
                if kind == 'stale-link':
                    outcome = 'partial deletion' if results[0][1] != results[1][1] else 'denial before deletion'
                    print(f'PASS labeled former {outcome} before symlink denial:', workload)
                else: assert results[0] == results[1], (workload, kind, results)
                count += 1
            for kind in differences + (['version-root-link'] if workload == 'satiksme' else []):
                observations = []
                for former in (True, False):
                    case = parent / f'{workload}-{kind}-{former}'; case.mkdir()
                    root = case / 'root'; setup(root, workload, kind); before = snapshot(root)
                    argv, env = command(binary, former, workload, root, source)
                    result = subprocess.run(argv, env=env, capture_output=True, timeout=8)
                    observations.append(result.returncode == 0)
                    if not former:
                        assert result.returncode, (workload, kind, 'unsafe path was accepted')
                        assert snapshot(root) == before, (workload, kind, 'unsafe path changed files')
                assert observations == [True, False], (workload, kind, observations)
                print('PASS labeled former unsafe-input behavior repaired:', workload, kind)
                count += 1
            # The current Rust parser rejects a128th container even in ignored
            # fields. Preserve that denial before any deletion; quoted delimiters
            # do not consume the nesting allowance.
            for depth in (127,128,129):
                case=parent/f'{workload}-nesting-{depth}'; case.mkdir()
                root=case/'root'; versions,outside=setup(root,workload,'healthy')
                raw='{"version":"active-v1","ignored":'+'['*(depth-1)+'0'+']'*(depth-1)+',"quoted":'+json.dumps('[{"escaped":"\\\\\\""}]'*128)+'}'
                (root/'active.json').write_text(raw); before=snapshot(root)
                argv,env=command(binary,False,workload,root,source)
                result=subprocess.run(argv,env=env,capture_output=True,timeout=8)
                assert result.returncode==(0 if depth==127 else 1), (workload,depth,result.stderr)
                if depth>=128: assert snapshot(root)==before, (workload,depth,'nesting denial changed files')
                else: assert (versions/'active-v1').is_dir() and not (versions/'stale-v0').exists() and not (versions/'stale-v2').exists()
                assert (outside/'unowned').read_bytes()==b'outside must remain\x00\xff'
                count+=1
            print('PASS current JSON nesting admission and denial before deletion:',workload)
        # A real SIGTERM interrupts real unlink operations. The current version
        # and pointer remain intact; a retry completes the residual stale tree.
        for former in (True, False):
            case = parent / f'interruption-{former}'; case.mkdir()
            root = case / 'root'; versions, outside = setup(root, 'train', 'healthy')
            stale = versions / 'stale-v0'; untouched = snapshot(versions / 'active-v1')
            for n in range(12000): (stale / f'f-{n:05}').touch()
            argv, env = command(binary, former, 'train', root, source)
            child = subprocess.Popen(argv, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            deadline = time.monotonic() + 8
            while (stale / 'manifest.json').exists() and child.poll() is None and time.monotonic() < deadline: time.sleep(.001)
            assert child.poll() is None and stale.exists(), 'failed to interrupt a partially removed directory'
            child.terminate(); child.communicate(timeout=3)
            assert child.returncode == -signal.SIGTERM
            assert snapshot(versions / 'active-v1') == untouched and (outside / 'unowned').read_bytes() == b'outside must remain\x00\xff'
            result = subprocess.run(argv, env=env, capture_output=True, timeout=8)
            assert result.returncode == 0 and not stale.exists() and (root / 'active.json').is_file()
            print('PASS actual interrupted partial deletion and residual retry:', 'former' if former else 'native')
            count += 1
        if os.geteuid() != 0:
            for former in (True, False):
                case = parent / f'permission-{former}'; case.mkdir()
                root = case / 'root'; versions, outside = setup(root, 'train', 'healthy')
                protected = versions / 'stale-v2'; protected.chmod(0)
                argv, env = command(binary, former, 'train', root, source)
                try:
                    result = subprocess.run(argv, env=env, capture_output=True, timeout=8)
                    assert result.returncode and not (versions / 'stale-v0').exists(), 'partial permission failure was not reached'
                    assert (versions / 'active-v1' / 'manifest.json').read_text() == 'active-v1'
                    assert (outside / 'unowned').read_bytes() == b'outside must remain\x00\xff'
                finally: protected.chmod(0o755)
                result = subprocess.run(argv, env=env, capture_output=True, timeout=8)
                assert result.returncode == 0 and not protected.exists() and (root / 'active.json').is_file()
                print('PASS real permission-denied partial deletion and residual retry:', 'former' if former else 'native')
                count += 1
        if args.deploy:
            caller_checks(binary, args.deploy, parent, former=True)
            caller_checks(binary, args.deploy, parent)
    print(f'PASS {count} actual cleanup CLI journeys; all owned trees removed' + ('; native guard type/bytes/mode/user verified separately' if LOCKED else ''))


if __name__ == '__main__': main()
