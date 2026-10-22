#!/usr/bin/env python3
"""Actual executable installs, interruption and recovery in disposable directories."""
import errno
import hashlib
import io
import json
import os
from pathlib import Path
import resource
import signal
import subprocess
import sys
import tarfile
import tempfile
import time


NATIVE = str(Path(sys.argv[1]).resolve())


def program(value, extra=b''):
    return f'#!/bin/sh\nprintf "{value}\\n"\nexit 0\n'.encode() + extra


def run(root, component, action, *args, ok=True, **kwargs):
    p = subprocess.run([NATIVE, 'access-release', action, str(root), component, *map(str, args)],
                       capture_output=True, text=True, timeout=20, **kwargs)
    assert (p.returncode == 0) == ok, (action, p.returncode, p.stdout, p.stderr)
    return p


def setup(base, component, large=False):
    root = base / component
    (root / 'bin').mkdir(parents=True)
    names = ['dropbearmulti'] if component == 'ssh' else ['tailscale', 'tailscaled']
    padding = b'#' * (32 * 1024 * 1024) if large else b''
    for name in names:
        p = root / 'bin' / name
        p.write_bytes(program('old', padding)); p.chmod(0o755)
    if component == 'ssh':
        for name in ['dropbear', 'dropbearkey', 'dbclient']:
            (root / 'bin' / name).symlink_to('dropbearmulti')
    for name in ['conf', 'state', 'etc/dropbear']:
        p = root / name / 'preserve'
        p.parent.mkdir(parents=True, exist_ok=True); p.write_bytes(b'private-fixture'); p.chmod(0o600)
    lock = base / 'mutation.lock'; lock.mkdir(); (lock / 'owner').write_text('fixture-transaction-one\n')
    return root, names, lock


def archive(base, names, contents=None):
    path = base / 'candidate.tar'
    with tarfile.open(path, 'w') as output:
        for name in names:
            body = (contents or {}).get(name, program('new'))
            info = tarfile.TarInfo('./bin/' + name); info.size = len(body); info.mode = 0o755
            output.addfile(info, io.BytesIO(body))
    return path, hashlib.sha256(path.read_bytes()).hexdigest()


def stable(root, expected):
    for p in (root / 'bin').iterdir():
        if p.name.startswith('.'): continue
        assert subprocess.check_output([str(p)], timeout=5).strip() == expected.encode(), p
    for p in root.glob('**/preserve'):
        assert p.read_bytes() == b'private-fixture' and p.stat().st_mode & 0o777 == 0o600
    assert (root / 'bin').is_dir() and not (root / 'bin').is_symlink()


def install(root, component, payload, digest, lock, pid=None, **kwargs):
    return run(root, component, 'install', payload, digest, pid or os.getpid(), lock, **kwargs)


def wait_for(predicate, child):
    deadline = time.monotonic() + 15
    while not predicate():
        assert child.poll() is None and time.monotonic() < deadline, 'interruption boundary not reached'
        time.sleep(.001)


def process_view(root="/proc"):
    try:
        entries = list(os.scandir(root))
    except OSError as error:
        raise AssertionError(f"process collector failed errno={error.errno}") from None
    incomplete = False
    for entry in entries:
        if not entry.name.isdigit():
            continue
        try:
            os.readlink(root + "/" + entry.name + "/exe")
        except OSError as error:
            if error.errno == errno.ENOENT:
                continue
            if error.errno is None:
                raise AssertionError("process collector failed") from None
            incomplete = True
    return incomplete


