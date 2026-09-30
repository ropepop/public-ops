#!/usr/bin/env python3
"""Actual frozen/current deployment callers in owned Linux mount namespaces.

Only SSH, Docker build/Certbot and systemd are executable adapters. The actual
ELF, root installer, rename failures, permissions and rollback files are real.
"""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile

REPO=pathlib.Path(__file__).resolve().parents[4]
STAGE=pathlib.Path(os.environ.get('MESH_STAGE',REPO))
CANDIDATE=pathlib.Path(os.environ.get('MESH_CANDIDATE',REPO/'tools/arbuzas/deploy.sh'))
NATIVE=pathlib.Path(os.environ.get('MESH_NATIVE',REPO/'tools/arbuzas/rust/target/release/arbuzas-meshcentral-renew-cert'))
RUNTIME=pathlib.Path('/usr/local/libexec/arbuzas-meshcentral-renew-cert')
CERTS=pathlib.Path('/etc/arbuzas/secrets/meshcentral')
UNITS=pathlib.Path('/etc/systemd/system')
CASES=['frozen-selected','native-selected','frozen-unrelated','native-unrelated','generic-install','build-failure','invalid-native','missing-unit','busy-service','unsupported-timer','unit-rename-failure','native-write-failure','certbot-failure','late-service-failure','rollback-write-failure','rollback-symlink','active-rollback','inactive-rollback','absent-rollback']

DRIVER=r'''set -euo pipefail
fixture=/tmp/owned
load_function() {
  eval "$(awk -v start="$2() {" '$0 == start { copying=1; print; next } copying && /^[a-zA-Z_][a-zA-Z0-9_]*\(\) \{/ { exit } copying { print }' "$1")"
}
remote_shell() { printf '%s\n' 'set -euo pipefail' "$1" | bash -s; }
remote_root_command() { remote_shell "$1"; }
sudo() { [[ "$1" != -n ]] || shift; "$@"; }
log() { printf '%s\n' "$*" >&2; }
tar() {
  local -a args=()
  local arg
  for arg in "$@"; do [[ "$arg" == --no-mac-metadata ]] || args+=("$arg"); done
  command tar "${args[@]}"
}
export -f sudo tar
SCRIPT_DIR="$fixture/source"
REMOTE_RELEASES_ROOT=/etc/arbuzas/releases ARBUZAS_RELEASE_ID=owned-release ARBUZAS_HOST=owned ARBUZAS_USER=ropepop
TARGETED_MODE=1
COMPOSE_TARGET_SERVICES=(meshcentral)
source="$fixture/candidate.sh"
[[ "$F_CASE" != frozen-* ]] || source="$fixture/frozen.sh"
for function in shell_quote targeted_service_selected stage_config_tools_to_remote install_remote_config_tools meshcentral_certificate_restore_commands prepare_remote_meshcentral_certificate_rollback restore_remote_meshcentral_certificate_rollback install_remote_meshcentral_certificate_runtime; do
  load_function "$source" "$function"
done
if [[ "$F_CASE" == *unrelated ]]; then COMPOSE_TARGET_SERVICES=(ticket_remote); fi
if [[ -f /usr/local/libexec/arbuzas-meshcentral-renew-cert ]]; then exec 3< /usr/local/libexec/arbuzas-meshcentral-renew-cert; fi
set +e
if [[ "$F_CASE" == generic-install ]]; then install_remote_config_tools; else install_remote_meshcentral_certificate_runtime; fi
status=$?
set -e
if [[ -e /proc/$$/fd/3 ]]; then cat <&3 > "$fixture/opened-owner";exec 3<&-; fi
printf '%s\n' "$status" > "$fixture/status"
if [[ "$F_CASE" == rollback-symlink ]]; then
  cp --preserve=all "$MESHCENTRAL_CERT_ROLLBACK_ROOT/arbuzas-meshcentral-renew-cert" "$fixture/foreign-owner"
  rm -f /usr/local/libexec/arbuzas-meshcentral-renew-cert
  ln -s "$fixture/foreign-owner" /usr/local/libexec/arbuzas-meshcentral-renew-cert
  set +e
  restore_remote_meshcentral_certificate_rollback "$MESHCENTRAL_CERT_ROLLBACK_ROOT"
  unsafe_status=$?
  set -e
  printf '%s\n' "$unsafe_status" > "$fixture/unsafe-status"
  stat -c '%a' "$fixture/foreign-owner" > "$fixture/foreign-mode"
  rm /usr/local/libexec/arbuzas-meshcentral-renew-cert
  install -o root -g root -m 0755 "$fixture/artifacts/arbuzas-meshcentral-renew-cert" /usr/local/libexec/arbuzas-meshcentral-renew-cert
  restore_remote_meshcentral_certificate_rollback "$MESHCENTRAL_CERT_ROLLBACK_ROOT"
fi
if [[ "$F_CASE" == rollback-write-failure ]]; then
  cp /usr/local/libexec/arbuzas-meshcentral-renew-cert "$fixture/failed-restore-owner"
  rm -f /usr/local/libexec/owned-fill
  restore_remote_meshcentral_certificate_rollback "$MESHCENTRAL_CERT_ROLLBACK_ROOT"
fi
if [[ "$F_CASE" == active-rollback || "$F_CASE" == inactive-rollback || "$F_CASE" == absent-rollback ]]; then
  cp /usr/local/libexec/arbuzas-meshcentral-renew-cert "$fixture/published-owner"
  runuser -u ropepop -- /usr/local/libexec/arbuzas-meshcentral-renew-cert --help > "$fixture/user-help"
  stat -c '%u:%g:%a' /usr/local/libexec/arbuzas-meshcentral-renew-cert > "$fixture/published-meta"
  restore_remote_meshcentral_certificate_rollback "$MESHCENTRAL_CERT_ROLLBACK_ROOT"
fi
'''

