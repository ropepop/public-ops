#!/usr/bin/env python3
"""Compare real release-env commands and disposable filesystem outcomes."""
import json
import os
from pathlib import Path
import re
import resource
import shutil
import signal
import stat
import statistics
import subprocess
import sys
import tempfile
import time

REPO = Path(__file__).resolve().parents[4]
NATIVE = Path(os.environ.get('RELEASE_ENV_BIN', REPO / 'tools/example.invalid/go/bin/arbuzas-release-env-native')).resolve()
BASELINE = os.environ.get('RELEASE_ENV_BASELINE', '7d8d7f8e')
UID, GID = '00555', '00666'  # File ownership must not change to these values.
SUFFIX = (f'ARBUZAS_QBITTORRENT_PUID={UID}\nARBUZAS_QBITTORRENT_PGID={GID}\n'
          f'ARBUZAS_JELLYFIN_PUID={UID}\nARBUZAS_JELLYFIN_PGID={GID}\n').encode()


def old_command():
    source = subprocess.run(['git', 'show', f'{BASELINE}:tools/example.invalid/deploy.sh'], cwd=REPO,
                            check=True, capture_output=True, text=True).stdout
    block = next(block for block in re.findall(r"<<'PY'\n(.*?)\nPY", source, re.S)
                 if 'managed = {' in block and "'ARBUZAS_QBITTORRENT_PUID'" in block)
    return [sys.executable, '-c', block.replace('\\\\', '\\')]


def snapshot(root):
    records = {}
    for path in sorted(root.rglob('*')):
        info = path.lstat()
        row = [stat.S_IMODE(info.st_mode), info.st_uid, info.st_gid]
        if stat.S_ISLNK(info.st_mode): row += ['link', os.readlink(path).replace(str(root), '{ROOT}')]
        elif stat.S_ISREG(info.st_mode): row += ['file', path.read_bytes()]
        elif stat.S_ISDIR(info.st_mode): row += ['dir']
        else: row += ['other']
        records[str(path.relative_to(root))] = row
    return records


def setup(root, case):
    root.mkdir()
    if case.get('directoryOwner') is not None: os.chown(root, *case['directoryOwner'])
    target = root / 'release.env'
    body = case.get('body', b'PRIVATE=SYNTHETIC_ONLY\nKEEP=a=b\n')
    target.write_bytes(body)
    target.chmod(case.get('mode', 0o600))
    if case.get('owner') is not None: os.chown(target, *case['owner'])
    if case.get('group') is not None: os.chown(target, os.getuid(), case['group'])
    kind = case.get('kind')
    if kind in ('link', 'dangling-link'):
        actual = root / 'actual.env'
        if kind == 'link': target.rename(actual)
        else: target.unlink()
        target.symlink_to(actual)
    elif kind in ('directory', 'fifo'):
        target.unlink()
        if kind == 'directory': target.mkdir()
        else: os.mkfifo(target)
    elif kind == 'missing': target.unlink()
    elif kind == 'missing-parent': target = root / 'missing' / 'release.env'
    elif kind == 'parent-link':
        (root / 'actual').mkdir()
        target.rename(root / 'actual' / target.name)
        (root / 'alias').symlink_to(root / 'actual', target_is_directory=True)
        target = root / 'alias' / target.name
    elif kind == 'parent-link-raw':
        (root / 'actual' / 'sub').mkdir(parents=True)
        target.rename(root / 'actual' / target.name)
        (root / 'release.env').write_bytes(b'CLEANED_PARENT=preserved\n')
        (root / 'alias').symlink_to(root / 'actual' / 'sub', target_is_directory=True)
        target = root / 'alias' / '..' / target.name
        root.chmod(0o500)
    elif kind == 'hardlink': os.link(target, root / 'retained.env')
    if kind == 'unwritable-parent': root.chmod(0o500)
    return target, body