def main():
    for component in ['ssh', 'vpn']:
        with tempfile.TemporaryDirectory(prefix='pixel-access-') as tmp:
            base = Path(tmp); root, names, lock = setup(base, component)
            payload, digest = archive(base, names)
            install(root, component, payload, '0' * 64, lock, ok=False); stable(root, 'old')
            run(root, component, 'stage', payload, digest, os.getpid(), lock)
            stable(root, 'old')
            assert not (root / 'current').exists() and not (root / 'access-update.json').exists()
            assert (root / 'staged').is_symlink()
            install(root, component, payload, digest, lock)
            stable(root, 'new')
            previous = os.readlink(root / 'confirmed')
            assert previous.startswith('releases/legacy-')
            # Native install has exited; the long-lived Android-equivalent owner still owns it.
            run(root, component, 'recover'); stable(root, 'new')
            assert (root / 'access-update.json').exists()
            (lock / 'owner').write_text('different-acquisition\n')
            run(root, component, 'confirm', ok=False)
            (lock / 'owner').write_text('fixture-transaction-one\n')
            # Failed readiness restores the actual prior executable generation.
            run(root, component, 'rollback'); stable(root, 'old')
            install(root, component, payload, digest, lock)
            pending_record = (root / 'access-update.json').read_bytes()
            run(root, component, 'confirm'); stable(root, 'new')
            # Replay the durable crash image after confirmed rename, before journal removal.
            (root / 'access-update.json').write_bytes(pending_record)
            assert run(root, component, 'rollback').stdout.strip() == 'restart_required=false'
            stable(root, 'new')
            assert os.readlink(root / 'previous') == previous
            install(root, component, payload, digest, lock)
            assert not (root / 'access-update.json').exists()
            run(root, component, 'prune'); stable(root, 'new')
            assert (root / previous).is_dir()
        print('PASS stable migration, live owner, failed readiness, confirmation, retention:', component)

    for reason in ['dead-owner', 'new-boot-or-reused-pid', 'released-lock', 'rollback-failure']:
        with tempfile.TemporaryDirectory(prefix='pixel-access-recovery-') as tmp:
            base = Path(tmp); root, names, lock = setup(base, 'vpn'); payload, digest = archive(base, names)
            owner = subprocess.Popen(['sleep', '30'])
            try:
                install(root, 'vpn', payload, digest, lock, owner.pid)
                record = json.loads((root / 'access-update.json').read_text())
                if reason == 'dead-owner': owner.terminate(); owner.wait()
                elif reason == 'new-boot-or-reused-pid':
                    record['owner'] += ':different-boot'
                    (root / 'access-update.json').write_text(json.dumps(record))
                elif reason == 'released-lock': (lock / 'owner').write_text('new-transaction\n')
                else:
                    previous = root / record['previous']; missing = previous.with_name('temporarily-missing')
                    previous.rename(missing)
                    run(root, 'vpn', 'rollback', ok=False)
                    assert (root / 'access-update.json').exists(); stable(root, 'new')
                    missing.rename(previous); owner.terminate(); owner.wait()
                run(root, 'vpn', 'recover'); stable(root, 'old')
                assert not (root / 'access-update.json').exists()
            finally:
                if owner.poll() is None: owner.terminate(); owner.wait()
        print('PASS abandoned recovery:', reason)

    with tempfile.TemporaryDirectory(prefix='pixel-access-interrupt-') as tmp:
        base = Path(tmp); root, names, lock = setup(base, 'ssh', large=True)
        payload, digest = archive(base, names)
        child = subprocess.Popen([NATIVE, 'access-release', 'install', str(root), 'ssh', str(payload), digest,
                                  str(os.getpid()), str(lock)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
        try:
            wait_for(lambda: (root / 'bin/dropbearmulti').is_symlink(), child)
            os.killpg(child.pid, signal.SIGKILL); child.communicate(timeout=5)
            stable(root, 'old')
            install(root, 'ssh', payload, digest, lock); stable(root, 'new')
        finally:
            if child.poll() is None: os.killpg(child.pid, signal.SIGKILL); child.wait()
    print('PASS interruption during first migration keeps every original executable path usable')

    with tempfile.TemporaryDirectory(prefix='pixel-access-space-') as tmp:
        base = Path(tmp); root, names, lock = setup(base, 'vpn')
        payload, digest = archive(base, names, {name: program('new', b'#' * 10000) for name in names})
        install(root, 'vpn', payload, digest, lock, ok=False,
                preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_FSIZE, (1024, 1024)))
        stable(root, 'old')
        assert not (root / 'access-update.json').exists()
    print('PASS interrupted/limited extraction cannot overwrite working binaries')

    for tamper in ['partial-legacy', 'release-symlink', 'binary-directory-symlink', 'manifest-symlink', 'alias-symlink']:
        with tempfile.TemporaryDirectory(prefix='pixel-access-validation-') as tmp:
            base = Path(tmp); component = 'vpn' if tamper == 'partial-legacy' else 'ssh'
            root, names, lock = setup(base, component); payload, digest = archive(base, names)
            if tamper == 'partial-legacy':
                (root / 'bin/tailscaled').unlink()
                before = (root / 'bin/tailscale').read_bytes()
                install(root, component, payload, digest, lock, ok=False)
                assert (root / 'bin/tailscale').read_bytes() == before and not (root / 'current').exists()
            else:
                run(root, component, 'stage', payload, digest, os.getpid(), lock)
                generation = root / 'releases' / digest
                path = {'release-symlink':generation, 'binary-directory-symlink':generation/'bin',
                        'manifest-symlink':generation/'executables.json', 'alias-symlink':generation/'bin/dropbear'}[tamper]
                moved = base / 'outside'
                path.rename(moved); path.symlink_to(moved)
                install(root, component, payload, digest, lock, ok=False)
                stable(root, 'old')
        print('PASS reject unsafe access release:', tamper)

    for linked in (0, 1):
        with tempfile.TemporaryDirectory(prefix='pixel-access-fresh-restart-') as tmp:
            base = Path(tmp); root = base / 'vpn'; names = ['tailscale', 'tailscaled']
            lock = base / 'mutation.lock'; lock.mkdir(); (lock / 'owner').write_text('fresh\n')
            payload, digest = archive(base, names)
            run(root, 'vpn', 'stage', payload, digest, os.getpid(), lock)
            # Actual interrupted fresh-bootstrap filesystem: current persisted before all links.
            (root / 'current').symlink_to('releases/' + digest)
            if linked: (root / 'bin/tailscale').symlink_to('../current/bin/tailscale')
            install(root, 'vpn', payload, digest, lock); stable(root, 'new')
        print('PASS fresh-bootstrap resumes after current publication; executable links:', linked)

    if Path('/proc/self/exe').exists():
        with tempfile.TemporaryDirectory(prefix='pixel-access-linux-proc-') as tmp:
            base = Path(tmp); root, names, lock = setup(base, 'vpn')
            running = None
            first = None
            try:
                for label in ['first', 'second', 'third']:
                    executable = base / label
                    source = base / (label + '.go')
                    source.write_text('package main\nimport ("fmt"; "os"; "time")\n'
                                      'func main() { if len(os.Args)>1 && os.Args[1]=="hold" { time.Sleep(30*time.Second); return }; fmt.Println("' + label + '") }\n')
                    subprocess.run(['go', 'build', '-mod=readonly', '-p=1', '-trimpath', '-buildvcs=false', '-o', str(executable), str(source)],
                                   env=dict(os.environ, GOTOOLCHAIN='go1.26.10', GOENV='off', GOWORK='off', GOFLAGS='', CGO_ENABLED='0',
                                            GOOS='', GOARCH='', GOAMD64='v1', GOMAXPROCS='2'), check=True)
                    payload, digest = archive(base, names, {name: executable.read_bytes() for name in names})
                    install(root, 'vpn', payload, digest, lock); run(root, 'vpn', 'confirm')
                    if label == 'first':
                        first = root / 'releases' / digest
                        running = subprocess.Popen([str(first / 'bin/tailscaled'), 'hold'])
                        assert Path(f'/proc/{running.pid}/exe').resolve() == first / 'bin/tailscaled'
                running_view = process_view()
                run(root, 'vpn', 'prune')
                assert first.is_dir(), 'pruning removed an executing, non-current/non-previous ELF generation'
                running.terminate(); running.wait()
                stopped_view = process_view()
                run(root, 'vpn', 'prune')
                if stopped_view:
                    assert first.is_dir(), 'incomplete process view deleted a release after the ELF stopped'
                else:
                    assert not first.exists(), 'fixture did not prove positive pruning after the ELF stopped'
            finally:
                if running is not None and running.poll() is None: running.kill(); running.wait()
        if stopped_view:
            print('PASS Linux /proc: incomplete process view retained the release after the ELF stopped')
        elif running_view:
            print('PASS Linux /proc: complete process view removed the stopped generation')
        else:
            print('PASS Linux /proc: actual ELF generation retained while executing and pruned after stop')
    else:
        print('NOT CHECKED on this host: Linux /proc ELF retention (fixture runs automatically on Linux)')


if __name__ == '__main__': main()
