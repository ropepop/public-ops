"""Frozen deployment callers versus native CLI; root paths use private mounts only."""
import argparse
import copy
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tempfile

BASELINE = 'af78e96f'
UNSET = object()
PORT = '28443'
OLD_IMAGE = 'ghcr.io/ylianst/meshcentral:1.2.6-slim@sha256:48f9cb31bd1e9209b043f30c2a70a0eac1595d330b1a71ab04551eefc03347e3'
IMAGE = 'example.invalid/meshcentral-1.3.0-node24.22.1:fixture'
CONFIG = {'settings': {'tlsOffload': False, 'allowFraming': False, 'allowLoginToken': False,
    'sessionTime': 60, 'maxInvalidLogin': {'time': 10, 'count': 5, 'coolofftime': 30},
    'maxInvalid2fa': {'time': 10, 'count': 5, 'coolofftime': 30}},
    'domains': {'': {'newAccounts': False, 'userSessionIdleTimeout': 30,
        'passwordRequirements': {'min': 14, 'banCommonPasswords': False,
        'loginTokens': False, 'force2factor': False, 'otp2factor': True}}}}
PRIVATE = [Path('/etc/example.invalid/env/meshcentral.env'), Path('/etc/example.invalid/env/meshcentral-config.json'),
    Path('/etc/example.invalid/secrets/meshcentral/cloudflare-api-token'),
    Path('/etc/example.invalid/secrets/meshcentral/webserver-cert-private.key')]
ROOTS = [Path('/srv/example.invalid/meshcentral') / name for name in ['data', 'files', 'web', 'backups']]
MOUNTS = [('/opt/meshcentral/meshcentral-' + name, '/srv/example.invalid/meshcentral/' + name, True)
    for name in ['data', 'files', 'web', 'backups']] + [
    ('/opt/meshcentral/meshcentral-data/config.json', str(PRIVATE[1]), False),
    ('/opt/meshcentral/meshcentral-data/webserver-cert-public.crt', '/etc/example.invalid/secrets/meshcentral/webserver-cert-public.crt', False),
    ('/opt/meshcentral/meshcentral-data/webserver-cert-private.key', str(PRIVATE[3]), False)]
INSPECT = [{'Config': {'User': '0:0', 'Image': IMAGE,
    'Entrypoint': ['/bin/bash', '-lc', 'umask 077; exec /bin/bash /opt/meshcentral/entrypoint.sh']},
    'HostConfig': {'ReadonlyRootfs': True, 'Privileged': False, 'CapDrop': ['ALL'],
    'SecurityOpt': ['no-new-privileges:true'], 'PidsLimit': 256,
    'LogConfig': {'Type': 'local', 'Config': {'max-file': '3', 'max-size': '10m'}},
    'Tmpfs': {'/tmp': 'rw,noexec,nosuid,nodev,size=32m'}},
    'Mounts': [{'Destination': dest, 'Source': source, 'RW': rw} for dest, source, rw in MOUNTS],
    'NetworkSettings': {'Networks': {'arbuzas_meshcentral_private': {}},
    'Ports': {'28443/tcp': [{'HostIp': '0.0.0.0', 'HostPort': PORT}]}}}]


def capture(root, source, native, legacy=False):
    function = re.search(r'^validate_remote_meshcentral_workload_health\(\) \{\n.*?(?=^[A-Za-z_][A-Za-z0-9_]*\(\) \{|\Z)', source, re.M | re.S)
    assert function
    output = root / ('legacy' if legacy else 'native' if native else 'frozen')
    output.mkdir()
    release = output / 'release'
    release.mkdir()
    if native and not legacy:
        recipe = release / 'infra/example.invalid/docker/images/meshcentral.Dockerfile'
        recipe.parent.mkdir(parents=True)
        recipe.write_text('public image recipe\n')
    driver = output / 'capture.sh'
    driver.write_text('''set -eu
out=$1
DEPLOYMENT_VALIDATE_REMOTE_TOOL=$2
ARBUZAS_MESHCENTRAL_HOSTNAME=mesh.fixture.invalid
ARBUZAS_MESHCENTRAL_HOST_PORT=28443
validate_remote_running_services() { :; }
capture() { printf '%s\n' "$3" > "$out/$2"; }
validate_remote_probe() { capture "$@"; }
validate_remote_host_probe() { capture "$@"; }
validate_remote_root_probe() { capture "$@"; }
''' + function.group() + '\nvalidate_remote_meshcentral_workload_health ' + str(release) + '\n')
    subprocess.run(['bash', str(driver), str(output), native], check=True, capture_output=True)
    return {name: (output / ('MeshCentral ' + name)).read_text()
        for name in ['private state and policy', 'container boundary']}