DOCKER=r'''#!/usr/bin/python3
import json,os,pathlib,shutil,sys
base=pathlib.Path('/tmp/owned');args=sys.argv[1:];case=os.environ['F_CASE']
with open(base/'effects.jsonl','a') as f:f.write(json.dumps(['docker',*args])+'\n')
if args[:1]==['run'] and any(arg.endswith(':/stage') for arg in args):
    stage=next(arg[:-7] for arg in args if arg.endswith(':/stage'))
    if case=='build-failure':sys.exit(73)
    assert pathlib.Path(stage,'rust/src/meshcentral_cert.rs').is_file()
    for source in (base/'artifacts').iterdir():shutil.copy2(source,pathlib.Path(stage,'native',source.name))
    if case=='invalid-native':pathlib.Path(stage,'native/arbuzas-meshcentral-renew-cert').write_bytes(b'not an executable\n')
elif args[:1]==['run']:
    if '--cidfile' in args:pathlib.Path(args[args.index('--cidfile')+1]).write_text('c'*64)
    if case=='certbot-failure':sys.exit(17)
elif args[-2:]==['config','--services']:print('other\nmeshcentral')
'''
SYSTEMCTL=r'''#!/usr/bin/python3
import json,os,pathlib,subprocess,sys
base=pathlib.Path('/tmp/owned');args=sys.argv[1:];case=os.environ['F_CASE']
with open(base/'effects.jsonl','a') as f:f.write(json.dumps(['systemctl',*args])+'\n')
if args[0]=='is-enabled':
    state=(base/'enabled').read_text().strip() if pathlib.Path('/etc/systemd/system/arbuzas-meshcentral-cert-renew.timer').is_file() else 'not-found'
    print(state);sys.exit(0 if state=='enabled' else 1)
if args[0]=='is-active':
    if args[-1].endswith('.service'):state='active' if case=='busy-service' else 'inactive'
    else:state=(base/'active').read_text().strip()
    if '--quiet' not in args:print(state)
    sys.exit(0 if state=='active' else 3)
if args[0]=='stop':(base/'active').write_text('inactive')
if args[0]=='enable':
    (base/'enabled').write_text('enabled')
    if '--now' in args:(base/'active').write_text('active')
if args[0]=='disable':(base/'enabled').write_text('disabled')
if args[0]=='start':
    if args[-1].endswith('.timer'):(base/'active').write_text('active')
    else:
        status=subprocess.run(['/usr/local/libexec/arbuzas-meshcentral-renew-cert']).returncode
        if status==0 and case=='rollback-write-failure':
            with open('/usr/local/libexec/owned-fill','wb',buffering=0) as f:
                try:
                    while True:f.write(b'x'*4096)
                except OSError as error:
                    if error.errno!=28:raise
        sys.exit(79 if status==0 and case in ['late-service-failure','rollback-write-failure'] else status)
'''

