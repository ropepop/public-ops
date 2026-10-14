#!/usr/bin/env python3
"""Finite exported image bytes, typed identities and no-effect admission failures."""
import argparse
import copy
import datetime
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import shlex
import subprocess
import sys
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
    parser = argparse.ArgumentParser()
    parser.add_argument('--native', type=Path, default=ROOT / 'tools/example.invalid/go/bin/arbuzas-deployment-validate-native')
    native = parser.parse_args().native.resolve()
    source = (ROOT / 'tools/example.invalid/deploy.sh').read_text()
    with tempfile.TemporaryDirectory(prefix='artifact-contract-') as raw:
        root = Path(raw).resolve()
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

        cli('artifact-native', ROOT / 'tools/example.invalid/go/bin/arbuzas-memory-report')

        compose_model = write('compose.json', {'services': {
            'qbittorrent_housekeeper': {'image': 'example.invalid/qbittorrent-housekeeper:fixture', 'depends_on': {'qbittorrent': {}}},
            'qbittorrent': {'image': 'example.invalid/qbittorrent:fixture'}}})
        selected = cli('artifact-compose-images', compose_model, 'qbittorrent_housekeeper')
        assert selected.stdout.decode().splitlines() == ['example.invalid/qbittorrent-housekeeper:fixture']
        assert set(cli('artifact-compose-images', compose_model).stdout.decode().splitlines()) == {
            'example.invalid/qbittorrent-housekeeper:fixture', 'example.invalid/qbittorrent:fixture'}
        cli('artifact-compose-images', compose_model, 'unknown_service', good=False)

        # One primary package boundary owns byte, runtime, provenance and mode
        # admission. A manifest by itself is never a runnable component.
        runtime = 'alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce'
        application = root / 'component'; application.mkdir()
        program = application / 'qbittorrent-housekeeper'
        elf = bytearray(64); elf[:6] = b'\x7fELF\x02\x01'; elf[18:20] = b'\x3e\x00'
        program.write_bytes(elf); program.chmod(0o755)
        ca = b'-----BEGIN CERTIFICATE-----\nfixture trust bytes\n-----END CERTIFICATE-----\n'
        ca_path = application / 'ca-certificates.crt'; ca_path.write_bytes(ca); ca_path.chmod(0o644)
        manifest_path = application / 'manifest.json'
        manifest_path.write_bytes(cli('artifact-component-receipt', 'qbittorrent_housekeeper', application, 'fixture', SOURCE).stdout)
        manifest_path.chmod(0o644)
        component_manifest = manifest_path.read_bytes()
        cli('artifact-component-check', 'qbittorrent_housekeeper', application, 'fixture', SOURCE)
        for fault in ('bytes', 'wrong-platform', 'mode', 'manifest-only', 'extra-file', 'program-link', 'manifest-link', 'wrong-runtime', 'wrong-source', 'ca-bytes', 'ca-missing'):
            if fault == 'bytes': program.write_bytes(elf + b'changed')
            elif fault == 'wrong-platform':
                changed = elf.copy(); changed[18:20] = b'\xb7\x00'; program.write_bytes(changed)
            elif fault == 'mode': program.chmod(0o644)
            elif fault == 'manifest-only': program.unlink()
            elif fault == 'extra-file': (application / 'other').write_text('unselected')
            elif fault == 'program-link': program.unlink(); program.symlink_to(root / 'input-program')
            elif fault == 'manifest-link': manifest_path.unlink(); manifest_path.symlink_to(root / 'input-manifest')
            elif fault == 'wrong-runtime':
                changed = json.loads(component_manifest); changed['runtime'] = 'alpine:latest'; manifest_path.write_bytes(encode(changed))
            elif fault == 'wrong-source':
                changed = json.loads(component_manifest); changed['source'] = 'b' * 64; manifest_path.write_bytes(encode(changed))
            elif fault == 'ca-bytes': ca_path.write_bytes(ca + b'changed')
            elif fault == 'ca-missing': ca_path.unlink()
            cli('artifact-component-check', 'qbittorrent_housekeeper', application, 'fixture', SOURCE, good=False)
            program.unlink(missing_ok=True); program.write_bytes(elf); program.chmod(0o755)
            manifest_path.unlink(missing_ok=True); manifest_path.write_bytes(component_manifest); manifest_path.chmod(0o644)
            (application / 'other').unlink(missing_ok=True)
            ca_path.write_bytes(ca); ca_path.chmod(0o644)
        model = {'services': {'qbittorrent_housekeeper': {'image': runtime, 'entrypoint': ['/app/qbittorrent-housekeeper'],
            'volumes': [{'type': 'bind', 'source': str(application), 'target': '/app', 'read_only': True, 'bind': {'create_host_path': False}},
                {'type': 'bind', 'source': str(ca_path), 'target': '/etc/ssl/certs/ca-certificates.crt', 'read_only': True, 'bind': {'create_host_path': False}}]}}}
        cli('artifact-compose-programs', write('program-compose.json', model), 'qbittorrent_housekeeper')
        # Real server Compose output omits the explicit false creation flag.
        normalized = copy.deepcopy(model)
        for mount in normalized['services']['qbittorrent_housekeeper']['volumes']:
            mount['bind'] = {}
        cli('artifact-compose-programs', write('program-compose-normalized.json', normalized), 'qbittorrent_housekeeper')
        for index in (0, 1):
            for value in (True, 'false', 0, []):
                changed = copy.deepcopy(normalized)
                changed['services']['qbittorrent_housekeeper']['volumes'][index]['bind']['create_host_path'] = value
                cli('artifact-compose-programs', write('program-compose-invalid-creation.json', changed), 'qbittorrent_housekeeper', good=False)
        for fault in ('writable-bind', 'missing-bind', 'wrong-runtime', 'wrong-entrypoint'):
            changed = copy.deepcopy(model); service = changed['services']['qbittorrent_housekeeper']
            if fault == 'writable-bind': service['volumes'][0]['read_only'] = False
            elif fault == 'missing-bind': service['volumes'] = []
            elif fault == 'wrong-runtime': service['image'] = 'alpine:latest'
            else: service['entrypoint'] = ['/bin/true']
            cli('artifact-compose-programs', write('program-compose-' + fault + '.json', changed), 'qbittorrent_housekeeper', good=False)
        cli('artifact-compose-programs', compose_model, 'qbittorrent_housekeeper')

        # Exercise the actual producer with shell-local (unexported) release
        # facts. Only the public CA export is modeled; all three programs are
        # source-fresh Go builds through the existing build owner.
        train_release = root / 'train-release'; train_release.mkdir()
        (train_release/'workloads').symlink_to(ROOT/'workloads', target_is_directory=True)
        train_application = train_release/'generated/artifacts/train_bot'
        compiler_directory=root/'compiler';compiler_directory.mkdir()
        compiler=compiler_directory/'go';linker_facts=root/'train-linker-facts.json'
        real_go=shutil.which('go');assert real_go
        compiler.write_text('#!'+sys.executable+'\nimport json,os,sys\nfrom pathlib import Path\na=sys.argv[1:]\n'
            +'if "-ldflags" in a:\n Path('+repr(str(linker_facts))+').write_text(json.dumps(a[a.index("-ldflags")+1]))\n'
            +'os.execv('+repr(real_go)+',['+repr(real_go)+']+a)\n')
        compiler.chmod(0o755)
        producer = '''set -euo pipefail
array_contains() { local needle="$1"; shift; local item; for item in "$@"; do [[ "$item" != "$needle" ]] || return 0; done; return 1; }
prepare_housekeeper_artifact_reuse() { :; }
check_local_build() { :; }
require_cmd() { command -v "$1" >/dev/null; }
local_docker() {
  local argument
  for argument in "$@"; do
    if [[ "$argument" == type=local,dest=* ]]; then
      cp "$FIXTURE_CA" "${argument#type=local,dest=}/ca-certificates.crt"
    fi
  done
}
unset ARBUZAS_RELEASE_ID ARBUZAS_RELEASE_SOURCE_COMMIT ARBUZAS_RELEASE_SOURCE_DIRTY ARBUZAS_RELEASE_SOURCE_SHA256
ARBUZAS_RELEASE_DIR="$2"
ARBUZAS_RELEASE_ID=fixture
ARBUZAS_RELEASE_SOURCE_COMMIT=''' + 'c' * 40 + '''
ARBUZAS_RELEASE_SOURCE_DIRTY=clean
ARBUZAS_RELEASE_SOURCE_SHA256=''' + SOURCE + '''
COMPOSE_BUILD_SERVICES=(train_bot)
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$1"
''' + function(source, 'build_local_component_artifacts') + '\nbuild_local_component_artifacts\n'
        build_env=dict(os.environ, GOPROXY='off', FIXTURE_CA=str(ca_path),
            PATH=str(compiler_directory)+os.pathsep+os.environ['PATH'])
        result = subprocess.run(['bash', '-c', producer, 'fixture', str(native), str(train_release)],
            env=build_env, capture_output=True, timeout=120)
        assert result.returncode == 0, result.stderr
        count += 1
        # Evaluate the actual version owner with the same linker input used for
        # the Linux main; do not add a product flag or parse executable bytes.
        witness=root/'train-version';witness.mkdir()
        for name in ('go.mod','go.sum'):
            shutil.copy2(ROOT/'workloads/train-bot'/name,witness/name)
        shutil.copytree(ROOT/'workloads/train-bot/internal/version',witness/'internal/version')
        (witness/'main.go').write_text('package main\nimport("encoding/json";"os";v "github.com/ropepop/ops/workloads/train-bot/internal/version")\n'
            +'func main(){json.NewEncoder(os.Stdout).Encode(map[string]string{"releaseId":v.ReleaseID,"commit":v.Commit,"dirty":v.Dirty,"sourceSha256":v.SourceSHA256,"buildTime":v.BuildTime})}\n')
        witness_program=witness/'version'
        result=subprocess.run([real_go,'build','-mod=readonly','-p=1','-buildvcs=false','-trimpath',
            '-ldflags',json.loads(linker_facts.read_text()),'-o',str(witness_program),'.'],cwd=witness,
            env=dict(build_env,GOTOOLCHAIN='go1.26.7',GOENV='off',CGO_ENABLED='0',GOFLAGS='',GOWORK='off',
                GOOS='',GOARCH='',GOMAXPROCS='2'),capture_output=True,timeout=30)
        assert result.returncode==0,result.stderr
        result=subprocess.run([str(witness_program)],capture_output=True,timeout=5)
        assert result.returncode==0,result.stderr
        facts=json.loads(result.stdout)
        assert {key:facts[key] for key in ('releaseId','commit','dirty','sourceSha256')}=={
            'releaseId':'fixture','commit':'c'*40,'dirty':'clean','sourceSha256':SOURCE},facts
        assert datetime.datetime.fromisoformat(facts['buildTime']).utcoffset()==datetime.timedelta(0),facts
        health=write('compiled-train-version.json',{'version':facts})
        identity_env=dict(os.environ,EXPECTED_RELEASE_ID='fixture',EXPECTED_RELEASE_SOURCE_COMMIT='c'*40,
            EXPECTED_RELEASE_SOURCE_DIRTY='clean',EXPECTED_RELEASE_SOURCE_SHA256=SOURCE)
        result=subprocess.run([str(native),'release-identity',str(health)],env=identity_env,capture_output=True,timeout=5)
        assert result.returncode==0,result.stderr
        count+=1
        # The fast caller must admit the served identity after readiness, rather
        # than accepting any healthy process. Old releases lacking source facts
        # keep their existing skip; unselected Train is never queried.
        release_env=train_release/'release.env'
        release_facts=''.join(key.replace('EXPECTED_','ARBUZAS_')+'='+value+'\n'
            for key,value in identity_env.items() if key.startswith('EXPECTED_RELEASE_'))
        smoke=function(source,'validate_remote_selected_smoke_health')
        defaults=''.join(name+'=fixture\n' for name in sorted(set(re.findall(r'\$\{([A-Z][A-Z0-9_]+)',smoke))))
        caller='set -euo pipefail\n'+defaults+'''
compose_target_service_args() { printf ' train_bot'; }
populate_current_diagnostic_services() { :; }
validate_remote_probe() {
  [[ "$2" != 'batched selected-service smoke readiness' ]] || return 0
  bash -euo pipefail -c "$3"
}
compose() { printf 'identity\\n' >> "$FIXTURE_EFFECTS"; cat "$FIXTURE_HEALTH"; }
export -f compose
VALIDATE_SATIKSME=0 VALIDATE_TICKET_PHONE_BRIDGE=0 VALIDATE_QBITTORRENT=0 VALIDATE_JELLYFIN=0
VALIDATE_MESHCENTRAL=0 VALIDATE_TICKET_REMOTE=0
VALIDATION_PROFILE=fast REMOTE_CURRENT_LINK=fixture
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$1"
ARBUZAS_FAST_SMOKE_TIMEOUT_SECONDS=4
VALIDATE_TRAIN="$3"
''' + function(source,'validate_remote_release_identity') + smoke + '\nvalidate_remote_selected_smoke_health "$2" 1\n'
        effects_path=root/'identity-effects';temporary=root/'identity-temporary';temporary.mkdir()
        caller_env=dict(os.environ,FIXTURE_HEALTH=str(health),FIXTURE_EFFECTS=str(effects_path),TMPDIR=str(temporary))
        for fault in ('none','releaseId','commit','dirty','sourceSha256','buildTime','legacy','unselected'):
            release_env.write_text('' if fault=='legacy' else release_facts)
            served=copy.deepcopy(facts)
            if fault in served:served[fault]='unknown'
            health.write_bytes(encode({'version':served}));effects_path.write_text('')
            result=subprocess.run(['bash','-c',caller,'fixture',str(native),str(train_release),
                '0' if fault=='unselected' else '1'],env=caller_env,capture_output=True,timeout=10)
            assert (result.returncode==0)==(fault in ('none','legacy','unselected')),(fault,result.stderr)
            assert effects_path.read_text()==('' if fault in ('legacy','unselected') else 'identity\n'),fault
            assert not list(temporary.iterdir()),'identity caller left temporary health data'
            count+=1
        health.write_bytes(encode({'version':facts}));release_env.write_text(release_facts)
        ready_programs = {}
        for name in ('train-bot','train-scrape','train-bundle'):
            ready = root / ('ready-' + name); shutil.copy2(train_application/name,ready)
            ready_programs[name] = ready
        train_manifest=(train_application/'manifest.json').read_bytes()
        cli('artifact-component-check','train_bot',train_application,'fixture',SOURCE)
        value=json.loads(train_manifest)
        assert set(value['files'])=={'train-bot','train-scrape','train-bundle','ca-certificates.crt'}
        assert value['entrypoint']=='/usr/local/bin/train-bot' and value['runtime']==runtime
        for name,ready in ready_programs.items():
            for fault in ('bytes','mode','missing','link','platform'):
                target=train_application/name
                if fault=='bytes':target.write_bytes(target.read_bytes()+b'changed')
                elif fault=='mode':target.chmod(0o644)
                elif fault=='missing':target.unlink()
                elif fault=='link':target.unlink();target.symlink_to(ready)
                else:
                    changed=bytearray(target.read_bytes());changed[18:20]=b'\xb7\x00';target.write_bytes(changed)
                cli('artifact-component-check','train_bot',train_application,'fixture',SOURCE,good=False)
                target.unlink(missing_ok=True);shutil.copy2(ready,target);target.chmod(0o755)
        train_model={'services':{'train_bot':{'image':runtime,'entrypoint':[],
            'command':['/bin/sh','-lc','export SCRAPER_EXECUTABLE="/usr/local/bin/train-scrape"\nexport TRAIN_BUNDLE_EXECUTABLE="/usr/local/bin/train-bundle"\nexec /usr/local/bin/train-bot'],
            'volumes':[{'type':'bind','source':str(train_application),'target':'/usr/local/bin','read_only':True,'bind':{'create_host_path':False}},
                {'type':'bind','source':str(train_application/'ca-certificates.crt'),'target':'/etc/ssl/certs/ca-certificates.crt','read_only':True,'bind':{'create_host_path':False}}]}}}
        cli('artifact-compose-programs',write('train-compose.json',train_model),'train_bot')
        for fault in ('writable','missing-helper-export','wrong-command','wrong-runtime','wrong-ca'):
            changed=copy.deepcopy(train_model);service=changed['services']['train_bot']
            if fault=='writable':service['volumes'][0]['read_only']=False
            elif fault=='missing-helper-export':service['command'][2]='exec /usr/local/bin/train-bot'
            elif fault=='wrong-command':service['command'][2]+='\nexec /bin/true'
            elif fault=='wrong-runtime':service['image']='alpine:latest'
            else:service['volumes'][1]['source']=str(application/'ca-certificates.crt')
            cli('artifact-compose-programs',write('train-denial.json',changed),'train_bot',good=False)
        cli('artifact-compose-programs',write('legacy-train-compose.json',{'services':{'train_bot':{'image':REF}}}),'train_bot')
        cli('artifact-component-check','unsupported',train_application,good=False)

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
        for rows, expected_id in ((modern, manifest_id), (classic, config_id)):
            cached = copy.deepcopy(rows)
            cached[0]['RepoTags'] = ['example.invalid/train-bot:retained']
            cached_path = write('cached.json', cached)
            assert cli('artifact-images-cache-check', receipt, cached_path, 'fixture', SOURCE, REF).stdout.decode() == f'{expected_id}\t{REF}\n'
            cli('artifact-images-check', receipt, cached_path, 'fixture', SOURCE, REF, good=False)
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
            if change != 'ambiguous':
                cli('artifact-images-cache-check', receipt, write(change + '.json', rows), 'fixture', SOURCE, REF, good=False)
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
        (release.parents[1] / 'release.env').write_text('SYNTHETIC_FIXTURE=1\n')
        shutil.copytree(train_application,release/'train_bot')
        bin_dir = root / 'bin'; bin_dir.mkdir()
        docker = bin_dir / 'docker'
        docker.write_text('''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
root = Path(os.environ['ROOT_ARTIFACT_FIXTURE']); args = sys.argv[1:]; fault = os.environ['FAULT']
with (root / 'effects').open('a') as out: out.write(' '.join(args[:2]) + '\\n')
engine = root / 'engine.json'
rows = json.loads(engine.read_text())
if args[:2] == ['image', 'load']:
    if fault == 'load': raise SystemExit(71)
    if fault == 'unpack': print('Error: unpack failed')
    engine.write_bytes((root / 'inspect.json').read_bytes())
elif args[:2] == ['image', 'inspect']:
    if args[2:] == ['--help']: raise SystemExit(0)
    if fault == 'inspect': raise SystemExit(72)
    refs = args[2:]
    found = [row for row in rows if row['Id'] in refs or any(tag in refs for tag in row.get('RepoTags', []))]
    print(json.dumps(found))
    if not found: raise SystemExit(1)
elif args[:2] == ['image', 'tag']:
    found = [row for row in rows if row['Id'] == args[2]]
    if not found or fault == 'evicted': raise SystemExit(74)
    for row in rows:
        row['RepoTags'] = [tag for tag in row.get('RepoTags', []) if tag != args[3]]
    found[0]['RepoTags'].append(args[3]); engine.write_text(json.dumps(rows))
elif args[:2] == ['run', '--rm']:
    if '--entrypoint' in args and args[args.index('--entrypoint')+1] == '/app/qbittorrent-housekeeper':
        if fault == 'component-loader': raise SystemExit(127)
        print('parse SOFT_CAP_BYTES: invalid digit found in string'); raise SystemExit(1)
    if '--entrypoint' in args and args[args.index('--entrypoint')+1] == '/bin/sh':
        raise SystemExit(76 if fault == 'component-runtime' else 0)
    if fault == 'smoke': raise SystemExit(73)
    if not any(args[-1] in row.get('RepoTags', []) for row in rows): raise SystemExit(75)
else: raise SystemExit(90)
''')
        docker.chmod(0o755)
        if not shutil.which('timeout'):
            # The enclosing fixture process has a ten-second deadline on Mac.
            timer = bin_dir / 'timeout'
            timer.write_text('#!/bin/sh\nshift\nexec "$@"\n'); timer.chmod(0o755)
        temporary = root / 'tmp'; temporary.mkdir()
        env = dict(os.environ, ROOT_ARTIFACT_FIXTURE=str(root), PATH=str(bin_dir) + ':' + os.environ['PATH'], TMPDIR=str(temporary))
        installed_component = release / 'qbittorrent_housekeeper'
        shutil.copytree(application, installed_component)
        component_harness = '''set -euo pipefail
remote_root_shell() { bash -euo pipefail -c "$1"; }
shell_quote() { printf '%q' "$1"; }
array_contains() { local value="$1" item; shift; for item in "$@"; do [[ "$item" != "$value" ]] || return 0; done; return 1; }
REMOTE_RELEASES_ROOT="$ROOT_ARTIFACT_FIXTURE/releases"
ARBUZAS_RELEASE_ID=fixture
ARBUZAS_RELEASE_SOURCE_SHA256=''' + SOURCE + '''
ARBUZAS_QBITTORRENT_PUID=1000; ARBUZAS_QBITTORRENT_PGID=1000
COMPOSE_BUILD_SERVICES=(qbittorrent_housekeeper)
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$1"
''' + function(source, 'load_remote_component_artifacts') + '\nload_remote_component_artifacts\n'
        for fault in ('none', 'component-loader', 'component-runtime', 'component-bytes', 'component-source'):
            effects = root / 'effects'; effects.write_text(''); write('engine.json', [])
            if fault == 'component-bytes': (installed_component / 'qbittorrent-housekeeper').write_bytes(elf + b'changed')
            body = component_harness.replace(SOURCE, 'b' * 64) if fault == 'component-source' else component_harness
            result = subprocess.run(['bash', '-c', body, 'fixture', str(native)], env=dict(env, FAULT=fault), capture_output=True, timeout=10)
            assert (result.returncode == 0) == (fault == 'none'), (fault, result.stderr)
            if fault in ('component-bytes', 'component-source'): assert not effects.read_text()
            (installed_component / 'qbittorrent-housekeeper').write_bytes(elf)
            count += 1

        # A later unrelated release keeps the original build identity and
        # executable through the actual retained-component copying owner.
        current = root / 'current'; current.symlink_to(release.parents[1])
        retained_harness = '''set -euo pipefail
shell_quote() { printf '%q' "$1"; }
array_contains() { local value="$1" item; shift; for item in "$@"; do [[ "$item" != "$value" ]] || return 0; done; return 1; }
COMPOSE_BUILD_SERVICES=()
REMOTE_CURRENT_LINK="$ROOT_ARTIFACT_FIXTURE/current"
REMOTE_RELEASES_ROOT="$ROOT_ARTIFACT_FIXTURE/releases"
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$1"
remote_tmp_dir="$ROOT_ARTIFACT_FIXTURE/releases/next"
mkdir -p "$remote_tmp_dir"
''' + function(source, 'clone_retained_component_artifacts') + '\neval "$(clone_retained_component_artifacts)"\n'
        result = subprocess.run(['bash', '-c', retained_harness, 'fixture', str(native)], env=env, capture_output=True, timeout=10)
        assert result.returncode == 0, result.stderr
        retained = root / 'releases/next/generated/artifacts/qbittorrent_housekeeper'
        assert (retained / 'manifest.json').read_bytes() == component_manifest
        cli('artifact-component-check', 'qbittorrent_housekeeper', retained)

        # A selected unchanged package must reach the build owner without
        # invoking the compiler or export engine, and keep its original receipt.
        local_release = root / 'local-reuse'
        (local_release / 'workloads/qbittorrent-housekeeper').mkdir(parents=True)
        (local_release / 'release.env').write_text('SYNTHETIC_FIXTURE=1\n')
        reuse_harness = '''set -euo pipefail
remote_root_shell() { bash -euo pipefail -c "$1"; }
shell_quote() { printf '%q' "$1"; }
array_contains() { local value="$1" item; shift; for item in "$@"; do [[ "$item" != "$value" ]] || return 0; done; return 1; }
log() { :; }
check_local_build() { :; }
require_cmd() { :; }
go() { printf 'compile\\n' >> "$ROOT_ARTIFACT_FIXTURE/effects"; return 79; }
local_docker() { printf 'export\\n' >> "$ROOT_ARTIFACT_FIXTURE/effects"; return 78; }
REMOTE_CURRENT_LINK="$ROOT_ARTIFACT_FIXTURE/current"
REMOTE_RELEASES_ROOT="$ROOT_ARTIFACT_FIXTURE/releases"
ARBUZAS_RELEASE_DIR="$ROOT_ARTIFACT_FIXTURE/local-reuse"
ARBUZAS_RELEASE_ID=reused
ARBUZAS_RELEASE_SOURCE_SHA256=''' + SOURCE + '''
COMPOSE_BUILD_SERVICES=(qbittorrent_housekeeper)
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$1"
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$1"
''' + function(source, 'prepare_housekeeper_artifact_reuse') + function(source, 'build_local_component_artifacts')
        effects.write_text('')
        result = subprocess.run(['bash', '-c', reuse_harness + '\nbuild_local_component_artifacts\n', 'fixture', str(native)], env=env, capture_output=True, timeout=10)
        assert result.returncode == 0 and not effects.read_text(), (result.returncode, result.stderr, effects.read_text())
        count += 1

        original_release = installed_component.parents[2]
        (original_release / 'infra/example.invalid/docker').mkdir(parents=True)
        (original_release / 'infra/example.invalid/docker/compose.yml').write_text('services: {}\n')
        shutil.copytree(original_release / 'infra', local_release / 'infra')
        for service in ('train-bot', 'satiksme-bot', 'ticket-remote'):
            for owner in (original_release, local_release):
                asset = owner / f'workloads/{service}/internal/web/static/app.js'
                asset.parent.mkdir(parents=True); asset.write_text('retained asset\n')
        for name in ('qbittorrent-housekeeper', 'ca-certificates.crt', 'manifest.json'):
            assert (installed_component / name).read_bytes() == (application / name).read_bytes()
        original_stats = {name: (installed_component / name).stat() for name in ('qbittorrent-housekeeper', 'ca-certificates.crt', 'manifest.json')}
        received_owner = reuse_harness + '''
ARBUZAS_HOST=fixture; VALIDATE_TINY_VLESS=0
ARBUZAS_QBITTORRENT_PUID=1000; ARBUZAS_QBITTORRENT_PGID=1000
FAST_RELEASE_OVERLAY_PATHS=(release.env)
ARCHIVE="$ROOT_ARTIFACT_FIXTURE/reuse-upload.tar.gz"
harden_remote_release_env_permissions() { :; }
upload_remote_file() { UPLOADED_PATH="$2"; cp "$1" "$ARCHIVE"; cp "$1" "$ARCHIVE.capture"; }
remote_shell() { local script="${1//$UPLOADED_PATH/$ARCHIVE}"; bash -euo pipefail -c "$script"; }
sudo() { [[ "$1" == -n ]]; shift; "$@"; }
mv() { printf 'publish\\n' >> "$ROOT_ARTIFACT_FIXTURE/effects"; command mv "$@"; }
export -f sudo mv
''' + ''.join(function(source, name) for name in ('archive_tar', 'pack_runtime_release', 'clone_reused_tiny_release_artifacts', 'clone_retained_component_artifacts', 'copy_release_to_remote', 'copy_fast_release_overlay_to_remote', 'load_remote_component_artifacts'))
        for profile in ('standard', 'fast'):
            # Even a stale local subtree must not be packed or replace the
            # exact retained package chosen by the successful source check.
            local_component = local_release / 'generated/artifacts/qbittorrent_housekeeper'
            local_component.mkdir(parents=True, exist_ok=True)
            (local_component / 'local-stale').write_text('must not ship\n')
            body = received_owner + f'\nARBUZAS_RELEASE_ID=reused-{profile}\nbuild_local_component_artifacts\n'
            body += f'copy_{"fast_release_overlay" if profile == "fast" else "release"}_to_remote\nload_remote_component_artifacts\n'
            effects.write_text('')
            result = subprocess.run(['bash', '-c', body, 'fixture', str(native)], env=dict(env, FAULT='none'), capture_output=True, timeout=10)
            assert result.returncode == 0 and 'compile' not in effects.read_text() and 'export' not in effects.read_text() and 'publish' in effects.read_text(), (profile, result.stderr, effects.read_text())
            with tarfile.open(root / 'reuse-upload.tar.gz.capture') as payload:
                assert not any(name.startswith('generated/artifacts/qbittorrent_housekeeper') for name in payload.getnames())
            copied = root / f'releases/reused-{profile}/generated/artifacts/qbittorrent_housekeeper'
            assert (copied / 'manifest.json').read_bytes() == component_manifest
            for name, metadata in original_stats.items():
                assert (copied / name).stat().st_ino == metadata.st_ino
                assert (installed_component / name).stat().st_mode == metadata.st_mode
            cli('artifact-component-check', 'qbittorrent_housekeeper', copied, 'fixture', SOURCE)
            current.unlink(); current.symlink_to(copied.parents[2])
            count += 1
        current.unlink(); current.symlink_to(original_release)

        other = root / 'releases/other'; shutil.copytree(original_release, other)
        other_component = other / 'generated/artifacts/qbittorrent_housekeeper'
        (other_component / 'manifest.json').write_bytes(cli('artifact-component-receipt', 'qbittorrent_housekeeper', other_component, 'other', 'b' * 64).stdout)
        body = received_owner + '\nARBUZAS_RELEASE_ID=frozen-reuse\nbuild_local_component_artifacts\n'
        body += 'ln -sfn ' + shlex.quote(str(other)) + ' "$REMOTE_CURRENT_LINK"\ncopy_release_to_remote\nload_remote_component_artifacts\n'
        result = subprocess.run(['bash', '-c', body, 'fixture', str(native)], env=dict(env, FAULT='none'), capture_output=True, timeout=10)
        assert result.returncode == 0, result.stderr
        frozen_component = root / 'releases/frozen-reuse/generated/artifacts/qbittorrent_housekeeper'
        assert (frozen_component / 'manifest.json').read_bytes() == component_manifest
        current.unlink(); current.symlink_to(original_release)
        count += 1

        # A valid source mismatch or an absent legacy package enters the fresh
        # producer; invalid retained state stops before compiler/export effects.
        legacy = root / 'releases/legacy'; legacy.mkdir()
        shutil.copytree(train_application,legacy/'generated/artifacts/train_bot')
        for fault in ('source-mismatch', 'legacy', 'bytes', 'ca-missing', 'manifest', 'runtime', 'target', 'mode', 'link'):
            shutil.rmtree(local_release / 'generated', ignore_errors=True)
            current.unlink(); current.symlink_to(legacy if fault == 'legacy' else original_release)
            if fault == 'bytes': (installed_component / 'qbittorrent-housekeeper').write_bytes(elf + b'changed')
            elif fault == 'ca-missing': (installed_component / 'ca-certificates.crt').unlink()
            elif fault == 'manifest': (installed_component / 'manifest.json').write_text('{invalid')
            elif fault in ('runtime', 'target'):
                changed = json.loads(component_manifest); changed['runtime' if fault == 'runtime' else 'platform'] = 'unsupported'
                (installed_component / 'manifest.json').write_bytes(encode(changed))
            elif fault == 'mode': (installed_component / 'qbittorrent-housekeeper').chmod(0o644)
            elif fault == 'link':
                (installed_component / 'qbittorrent-housekeeper').unlink(); (installed_component / 'qbittorrent-housekeeper').symlink_to(program)
            body = reuse_harness.replace(SOURCE, 'b' * 64) if fault == 'source-mismatch' else reuse_harness
            effects.write_text('')
            result = subprocess.run(['bash', '-c', body + '\nbuild_local_component_artifacts\n', 'fixture', str(native)], env=env, capture_output=True, timeout=10)
            assert result.returncode != 0, (fault, result.stderr)
            assert effects.read_text() == ('compile\n' if fault in ('source-mismatch', 'legacy') else ''), (fault, result.stderr, effects.read_text())
            for name, content, mode in (('qbittorrent-housekeeper', elf, 0o755), ('ca-certificates.crt', ca, 0o644), ('manifest.json', component_manifest, 0o644)):
                target = installed_component / name; target.unlink(missing_ok=True); target.write_bytes(content); target.chmod(mode)
            count += 1
        current.unlink(); current.symlink_to(original_release)

        fresh_producer = '''
go() {
  printf 'compile\\n' >> "$ROOT_ARTIFACT_FIXTURE/effects"
  while [[ "$1" != -o ]]; do shift; done
  cp "$ROOT_ARTIFACT_FIXTURE/component/qbittorrent-housekeeper" "$2"
}
local_docker() {
  printf 'export\\n' >> "$ROOT_ARTIFACT_FIXTURE/effects"
  local argument
  for argument in "$@"; do
    if [[ "$argument" == type=local,dest=* ]]; then
      cp "$ROOT_ARTIFACT_FIXTURE/component/ca-certificates.crt" "${argument#type=local,dest=}/ca-certificates.crt"
    fi
  done
}
'''
        for fault in ('source-mismatch', 'legacy'):
            shutil.rmtree(local_release / 'generated', ignore_errors=True)
            current.unlink(); current.symlink_to(legacy if fault == 'legacy' else original_release)
            expected_source = 'b' * 64 if fault == 'source-mismatch' else SOURCE
            body = received_owner.replace(SOURCE, expected_source) + fresh_producer
            body += f'\nARBUZAS_RELEASE_ID=fresh-{fault}\nbuild_local_component_artifacts\ncopy_release_to_remote\nload_remote_component_artifacts\n'
            effects.write_text('')
            result = subprocess.run(['bash', '-c', body, 'fixture', str(native)], env=dict(env, FAULT='none'), capture_output=True, timeout=10)
            assert result.returncode == 0 and effects.read_text().startswith('compile\nexport\npublish\n'), (fault, result.stderr, effects.read_text())
            fresh = root / f'releases/fresh-{fault}/generated/artifacts/qbittorrent_housekeeper'
            cli('artifact-component-check', 'qbittorrent_housekeeper', fresh, f'fresh-{fault}', expected_source)
            with tarfile.open(root / 'reuse-upload.tar.gz.capture') as payload:
                assert 'generated/artifacts/qbittorrent_housekeeper/qbittorrent-housekeeper' in payload.getnames()
            count += 1
        current.unlink(); current.symlink_to(original_release)

        # After omission, late corruption/eviction must fail before publishing.
        # A valid JSON reformat still differs from the frozen original receipt.
        for profile in ('standard', 'fast'):
            for fault in ('bytes', 'manifest', 'evicted'):
                effects.write_text('')
                body = received_owner + f'\nARBUZAS_RELEASE_ID=late-{profile}-{fault}\nbuild_local_component_artifacts\n'
                path = str(installed_component / ('qbittorrent-housekeeper' if fault == 'bytes' else 'manifest.json'))
                if fault == 'bytes': body += 'printf changed >> ' + shlex.quote(path) + '\n'
                elif fault == 'manifest': body += 'printf "\\n" >> ' + shlex.quote(path) + '\n'
                else: body += 'mv ' + shlex.quote(str(installed_component)) + ' ' + shlex.quote(str(installed_component) + '.saved') + '\n: > "$ROOT_ARTIFACT_FIXTURE/effects"\n'
                body += f'copy_{"fast_release_overlay" if profile == "fast" else "release"}_to_remote\n'
                result = subprocess.run(['bash', '-c', body, 'fixture', str(native)], env=dict(env, FAULT='none'), capture_output=True, timeout=10)
                assert result.returncode != 0 and 'publish' not in effects.read_text() and not (root / f'releases/late-{profile}-{fault}').exists(), (profile, fault, result.stderr, effects.read_text())
                if fault == 'evicted': Path(str(installed_component) + '.saved').rename(installed_component)
                else: (installed_component / ('qbittorrent-housekeeper' if fault == 'bytes' else 'manifest.json')).write_bytes(elf if fault == 'bytes' else component_manifest)
                count += 1
        harness = '''set -euo pipefail
remote_root_shell() { bash -euo pipefail -c "$1"; }
release_image_references() { printf '%s\\n' 'example.invalid/train-bot:fixture'; }
shell_quote() { printf '%q' "$1"; }
REMOTE_RELEASES_ROOT="$ROOT_ARTIFACT_FIXTURE/releases"
ARBUZAS_RELEASE_ID=fixture
ARBUZAS_RELEASE_SOURCE_SHA256=''' + SOURCE + '''
DEPLOYMENT_VALIDATE_REMOTE_TOOL="$1"
''' + function(source, 'release_image_cache_script') + function(source, 'load_remote_release_images') + '\nload_remote_release_images\n'
        for fault in ('none', 'load', 'unpack', 'inspect', 'smoke', 'corrupt-transfer'):
            effects = root / 'effects'; effects.write_text('')
            write('engine.json', [])
            if fault == 'corrupt-transfer': (release / 'images.tar.gz').write_bytes(b'broken transfer')
            result = subprocess.run(['bash', '-c', harness, 'fixture', str(native)], env=dict(env, FAULT=fault), capture_output=True, timeout=10)
            assert (result.returncode == 0) == (fault == 'none'), (fault, result.stderr)
            if fault == 'corrupt-transfer': assert not effects.read_text()
            if fault in ('load', 'unpack', 'inspect'): assert 'run --rm' not in effects.read_text()
            count += 1

        # The real pre-pack decision and receiving owner share exact cache proof.
        # Changed/missing content ships normally; late eviction never tags or loads.
        (release / 'images.tar.gz').write_bytes((root / 'images.tar.gz').read_bytes())
        probe = harness[:harness.index(function(source, 'load_remote_release_images'))]
        probe += '''
remote_root_shell() { bash -euo pipefail -c "$1"; }
log() { :; }
ARBUZAS_RELEASE_DIR="$ROOT_ARTIFACT_FIXTURE/releases/fixture"
REMOTE_CURRENT_LINK="$ROOT_ARTIFACT_FIXTURE/current"
DEPLOYMENT_VALIDATE_LOCAL_TOOL="$1"
''' + function(source, 'archive_tar') + function(source, 'pack_runtime_release') + function(source, 'tiny_release_reuse_script') + function(source, 'prepare_release_artifact_reuse') + '''
prepare_release_artifact_reuse
pack_runtime_release "$ROOT_ARTIFACT_FIXTURE/payload.tar.gz"
printf 'reuse=%s\\n' "$RELEASE_REUSE_IMAGES"
'''
        for fault, rows, reuse in (
                ('cached', [{'RepoTags': ['example.invalid/train-bot:retained'], 'Id': config_id, 'Os': 'linux', 'Architecture': 'amd64'}], True),
                ('missing', [], False),
                ('changed', [{'RepoTags': [REF], 'Id': 'sha256:' + 'b' * 64, 'Os': 'linux', 'Architecture': 'amd64'}], False),
                ('wrong-platform', [{'RepoTags': [], 'Id': config_id, 'Os': 'linux', 'Architecture': 'arm64'}], False)):
            write('engine.json', rows); effects.write_text('')
            result = subprocess.run(['bash', '-c', probe, 'fixture', str(native)], env=dict(env, FAULT=fault), capture_output=True, timeout=10)
            assert result.returncode == 0 and f'reuse={int(reuse)}' in result.stdout.decode(), (fault, result.stderr)
            assert 'image tag' not in effects.read_text() and 'image load' not in effects.read_text()
            with tarfile.open(root / 'payload.tar.gz') as payload:
                names = set(payload.getnames())
            assert ('generated/artifacts/images.tar.gz' not in names) == reuse
            assert {'generated/artifacts/images.receipt', 'generated/artifacts/source-inspect.json', 'generated/artifacts/images.upload-receipt'} <= names
            if reuse:
                (release / 'images.tar.gz').unlink()
                result = subprocess.run(['bash', '-c', harness, 'fixture', str(native)], env=dict(env, FAULT=fault), capture_output=True, timeout=10)
                assert result.returncode == 0 and 'image tag' in effects.read_text() and 'image load' not in effects.read_text(), result.stderr
                for late_fault in ('missing', 'wrong-platform', 'evicted', 'wrong-source'):
                    write('engine.json', [] if late_fault == 'missing' else rows)
                    if late_fault == 'wrong-platform':
                        changed = copy.deepcopy(rows); changed[0]['Architecture'] = 'arm64'; write('engine.json', changed)
                    effects.write_text('')
                    late_harness = harness.replace(SOURCE, 'c' * 64) if late_fault == 'wrong-source' else harness
                    result = subprocess.run(['bash', '-c', late_harness, 'fixture', str(native)], env=dict(env, FAULT=late_fault), capture_output=True, timeout=10)
                    assert result.returncode != 0 and 'image load' not in effects.read_text() and 'run --rm' not in effects.read_text(), (late_fault, result.stderr)
                    if late_fault != 'evicted': assert 'image tag' not in effects.read_text()
                    count += 1
                (release / 'images.tar.gz').write_bytes((root / 'images.tar.gz').read_bytes())
            else:
                result = subprocess.run(['bash', '-c', harness, 'fixture', str(native)], env=dict(env, FAULT=fault), capture_output=True, timeout=10)
                assert result.returncode == 0 and 'image load' in effects.read_text() and 'image tag' not in effects.read_text() and 'run --rm' in effects.read_text(), (fault, result.stderr)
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