def path_set(value, path, replacement):
    for key in path[:-1]:
        value = value[key]
    value[path[-1]] = replacement


def run_script(script, root, payload=UNSET, umask='0077', image=IMAGE, node='v24.22.1'):
    env = dict(os.environ, PATH=str(root / 'bin') + ':' + os.environ['PATH'],
        MESH_INSPECT=str(root / 'inspect.json'), MESH_UMASK=umask, MESH_NODE_VERSION=node, MESH_EXPECTED_IMAGE=image)
    if payload is not UNSET:
        (root / 'inspect.json').write_text(json.dumps(payload))
    return subprocess.run(['bash', '-euc', 'compose() { if [[ $1 == config ]]; then printf "%s\\n" "$MESH_EXPECTED_IMAGE"; else printf "%s\\n" owned-container; fi; };\n' + script],
        env=env, capture_output=True, timeout=10)


def check(name, scripts, root, allowed, payload=UNSET, umask='0077', prefix=None):
    def state_snapshot():
        paths = list(PRIVATE)
        for parent in ROOTS:
            paths.append(parent)
            for directory, dirs, files in os.walk(parent, followlinks=False):
                paths.extend(Path(directory) / name for name in dirs + files)
        return {str(path): (info.st_mode, info.st_uid, info.st_gid, info.st_ino, info.st_nlink,
            info.st_size, info.st_mtime_ns,
            hashlib.sha256(path.read_bytes()).hexdigest() if stat.S_ISREG(info.st_mode) else None)
            for path in paths if path.exists() or path.is_symlink()
            for info in [path.lstat()]}
    before = state_snapshot() if payload is UNSET and os.geteuid() == 0 else None
    results = []
    for owner in ['frozen', 'native']:
        selected = copy.deepcopy(payload) if payload is not UNSET else payload
        for container in selected if owner == 'frozen' and isinstance(selected, list) else []:
            if isinstance(container, dict) and isinstance(container.get('Config'), dict) and container['Config'].get('Image') == IMAGE:
                container['Config']['Image'] = OLD_IMAGE
        results.append(run_script(scripts[owner], root, selected, umask))
    if before is not None:
        assert state_snapshot() == before, (name, 'validation changed private state metadata')
    for owner, result in zip(['frozen', 'native'], results):
        assert (result.returncode == 0) == allowed, (name, owner, result.returncode, result.stderr)
        assert result.stdout == b'', (name, owner, result.stdout)
        if prefix is not None:
            assert result.stderr.startswith(prefix.encode()), (name, owner, result.stderr)
    return {'case': name, 'allowed': allowed, 'frozen_rc': results[0].returncode,
        'native_rc': results[1].returncode}