def inside(original,case):
    for name,target in [('etc-arbuzas','/etc/arbuzas'),('libexec','/usr/local/libexec'),('units','/etc/systemd/system'),('state','/srv/arbuzas/meshcentral/certbot'),('run','/run'),('tmp','/tmp')]:
        subprocess.run(['mount','--bind',str(original/name),target],check=True)
    base=pathlib.Path('/tmp/owned')
    if case in ['native-write-failure','rollback-write-failure']:
        data=RUNTIME.read_bytes()
        size='4k' if case=='native-write-failure' else '1m'
        subprocess.run(['mount','-t','tmpfs','-o',f'size={size},mode=755','tmpfs','/usr/local/libexec'],check=True)
        RUNTIME.write_bytes(data);RUNTIME.chmod(0o750)
    if case=='unit-rename-failure':
        path=UNITS/'arbuzas-meshcentral-cert-renew.timer';subprocess.run(['mount','--bind',str(path),str(path)],check=True)
    before={path:(path.read_bytes(),path.stat().st_uid,path.stat().st_gid,path.stat().st_mode&0o7777,path.stat().st_ino) for path in [RUNTIME,UNITS/'arbuzas-meshcentral-cert-renew.service',UNITS/'arbuzas-meshcentral-cert-renew.timer',CERTS/'webserver-cert-public.crt',CERTS/'webserver-cert-private.key'] if path.exists()}
    env=dict(os.environ,PATH=str(base/'bin')+os.pathsep+os.environ['PATH'],F_CASE=case)
    r=subprocess.run(['bash',str(base/'driver.sh')],env=env,capture_output=True,text=True,timeout=20)
    assert r.returncode==0,(case,r.stdout,r.stderr)
    status=int((base/'status').read_text())
    success=case in ['frozen-selected','native-selected','frozen-unrelated','native-unrelated','generic-install','rollback-symlink','active-rollback','inactive-rollback','absent-rollback']
    assert (status==0)==success,(case,status,r.stderr)
    effects=[json.loads(line) for line in (base/'effects.jsonl').read_text().splitlines()] if (base/'effects.jsonl').exists() else []
    for path,(data,uid,gid,mode,inode) in before.items():
        if case in ['frozen-selected','native-selected']:
            if path.parent==CERTS:
                expected=b'new owned public certificate\n' if path.name.endswith('.crt') else b'new owned private key\n'
                assert path.read_bytes()==expected,(case,str(path),'selected certificate bytes')
                continue
            if path==RUNTIME and case=='native-selected':
                assert path.read_bytes()==(base/'artifacts/arbuzas-meshcentral-renew-cert').read_bytes()
                meta=path.stat();assert (meta.st_uid,meta.st_gid,meta.st_mode&0o7777)==(0,0,0o755)
                continue
        if case=='frozen-unrelated' and path==RUNTIME:assert path.read_bytes()!=(data);continue
        assert path.read_bytes()==data,(case,str(path),'bytes changed')
        actual=path.stat();expected_mode=0o755 if path==RUNTIME and case in ['unit-rename-failure','native-write-failure','certbot-failure','late-service-failure','rollback-write-failure','rollback-symlink','active-rollback','inactive-rollback'] else mode
        assert (actual.st_uid,actual.st_gid,actual.st_mode&0o7777)==(uid,gid,expected_mode),(case,str(path),'metadata changed')
        if case in ['native-unrelated','build-failure','invalid-native','missing-unit','busy-service','unsupported-timer']:
            assert actual.st_ino==inode,(case,str(path),'untouched inode changed')
    if case=='rollback-symlink':
        assert int((base/'unsafe-status').read_text())!=0,'unsafe restore accepted a helper symlink'
        assert (base/'foreign-mode').read_text().strip()=='750','unsafe restore changed the symlink target'
    if case=='rollback-write-failure':
        assert (base/'failed-restore-owner').read_bytes()==(base/'artifacts/arbuzas-meshcentral-renew-cert').read_bytes(), 'failed restore replaced the complete published helper'
        assert 'MeshCentral rollback needs attention:' in r.stderr
    if case=='frozen-unrelated':assert RUNTIME.read_bytes()==(base/'old-owner.sh').read_bytes() and effects
    if case=='native-unrelated':assert not effects
    if case=='native-selected':subprocess.run(['runuser','-u','ropepop','--',str(RUNTIME),'--help'],check=True,stdout=subprocess.DEVNULL)
    if case in ['frozen-selected','native-selected']:
        assert sum(entry[:1]==['systemctl'] and entry[1:2]==['start'] and entry[-1].endswith('.service') for entry in effects)==1
        assert any(entry[:1]==['docker'] and entry[-2:]==['restart','meshcentral'] for entry in effects)
        for path,mode in [(CERTS/'webserver-cert-public.crt',0o644),(CERTS/'webserver-cert-private.key',0o600)]:
            meta=path.stat();assert (meta.st_uid,meta.st_gid,meta.st_mode&0o7777)==(0,0,mode)

    if case=='generic-install':
        assert all(not entry[1:2]==['start'] for entry in effects if entry[:1]==['systemctl'])
        for source in (base/'generic').iterdir():
            path=pathlib.Path('/usr/local/libexec')/source.name;assert path.read_bytes()==source.read_bytes();subprocess.run([str(path),'--help'],check=True,stdout=subprocess.DEVNULL)
            meta=path.stat();assert (meta.st_uid,meta.st_gid,meta.st_mode&0o7777)==(0,0,0o755)
        assert RUNTIME.stat().st_ino==before[RUNTIME][4]
    if case in ['build-failure','invalid-native','missing-unit']:
        assert not any(entry[:1]==['systemctl'] for entry in effects),(case,effects)
    if case=='unsupported-timer':assert not any(entry[1:2]==['stop'] for entry in effects)
    if case in ['active-rollback','inactive-rollback','absent-rollback']:
        assert (base/'published-owner').read_bytes()==(base/'artifacts/arbuzas-meshcentral-renew-cert').read_bytes()
        assert (base/'published-meta').read_text().strip()=='0:0:755'
        assert 'usage: arbuzas-meshcentral-renew-cert' in (base/'user-help').read_text()
    if case=='absent-rollback':assert not RUNTIME.exists() and not (UNITS/'arbuzas-meshcentral-cert-renew.timer').exists()
    initial_enabled='disabled' if case=='inactive-rollback' else 'masked' if case=='unsupported-timer' else 'enabled'
    assert (base/'enabled').read_text().strip()==initial_enabled if case!='absent-rollback' else (base/'enabled').read_text().strip()=='disabled'
    assert (base/'active').read_text().strip()==('inactive' if case in ['inactive-rollback','absent-rollback'] else 'active')
    if RUNTIME in before:assert (base/'opened-owner').read_bytes()==before[RUNTIME][0],(case,'existing open file was overwritten')
    assert not list(pathlib.Path('/usr/local/libexec').glob('.*.??????')) and not list(UNITS.glob('.*.??????'))
    assert not list(pathlib.Path('/tmp').glob('arbuzas-config-tools.*'))
    backups=list(pathlib.Path('/tmp').glob('arbuzas-meshcentral-rollback.*'))
    for backup in backups:
        meta=backup.stat();assert (meta.st_uid,meta.st_gid,meta.st_mode&0o7777)==(0,0,0o700)
    return {'case':case,'status':status,'effects':len(effects),'rollbackSnapshots':len(backups),'oldOwnerSha':hashlib.sha256(before[RUNTIME][0]).hexdigest() if RUNTIME in before else None}