def execute(command, root, case):
    target, body = setup(root, case)
    before = snapshot(root)
    info = target.stat() if target.is_file() else None
    preexec = None
    if case.get('limited'):
        def preexec(): resource.setrlimit(resource.RLIMIT_FSIZE, (4096, 4096))
    result = subprocess.run(command + [str(target), UID, GID], capture_output=True,
                            preexec_fn=preexec, timeout=10)
    assert result.returncode == (1 if case.get('failure') else 0), (case, result.returncode, result.stderr)
    assert result.stdout == b'', (case, result.stdout)
    assert b'SYNTHETIC_ONLY' not in result.stderr, 'env content escaped an error'
    after = snapshot(root)
    if case.get('failure'):
        assert result.stderr and after == before, (case, after)
    else:
        assert target.read_bytes() == case.get('expected', body) + SUFFIX, case
        current = target.stat()
        assert (current.st_uid, current.st_gid) == (info.st_uid, info.st_gid), case
        assert current.st_ino != info.st_ino, 'destination was modified in place'
        mode = case.get('mode', 0o600)
        expected_mode = mode & ~0o4000
        if sys.platform != 'linux' or mode & 0o010: expected_mode &= ~0o2000
        assert stat.S_IMODE(current.st_mode) == expected_mode, case
        assert not list(root.rglob('.release.env.*')), 'staging file leaked'
        if case.get('kind') == 'hardlink':
            # A caller can lose the completed command result and repeat it.
            # Keep the previous file open through that retry as well as linked.
            with (root / 'retained.env').open('rb') as retained:
                assert retained.read() == body
                retry = subprocess.run(command + [str(target), UID, GID], capture_output=True, timeout=10)
                assert retry.returncode == 0 and not retry.stdout and not retry.stderr
                assert target.read_bytes() == case.get('expected', body) + SUFFIX
                retried = target.stat()
                assert (retried.st_uid, retried.st_gid, stat.S_IMODE(retried.st_mode)) == (
                    current.st_uid, current.st_gid, stat.S_IMODE(current.st_mode))
                retained.seek(0)
                assert retained.read() == body
                assert (root / 'retained.env').read_bytes() == body
            after = snapshot(root)
    root.chmod(0o700)
    return after


def ownership_denial(root):
    if sys.platform == 'linux' and os.getuid() == 0:
        prefix = ['setpriv', '--reuid=65534', '--regid=65534', '--clear-groups']
        root.chmod(0o755)
        target = root / 'owner-probe'
        target.write_bytes(b'synthetic')
        code = ('import errno,os,sys\nprint("entered-owner-probe",flush=True)\n'
                'try: os.chown(sys.argv[1],0,0)\n'
                'except PermissionError as error:\n'
                ' if error.errno != errno.EPERM: raise\n'
                ' print("chown-EPERM",flush=True);sys.exit(1)\n')
        denied = subprocess.run(prefix + [sys.executable, '-c', code, str(target)], capture_output=True)
        target.unlink()
        assert denied.returncode == 1 and denied.stdout == b'entered-owner-probe\nchown-EPERM\n' and not denied.stderr
        return prefix, None
    if not shutil.which('sandbox-exec'): return None, 'sandbox-exec unavailable'
    target = root / 'owner-probe'
    target.write_bytes(b'synthetic')
    code = ('import errno,os,sys\nprint("entered-owner-probe",flush=True)\n'
            'try: os.chown(sys.argv[1],os.getuid(),os.getgid())\n'
            'except PermissionError as error:\n'
            ' if error.errno != errno.EPERM: raise\n'
            ' print("chown-EPERM",flush=True);sys.exit(1)\n')
    probe = [sys.executable, '-c', code, str(target)]
    allowed = subprocess.run(probe, capture_output=True)
    assert allowed.returncode == 0 and allowed.stdout == b'entered-owner-probe\n' and not allowed.stderr
    prefix = ['sandbox-exec', '-p', '(version 1) (allow default) (deny file-write-owner)']
    denied = subprocess.run(prefix + probe, capture_output=True)
    target.unlink()
    error = b'sandbox-exec: sandbox_apply: Operation not permitted'
    if denied.returncode in (1, 71) and not denied.stdout and denied.stderr.strip() == error:
        return None, f'{error.decode()} (exit {denied.returncode})'
    assert denied.returncode == 1 and denied.stdout == b'entered-owner-probe\nchown-EPERM\n' and not denied.stderr
    return prefix, None