def inspect_cases(scripts, root):
    result = [check('configured container', scripts, root, True, INSPECT)]
    mutations = [
        (['Config', 'User'], 'root', 'explicit root'),
        (['Config', 'Image'], 'example.invalid/meshcentral:wrong-runtime', 'image pin'),
        (['Config', 'Entrypoint'], ['/bin/bash', '/opt/meshcentral/entrypoint.sh'], 'umask entrypoint'),
        (['HostConfig', 'ReadonlyRootfs'], False, 'writable filesystem'),
        (['HostConfig', 'ReadonlyRootfs'], 1, 'numeric readonly'),
        (['HostConfig', 'Privileged'], True, 'privileged'),
        (['HostConfig', 'Privileged'], 0, 'numeric privileged'),
        (['HostConfig', 'CapDrop'], [], 'capabilities'),
        (['HostConfig', 'CapDrop'], ['ALL', 'NET_ADMIN'], 'extra capabilities'),
        (['HostConfig', 'SecurityOpt'], [], 'missing no new privileges'),
        (['HostConfig', 'PidsLimit'], 257, 'process limit'),
        (['HostConfig', 'PidsLimit'], '256', 'string process limit'),
        (['HostConfig', 'LogConfig', 'Type'], 'json-file', 'logging driver'),
        (['HostConfig', 'LogConfig', 'Config'], {'max-size': '10m'}, 'unbounded files'),
        (['HostConfig', 'LogConfig', 'Config'], {'max-file': '3', 'max-size': '10m', 'extra': '1'}, 'extra logging setting'),
        (['HostConfig', 'Tmpfs'], {'/tmp': 'rw,nosuid,nodev'}, 'executable tmpfs'),
        (['HostConfig', 'Tmpfs'], {'/tmp': 'rw,noexec,nosuid,nodev', '/other': 'rw'}, 'extra tmpfs'),
        (['NetworkSettings', 'Networks'], {}, 'missing network'),
        (['NetworkSettings', 'Networks'], {'arbuzas_meshcentral_private': {}, 'other': {}}, 'extra network'),
        (['NetworkSettings', 'Ports'], {}, 'missing HTTPS'),
        (['NetworkSettings', 'Ports'], {'28443/tcp': [{'HostPort': '8443'}]}, 'wrong HTTPS port'),
        (['NetworkSettings', 'Ports'], {'28443/tcp': [{'HostPort': 28443}]}, 'numeric HTTPS port'),
        (['NetworkSettings', 'Ports'], {'28443/tcp': [{'HostPort': PORT}], '80/tcp': [{'HostPort': '80'}]}, 'extra public port'),
    ]
    for path, value, name in mutations:
        payload = copy.deepcopy(INSPECT)
        path_set(payload[0], path, value)
        result.append(check(name, scripts, root, False, payload))
    for index, (_, _, rw) in enumerate(MOUNTS):
        payload = copy.deepcopy(INSPECT)
        payload[0]['Mounts'][index]['RW'] = not rw
        result.append(check('mount access ' + str(index), scripts, root, False, payload))
        payload[0]['Mounts'][index]['RW'] = rw
        payload[0]['Mounts'][index]['Source'] = '/foreign'
        result.append(check('mount source ' + str(index), scripts, root, False, payload))
    compatibility = [
        (['HostConfig', 'PidsLimit'], 256.0, 'numeric equality'),
        (['HostConfig', 'Tmpfs'], {'/tmp': 'rw,noexec,nosuid,nodev,size=1g,mode=1777'}, 'unrestricted old tmpfs size'),
        (['HostConfig', 'SecurityOpt'], 'prefix-no-new-privileges:true-suffix', 'old string membership'),
        (['NetworkSettings', 'Networks'], ['arbuzas_meshcentral_private'], 'old network key iterable'),
        (['NetworkSettings', 'Ports'], {'28443/tcp': [{'HostPort': PORT}, {'HostPort': PORT}], '80/tcp': None}, 'multiple and unpublished bindings'),
    ]
    for path, value, name in compatibility:
        payload = copy.deepcopy(INSPECT)
        path_set(payload[0], path, value)
        result.append(check(name, scripts, root, True, payload))
    payload = copy.deepcopy(INSPECT)
    payload[0]['Mounts'].insert(0, {'Destination': MOUNTS[0][0], 'Source': '/foreign', 'RW': False})
    for mount in payload[0]['Mounts']: mount['RW'] = int(mount['RW'])
    result.append(check('last mount wins and numeric access', scripts, root, True, payload))
    for umask in ['0022', '', '077']:
        result.append(check('actual process umask ' + repr(umask), scripts, root, False, INSPECT, umask,
            'MeshCentral process umask is '))
    for payload in [[], None, [{}]]:
        result.append(check('malformed inspection ' + repr(payload), scripts, root, False, payload))
    return result


