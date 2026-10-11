#!/usr/bin/env python3
"""Real frozen/native metadata CLI and Cargo cache contracts, without app builds."""
import json
import hashlib
from datetime import datetime, timezone
import os
from pathlib import Path
import shutil
import signal
import select
import subprocess
import tempfile
import time

from legacy_source import materialize_legacy

ROOT = Path(__file__).resolve().parents[4]
FROZEN = os.environ.get('METADATA_LEGACY_REF', 'be01e299bf068e5805064776d05c5a6d93c10269')
FIELDS = ['COMMIT', 'BUILD_TIME', 'DIRTY', 'RELEASE_ID', 'SOURCE_SHA256']
CHECKS = 0
TIMINGS = {}


def run(args, cwd, env, timeout=20):
    started = time.monotonic()
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=timeout)
    result.elapsed = time.monotonic() - started
    return result


def check(condition, label):
    global CHECKS
    assert condition, label
    CHECKS += 1


def frozen(path):
    return subprocess.check_output(['git', 'show', f'{FROZEN}:{path}'], cwd=ROOT)


def proof_workload(base, workload, prefix):
    work = base / workload
    (work / 'scripts').mkdir(parents=True)
    (work / 'rust/src').mkdir(parents=True)
    (work / 'internal/web/static').mkdir(parents=True)
    script = work / 'scripts/ldflags.sh'
    old = work / 'scripts/legacy-ldflags.sh'
    script.write_bytes((ROOT / 'workloads' / workload / 'scripts/ldflags.sh').read_bytes())
    old.write_bytes(frozen(f'workloads/{workload}/scripts/ldflags.sh'))
    (work / 'rust/build.rs').write_bytes((ROOT / 'workloads' / workload / 'rust/build.rs').read_bytes())
    (work / 'rust/legacy-build.rs').write_bytes(frozen(f'workloads/{workload}/rust/build.rs'))
    (work / '.gitignore').write_text('rust/target/\n')
    (work / 'tracked.txt').write_text('baseline\n')
    (work / 'internal/web/static/index.html').write_text('<p>owned fixture</p>')
    shared = base / 'shared-web'
    shared.mkdir(exist_ok=True)
    (shared / 'transit.css').write_text('')
    (shared / 'transit.js').write_text('')
    (work / 'rust/Cargo.toml').write_text('[package]\nname="metadata-fixture"\nversion="0.1.0"\nedition="2021"\n[features]\nserver=[]\n')
    (work / 'rust/src/main.rs').write_text('fn main() {\n' + ''.join(
        f'print!("{{}}\\0", env!("{prefix}_{field}"));\n' for field in FIELDS) + '}\n')
    env = {k: v for k, v in os.environ.items() if not k.startswith(('ARBUZAS_RELEASE_', 'TRAIN_', 'SATIKSME_', 'CARGO_'))}
    clocks = base / 'clock'
    clocks.mkdir(exist_ok=True)
    date = clocks / 'date'
    date.write_text('#!/bin/sh\n[ "$1" = -u ] && [ "$2" = "+%Y-%m-%dT%H:%M:%SZ" ] || exit 99\nif [ "${METADATA_DATE_SIGNAL:-}" = TERM ]; then kill -TERM $$; fi\nprintf "%s\\n" "$METADATA_CLOCK"\nexit "${METADATA_DATE_EXIT:-0}"\n')
    date.chmod(0o755)
    env.update(PATH=f'{clocks}:{env["PATH"]}', METADATA_CLOCK='2026-09-30T01:02:03Z', TZ='Pacific/Honolulu')
    probe = 'import os,json,sys;print(json.dumps({"values":{k:os.environ.get(sys.argv[1]+"_"+k) for k in '+repr(FIELDS)+'},"args":sys.argv[2:],"cwd":os.getcwd(),"startup":os.environ.get("METADATA_STARTUP_COUNT")},ensure_ascii=False))'
    command = ['--rust', shutil.which('python3'), '-c', probe, prefix, '', 'a b', 'Rīga 🦀', '$literal', 'line\nnext']

    def pair(label, extra=None, arguments=None):
        scenario = env | (extra or {})
        args = command if arguments is None else arguments
        before = run(['bash', str(old), *args], work, scenario)
        after = run(['bash', str(script), *args], work, scenario)
        check(before.returncode == after.returncode, f'{prefix} {label} exit: {before.returncode}/{after.returncode}: {before.stderr!r}/{after.stderr!r}')
        check(before.stdout == after.stdout, f'{prefix} {label} stdout: {before.stdout!r}/{after.stdout!r}')
        check(not list((work / 'rust/target').glob('.metadata.*')), f'{prefix} {label} temporary cleanup')
        if arguments is None:
            check(before.stderr == after.stderr, f'{prefix} {label} stderr: {before.stderr!r}/{after.stderr!r}')
            return json.loads(after.stdout)['values']
        return before, after

    defaults = pair('no git')
    check(defaults == dict(zip(FIELDS, ['nogit', env['METADATA_CLOCK'], 'unknown', 'unknown', 'unknown'])), f'{prefix} no-git defaults')
    for dirty in ['clean', 'dirty', 'unknown', 'false', '0', 'no', 'False', 'yes', ' DIRTY ', '不明']:
        values = pair(f'dirty {dirty}', {'ARBUZAS_RELEASE_SOURCE_COMMIT': 'release🦀', 'ARBUZAS_RELEASE_SOURCE_DIRTY': dirty})
        check(values['DIRTY'] == (dirty if dirty in ['clean', 'dirty', 'unknown'] else 'clean' if dirty in ['false', '0', 'no'] else 'dirty'), f'{prefix} normalization {dirty}')
    pair('explicit empty', {name: '' for name in ['ARBUZAS_RELEASE_SOURCE_COMMIT', 'ARBUZAS_RELEASE_SOURCE_DIRTY', 'ARBUZAS_RELEASE_ID', 'ARBUZAS_RELEASE_SOURCE_SHA256']})
    pair('Unicode/env/override', {'ARBUZAS_RELEASE_SOURCE_COMMIT': 'a\nRīga', 'ARBUZAS_RELEASE_SOURCE_DIRTY': 'clean', 'ARBUZAS_RELEASE_ID': 'r-🦀 " $ `', 'ARBUZAS_RELEASE_SOURCE_SHA256': 'a'*64, f'{prefix}_COMMIT': 'must-overwrite', f'{prefix}_BUILD_TIME': 'must-overwrite'})
    startup = work / 'startup.sh'
    startup.write_text('export METADATA_STARTUP_COUNT=$((${METADATA_STARTUP_COUNT:-0}+1))\n')
    pair('inherited Bash startup once', {'BASH_ENV': str(startup)})
    actual_env = env | {'PATH': os.environ['PATH']}
    started = datetime.now(timezone.utc)
    actual_old = run(['bash', str(old), *command], work, actual_env)
    actual_native = run(['bash', str(script), *command], work, actual_env)
    ended = datetime.now(timezone.utc)
    old_values = json.loads(actual_old.stdout)['values']; new_values = json.loads(actual_native.stdout)['values']
    check(actual_old.returncode == actual_native.returncode == 0, f'{prefix} actual clock exits')
    for values in [old_values, new_values]:
        observed = datetime.strptime(values['BUILD_TIME'], '%Y-%m-%dT%H:%M:%SZ').replace(tzinfo=timezone.utc)
        check(int(started.timestamp()) <= observed.timestamp() <= ended.timestamp(), f'{prefix} real UTC under non-UTC TZ')
    check({k:v for k,v in old_values.items() if k != 'BUILD_TIME'} == {k:v for k,v in new_values.items() if k != 'BUILD_TIME'}, f'{prefix} real UTC other fields')
    for args in [[], ['--rust'], ['--go'], ['--rust', '/nonexistent-metadata-fixture'], ['--rust', shutil.which('python3'), '-c', 'raise SystemExit(37)']]:
        before, after = pair(f'CLI {args}', arguments=args)
        if not args or args == ['--rust'] or args == ['--go']:
            check(before.stderr.replace(str(old).encode(), b'SCRIPT') == after.stderr.replace(str(script).encode(), b'SCRIPT'), f'{prefix} usage')
    pair('clock failure precedes usage', {'METADATA_DATE_EXIT': '23'}, [])
    before, after = pair('clock signal precedes usage', {'METADATA_DATE_SIGNAL': 'TERM'}, [])
    check(before.returncode == after.returncode == 143, f'{prefix} exact clock signal exit')
    raw = work / 'raw-script'
    raw.write_text('printf "fallback:%s\\n" "$1"\nexit 19\n')
    raw.chmod(0o755)
    pair('Bash ENOEXEC contract', arguments=['--rust', str(raw), 'argv 🦀'])
    pair('not executable', arguments=['--rust', str(work / 'tracked.txt')])

    tools = work / 'no-rustc'
    tools.mkdir()
    for name in ['bash', 'dirname', 'mkdir', 'mktemp', 'rm', 'git', 'date']:
        (tools / name).symlink_to(date if name == 'date' else shutil.which(name))
    no_compiler = env | {'PATH': str(tools)}
    before = run(['bash', str(old), *command], work, no_compiler)
    after = run(['bash', str(script), *command], work, no_compiler)
    check(before.returncode == 0 and after.returncode == 127 and b'rustc' in after.stderr, f'{prefix} explicit rustc practicality ceiling')
    check(not list((work / 'rust/target').glob('.metadata.*')), f'{prefix} compiler failure cleanup')
    target = work / 'rust/target'
    target.chmod(0o500)
    try:
        before = run(['bash', str(old), *command], work, env)
        after = run(['bash', str(script), *command], work, env)
        check(before.returncode == 0 and after.returncode != 0 and b'mktemp' in after.stderr, f'{prefix} explicit writable-target practicality ceiling')
    finally:
        target.chmod(0o700)
    for args in [['git', 'init', '-q'], ['git', 'config', 'user.email', 'user@example.invalid'], ['git', 'config', 'user.name', 'fixture']]:
        check(run(args, work, env).returncode == 0, f'{prefix} git setup')
    unborn = pair('unborn Git')
    check(unborn['COMMIT'] == 'nogit' and unborn['DIRTY'] == 'dirty', f'{prefix} unborn Git')
    check(run(['git', 'add', '.'], work, env).returncode == 0, f'{prefix} git add')
    check(run(['git', 'commit', '-qm', 'owned baseline'], work, env).returncode == 0, f'{prefix} git commit')
    head = subprocess.check_output(['git', 'rev-parse', '--short=12', 'HEAD'], cwd=work).decode().strip()
    values = pair('clean Git')
    check(values['COMMIT'] == head and values['DIRTY'] == 'clean', f'{prefix} Git identity')
    pair('partial commit', {'ARBUZAS_RELEASE_SOURCE_COMMIT': 'override'})
    pair('partial dirty', {'ARBUZAS_RELEASE_SOURCE_DIRTY': 'false'})
    (work / 'untracked.txt').write_text('untracked\n')
    check(pair('untracked Git')['DIRTY'] == 'clean', f'{prefix} untracked not dirty')
    (work / 'tracked.txt').write_text('modified\n')
    check(pair('tracked Git')['DIRTY'] == 'dirty', f'{prefix} tracked dirty')
    check(run(['git', 'add', 'tracked.txt'], work, env).returncode == 0, f'{prefix} stage')
    check(pair('staged Git')['DIRTY'] == 'dirty', f'{prefix} staged dirty')
    run(['git', 'reset', '--hard', '-q', 'HEAD'], work, env)
    run(['git', 'checkout', '--detach', '-q'], work, env)
    check(pair('detached Git')['COMMIT'] == head, f'{prefix} detached identity')

    # Actual Cargo artifact readback: exact source owner, minimal real crate, no mocks.
    cargo = shutil.which('cargo')
    readings = []
    native_build = ROOT / 'workloads' / workload / 'rust/build.rs'
    if prefix in ('SATIKSME', 'TRAIN'):
        native_build = ROOT / 'workloads' / workload / 'rust/server/build.rs'
    for label, launcher, source in [('old', old, work / 'rust/legacy-build.rs'), ('native', script, native_build)]:
        (work / 'rust/build.rs').write_bytes(source.read_bytes())
        target = base / f'{workload}-{label}-cargo'
        cli = ['--rust', cargo, 'build', '--manifest-path', str(work / 'rust/Cargo.toml'), '--target-dir', str(target), '--features', 'server', '-j1']
        if prefix in ('SATIKSME', 'TRAIN') and label == 'native':
            # The launcher compiles the root build script as its wrapper. Cargo then
            # runs the server member's build script, which owns the five env values.
            (work / 'rust/build.rs').write_bytes((ROOT / 'workloads' / workload / 'rust/build.rs').read_bytes())
            member = work / 'rust/server'
            (member / 'src').mkdir(parents=True)
            (member / 'build.rs').write_bytes(source.read_bytes())
            (member / 'src/main.rs').write_text((work / 'rust/src/main.rs').read_text())
            features = '\n[features]\nserver=[]\n' if prefix == 'SATIKSME' else '\n'
            (member / 'Cargo.toml').write_text(f'[package]\nname="metadata-fixture"\nversion="0.1.0"\nedition="2021"{features}')
            (work / 'rust/Cargo.toml').write_text('[workspace]\nresolver="3"\nmembers=["server"]\ndefault-members=["server"]\n')
            cli = ['--rust', cargo, 'build', '--manifest-path', str(work / 'rust/Cargo.toml'), '--target-dir', str(target), '-p', 'metadata-fixture', '-j1']
            if prefix == 'SATIKSME':
                cli[7:7] = ['--features', 'server']
        executable = target / 'debug/metadata-fixture'
        def build(clock):
            response = run(['bash', str(launcher), *cli], work, env | {'METADATA_CLOCK': clock, 'ARBUZAS_RELEASE_SOURCE_COMMIT': 'fixture-source', 'ARBUZAS_RELEASE_SOURCE_DIRTY': 'clean'})
            check(response.returncode == 0, f'{prefix} Cargo {label}: {response.stderr.decode()}')
            check(not list((work / 'rust/target').glob('.metadata.*')), f'{prefix} Cargo temporary cleanup')
            return subprocess.check_output([str(executable)]), executable.stat().st_mtime_ns
        first = build(env['METADATA_CLOCK'])
        warm = build(env['METADATA_CLOCK'])
        check(first == warm, f'{prefix} Cargo {label} unchanged timestamp is cached')
        changed = build('2026-09-30T01:02:04Z')
        check(first[0] != changed[0] and first[1] != changed[1], f'{prefix} Cargo {label} timestamp invalidates')
        readings.append([first[0].decode(), changed[0].decode()])
        # Direct Cargo still uses old dev/unknown defaults and same env override rules.
        direct_cmd = [cargo, 'build', '--manifest-path', str(work / 'rust/Cargo.toml'), '--target-dir', str(target), '--features', 'server', '-j1']
        if prefix in ('SATIKSME', 'TRAIN') and label == 'native':
            direct_cmd = [cargo, 'build', '--manifest-path', str(work / 'rust/Cargo.toml'), '--target-dir', str(target), '-p', 'metadata-fixture', '-j1']
            if prefix == 'SATIKSME':
                direct_cmd[6:6] = ['--features', 'server']
        direct = run(direct_cmd, work, env)
        check(direct.returncode == 0, f'{prefix} direct Cargo')
        check(subprocess.check_output([str(executable)]).decode().split('\0')[:-1] == ['dev', 'unknown', 'unknown', 'unknown', 'unknown'], f'{prefix} direct Cargo defaults')
    check(readings[0] == readings[1], f'{prefix} frozen/native real artifact parity')
    # Restore candidate build script after old Cargo fixtures.
    (work / 'rust/build.rs').write_bytes((ROOT / 'workloads' / workload / 'rust/build.rs').read_bytes())
    for label, launcher in [('old', old), ('native', script)]:
        started = time.monotonic()
        response = run(['bash', str(launcher), *command], work, env)
        check(response.returncode == 0, f'{prefix} timing')
        TIMINGS[f'{prefix}_{label}_milliseconds'] = round((time.monotonic() - started) * 1000, 2)
        # Exec PID is preserved; signal reaches the real child and leaves no adapter.
        child = subprocess.Popen(['bash', str(launcher), '--rust', shutil.which('python3'), '-u', '-c', 'import os,time;print(os.getpid(),flush=True);time.sleep(60)'], cwd=work, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            ready, _, _ = select.select([child.stdout], [], [], 5)
            seen = child.stdout.readline() if ready else b''
            check(seen.strip() == str(child.pid).encode(), f'{prefix} {label} exec PID {seen!r}/{child.pid}')
            child.send_signal(signal.SIGTERM)
            check(child.wait(timeout=2) == -signal.SIGTERM, f'{prefix} {label} child signal')
        finally:
            if child.poll() is None:
                child.terminate(); child.wait(timeout=2)
        check(not list((work / 'rust/target').glob('.metadata.*')), f'{prefix} {label} signal cleanup')

    if prefix in ('SATIKSME', 'TRAIN'):
        native_target = base / f'{workload}-native-cargo'
        native_bin = native_target / 'debug/metadata-fixture'
        feature = ['--features', 'server'] if prefix == 'SATIKSME' else []
        def compiled(extra, feature=feature):
            response = run([cargo, 'build', '--manifest-path', str(work / 'rust/Cargo.toml'), '--target-dir', str(native_target), '-p', 'metadata-fixture', *feature, '-j1'], work, env | extra)
            check(response.returncode == 0, f'{prefix} compiled edge: {response.stderr.decode()}')
            return subprocess.check_output([str(native_bin)]).decode('utf-8', 'surrogateescape').split('\0')[:-1]
        key = f'{prefix}_COMMIT'
        check(compiled({key: ''})[0] == '', f'{prefix} compiled empty commit')
        check(compiled({key: 'Rīga 🦀'})[0] == 'Rīga 🦀', f'{prefix} compiled Unicode commit')
        check(compiled({key: 'line1\nline2'})[0] == 'line1', f'{prefix} compiled newline commit')
        check(compiled({key: bytes([0xff]).decode('utf-8', 'surrogateescape')})[0] == 'dev', f'{prefix} compiled non-UTF8 commit')
        check(compiled({key: 'marker-runtime-a'})[0] == 'marker-runtime-a', f'{prefix} compiled marker')
        check(subprocess.check_output([str(native_bin)], env=env | {key: 'marker-runtime-changed'}).decode().split('\0')[0] == 'marker-runtime-a', f'{prefix} runtime override stays baked')
        check(subprocess.check_output([str(native_bin)], env=env).decode().split('\0')[0] == 'marker-runtime-a', f'{prefix} unset runtime stays baked')
    if prefix == 'TRAIN':
        train_isolation(base, cargo, env)
    if prefix == 'SATIKSME':
        # The retained real enrollment executable has no custom metadata stamp.
        # Even explicit wrapper metadata must not alter its build or help contract.
        source = materialize_legacy(base / 'go-legacy', FROZEN)
        binaries = []
        for label, launcher in [('old', old), ('native', script)]:
            binary = base / f'enrollment-{label}'
            response = run(['bash', str(launcher), '--rust', shutil.which('go'), 'build', '-o', str(binary), './cmd/chat-analyzer-session'], source, env | {'CGO_ENABLED':'0'}, timeout=60)
            check(response.returncode == 0, f'retained enrollment build {label}: {response.stderr.decode()}')
            help_output = run([str(binary), '-h'], source, env)
            check(help_output.returncode == 0 and b'validate-only' in help_output.stderr and b'list-dialogs' in help_output.stderr, f'retained enrollment help {label}')
            build_info = subprocess.check_output(['go', 'version', '-m', str(binary)]).decode().splitlines()[1:]
            binaries.append((hashlib.sha256(binary.read_bytes()).hexdigest(), build_info))
        check(binaries[0] == binaries[1], 'retained Go enrollment exact binary/metadata parity')
        TIMINGS['retained_Go_enrollment_sha256'] = binaries[0][0]


def train_isolation(base, cargo, env):
    work = base / 'train-iso'
    rust = work / 'rust'
    (rust / 'src').mkdir(parents=True)
    (rust / 'server/src').mkdir(parents=True)
    static = work / 'internal/web/static'
    static.mkdir(parents=True)
    (static / 'kept.js').write_text('asset')
    (rust / 'build.rs').write_bytes((ROOT / 'workloads/train-bot/rust/build.rs').read_bytes())
    (rust / 'server/build.rs').write_bytes((ROOT / 'workloads/train-bot/rust/server/build.rs').read_bytes())
    (rust / 'src/lib.rs').write_text('pub fn marker() -> i32 { 250 }\n')
    (rust / 'server/src/main.rs').write_text(
        'fn main() {\n'
        '    print!("{}\\0{}\\0{}\\0{}\\0{}\\0{}\\0", train_lib::marker(), env!("TRAIN_COMMIT"), env!("TRAIN_BUILD_TIME"), env!("TRAIN_DIRTY"), env!("TRAIN_RELEASE_ID"), env!("TRAIN_SOURCE_SHA256"));\n'
        '}\n')
    (rust / 'Cargo.toml').write_text('[workspace]\nresolver="3"\nmembers=[".", "server"]\ndefault-members=[".", "server"]\n\n[package]\nname="train-lib"\nversion="0.1.0"\nedition="2021"\n')
    (rust / 'server/Cargo.toml').write_text('[package]\nname="train-server-fixture"\nversion="0.1.0"\nedition="2021"\nautobins=false\n\n[dependencies]\ntrain-lib={ path = ".." }\n\n[[bin]]\nname="train-server-fixture"\npath="src/main.rs"\n')
    target = base / 'train-iso-target'
    fields = ['TRAIN_COMMIT', 'TRAIN_BUILD_TIME', 'TRAIN_DIRTY', 'TRAIN_RELEASE_ID', 'TRAIN_SOURCE_SHA256']
    baseline = {
        'TRAIN_COMMIT': 'marker-a',
        'TRAIN_BUILD_TIME': '2026-01-01T00:00:00Z',
        'TRAIN_DIRTY': 'clean',
        'TRAIN_RELEASE_ID': 'release-a',
        'TRAIN_SOURCE_SHA256': 'ab' * 32,
    }
    exe = target / 'debug/train-server-fixture'

    def artifacts(extra):
        response = run([cargo, 'build', '--manifest-path', str(rust / 'Cargo.toml'), '--target-dir', str(target), '--message-format=json', '-j1'], work, env | baseline | extra, timeout=180)
        check(response.returncode == 0, f'TRAIN isolation build: {response.stderr.decode()[-1800:]}')
        rows = []
        for line in response.stdout.splitlines():
            if not line.startswith(b'{'):
                continue
            message = json.loads(line)
            if message.get('reason') == 'compiler-artifact':
                rows.append(message)
        return rows

    def pick(rows, package, kind):
        found = [row for row in rows if kind in row.get('target', {}).get('kind', []) and (row.get('package_id', '').startswith(package + ' ') or row.get('package_id', '').startswith(package + '@') or f'#{package}@' in row.get('package_id', ''))]
        check(len(found) == 1, f'TRAIN isolation {package} {kind} count {len(found)}')
        return found[0]

    def library(row):
        path = next(name for name in row['filenames'] if name.endswith('.rlib'))
        return path, hashlib.sha256(Path(path).read_bytes()).hexdigest()

    def produced():
        return subprocess.check_output([exe]).decode().split('\0')[:-1]

    first = artifacts({})
    lib_path, lib_hash = library(pick(first, 'train-lib', 'lib'))
    member = pick(first, 'train-server-fixture', 'bin')
    exe_path, exe_hash = member['executable'], hashlib.sha256(Path(member['executable']).read_bytes()).hexdigest()
    check(produced() == ['250', *[baseline[name] for name in fields]], 'TRAIN isolation prints 250 and baked fields')
    again = artifacts({})
    check(pick(again, 'train-lib', 'lib')['fresh'] is True and pick(again, 'train-server-fixture', 'bin')['fresh'] is True, 'TRAIN isolation repeat fresh')
    check(library(pick(again, 'train-lib', 'lib')) == (lib_path, lib_hash), 'TRAIN isolation repeat library path/hash')
    check(pick(again, 'train-server-fixture', 'bin')['executable'] == exe_path and hashlib.sha256(Path(exe_path).read_bytes()).hexdigest() == exe_hash, 'TRAIN isolation repeat executable path/hash')
    replacements = {
        'TRAIN_COMMIT': 'marker-b',
        'TRAIN_BUILD_TIME': '2026-01-01T00:00:01Z',
        'TRAIN_DIRTY': 'dirty',
        'TRAIN_RELEASE_ID': 'release-b',
        'TRAIN_SOURCE_SHA256': 'cd' * 32,
    }
    for index, (name, value) in enumerate(replacements.items()):
        if index:
            restored = artifacts({})
            path, digest = library(pick(restored, 'train-lib', 'lib'))
            check(pick(restored, 'train-lib', 'lib')['fresh'] is True and path == lib_path and digest == lib_hash, f'TRAIN isolation {name} baseline library')
            check(produced() == ['250', *[baseline[field] for field in fields]], f'TRAIN isolation {name} baseline output')
        rows = artifacts({name: value})
        path, digest = library(pick(rows, 'train-lib', 'lib'))
        rebuilt = pick(rows, 'train-server-fixture', 'bin')
        check(pick(rows, 'train-lib', 'lib')['fresh'] is True and path == lib_path and digest == lib_hash, f'TRAIN isolation {name} library fresh')
        check(rebuilt['fresh'] is False and rebuilt['executable'] == exe_path, f'TRAIN isolation {name} member rebuilt')
        expect = [baseline[field] for field in fields]
        expect[fields.index(name)] = value
        check(produced() == ['250', *expect], f'TRAIN isolation {name} output')
    check(artifacts({'TRAIN_COMMIT': ''}) and produced()[1] == '', 'TRAIN isolation explicit empty commit')
    artifacts({'TRAIN_COMMIT': 'Rīga 🦀'})
    check(produced()[1] == 'Rīga 🦀', 'TRAIN isolation Unicode commit')
    artifacts({'TRAIN_COMMIT': 'line1\nline2'})
    check(produced()[1] == 'line1', 'TRAIN isolation newline commit')
    artifacts({'TRAIN_COMMIT': bytes([0xff]).decode('utf-8', 'surrogateescape')})
    check(produced()[1] == 'dev', 'TRAIN isolation non-UTF8 commit')
    artifacts({'TRAIN_COMMIT': 'marker-runtime-a'})
    check(produced()[1] == 'marker-runtime-a', 'TRAIN isolation baked A')
    check(subprocess.check_output([exe], env=env | {'TRAIN_COMMIT': 'marker-runtime-b'}).decode().split('\0')[1] == 'marker-runtime-a', 'TRAIN isolation conflicting runtime stays baked')
    check(subprocess.check_output([exe], env=env).decode().split('\0')[1] == 'marker-runtime-a', 'TRAIN isolation unset runtime stays baked')
    direct = run([cargo, 'build', '--manifest-path', str(rust / 'Cargo.toml'), '--target-dir', str(target), '-j1'], work, env, timeout=180)
    check(direct.returncode == 0, f'TRAIN isolation direct: {direct.stderr.decode()[-800:]}')
    check(produced()[1:] == ['dev', 'unknown', 'unknown', 'unknown', 'unknown'], 'TRAIN isolation direct defaults')
    restored = artifacts({})
    path, digest = library(pick(restored, 'train-lib', 'lib'))
    check(pick(restored, 'train-lib', 'lib')['fresh'] is True and path == lib_path and digest == lib_hash, 'TRAIN isolation pre-edit baseline library')
    check(produced() == ['250', *[baseline[field] for field in fields]], 'TRAIN isolation pre-edit baseline output')
    (rust / 'src/lib.rs').write_text('pub fn marker() -> i32 { 251 }\n')
    changed = artifacts({})
    check(pick(changed, 'train-lib', 'lib')['fresh'] is False and pick(changed, 'train-server-fixture', 'bin')['fresh'] is False, 'TRAIN isolation export invalidates library and member')
    check(produced() == ['251', *[baseline[field] for field in fields]], 'TRAIN isolation executes 251 with unchanged metadata')


def main():
    with tempfile.TemporaryDirectory(prefix='build-metadata-owned-Rīga-🦀-') as directory:
        base = Path(directory)
        for workload, prefix in [('satiksme-bot', 'SATIKSME'), ('train-bot', 'TRAIN')]:
            proof_workload(base, workload, prefix)
    receipt = ROOT / 'output/rust-migration/build-metadata-proof.json'
    receipt.parent.mkdir(parents=True, exist_ok=True)
    receipt.write_text(json.dumps({'checks': CHECKS, 'frozen': FROZEN, 'timings': TIMINGS, 'production_effects': False}, indent=2) + '\n')
    receipt.chmod(0o600)
    print(f'PASS {CHECKS} actual frozen/native CLI, Git, Cargo artifact/cache and child-lifecycle checks')
    print(json.dumps(TIMINGS, sort_keys=True))


if __name__ == '__main__':
    main()