ASSEMBLY=r'''#!/usr/bin/env bash
set -euo pipefail
script="$1" output="$2"
mkdir -p "$output"
load_function() {
  eval "$(awk -v start="$1() {" '$0 == start { copying=1; print; next } copying && /^[A-Za-z_][A-Za-z0-9_]*\(\) \{/ { exit } copying { print }' "$script")"
  declare -F "$1" >/dev/null
}
for name in remote_target run_ssh shell_quote remote_shell remote_root_command targeted_service_selected stage_config_tools_to_remote meshcentral_certificate_restore_commands prepare_remote_meshcentral_certificate_rollback restore_remote_meshcentral_certificate_rollback install_remote_meshcentral_certificate_runtime; do load_function "$name"; done
SCRIPT_DIR=/owned/source TARGETED_MODE=1 ARBUZAS_RELEASE_ID=owned-release REMOTE_RELEASES_ROOT=/etc/arbuzas/releases
COMPOSE_TARGET_SERVICES=(meshcentral)
log() { :; }
stage_config_tools_to_remote() { printf '%s\n' /tmp/arbuzas-config-tools.fixture; }
remote_root_command() {
  if [[ "$1" == 'umask 077; mktemp -d /tmp/arbuzas-meshcentral-rollback.XXXXXX' ]]; then
    printf '%s\n' /tmp/arbuzas-meshcentral-rollback.fixture
  else
    count=$(find "$output" -type f | wc -l | tr -d ' ')
    printf '%s\n' "$1" > "$output/$count.sh"
    /bin/bash -n "$output/$count.sh"
  fi
}
prepare_remote_meshcentral_certificate_rollback /tmp/arbuzas-meshcentral-rollback.fixture
restore_remote_meshcentral_certificate_rollback /tmp/arbuzas-meshcentral-rollback.fixture
install_remote_meshcentral_certificate_runtime
[[ $(find "$output" -type f | wc -l | tr -d ' ') == 5 ]]
printf '%s\n' 'PASS eleven actual canonical functions loaded; selected snapshot/restore/preflight/install assembly; no SSH/build/host effects'
'''

