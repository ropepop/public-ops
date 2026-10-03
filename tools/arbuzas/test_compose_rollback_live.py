#!/usr/bin/env python3
"""Exercise exact rollback on isolated containers through the canonical SSH owner.

Uses retained images, no ports/network or live service/state changes. All private
snapshots and owned containers are removed even when a check fails.
"""
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import uuid

ROOT = Path(__file__).resolve().parents[2]
OLD_IMAGE = 'sha256:cc152883a41b932557bd7c75b1bdcb2429fe73284d0913f1212c9113bd13187f'


def function(text, name):
    start = text.index(name + '() {\n')
    return text[start:text.index('\n}\n', start) + 3]


def main():
    source = (ROOT / 'tools/example.invalid/deploy.sh').read_text()
    binary = Path(os.environ.get('ARBUZAS_ROLLBACK_BINARY', ROOT / 'tools/example.invalid/rust/target/release/arbuzas-compose-rollback'))
    if 'ARBUZAS_ROLLBACK_BINARY' not in os.environ:
        subprocess.run(['cargo', 'build', '--quiet', '--locked', '--release', '--manifest-path',
                        str(ROOT / 'tools/example.invalid/rust/Cargo.toml'), '--bin', 'arbuzas-compose-rollback', '-j1'], check=True)
    with tempfile.TemporaryDirectory(prefix='arbuzas-rollback-live.') as tmp:
        local = Path(tmp)
        transport = local / 'transport.sh'
        transport.write_text('set -euo pipefail\nARBUZAS_HOST=example.invalid\nARBUZAS_USER=ropepop\n'
                             "ARBUZAS_SSH_PORT=''\nARBUZAS_SSH_KNOWN_HOSTS_FILE=''\nROOT_FALLBACK_IMAGE=debian:13-slim\n" +
                             '\n'.join(function(source, n) for n in ['remote_target', 'run_ssh', 'remote_root_dispatch', 'remote_root_shell']) +
                             '\nremote_root_shell "$(cat)"\n')
        transport.chmod(0o600)

        def remote(script):
            r = subprocess.run(['bash', str(transport)], input='set -eu\n' + script,
                               text=True, capture_output=True, timeout=90)
            if r.returncode:
                raise AssertionError('owned remote fixture failed; private output withheld')
            return r.stdout.strip()

        remote_root = remote('umask 077; mktemp -d /tmp/arbuzas-rollback-live.XXXXXX')
        suffix = uuid.uuid4().hex[:12]
        main_service, peer, new_service = ['rust_rollback_' + n + '_' + suffix for n in ['main', 'peer', 'new']]
        names = [main_service, peer, new_service]
        fallback_service = 'rust_rollback_expired_' + suffix
        names.append(fallback_service)
        pinned_service = 'rust_rollback_pinned_' + suffix
        names.append(pinned_service)
        owned_alias = 'example.invalid/compose-rollback-fixture:expired_' + suffix
        alias_created = False
        q = shlex.quote
        current = remote_root + '/current'
        releases = remote_root + '/releases'
        try:
            new_image = remote("id=$(docker ps -q --filter label=com.docker.compose.project=example.invalid --filter label=com.docker.compose.service=ticket_remote); docker inspect --format '{{.Image}}' \"$id\"")
            assert OLD_IMAGE != new_image
            remote(f'docker image inspect {q(OLD_IMAGE)} {q(new_image)} >/dev/null')
            for release, image in [('old', OLD_IMAGE), ('candidate', new_image)]:
                directory = releases + '/' + release
                row = {'image': image, 'entrypoint': ['/bin/sh', '-c'], 'command': ['sleep 300'],
                       'environment': {'PRIVATE_FIXTURE': 'unchanged-$$value'}, 'network_mode': 'none',
                       'read_only': True, 'cap_drop': ['ALL'], 'pids_limit': 16, 'mem_limit': '16m'}
                model = {'services': {n: dict(row) for n in names}}
                model['services'][main_service].update({'depends_on': [peer], 'volumes': ['../../../generated/marker:/fixture-marker:ro']})
                raw = json.dumps(model)
                remote(f"mkdir -p {q(directory + '/infra/example.invalid/docker')} {q(directory + '/generated')}; "
                       f"printf '%s' {q(raw)} > {q(directory + '/infra/example.invalid/docker/compose.yml')}; "
                       f"printf '%s' {q(release)} > {q(directory + '/generated/marker')}; "
                       f"touch {q(directory + '/release.env')}")

            def up(selected):
                remote(f"docker compose --project-name example.invalid --env-file {q(current + '/release.env')} "
                       f"-f {q(current + '/infra/example.invalid/docker/compose.yml')} up -d --no-build --pull never --no-deps --force-recreate " +
                       ' '.join(q(n) for n in selected))

            def inspect(name):
                return json.loads(remote(f"id=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter {q('label=com.docker.compose.service=' + name)}); docker inspect \"$id\""))[0]

            remote(f'ln -s {q(releases + "/old")} {q(current)}')
            up([peer])
            up([main_service])
            peer_before = inspect(peer)['Id']
            before = inspect(main_service)
            assert before['Image'] == OLD_IMAGE
            assert 'PRIVATE_FIXTURE=unchanged-$value' in before['Config']['Env']
            state = local / 'state.json'
            subprocess.run([str(binary), 'capture', str(transport), str(state), releases, current, main_service, new_service], check=True)
            assert state.stat().st_mode & 0o777 == 0o600
            saved = json.loads(state.read_text())['services'][0]
            assert saved['model']['services'][main_service]['volumes'][0]['source'] == releases + '/old/generated/marker'
            remote(f'ln -sfn {q(releases + "/candidate")} {q(current)}')
            up([main_service, new_service])
            assert inspect(main_service)['Image'] == new_image
            subprocess.run([str(binary), 'restore', str(transport), str(state)], check=True)
            restored = inspect(main_service)
            assert restored['Image'] == OLD_IMAGE
            assert restored['Config']['Env'] == before['Config']['Env']
            assert inspect(peer)['Id'] == peer_before
            assert remote(f'docker exec {q(restored["Id"])} cat /fixture-marker') == 'old'
            assert remote(f'docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter {q("label=com.docker.compose.service=" + new_service)}') == ''
            assert remote(f'readlink -f {q(current)}') == releases + '/old'
            subprocess.run([str(binary), 'capture', str(transport), str(local / 'again.json'), releases, current, main_service], check=True)
            # External image and model are identical across these releases;
            # only mounted file bytes differ. Advancing /current does not change
            # the old container's bind inode or its Compose configuration hash.
            remote(f'cp {q(releases + "/old/infra/example.invalid/docker/compose.yml")} {q(releases + "/candidate/infra/example.invalid/docker/compose.yml")}')
            up([main_service])
            external_before = inspect(main_service)
            remote(f'ln -sfn {q(releases + "/candidate")} {q(current)}')
            assert inspect(main_service)['Id'] == external_before['Id']
            assert remote(f'docker exec {q(external_before["Id"])} cat /fixture-marker') == 'old'
            external_state = local / 'external.json'
            subprocess.run([str(binary), 'capture', str(transport), str(external_state), releases, current, main_service], check=True)
            external_saved = json.loads(external_state.read_text())['services'][0]
            assert external_saved['origin'] == 'old', 'capture chose global pointer instead of the running bind inode'
            assert external_saved['model']['services'][main_service]['volumes'][0]['source'] == releases + '/old/generated/marker'
            up([main_service])
            assert remote(f'docker exec {q(inspect(main_service)["Id"])} cat /fixture-marker') == 'candidate'
            subprocess.run([str(binary), 'restore', str(transport), str(external_state)], check=True)
            assert inspect(main_service)['Image'] == OLD_IMAGE
            assert inspect(main_service)['Config']['Env'] == external_before['Config']['Env']
            assert remote(f'docker exec {q(inspect(main_service)["Id"])} cat /fixture-marker') == 'old'
            assert inspect(peer)['Id'] == peer_before
            assert remote(f'readlink -f {q(current)}') == releases + '/candidate'
            subprocess.run([str(binary), 'capture', str(transport), str(local / 'external-again.json'), releases, current, main_service], check=True)
            # Real immutable registry pins must survive an exact-image rollback.
            # The retained official compiler image supplies a harmless shell;
            # no image is pulled and no production container is selected.
            registry_pin = 'rust@sha256:77237dd363a0b127bb5ef532c2d64c0deb380b738e43a9c4bdac73398d6d0a08'
            pinned_image = remote(f"docker image inspect --format '{{{{.Id}}}}' {q(registry_pin)}")
            config_path = releases + '/candidate/infra/example.invalid/docker/compose.yml'
            pinned_model = json.loads(remote('cat ' + q(config_path)))
            pinned_model['services'][pinned_service]['image'] = registry_pin
            remote(f'printf %s {q(json.dumps(pinned_model))} > {q(config_path)}')
            up([pinned_service])
            preserved = {n: inspect(n)['Id'] for n in (main_service, peer)}
            pinned_state = local / 'pinned.json'
            subprocess.run([str(binary), 'capture', str(transport), str(pinned_state), releases, current, pinned_service], check=True)
            saved_pin = json.loads(pinned_state.read_text())
            assert saved_pin['services'][0]['model']['services'][pinned_service]['image'] == registry_pin
            # Exercise the actual pre-repair version-one snapshot shape.
            saved_pin['services'][0]['model']['services'][pinned_service]['image'] = pinned_image
            legacy_pin = local / 'pinned-legacy.json'
            legacy_pin.write_text(json.dumps(saved_pin)); legacy_pin.chmod(0o600)
            pin_baseline = os.environ.get('ARBUZAS_ROLLBACK_PIN_BASELINE')
            if pin_baseline:
                subprocess.run([pin_baseline, 'restore', str(transport), str(legacy_pin)], check=True)
                assert inspect(pinned_service)['Config']['Image'] == pinned_image
            subprocess.run([str(binary), 'restore', str(transport), str(legacy_pin)], check=True)
            assert inspect(pinned_service)['Image'] == pinned_image
            assert inspect(pinned_service)['Config']['Image'] == registry_pin
            subprocess.run([str(binary), 'capture', str(transport), str(local / 'pinned-again.json'), releases, current, pinned_service], check=True)
            unchanged_pin = inspect(pinned_service)['Id']
            saved_pin['services'][0]['originalImage'] = 'cloudflare/cloudflared@sha256:12ff5c6992a9863db4da270746af7c244bcaee49353039af8104268a18d6c4f0'
            legacy_pin.write_text(json.dumps(saved_pin))
            mismatch = subprocess.run([str(binary), 'restore', str(transport), str(legacy_pin)], capture_output=True)
            assert mismatch.returncode and inspect(pinned_service)['Id'] == unchanged_pin
            assert {n: inspect(n)['Id'] for n in preserved} == preserved
            assert remote(f'readlink -f {q(current)}') == releases + '/candidate'
            # A tagged image whose original release was removed must retain its
            # actual image and fixed payload, even when /current declares another
            # image. Only this fixture-owned alias and container are changed.
            assert json.loads(remote(f"docker image inspect --format '{{{{json .RepoTags}}}}' {q(new_image)}"))
            remote(f"if docker image inspect {q(owned_alias)} >/dev/null 2>&1; then exit 1; fi\ndocker image tag {q(new_image)} {q(owned_alias)}")
            alias_created = True
            fixed_marker = remote_root + '/fixed-marker'
            release_alias = remote_root + '/release-alias'
            remote(f"printf fixed > {q(fixed_marker)}\nln -s {q(releases + '/old/generated/marker')} {q(release_alias)}")
            config_path = releases + '/candidate/infra/example.invalid/docker/compose.yml'
            model = json.loads(remote('cat ' + q(config_path)))
            fallback_row = {'image': owned_alias, 'entrypoint': ['/bin/sh', '-c'], 'command': ['sleep 300'],
                            'environment': {'PRIVATE_FIXTURE': 'fixed-$$value'}, 'network_mode': 'none',
                            'read_only': True, 'cap_drop': ['ALL'], 'pids_limit': 16, 'mem_limit': '16m',
                            'volumes': [fixed_marker + ':/fixture-marker:ro']}

            def write_fallback(image, mount):
                model['services'][fallback_service] = dict(fallback_row, image=image, volumes=[mount + ':/fixture-marker:ro'])
                remote(f'printf %s {q(json.dumps(model))} > {q(config_path)}')

            write_fallback(owned_alias, fixed_marker)
            up([fallback_service])
            fallback_before = inspect(fallback_service)
            unchanged = {name: inspect(name)['Id'] for name in (main_service, peer)}
            write_fallback(OLD_IMAGE, fixed_marker)
            # GNU readlink -f accepts an absent final component. The supplied
            # SSH transport deliberately omits errexit, and a removed fixed
            # source remains visible through the already-mounted container inode.
            nonstrict = local / 'no-errexit-transport.sh'
            config_calls = local / 'no-errexit-config-calls'
            nonstrict.write_text('set -u\nfixture_command_text=$(cat)\n'
                                'case "$fixture_command_text" in *" config --format json"*|*" config --hash "*) '
                                f'printf config >> {q(str(config_calls))} ;; esac\n'
                                'printf %s "$fixture_command_text" | ssh example.invalid sudo -n bash -s\n')
            nonstrict.chmod(0o600)
            guard_baseline = os.environ.get('ARBUZAS_ROLLBACK_GUARD_BASELINE')
            remote('rm ' + q(fixed_marker))
            try:
                if guard_baseline:
                    admitted = local / 'unguarded-missing-source.json'
                    old = subprocess.run([guard_baseline, 'capture', str(nonstrict), str(admitted), releases, current, fallback_service], capture_output=True)
                    assert old.returncode == 0 and admitted.exists()
                    assert config_calls.exists()
                    config_calls.unlink()
                rejected = local / 'guarded-missing-source.json'
                result = subprocess.run([str(binary), 'capture', str(nonstrict), str(rejected), releases, current, fallback_service], capture_output=True)
                assert result.returncode and not rejected.exists()
                assert not config_calls.exists(), 'missing source reached configuration or hash'
                assert inspect(fallback_service)['Id'] == fallback_before['Id']
                assert {name: inspect(name)['Id'] for name in unchanged} == unchanged
                assert remote(f'docker exec {q(fallback_before["Id"])} cat /fixture-marker') == 'fixed'
            finally:
                remote(f'printf fixed > {q(fixed_marker)}')
            baseline_binary = os.environ.get('ARBUZAS_ROLLBACK_BASELINE')
            if baseline_binary:
                old = subprocess.run([baseline_binary, 'capture', str(transport), str(local / 'expired-old.json'), releases, current, fallback_service], capture_output=True)
                assert old.returncode and not (local / 'expired-old.json').exists()
                assert inspect(fallback_service)['Id'] == fallback_before['Id']
            fallback_state = local / 'expired.json'
            subprocess.run([str(binary), 'capture', str(transport), str(fallback_state), releases, current, fallback_service], check=True)
            fallback_saved = json.loads(fallback_state.read_text())['services'][0]
            assert fallback_saved['originalImage'] == owned_alias and fallback_saved['origin'] == 'candidate'
            assert fallback_saved['image'] == new_image
            up([fallback_service])
            assert inspect(fallback_service)['Image'] == OLD_IMAGE
            subprocess.run([str(binary), 'restore', str(transport), str(fallback_state)], check=True)
            fallback_restored = inspect(fallback_service)
            assert fallback_restored['Image'] == new_image and fallback_restored['Config']['Env'] == fallback_before['Config']['Env']
            assert remote(f'docker exec {q(fallback_restored["Id"])} cat /fixture-marker') == 'fixed'
            assert {name: inspect(name)['Id'] for name in unchanged} == unchanged
            subprocess.run([str(binary), 'capture', str(transport), str(local / 'expired-again.json'), releases, current, fallback_service], check=True)
            for index, mount in enumerate((releases + '/old/generated/marker', release_alias)):
                write_fallback(owned_alias, mount)
                up([fallback_service])
                before = inspect(fallback_service)
                write_fallback(OLD_IMAGE, mount)
                rejected = local / f'expired-bind-{index}.json'
                result = subprocess.run([str(binary), 'capture', str(transport), str(rejected), releases, current, fallback_service], capture_output=True)
                assert result.returncode and not rejected.exists()
                assert inspect(fallback_service)['Id'] == before['Id']
                assert remote(f'readlink -f {q(current)}') == releases + '/candidate'
                assert {name: inspect(name)['Id'] for name in unchanged} == unchanged
            print(json.dumps({'result': 'passed', 'source': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
                              'binarySha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
                              'oldImage': OLD_IMAGE, 'candidateImage': new_image,
                              'checks': ['real Compose dependency selection', 'current-path mount freeze', 'exact old image restored',
                                         'private environment preserved', 'mounted old file visible', 'peer unchanged',
                                         'new service removed', 'current pointer restored', 'second capture', '0600 snapshot',
                                         'unchanged external image with advanced pointer', 'old bind inode provenance',
                                         'external config restored despite newer current', 'external second capture',
                                         'expired owned image tag with exact current config proof', 'original image receipt',
                                         'fixed payload and exact image rollback', 'expired-image recapture',
                                         'actual release bind denial', 'symlink release bind denial',
                                         'GNU missing-final-path denial with no-errexit transport', 'unchanged peers']}, indent=2))
            print('PASS: real immutable registry pin and exact image retained, old receipt repaired, recapture passed, different actual image denied before effects')
        finally:
            # Separate explicit names: Docker filters of one kind otherwise OR
            # together, and no project-wide cleanup is permitted here.
            remote('\n'.join(f'ids=$(docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter {q("label=com.docker.compose.service=" + n)}); [ -z "$ids" ] || docker rm -f $ids >/dev/null' for n in names) +
                   f'\nrm -rf -- {q(remote_root)}')
            assert remote('\n'.join(f'docker ps -aq --filter label=com.docker.compose.project=example.invalid --filter {q("label=com.docker.compose.service=" + n)}' for n in names)) == ''
            if alias_created:
                remote(f'docker image rm {q(owned_alias)} >/dev/null')
                assert remote(f"docker image inspect --format '{{{{.Id}}}}' {q(new_image)}") == new_image
            print('PASS: all owned fixture containers and private remote/local snapshots cleaned up')


if __name__ == '__main__':
    main()
