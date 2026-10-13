#!/usr/bin/env python3
"""Finite exported image bytes, typed identities and no-effect admission failures."""
import copy
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tarfile

ROOT = Path(__file__).resolve().parents[4]
REF = 'example.invalid/train-bot:fixture'
SOURCE = 'a' * 64


def encode(value):
    return json.dumps(value, separators=(',', ':')).encode()


def sha(value):
    return 'sha256:' + hashlib.sha256(value).hexdigest()


def function(source, name):
    found = re.search(r'^' + name + r'\(\) \{\n.*?(?=^[A-Za-z_][A-Za-z0-9_]*\(\) \{|\Z)', source, re.M | re.S)
    assert found, name
    return found.group()


def main():
    native = ROOT / 'tools/example.invalid/rust/target/release/arbuzas-deployment-validate'
    source = (ROOT / 'tools/example.invalid/deploy.sh').read_text()
    with tempfile.TemporaryDirectory(prefix='artifact-contract-') as raw:
        root = Path(raw)
        count = 0

        def write(name, value):
            path = root / name
            path.write_bytes(encode(value))
            return path

        def cli(*args, good=True):
            nonlocal count
            result = subprocess.run([str(native), *map(str, args)], capture_output=True, timeout=10)
            assert (result.returncode == 0) == good, (args, result.stderr)
            count += 1
            return result

        compose_model = write('compose.json', {'services': {
            'qbittorrent_housekeeper': {'image': 'example.invalid/qbittorrent-housekeeper:fixture', 'depends_on': {'qbittorrent': {}}},
            'qbittorrent': {'image': 'example.invalid/qbittorrent:fixture'}}})
        selected = cli('artifact-compose-images', compose_model, 'qbittorrent_housekeeper')
        assert selected.stdout.decode().splitlines() == ['example.invalid/qbittorrent-housekeeper:fixture']
        assert set(cli('artifact-compose-images', compose_model).stdout.decode().splitlines()) == {
            'example.invalid/qbittorrent-housekeeper:fixture', 'example.invalid/qbittorrent:fixture'}
        cli('artifact-compose-images', compose_model, 'unknown_service', good=False)

        layer = io.BytesIO()
        with tarfile.open(fileobj=layer, mode='w'):
            pass
        layer = layer.getvalue()
        config = encode({'os': 'linux', 'architecture': 'amd64', 'rootfs': {'type': 'layers', 'diff_ids': [sha(layer)]}})
        config_id = sha(config)
        layer_path = 'blobs/sha256/' + sha(layer)[7:]
        config_path = 'blobs/sha256/' + config_id[7:]
        manifest = encode({'schemaVersion': 2, 'mediaType': 'application/vnd.oci.image.manifest.v1+json',
            'config': {'digest': config_id, 'size': len(config)}, 'layers': [{'digest': sha(layer), 'size': len(layer)}]})
        manifest_id = sha(manifest)
        manifest_path = 'blobs/sha256/' + manifest_id[7:]
        descriptor = {'digest': manifest_id, 'size': len(manifest), 'platform': {'os': 'linux', 'architecture': 'amd64'},
            'annotations': {'io.containerd.image.name': 'docker.io/' + REF}}
        members = {'manifest.json': encode([{'RepoTags': [REF], 'Config': config_path, 'Layers': [layer_path]}]),
            'index.json': encode({'schemaVersion': 2, 'manifests': [descriptor]}),
            'oci-layout': encode({'imageLayoutVersion': '1.0.0'}),
            config_path: config, manifest_path: manifest, layer_path: layer}

        def archive(parts, duplicate=False):
            nonlocal count
            path = root / 'images.tar.gz'
            with tarfile.open(path, 'w:gz') as out:
                for name, content in list(parts.items()) + ([('manifest.json', parts['manifest.json'])] if duplicate else []):
                    entry = tarfile.TarInfo(name); entry.size = len(content)
                    out.addfile(entry, io.BytesIO(content))
            body = function(source, 'inspect_saved_image_archive') + '\ninspect_saved_image_archive "$1" "$2"\n'
            result = subprocess.run(['bash', '-c', body, 'fixture', str(path), REF], capture_output=True, timeout=10)
            count += 1
            return result

        result = archive(members)
        assert result.returncode == 0, result.stderr
        saved = write('archive.json', json.loads(result.stdout))
        modern = [{'RepoTags': [REF], 'Id': manifest_id, 'Descriptor': descriptor}]
        inspected = write('inspect.json', modern)
        receipt = root / 'receipt.json'
        receipt.write_bytes(cli('artifact-images-receipt', 'fixture', SOURCE, inspected, saved, REF).stdout)
        cli('artifact-images-check', receipt, inspected, 'fixture', SOURCE, REF)
        # Docker29's single manifest inspection supplies top-level platform
        # fields and a descriptor without the optional platform object.
        single = copy.deepcopy(modern)
        del single[0]['Descriptor']['platform']
        single[0].update(Os='linux', Architecture='amd64')
        cli('artifact-images-check', receipt, write('single-manifest.json', single), 'fixture', SOURCE, REF)
        classic = [{'RepoTags': [REF], 'Id': config_id, 'Os': 'linux', 'Architecture': 'amd64'}]
        cli('artifact-images-check', receipt, write('classic.json', classic), 'fixture', SOURCE, REF)
        metadata = write('metadata.json', {'containerimage.digest': manifest_id})
        cli('artifact-build-check', metadata, inspected, REF)
        cli('artifact-build-check', write('race.json', {'containerimage.digest': 'sha256:' + 'b' * 64}), inspected, REF, good=False)

        for change in ('top-platform', 'descriptor-platform', 'manifest-id', 'absent', 'ambiguous'):
            rows = copy.deepcopy(modern)
            if change == 'top-platform': rows[0].update(Os='linux', Architecture='arm64')
            elif change == 'descriptor-platform': rows[0]['Descriptor']['platform']['architecture'] = 'arm64'
            elif change == 'manifest-id': rows[0]['Id'] = config_id
            elif change == 'absent': rows = []
            else: rows *= 2
            cli('artifact-images-check', receipt, write(change + '.json', rows), 'fixture', SOURCE, REF, good=False)
        cli('artifact-images-check', receipt, inspected, 'fixture', 'c' * 64, REF, good=False)
        cli('artifact-images-check', receipt, inspected, 'fixture', SOURCE, REF, 'example.invalid/ticket-remote:fixture', good=False)
        altered = json.loads(receipt.read_bytes()); altered['images']['example.invalid/extra:fixture'] = altered['images'][REF]
        cli('artifact-images-check', write('extra-receipt.json', altered), inspected, 'fixture', SOURCE, REF, good=False)

        for fault in ('config-bytes', 'layer-bytes', 'missing-layer', 'legacy-layer', 'wrong-config', 'extra-tag', 'nested-index', 'duplicate', 'path-alias'):
            parts = members.copy()
            if fault == 'config-bytes': parts[config_path] = config.replace(b'amd64', b'arm64')
            elif fault == 'layer-bytes': parts[layer_path] = b'X' + layer[1:]
            elif fault == 'missing-layer': del parts[layer_path]
            elif fault == 'legacy-layer': parts['manifest.json'] = encode([{'RepoTags': [REF], 'Config': config_path, 'Layers': []}])
            elif fault == 'wrong-config':
                wrong = json.loads(manifest); wrong['config']['digest'] = sha(layer)
                blob = encode(wrong); wrong_path = 'blobs/sha256/' + sha(blob)[7:]
                parts[wrong_path] = blob
                changed = copy.deepcopy(descriptor); changed.update(digest=sha(blob), size=len(blob))
                parts['index.json'] = encode({'manifests': [changed]})
            elif fault == 'extra-tag': parts['manifest.json'] = encode([{'RepoTags': [REF, 'example.invalid/extra:fixture'], 'Config': config_path, 'Layers': [layer_path]}])
            elif fault == 'nested-index':
                blob = encode({'manifests': [descriptor]}); nested = copy.deepcopy(descriptor); nested.update(digest=sha(blob), size=len(blob))
                parts['blobs/sha256/' + sha(blob)[7:]] = blob; parts['index.json'] = encode({'manifests': [nested]})
            elif fault == 'path-alias': parts['./index.json'] = encode({'manifests': []})
            assert archive(parts, fault == 'duplicate').returncode != 0, fault

        # Run the actual receiving owner with platform executables as adapters.
        # A load command's zero exit status cannot waive unpack or kernel failure.
        release = root / 'releases/fixture/generated/artifacts'; release.mkdir(parents=True)
        archive(members)
        (release / 'images.tar.gz').write_bytes((root / 'images.tar.gz').read_bytes())
        (release / 'images.receipt').write_bytes(receipt.read_bytes())
        (release / 'source-inspect.json').write_bytes(inspected.read_bytes())
        (release / 'images.upload-receipt').write_bytes(cli('upload-receipt', release / 'images.tar.gz').stdout)
        bin_dir = root / 'bin'; bin_dir.mkdir()
        docker = bin_dir / 'docker'
        docker.write_text('''#!/bin/sh
printf '%s\\n' "$1 $2" >> "$ROOT_ARTIFACT_FIXTURE/effects"
case "$1 $2" in
  'image load') [ "$FAULT" != load ] || exit 71; [ "$FAULT" != unpack ] || echo 'Error: unpack failed'; exit 0 ;;
  'image inspect') [ "${3:-}" != --help ] || exit 0; [ "$FAULT" != inspect ] || exit 72; cat "$ROOT_ARTIFACT_FIXTURE/inspect.json" ;;
  'run --rm') [ "$FAULT" != smoke ] || exit 73 ;;
  *) exit 90 ;;
esac
''')
        docker.chmod(0o755)
        if not shutil.which('timeout'):
            # The enclosing fixture process has a ten-second deadline on Mac.
            timer = bin_dir / 'timeout'
            timer.write_text('#!/bin/sh\nshift\nexec "$@"\n'); timer.chmod(0o755)
        env = dict(os.environ, ROOT_ARTIFACT_FIXTURE=str(root), PATH=str(bin_dir) + ':' + os.environ['PATH'])
        harness = '''set -euo pipefail
remote_root_shell() { bash -euo pipefail -c "$1"; }
release_image_references() { printf '%s\\n' 'example.invalid/train-bot:fixture'; }
shell_quote() { printf '%q' "$1"; }
REMOTE_RELEASES_ROOT="$ROOT_ARTIFACT_FIXTURE/releases"
ARBUZAS_RELEASE_ID=fixture
ARBUZAS_RELEASE_SOURCE_SHA256=''' + SOURCE + '''
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$1"
''' + function(source, 'load_remote_release_images') + '\nload_remote_release_images\n'
        for fault in ('none', 'load', 'unpack', 'inspect', 'smoke', 'corrupt-transfer'):
            effects = root / 'effects'; effects.write_text('')
            if fault == 'corrupt-transfer': (release / 'images.tar.gz').write_bytes(b'broken transfer')
            result = subprocess.run(['bash', '-c', harness, 'fixture', str(native)], env=dict(env, FAULT=fault), capture_output=True, timeout=10)
            assert (result.returncode == 0) == (fault == 'none'), (fault, result.stderr)
            if fault == 'corrupt-transfer': assert not effects.read_text()
            if fault in ('load', 'unpack', 'inspect'): assert 'run --rm' not in effects.read_text()
            count += 1

        # Admission precedes pointer/cleanup effects in the actual rollback.
        admission = function(source, 'compose_image_admission_script')
        body = 'DEPLOYMENT_VALIDATE_REMOTE_TOOL="$2"\n' + admission + '\n' + '''
eval "$(compose_image_admission_script)"
docker() { if [[ "$1" == compose ]]; then printf '%s\\n' '{"services":{"train_bot":{"image":"example.invalid/train-bot:fixture"}}}'; else return 44; fi; }
require_release_images /owned/release train_bot || exit $?
echo switched > "$1"
'''
        result = subprocess.run(['bash', '-c', body, 'fixture', str(root / 'switched'), str(native)], capture_output=True, timeout=10)
        assert result.returncode != 0 and not (root / 'switched').exists(); count += 1
    print(f'PASS {count} artifact byte/identity/scope and receiver admission cases; no server or cloud effects')


if __name__ == '__main__':
    main()