# macOS Bash3 must assemble the actual quoted scripts without expanding their
# remote variables; native namespace cases below cover the guards themselves.
if len(sys.argv)>1 and sys.argv[1]=='--assembly':
    candidate=pathlib.Path(sys.argv[2]) if len(sys.argv)>2 else CANDIDATE
    frozen=(pathlib.Path(os.environ['MESH_ASSEMBLY_FROZEN']).read_bytes() if 'MESH_ASSEMBLY_FROZEN' in os.environ
        else subprocess.check_output(['git','-C',str(REPO),'show','2cb5a137:tools/arbuzas/deploy.sh']))
    with tempfile.TemporaryDirectory(prefix='mesh-assembly-') as temporary:
        root=pathlib.Path(temporary)
        (root/'driver.sh').write_text(ASSEMBLY)
        (root/'frozen.sh').write_bytes(frozen)
        results=[]
        for owner,source in [('frozen',root/'frozen.sh'),('native',candidate)]:
            run=subprocess.run(['/bin/bash',str(root/'driver.sh'),str(source),str(root/owner)],capture_output=True,text=True)
            results.append({'owner':owner,'rc':run.returncode})
            if owner=='native':
                assert run.returncode==0,(run.stdout,run.stderr)
                assert len(list((root/owner).glob('*.sh')))==5
                assert 'unsafe MeshCentral runtime path: $path' in (root/owner/'0.sh').read_text()
            elif subprocess.check_output(['/bin/bash','--version']).startswith(b'GNU bash, version 3.'):
                assert run.returncode!=0 and 'path: unbound variable' in run.stderr,run.stderr
        print(json.dumps({'actualAssembly':results,'liveEffects':False}))
    sys.exit()

if len(sys.argv)>1 and sys.argv[1]=='inside':
    print(json.dumps(inside(pathlib.Path(sys.argv[2]),sys.argv[3])));sys.exit()

