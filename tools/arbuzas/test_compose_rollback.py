#!/usr/bin/env python3
"""Execute the deploy rollback owner against a disposable Docker command boundary.

The failure is the real mixed-release incident: /current has newer Rust source,
while Ticket still runs an older Go image. No Docker daemon or host is touched.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
DEPLOY = ROOT / 'tools/example.invalid/deploy.sh'
CANDIDATE = Path(os.environ.get('ARBUZAS_ROLLBACK_BINARY', ROOT / 'tools/example.invalid/go/bin/arbuzas-compose-rollback-native'))
FAKE_DOCKER = r'''#!/usr/bin/env python3
import hashlib,json,os,sys
from pathlib import Path
def config_hash(row):
 return hashlib.sha256(json.dumps({k:v for k,v in row.items() if k!='build'},sort_keys=True).encode()).hexdigest()
p=Path(os.environ['ROLLBACK_FIXTURE_STATE']);s=json.loads(p.read_text());a=sys.argv[1:]
s['calls'].append(a)
def done(value=None):
 p.write_text(json.dumps(s))
 if value is not None: print(value if isinstance(value,str) else json.dumps(value))
 sys.exit(0)
def service_arg():
 return next(x.split('=',2)[2] for x in a if x.startswith('label=com.docker.compose.service='))
if a==['info']: done()
if a and a[0]=='run':
 p.write_text(json.dumps(s));os.execvp(a[a.index('chroot')+2],a[a.index('chroot')+2:])
if a[:2]==['ps','-aq']:
 name=service_arg();done(name if name in s['containers'] else '')
if a and a[0]=='inspect':
 if '--format' in a: done('\n'.join(s['containers'][n]['Image'] for n in a[3:]))
 done([s['containers'][n] for n in a[1:]])
if a[:2]==['image','inspect']:
 reference=a[-1];image=s['tags'].get(reference,reference)
 if '--format' in a:
  if image not in s['images']:sys.exit(1)
  done(image)
 p.write_text(json.dumps(s));sys.exit(0 if image in s['images'] else 1)
if a[:2]==['rm','-f']:
 for n in a[2:]: s['containers'].pop(n,None)
 done()
if a and a[0]=='compose':
 cfg=a[a.index('-f')+1];model=json.loads(sys.stdin.read() if cfg=='-' else Path(cfg).read_text())
 if 'config' in a:
  if '--services' in a: done('\n'.join(model['services']))
  if '--hash' in a:
   name=a[a.index('--hash')+1];done(name+' '+config_hash(model['services'][name]))
  done(model)
 if 'up' in a:
  names=[n for n in a[a.index('up')+1:] if n in model['services']]
  for n in names:
   row=model['services'][n];image=s['build_image'] if '--build' in a else row['image']
   image=s['tags'].get(image,image)
   if image not in s['images']: sys.exit(1)
   s['containers'][n]={'Image':image,'Config':{'Image':row['image'],'Labels':dict(row['labels'],**{'com.docker.compose.config-hash':config_hash(row)}),'Env':row['environment']}}
  done()
raise SystemExit('unexpected Docker command '+repr(a))
'''

def function(text, name):
    start = text.index(name+'() {\n')
    end = text.index('\n}\n', start)+3
    return text[start:end]


def run_fixture(source, root, bin_dir, state, mode, snapshot, check=True):
    names = ['remote_target', 'run_ssh', 'remote_root_dispatch', 'remote_root_shell', 'rollback_remote_release', 'compose_image_admission_script']
    if mode == 'capture':
        names += ['prepare_remote_release_rollback', 'append_unique', 'array_contains', 'targeted_service_selected']
    funcs = '\n'.join(function(source,n) for n in names)
    # Actual functions/transport, with paths redirected into this owned fixture.
    script = f'''set -euo pipefail
SCRIPT_DIR={str(ROOT / 'tools/example.invalid')!r}
REMOTE_RELEASES_ROOT={str(root / 'releases')!r}
REMOTE_CURRENT_LINK={str(root / 'current')!r}
ARBUZAS_HOST=rollback-fixture
ARBUZAS_USER=fixture
ARBUZAS_SSH_PORT=''
ARBUZAS_SSH_KNOWN_HOSTS_FILE=''
ROOT_FALLBACK_IMAGE=unused
DEPLOYMENT_VALIDATE_REMOTE_TOOL={str(ROOT / "tools/example.invalid/go/bin/arbuzas-deployment-validate-native")!r}
TARGETED_MODE=1
VALIDATE_TUVUMA=0
VALIDATION_PROFILE=fast
requested_release_id=global-r7
previous_release_id=global-r7
ARBUZAS_RELEASE_ID=candidate
COMPOSE_TARGET_SERVICES=(ticket_remote ticket_remote_spacetime_sidecar)
DEPLOY_ROLLBACK_DIR={str(snapshot)!r}
DEPLOY_ROLLBACK_KEEP=1
require_cmd() {{ command -v "$1" >/dev/null; }}
make() {{ :; }}
compose_target_service_args_without_tunnels() {{ printf ' ticket_remote ticket_remote_spacetime_sidecar ticket_hdr_transformer'; }}
compose_target_tunnel_service_args() {{ :; }}
stabilize_remote_declared_docker_no_swap_limits() {{ :; }}
deployment_timing_on_exit() {{ exit "$1"; }}
deployment_timing_on_signal() {{ exit 143; }}
{funcs}
'''
    if mode=='capture':
        script += 'prepare_remote_release_rollback\nprintf "SNAPSHOT=%s\\n" "$DEPLOY_ROLLBACK_DIR"\n'
    else:
        script += 'rollback_remote_release\n'
    env=dict(os.environ,PATH=str(bin_dir)+os.pathsep+os.environ['PATH'],ROLLBACK_FIXTURE_STATE=str(state),TMPDIR=str(root),FIXTURE_PRIVILEGE='sudo')
    result=subprocess.run(['bash'],input=script,text=True,capture_output=True,env=env)
    if check and result.returncode:
        raise AssertionError(result.stdout+result.stderr)
    return result


def main():
    if 'ARBUZAS_ROLLBACK_BINARY' not in os.environ:
        subprocess.run(['make','--silent','-C',str(ROOT/'tools/example.invalid/go'),'build-compose-rollback'],check=True)
    source=DEPLOY.read_text().replace("${SCRIPT_DIR}/go/bin/arbuzas-compose-rollback-native", str(CANDIDATE))
    with tempfile.TemporaryDirectory(prefix='arbuzas-rollback-test.') as tmp:
        root=Path(tmp).resolve();bins=root/'bin';bins.mkdir()
        (bins/'docker').write_text(FAKE_DOCKER);(bins/'docker').chmod(0o755)
        for name,contents in [('ssh', '#!/usr/bin/env bash\nprintf ssh >> "${ROLLBACK_FIXTURE_STATE}.ssh"\nexec bash -c "${!#}"\n'),
                              ('id', '#!/usr/bin/env bash\n[[ "$FIXTURE_PRIVILEGE" == root ]] && echo 0 || echo 1000\n'),
                              ('sudo', '#!/usr/bin/env bash\n[[ "$FIXTURE_PRIVILEGE" == sudo ]] || exit 1\nshift; exec "$@"\n')]:
            (bins/name).write_text(contents);(bins/name).chmod(0o755)
        ids={name:'sha256:'+char*64 for name,char in [('go','a'),('side','b'),('train','c'),('candidate','d'),('newside','e'),('hdr','f')]}
        def row(service,release,image):
            return {'image':f'example.invalid/{service}:{release}','build':{'context':'.'},'labels':{'fixture_hash':release+'-'+service},'environment':{'OLD_CONFIG':release,'PRIVATE_FIXTURE':'do-not-print-$$value'}}
        models={}
        for release in ['global-r7','ticket-old','side-old','candidate']:
            directory=root/'releases'/release/'infra/example.invalid/docker';directory.mkdir(parents=True)
            model={'services':{'ticket_remote':row('ticket_remote',release,ids['go']),'ticket_remote_spacetime_sidecar':row('ticket_remote_spacetime_sidecar',release,ids['side'])}}
            (directory/'compose.yml').write_text(json.dumps(model));(root/'releases'/release/'release.env').write_text('')
            models[release]=model
        (root/'current').symlink_to(root/'releases/global-r7')
        def container(service,release,image):
            r=models[release]['services'][service]
            return {'Image':image,'Config':{'Image':r['image'],'Labels':{'com.docker.compose.config-hash':__import__('hashlib').sha256(json.dumps({k:v for k,v in r.items() if k!='build'},sort_keys=True).encode()).hexdigest()},'Env':r['environment']}}
        initial={'containers':{'ticket_remote':container('ticket_remote','ticket-old',ids['go']),'ticket_remote_spacetime_sidecar':container('ticket_remote_spacetime_sidecar','side-old',ids['side']),'train_bot':{'Image':ids['train'],'Config':{'unchanged':'yes'}}},'images':list(ids.values()),'tags':{},'calls':[],'build_image':ids['candidate']}
        state=root/'docker.json';state.write_text(json.dumps(initial))
        result=run_fixture(source,root,bins,state,'capture','')
        snapshot=Path(next(x.removeprefix('SNAPSHOT=') for x in result.stdout.splitlines() if x.startswith('SNAPSHOT=')))
        assert snapshot.stat().st_mode&0o777==0o700
        assert (snapshot/'state.json').stat().st_mode&0o777==0o600
        assert 'PRIVATE_FIXTURE' not in result.stdout+result.stderr
        captured=json.loads((snapshot/'state.json').read_text())
        assert [x.get('origin') for x in captured['services'][:2]]==['ticket-old','side-old']
        deployed=json.loads(state.read_text());deployed['calls']=[]
        deployed['containers']['ticket_remote']=container('ticket_remote','candidate',ids['candidate'])
        deployed['containers']['ticket_remote_spacetime_sidecar']=container('ticket_remote_spacetime_sidecar','candidate',ids['newside'])
        deployed['containers']['ticket_hdr_transformer']={'Image':ids['hdr']}
        deployed['tags']['example.invalid/ticket_remote:ticket-old']=ids['candidate']
        (root/'current').unlink();(root/'current').symlink_to(root/'releases/candidate')
        state.write_text(json.dumps(deployed))
        run_fixture(source,root,bins,state,'restore',snapshot)
        restored=json.loads(state.read_text())
        for service,origin,image in [('ticket_remote','ticket-old','go'),('ticket_remote_spacetime_sidecar','side-old','side')]:
            assert restored['containers'][service]['Image']==ids[image]
            assert restored['containers'][service]['Config']['Env']['OLD_CONFIG']==origin
        assert restored['containers']['train_bot']==initial['containers']['train_bot']
        assert 'ticket_hdr_transformer' not in restored['containers']
        assert (root/'current').resolve()==root/'releases/global-r7'
        ups=[c for c in restored['calls'] if 'up' in c]
        assert len(ups)==2 and all('--no-build' in c and '--pull' in c and c[c.index('--pull')+1]=='never' for c in ups)
        assert not any('--build' in c for c in restored['calls'])
        # Missing saved image must block before pointer or first service changes.
        deployed['images'].remove(ids['side']);deployed['calls']=[];state.write_text(json.dumps(deployed))
        (root/'current').unlink();(root/'current').symlink_to(root/'releases/candidate')
        failure=run_fixture(source,root,bins,state,'restore',snapshot,False)
        assert failure.returncode and (root/'current').resolve()==root/'releases/candidate'
        assert not any('up' in c for c in json.loads(state.read_text())['calls'])
        # A retained release that no longer describes the running component is
        # not acceptable provenance, even when its image tag looks plausible.
        initial['containers']['ticket_remote']['Config']['Labels']['com.docker.compose.config-hash']='drift'
        state.write_text(json.dumps(initial))
        failure=run_fixture(source,root,bins,state,'capture','',False)
        assert failure.returncode and 'does not match running ticket_remote' in failure.stderr
        assert not any('up' in c for c in json.loads(state.read_text())['calls'])
        print("PASS: rollback restores original service images and settings, and rejects missing or mismatched snapshot inputs")


if __name__ == '__main__':
    main()
