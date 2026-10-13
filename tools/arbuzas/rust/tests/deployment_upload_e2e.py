#!/usr/bin/env python3
"""Frozen upload owner versus the native CLI over disposable real files."""
import argparse
import hashlib
import os
from pathlib import Path
import resource
import shlex
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time


def caller_cases(native, current, frozen):
    """Actual shell command with a local SSH adapter and real process/filesystem effects."""
    def function(source):
        return 'upload_remote_file() {' + source.split('upload_remote_file() {', 1)[1].split('\nusage() {', 1)[0]
    passed = []
    with tempfile.TemporaryDirectory(prefix='upload-caller-') as raw:
        root = Path(raw)
        staged = root / "private native Rīga 'quoted\npath"
        staged.mkdir(mode=0o700)
        tool = staged / 'finalizer'
        shutil.copyfile(native, tool); tool.chmod(0o755)
        script_dir = root/'compiler-adapter'
        local_tool = script_dir/'go/bin/arbuzas-deployment-validate-native'
        local_tool.parent.mkdir(parents=True)
        shutil.copyfile(native, local_tool); local_tool.chmod(0o755)
        old_tool = script_dir/'rust/target/release/arbuzas-deployment-validate'
        old_tool.parent.mkdir(parents=True)
        shutil.copyfile(native, old_tool); old_tool.chmod(0o755)
        payload = root / 'input'; payload.write_bytes(b'complete\x00\xff receipt\n' * 1024)
        def invoke(owner, destination, finalizer=None, source=None, limit=False, background=False, default=None, transport=None, cargo_failure=False):
            script = '''set -euo pipefail
shell_quote() { printf '%q' "$1"; }
remote_target() { printf owned; }
require_cmd() { :; }
cargo() { return "$CARGO_FAILURE"; }
build_deployment_validator() { return "$CARGO_FAILURE"; }
run_ssh() { if [[ -n "$TRANSFER_INPUT" ]]; then bash -euo pipefail -c "${@: -1}" < "$TRANSFER_INPUT"; else bash -euo pipefail -c "${@: -1}"; fi; }
'''+function(frozen if owner == 'old' else current)+'''
SCRIPT_DIR=$1; CARGO_FAILURE=$2; TRANSFER_INPUT=$3; shift 3
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$SCRIPT_DIR/go/bin/arbuzas-deployment-validate-native"
DEPLOYMENT_VALIDATE_REMOTE_TOOL=$1
upload_remote_file "$2" "$3" ${4+"$4"}
'''
            argv = ['/bin/bash', '-c', script, 'caller', str(script_dir), '19' if cargo_failure else '0', str(transport or ''), str(default or native), str(source or payload), str(destination)]
            if finalizer is not None: argv.append(str(finalizer))
            kwargs = dict(stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            if limit: kwargs['preexec_fn'] = lambda: resource.setrlimit(resource.RLIMIT_FSIZE, (16, 16))
            if background: return subprocess.Popen(argv, start_new_session=True, **kwargs)
            return subprocess.run(argv, timeout=10, **kwargs)
        for owner in ['old', 'native']:
            directory = root / owner; directory.mkdir()
            destination = directory / "Rīga 'quoted\nfile"
            result = invoke(owner, destination)
            assert result.returncode == 0, result.stderr
            assert destination.read_bytes() == payload.read_bytes() and destination.stat().st_mode & 0o7777 == 0o600
            assert destination.stat().st_uid == os.getuid() and not list(directory.glob('.arbuzas-upload.*'))
            passed.append(owner+' complete shell upload')
            before = destination.read_bytes(); destination.chmod(0o644)
            result = invoke(owner, destination, limit=True)
            assert result.returncode != 0 and destination.read_bytes() == before and destination.stat().st_mode & 0o7777 == 0o644
            assert not list(directory.glob('.arbuzas-upload.*'))
            assert invoke(owner, destination).returncode == 0 and destination.read_bytes() == before
            passed.append(owner+' actual short cat write and retry')
            for existing in [False, True]:
                target = directory / ('cancel-existing' if existing else 'cancel-absent')
                if existing: target.write_bytes(b'old complete file'); target.chmod(0o644)
                fifo = root / (owner+str(existing)+'.fifo'); os.mkfifo(fifo, 0o600)
                # The real receipt helper reads a regular complete source;
                # this transport adapter holds a partial incoming stream.
                process = invoke(owner, target, transport=fifo, background=True)
                writer = os.open(fifo, os.O_WRONLY)
                try:
                    os.write(writer, b'partial transfer')
                    deadline = time.monotonic()+5
                    while not any(p.stat().st_size for p in directory.glob('.arbuzas-upload.*/payload')):
                        assert process.poll() is None and time.monotonic() < deadline, 'No partial shell upload reached staging'
                        time.sleep(0.01)
                    os.killpg(process.pid, signal.SIGTERM)
                    process.communicate(timeout=5)
                    assert process.returncode != 0 and not list(directory.glob('.arbuzas-upload.*'))
                    assert target.read_bytes() == b'old complete file' if existing else not target.exists()
                    if existing: assert target.stat().st_mode & 0o7777 == 0o644
                finally:
                    os.close(writer)
                    if process.poll() is None: os.killpg(process.pid, signal.SIGTERM); process.wait(timeout=5)
                assert invoke(owner, target).returncode == 0 and target.read_bytes() == payload.read_bytes()
                passed.append(owner+' actual TERM during partial transfer and retry '+str(existing))
        for fault in ['short', 'same-length-corrupt']:
            received = root/fault
            received.write_bytes(b'partial' if fault=='short' else b'X'+payload.read_bytes()[1:])
            for owner in ['old','native']:
                target=root/(fault+'-'+owner); target.write_bytes(b'previous complete file'); target.chmod(0o644)
                result=invoke(owner,target,transport=received)
                if owner=='old':
                    assert result.returncode==0 and target.read_bytes()==received.read_bytes()
                else:
                    assert result.returncode!=0 and b'incomplete or changed' in result.stderr
                    assert target.read_bytes()==b'previous complete file' and target.stat().st_mode&0o7777==0o644
                assert not list(root.glob('.arbuzas-upload.*'))
                passed.append(owner+' actual receipt '+fault)
        destination=root/'cargo-failure'/'file'
        assert invoke('native',destination,cargo_failure=True).returncode!=0 and not destination.parent.exists()
        passed.append('native compiler failure before any remote writes')
        for name, receipt in [('empty', ''), ('invalid-length', '-1 '+'a'*64), ('invalid-digest', '18 '+'G'*64)]:
            # Deliberately malformed receipt adapter: only denial is asserted.
            local_tool.write_text('#!/bin/sh\nprintf %s '+shlex.quote(receipt)+'\n')
            local_tool.chmod(0o755)
            destination=root/('malformed-receipt-'+name)/'file'
            result=invoke('native',destination)
            assert result.returncode!=0 and b'invalid native upload receipt' in result.stderr, result.stderr
            assert not destination.parent.exists()
            passed.append('native malformed receipt before any remote writes '+name)
        shutil.copyfile(native, local_tool); local_tool.chmod(0o755)
        wrong_abi = root/'wrong-abi'
        wrong_abi.write_text('#!/bin/sh\nprintf "other commands only\\n"\n'); wrong_abi.chmod(0o755)
        for wrong in [root/'missing', wrong_abi]:
            destination = root / ('no-effects-'+wrong.name) / 'file'
            result = invoke('native', destination, finalizer=wrong)
            assert result.returncode != 0 and b'run install-config-tools first' in result.stderr
            assert not destination.parent.exists()
            passed.append('native before-write ABI denial '+wrong.name)
        destination = root/'fresh-staged-only'/'file'
        # A finite staged executable works even with the default install absent.
        result = invoke('native', destination, finalizer=tool, default=root/'uninstalled')
        assert result.returncode == 0 and destination.read_bytes() == payload.read_bytes()
        passed.append('native quoted private staged finalizer')
    return passed


def snapshot(root):
    rows = {}
    for p in sorted(root.rglob('*')):
        meta = p.lstat()
        value = os.readlink(p) if p.is_symlink() else p.read_bytes() if p.is_file() else None
        rows[p.relative_to(root).as_posix()] = (stat.S_IFMT(meta.st_mode), stat.S_IMODE(meta.st_mode), value)
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('native', type=Path)
    parser.add_argument('--deploy', type=Path)
    parser.add_argument('--frozen', type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[4]
    native = args.native.resolve()
    current = (args.deploy or repo/'tools/example.invalid/deploy.sh').read_text()
    source = (args.frozen.read_text() if args.frozen else
              subprocess.check_output(['git', 'show', 'b4b1aff2:tools/example.invalid/deploy.sh'], cwd=repo).decode())
    function = source.split('upload_remote_file() {', 1)[1].split('\nusage() {', 1)[0]
    oracle = function.split("<<'PY'\n", 1)[1].split('\nPY', 1)[0]
    cases = ('absent', 'existing', 'unicode', 'empty', 'destination-link', 'destination-dangling',
             'destination-directory', 'source-link', 'source-dangling', 'source-directory',
             'source-fifo', 'source-missing', 'staging-link', 'staging-missing', 'staging-file',
             'staging-mode', 'staging-special-mode', 'source-mode', 'source-special-mode',
             'truncation', 'same-length-corruption', 'invalid-length', 'invalid-digest', 'old-arity')
    with tempfile.TemporaryDirectory(prefix='deployment-upload-') as raw:
        base = Path(raw)
        old = base / 'frozen.py'
        old.write_text(oracle)
        for case in cases:
            results = []
            for executable in ([sys.executable, '-B', str(old)], [str(args.native.resolve()), 'upload-finalize']):
                root = base / 'owned'
                root.mkdir()
                stage = root / 'stage'
                stage.mkdir(mode=0o700)
                payload = stage / 'payload'
                payload.write_bytes(b'complete\x00\xff receipt\n')
                payload.chmod(0o600)
                expected = b'' if case=='empty' else payload.read_bytes()
                size = str(len(expected)); digest = hashlib.sha256(expected).hexdigest()
                destination = root / ('Rīga ° final' if case == 'unicode' else 'destination')
                outside = root / 'outside'
                outside.write_bytes(b'owned outside stays unchanged')
                outside.chmod(0o600)
                if case == 'existing':
                    destination.write_bytes(b'previous complete release')
                    destination.chmod(0o644)
                elif case == 'empty': payload.write_bytes(b'')
                elif case=='truncation': payload.write_bytes(expected[:4])
                elif case=='same-length-corruption':payload.write_bytes(b'X'+expected[1:])
                elif case=='invalid-length':size='-1'
                elif case=='invalid-digest':digest='G'*64
                elif case.startswith('destination-'):
                    if case == 'destination-directory': destination.mkdir()
                    else: destination.symlink_to(outside if case == 'destination-link' else root / 'missing')
                elif case.startswith('source-'):
                    payload.unlink()
                    if case == 'source-link': payload.symlink_to(outside)
                    elif case == 'source-dangling': payload.symlink_to(root / 'missing')
                    elif case == 'source-directory': payload.mkdir()
                    elif case == 'source-fifo': os.mkfifo(payload, 0o600)
                    elif case != 'source-missing':
                        payload.write_bytes(b'complete\x00\xff receipt\n')
                        payload.chmod(0o640 if case == 'source-mode' else 0o4600)
                elif case.startswith('staging-'):
                    if case == 'staging-mode': stage.chmod(0o750)
                    elif case == 'staging-special-mode': stage.chmod(0o4700)
                    else:
                        payload.unlink(); stage.rmdir()
                        if case == 'staging-link': stage.symlink_to(root, target_is_directory=True)
                        elif case == 'staging-file': stage.write_bytes(b'not a directory')
                before = snapshot(root)
                cli = executable + [str(stage), str(payload), str(destination)]
                is_native = executable[0]==str(native)
                if is_native and case!='old-arity':cli += [size,digest]
                result = subprocess.run(cli, capture_output=True, timeout=5)
                original_success = case in ('absent','existing','unicode','empty')
                receipt_hardening = case in ('truncation','same-length-corruption','invalid-length','invalid-digest','old-arity')
                assert (result.returncode == 0) == (original_success or (receipt_hardening and not is_native)), (case, result.stderr)
                assert not result.stdout, (case, result.stdout)
                if result.returncode: assert snapshot(root) == before, case
                else:
                    assert not payload.exists()
                    assert destination.read_bytes() == before['stage/payload'][2]
                    assert stat.S_IMODE(destination.stat().st_mode) == 0o600
                assert outside.read_bytes() == b'owned outside stays unchanged', case
                results.append(snapshot(root))
                shutil.rmtree(root)
            if not receipt_hardening:assert results[0] == results[1], case
        receipt = subprocess.check_output([str(native),'upload-receipt',str(old)])
        assert receipt.decode().strip()==str(old.stat().st_size)+' '+hashlib.sha256(old.read_bytes()).hexdigest()
    callers = caller_cases(native, current, source)
    print(f'PASS {len(cases)} actual old/native finalizer/receipt-hardening cases and {len(callers)} actual shell-expanded upload/cancellation/short-write/retry/preflight/staged-helper cases; SSH and Cargo are adapters, receipt/finalization helpers are real')


if __name__ == '__main__':
    main()