results=[]
frozen=pathlib.Path(os.environ['MESH_FROZEN']).read_bytes() if 'MESH_FROZEN' in os.environ else subprocess.check_output(['git','-C',str(REPO),'show','af78e96f:tools/arbuzas/deploy.sh'])
old=pathlib.Path(os.environ['MESH_OLD']).read_bytes() if 'MESH_OLD' in os.environ else subprocess.check_output(['git','-C',str(REPO),'show','af78e96f:infra/arbuzas/meshcentral/renew-cert.sh'])
units_source=pathlib.Path(os.environ.get('MESH_UNITS',REPO/'infra/arbuzas/meshcentral'))
with tempfile.TemporaryDirectory(prefix='mesh-deploy-e2e-') as temporary:
    root=pathlib.Path(temporary)
    for case in os.environ.get('MESH_CASES',','.join(CASES)).split(','):
        original=root/case;original.mkdir()
        for name in ['etc-arbuzas','libexec','units','state','run','tmp']:(original/name).mkdir()
        base=original/'tmp/owned';base.mkdir()
        for name in ['artifacts','generic','bin','source/rust']:(base/name).mkdir(parents=True)
        for source in pathlib.Path('/usr/local/libexec').glob('arbuzas-*'):
            if source.name in ['arbuzas-qbittorrent-config','arbuzas-cloudflared-config','arbuzas-release-env','arbuzas-tailscale-route','arbuzas-jellyfin-bootstrap','arbuzas-qbittorrent-storage','arbuzas-deployment-validate']:
                shutil.copy2(source,base/'artifacts'/source.name);shutil.copy2(source,base/'generic'/source.name)
        for target in ['artifacts','generic']:
            shutil.copy2(NATIVE.parent/'arbuzas-public-validate',base/target/'arbuzas-public-validate')
        assert len(list((base/'generic').iterdir()))==8
        shutil.copy2(NATIVE,base/'artifacts/arbuzas-meshcentral-renew-cert')
        shutil.copy2(NATIVE.parent/'arbuzas-netdata-dashboard',base/'artifacts/arbuzas-netdata-dashboard')
        (base/'candidate.sh').write_bytes(CANDIDATE.read_bytes());(base/'frozen.sh').write_bytes(frozen);(base/'old-owner.sh').write_bytes(old)
        (base/'driver.sh').write_text(DRIVER)
        for name,body in [('docker',DOCKER),('systemctl',SYSTEMCTL)]:
            (base/'bin'/name).write_text(body);(base/'bin'/name).chmod(0o755)
        for name in ['Cargo.toml','Cargo.lock']:shutil.copy2(STAGE/'tools/arbuzas/rust'/name,base/'source/rust'/name)
        shutil.copytree(STAGE/'tools/arbuzas/rust/src',base/'source/rust/src')
        release=original/'etc-arbuzas/releases/owned-release';(release/'infra/arbuzas/meshcentral').mkdir(parents=True);(release/'infra/arbuzas/docker').mkdir()
        (original/'etc-arbuzas/current').symlink_to('/etc/arbuzas/releases/owned-release')
        for name in ['arbuzas-meshcentral-cert-renew.service','arbuzas-meshcentral-cert-renew.timer']:
            shutil.copy2(units_source/name,release/'infra/arbuzas/meshcentral'/name);shutil.copy2(units_source/name,original/'units'/name)
        (release/'infra/arbuzas/meshcentral/renew-cert.sh').write_bytes(old)
        if case=='unit-rename-failure':
            for path in (release/'infra/arbuzas/meshcentral').glob('*.service'):path.write_text(path.read_text()+'# owned updated unit\n')
            for path in (release/'infra/arbuzas/meshcentral').glob('*.timer'):path.write_text(path.read_text()+'# owned updated unit\n')
        if case=='missing-unit':(release/'infra/arbuzas/meshcentral/arbuzas-meshcentral-cert-renew.service').unlink()
        (release/'release.env').write_text('OWNED=1\n');(release/'infra/arbuzas/docker/compose.yml').write_text('services: {}\n')
        secret=original/'etc-arbuzas/secrets/meshcentral';secret.mkdir(parents=True)
        for name,data,mode in [('cloudflare-api-token',b'owned synthetic token\n',0o600),('webserver-cert-public.crt',b'previous public certificate\n',0o644),('webserver-cert-private.key',b'previous private key\n',0o600)]:
            (secret/name).write_bytes(data);(secret/name).chmod(mode)
        live=original/'state/config/live/mesh-jolkins';live.mkdir(parents=True)
        (live/'fullchain.pem').write_bytes(b'new owned public certificate\n');(live/'privkey.pem').write_bytes(b'new owned private key\n')
        runtime=original/'libexec/arbuzas-meshcentral-renew-cert'
        if case in ['frozen-unrelated','native-unrelated']:shutil.copy2(NATIVE,runtime);runtime.chmod(0o755)
        else:runtime.write_bytes(old);runtime.chmod(0o750)
        if case=='absent-rollback':
            runtime.unlink()
            for path in (original/'units').iterdir():path.unlink()
        (base/'enabled').write_text('masked' if case=='unsupported-timer' else 'disabled' if case=='inactive-rollback' else 'enabled')
        (base/'active').write_text('inactive' if case in ['inactive-rollback','absent-rollback'] else 'active')
        try:
            subprocess.run(['sudo','-n','chown','-R','0:0',str(secret),str(original/'libexec'),str(original/'units')],check=True)
            r=subprocess.run(['sudo','-n','unshare','-m','--propagation','private',sys.executable,'-B',str(pathlib.Path(__file__).resolve()),'inside',str(original),case],capture_output=True,text=True,timeout=30)
            assert r.returncode==0,(case,r.stdout,r.stderr)
            results.append(json.loads(r.stdout))
        finally:subprocess.run(['sudo','-n','chown','-R',f'{os.getuid()}:{os.getgid()}',str(original)],check=True)
print(json.dumps({'actualCallerCases':len(results),'passed':results,'liveEffects':False},indent=2))