def state_cases(scripts, root):
    assert os.geteuid() == 0 and os.uname().sysname == 'Linux'
    assert os.readlink('/proc/self/ns/mnt') != os.readlink('/proc/1/ns/mnt'), 'requires private mount namespace'
    subprocess.run(['mount', '--make-rprivate', '/'], check=True)
    for target in [Path('/etc/example.invalid'), Path('/srv/example.invalid/meshcentral')]:
        owned = root / target.name
        owned.mkdir()
        subprocess.run(['mount', '--bind', str(owned), str(target)], check=True)

    def reset(config=CONFIG):
        for target in [Path('/etc/example.invalid'), Path('/srv/example.invalid/meshcentral')]:
            for child in target.iterdir():
                if child.is_dir() and not child.is_symlink(): shutil.rmtree(child)
                else: child.unlink()
        for path in PRIVATE:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(config) if path == PRIVATE[1] else 'synthetic-private-fixture\n')
            path.chmod(0o600)
        for path in ROOTS:
            path.mkdir(mode=0o700)
            (path / 'nested').mkdir(mode=0o700)
            (path / 'nested' / 'record').write_text('owned-state\n')
            (path / 'nested' / 'record').chmod(0o600)

    result = []
    reset()
    result.append(check('configured private state', scripts, root, True))
    for index, path in enumerate(PRIVATE):
        for name, change in [
            ('mode', lambda p: p.chmod(0o640)), ('owner', lambda p: os.chown(p, 1001, 0)),
            ('group', lambda p: os.chown(p, 0, 1001)), ('missing', lambda p: p.unlink()),
            ('symlink', lambda p: (p.unlink(), p.symlink_to('/dev/null'))),
            ('directory', lambda p: (p.unlink(), p.mkdir(mode=0o600))),
        ]:
            reset(); change(path)
            result.append(check(f'private {index} {name}', scripts, root, False))
    for name, change in [
        ('directory mode', lambda p: p.chmod(0o750)),
        ('setgid directory', lambda p: p.chmod(0o2700)),
        ('directory owner', lambda p: os.chown(p, 1001, 0)),
        ('directory group', lambda p: os.chown(p, 0, 1001)),
        ('file mode', lambda p: (p / 'record').chmod(0o644)),
        ('file owner', lambda p: os.chown(p / 'record', 1001, 0)),
        ('file group', lambda p: os.chown(p / 'record', 0, 1001)),
        ('state symlink', lambda p: (p / 'link').symlink_to('/dev/null')),
        ('directory symlink', lambda p: (p / 'link').symlink_to(ROOTS[1], target_is_directory=True)),
        ('FIFO', lambda p: os.mkfifo(p / 'fifo', 0o600)),
    ]:
        reset(); change(ROOTS[0] / 'nested')
        result.append(check(name, scripts, root, False))
    reset(); shutil.rmtree(ROOTS[0]); ROOTS[0].write_text('old root file accepted'); ROOTS[0].chmod(0o600)
    result.append(check('old regular state root', scripts, root, True))
    reset()
    raw_name = os.fsencode(ROOTS[0]) + b'/\xff'
    descriptor = os.open(raw_name, os.O_WRONLY | os.O_CREAT, 0o600)
    os.close(descriptor)
    result.append(check('old invalid byte filename', scripts, root, True))
    policy = [
        (['settings', key], True, False, key) for key in ['tlsOffload', 'allowFraming', 'allowLoginToken']
    ] + [
        (['settings', 'sessionTime'], 61, False, 'session duration'),
        (['settings', 'maxInvalidLogin', 'count'], 6, False, 'login attempts'),
        (['settings', 'maxInvalid2fa', 'coolofftime'], 31, False, 'MFA cooldown'),
        (['domains', '', 'newAccounts'], 0, False, 'numeric account boolean'),
        (['domains', '', 'userSessionIdleTimeout'], 31, False, 'idle timeout'),
        (['domains', '', 'passwordRequirements', 'min'], 13, False, 'short password'),
        (['domains', '', 'passwordRequirements', 'banCommonPasswords'], True, False, 'common password check'),
        (['domains', '', 'passwordRequirements', 'loginTokens'], 0, False, 'numeric token boolean'),
        (['domains', '', 'passwordRequirements', 'force2factor'], True, False, 'forced MFA'),
        (['domains', '', 'passwordRequirements', 'otp2factor'], 1, False, 'numeric TOTP boolean'),
        (['settings', 'tlsOffload'], 0, True, 'old numeric false equality'),
        (['settings', 'sessionTime'], 60.0, True, 'old numeric session equality'),
        (['domains', '', 'passwordRequirements', 'banCommonPasswords'], 1, True, 'old common password identity'),
        (['domains', '', 'passwordRequirements', 'min'], 14.0, True, 'old numeric password equality'),
    ]
    for path, value, allowed, name in policy:
        config = copy.deepcopy(CONFIG); path_set(config, path, value); reset(config)
        result.append(check(name, scripts, root, allowed))
    for config in [{}, None, {'settings': []}, {'settings': CONFIG['settings'], 'domains': {'': None}}]:
        reset(config); result.append(check('malformed policy ' + repr(config), scripts, root, False))
    reset(); PRIVATE[1].write_bytes(b'\xff')
    result.append(check('invalid UTF8 policy', scripts, root, False))
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--native', required=True)
    parser.add_argument('--candidate', '--deploy', required=True)
    parser.add_argument('--frozen')
    parser.add_argument('--states', action='store_true')
    args = parser.parse_args()
    frozen = Path(args.frozen).read_text() if args.frozen else subprocess.check_output(
        ['git', 'show', BASELINE + ':tools/example.invalid/deploy.sh']).decode()
    candidate = Path(args.candidate).read_text()
    with tempfile.TemporaryDirectory(prefix='mesh-validation-') as temp:
        root = Path(temp)
        captures = {owner: capture(root, source, str(Path(args.native).resolve()) if owner == 'native' else '')
            for owner, source in [('frozen', frozen), ('native', candidate)]}
        (root / 'bin').mkdir()
        docker = root / 'bin/docker'
        docker.write_text('''#!/bin/sh
case "$1" in
exec) if [ "$3" = node ]; then printf '%s\\n' "$MESH_NODE_VERSION"; else printf '%s\\n' "$MESH_UMASK"; fi ;;
inspect) cat "$MESH_INSPECT" ;;
*) exit 74 ;;
esac
''')
        docker.chmod(0o755)
        kind = 'private state and policy' if args.states else 'container boundary'
        scripts = {owner: body[kind] for owner, body in captures.items()}
        results = state_cases(scripts, root) if args.states else inspect_cases(scripts, root)
        if not args.states:
            old_payload = copy.deepcopy(INSPECT)
            old_payload[0]['Config']['Image'] = OLD_IMAGE
            legacy = capture(root, candidate, str(Path(args.native).resolve()), legacy=True)
            for label, body, image, node, allowed in [
                ('retained legacy model rollback', legacy[kind], OLD_IMAGE, 'v22.19.0', True),
                ('new source old image override', scripts['native'], OLD_IMAGE, 'v24.22.1', False),
                ('legacy source new image denial', legacy[kind], IMAGE, 'v24.22.1', False),
                ('new model old runtime denial', scripts['native'], IMAGE, 'v24.22.0', False),
            ]:
                payload = old_payload if image == OLD_IMAGE else INSPECT
                checked = run_script(body, root, payload, image=image, node=node)
                assert (checked.returncode == 0) == allowed, (label, checked.stderr)
                results.append({'case': label, 'allowed': allowed, 'native_rc': checked.returncode})
        print(json.dumps({'baseline': BASELINE, 'frozen_sha256': hashlib.sha256(frozen.encode()).hexdigest(),
            'candidate_sha256': hashlib.sha256(candidate.encode()).hexdigest(),
            'native_sha256': hashlib.sha256(Path(args.native).read_bytes()).hexdigest(),
            'kind': kind, 'cases': results}, indent=2))


if __name__ == '__main__': main()