def interrupted(command, root):
    target, body = setup(root, {'body': b'KEEP=' + b'x' * (16 << 20) + b'\n'})
    before = target.stat()
    child = subprocess.Popen(command + [str(target), UID, GID], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        deadline = time.monotonic() + 10
        staged = []
        while time.monotonic() < deadline:
            staged = list(root.glob('.release.env.*'))
            if staged:
                child.send_signal(signal.SIGSTOP)
                pid, status = os.waitpid(child.pid, os.WUNTRACED)
                assert pid == child.pid and os.WIFSTOPPED(status)
                break
            assert child.poll() is None, 'command completed before interruption precondition'
            time.sleep(0.0001)
        assert staged and staged[0].exists(), 'staging/stop precondition was not reached'
        assert target.read_bytes() == body, 'destination changed before commit'
        assert stat.S_IMODE(staged[0].stat().st_mode) == 0o600, 'interrupted staging was not private'
        child.send_signal(signal.SIGTERM)
        child.send_signal(signal.SIGCONT)
        stdout, stderr = child.communicate(timeout=5)
        assert child.returncode == -signal.SIGTERM and not stdout and not stderr
        after = target.stat()
        assert target.read_bytes() == body and (after.st_ino, after.st_uid, after.st_gid, stat.S_IMODE(after.st_mode)) == (
            before.st_ino, before.st_uid, before.st_gid, stat.S_IMODE(before.st_mode))
        # Neither implementation handles SIGTERM: a private uncommitted temp may
        # remain. The disposable fixture owns cleanup; no silent recovery claim.
    finally:
        if child.poll() is None:
            child.kill()
            child.send_signal(signal.SIGCONT)
            child.wait()


def resource_capability():
    timing = ['/usr/bin/time', '-l', '-p'] if sys.platform == 'darwin' else [
        '/usr/bin/time', '-f', 'user %U\nsys %S\nrssKiB %M']
    try:
        probe = subprocess.run(timing + ['/usr/bin/true'], capture_output=True, timeout=5)
    except FileNotFoundError:
        return [], '/usr/bin/time unavailable'
    error = 'time: sysctl kern.clockrate: Operation not permitted'
    lines = probe.stderr.decode().splitlines()
    if sys.platform == 'darwin' and probe.returncode == 1 and error in lines:
        # Only the independently probed collector capability may be unavailable;
        # owner commands below still run directly and must succeed normally.
        assert not probe.stdout and all(line == error or re.fullmatch(r'(real|user|sys) [0-9.]+', line)
                                        for line in lines), probe.stderr
        return [], error
    assert probe.returncode == 0 and not probe.stdout, probe.stderr
    return timing, None


def resources(command, root, body, timing):
    target, _ = setup(root, {'body': body})
    original = target.stat()
    samples = []
    for _ in range(6):
        started = time.perf_counter()
        result = subprocess.run(timing + command + [str(target), UID, GID], capture_output=True, timeout=20)
        elapsed = (time.perf_counter() - started) * 1000
        assert result.returncode == 0 and not result.stdout, result.stderr
        assert target.read_bytes() == body + SUFFIX
        current = target.stat()
        assert (current.st_uid, current.st_gid, stat.S_IMODE(current.st_mode)) == (
            original.st_uid, original.st_gid, stat.S_IMODE(original.st_mode))
        sample = {'elapsedMs': round(elapsed, 3)}
        if timing:
            report = result.stderr.decode()
            user = float(re.search(r'^user ([0-9.]+)$', report, re.M)[1])
            system = float(re.search(r'^sys ([0-9.]+)$', report, re.M)[1])
            if sys.platform == 'darwin':
                rss = int(re.search(r'^\s*(\d+)\s+maximum resident set size$', report, re.M)[1]) / 1024
            else:
                rss = int(re.search(r'^rssKiB (\d+)$', report, re.M)[1])
            sample.update(cpuMs=round((user + system) * 1000, 3), peakRssKiB=rss)
        else:
            assert not result.stderr, result.stderr
        samples.append(sample)
    assert not list(root.glob('.release.env.*'))
    return {'inputBytes': len(body), 'first': samples[0], 'warm': {
        metric: {'median': round(statistics.median(sample[metric] for sample in samples[1:]), 3),
                 'max': max(sample[metric] for sample in samples[1:])}
        for metric in samples[0]}}


def main():
    commands = [old_command(), [str(NATIVE)]]
    cases = [
        {}, {'body': b'', 'expected': b''}, {'body': b'KEEP=x', 'expected': b'KEEP=x\n'},
        {'body': b'KEEP=x\n\n', 'expected': b'KEEP=x\n\n'},
        {'body': b'ARBUZAS_QBITTORRENT_PUID=old\nARBUZAS_QBITTORRENT_PUID=again\n'
                 b'ARBUZAS_QBITTORRENT_PGID\nARBUZAS_JELLYFIN_PUID=old\nARBUZAS_JELLYFIN_PGID=old\n'
                 b' ARBUZAS_QBITTORRENT_PUID=keep\nexport ARBUZAS_JELLYFIN_PUID=keep\n'
                 b'arbuzas_jellyfin_pgid=keep\n',
         'expected': b' ARBUZAS_QBITTORRENT_PUID=keep\nexport ARBUZAS_JELLYFIN_PUID=keep\narbuzas_jellyfin_pgid=keep\n'},
        {'body': ('\ufeffKEEP=a\r\nKEEP=b\rKEEP=c\vKEEP=d\fKEEP=e\x1cKEEP=f\x1dKEEP=g\x1eKEEP=h'
                  '\x85KEEP=i\u2028KEEP=j\u2029KEEP=k\x1fend\n').encode(),
         'expected': ('\ufeffKEEP=a\nKEEP=b\nKEEP=c\nKEEP=d\nKEEP=e\nKEEP=f\nKEEP=g\nKEEP=h\n'
                      'KEEP=i\nKEEP=j\nKEEP=k\x1fend\n').encode()},
        {'body': b'\xff', 'failure': True},
        *[{'mode': mode} for mode in (0o400, 0o640, 0o660, 0o4750, 0o2750, 0o2640, 0o6750, 0o1600)],
        *[{'kind': kind, 'failure': True} for kind in ('link', 'dangling-link', 'directory', 'fifo', 'missing', 'missing-parent')],
        {'kind': 'parent-link'}, {'kind': 'hardlink'},
        {'body': b'KEEP=' + b'x' * 8192 + b'\n', 'limited': True, 'failure': True},
    ]
    if os.getuid() != 0:
        cases += [{'kind': 'unwritable-parent', 'failure': True}, {'kind': 'parent-link-raw', 'currentOnly': True}]
    else: cases.append({'owner': (65534, 65534), 'mode': 0o640})
    other_group = next((group for group in os.getgroups() if group != os.getgid()), None)
    if other_group is not None: cases.append({'group': other_group})
    with tempfile.TemporaryDirectory(prefix='release-env-e2e-') as temporary:
        root = Path(temporary).resolve()
        for index, case in enumerate(cases):
            # The accepted Rust owner preserves raw traversal; the older Python
            # reference cleans it before staging, so it is not this contract's oracle.
            selected = commands[1:] if case.get('currentOnly') else commands
            results = [execute(command, root / f'case-{index}-{version}', case) for version, command in enumerate(selected)]
            if not case.get('currentOnly'): assert results[0] == results[1], case
        prefix, ownership_error = ownership_denial(root)
        if prefix:
            for version, command in enumerate(commands):
                case = {'failure': True}
                if sys.platform == 'linux': case.update(directoryOwner=(65534, 65534), mode=0o644)
                execute(prefix + command, root / f'owner-denied-{version}', case)
        for version, command in enumerate(commands): interrupted(command, root / f'interrupted-{version}')
        timing, resource_error = resource_capability()
        observations = {}
        for label, body in [('ordinary', ''.join(f'SYNTHETIC_{index:03}=ordinary-value-$literal\\path\n'
                                                for index in range(128)).encode()),
                            ('16MiB', b'KEEP=' + b'x' * ((16 << 20) - 6) + b'\n')]:
            observations[label] = {owner: resources(command, root / f'timing-{label}-{owner}', body, timing)
                                   for owner, command in zip(('python', 'native'), commands)}
    print(json.dumps({'passedFileCases': len(cases), 'baseline': BASELINE, 'ownershipDenial': bool(prefix),
                      'ownershipDenialError': ownership_error,
                      'sigtermBeforeRename': 2, 'partialWriteErrorCleanup': 2, 'committedRetry': 2,
                      'platform': sys.platform, 'liveHostActions': 0, 'resources': observations,
                      'resourceCapability': {'cpuRssVerified': bool(timing), 'error': resource_error,
                                             'elapsedIncludesTimeWrapper': bool(timing)},
                      'resourceMethod': 'cached files; one initial measured process + five subsequent processes; stdlib elapsed; available CPU user+sys and peak RSS only'}))


if __name__ == '__main__': main()
