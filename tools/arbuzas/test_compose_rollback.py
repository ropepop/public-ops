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


def run_fixture(source, root, bin_dir, state, mode, snapshot, check=True, privilege="sudo", selected=None):
    names = ['remote_target','run_ssh','remote_root_shell','rollback_remote_release']
    if mode.startswith('remote_'):
        names += ['remote_shell', 'remote_inline_shell', 'remote_root_command']
    if 'remote_root_dispatch() {' in source:
        names.insert(2, 'remote_root_dispatch')
    if mode=='capture':
        names += ['prepare_remote_release_rollback','append_unique','array_contains','targeted_service_selected']
    if 'compose_image_admission_script() {' in source:
        names.append('compose_image_admission_script')
    if mode=='activate':
        names += ['activate_remote_release_services','targeted_service_selected','compose_all_service_args','compose_all_tunnel_service_args']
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
    if selected is not None:
        script += 'COMPOSE_TARGET_SERVICES=('+' '.join(selected)+')\n'
        script += 'COMPOSE_ALL_SERVICES=(); COMPOSE_ALL_TUNNEL_SERVICES=()\n'
        script += 'COMPOSE_TUNNEL_SERVICES=('+' '.join(s for s in selected if s.endswith('_tunnel'))+')\n'
        script += '\n'.join(function(source,n) for n in ['array_contains','compose_service_args','compose_target_service_args_without_tunnels','compose_target_tunnel_service_args'])
        script += '\n'+function(source,'stabilize_remote_declared_docker_no_swap_limits')
        script += '\nremote_root_command() { printf stabilized > "${ROLLBACK_FIXTURE_STATE}.stabilized"; }\n'
    if mode=='capture':
        script += 'prepare_remote_release_rollback\nprintf "SNAPSHOT=%s\\n" "$DEPLOY_ROLLBACK_DIR"\n'
    elif mode=='activate':
        script += 'ARBUZAS_RELEASE_ID=global-r7\nactivate_remote_release_services\nstabilize_remote_declared_docker_no_swap_limits\n'
    elif mode.startswith('remote_'):
        script += 'log() { :; }; sleep() { :; }\n' + mode + '\n'
    else:
        script += 'rollback_remote_release\n'
    env=dict(os.environ,PATH=str(bin_dir)+os.pathsep+os.environ['PATH'],ROLLBACK_FIXTURE_STATE=str(state),TMPDIR=str(root),FIXTURE_PRIVILEGE=privilege)
    result=subprocess.run(['bash'],input=script,text=True,capture_output=True,env=env)
    if check and result.returncode:
        raise AssertionError(result.stdout+result.stderr)
    return result


def selected_release_admission(source, root, bins, state, initial):
    # Tiny's separate manager owns its artifacts; no main selection means no
    # main image admission, cleanup, recreation or host-wide stabilization.
    config=root/'releases/global-r7/infra/example.invalid/docker/compose.yml';original=config.read_bytes()
    model=json.loads(original)
    for name, row in model['services'].items(): row['image']='example.invalid/'+name.replace('_','-')+':global-r7'
    config.write_text(json.dumps(model))
    for mode in ('restore','activate'):
        for selected, missing in (([], True), (['ticket_remote_spacetime_sidecar'], True), (['ticket_remote_spacetime_sidecar'], False)):
            case=json.loads(json.dumps(initial));case['calls']=[]
            if missing: case['images']=[]
            case['tags']['example.invalid/ticket-remote-spacetime-sidecar:global-r7']=initial['containers']['ticket_remote_spacetime_sidecar']['Image']
            state.write_text(json.dumps(case))
            current=root/'current';current.unlink();current.symlink_to(root/'releases/candidate')
            stabilized=Path(str(state)+'.stabilized');stabilized.unlink(missing_ok=True)
            result=run_fixture(source,root,bins,state,mode,'',False,selected=selected)
            got=json.loads(state.read_text())
            if not selected:
                assert result.returncode==0 and current.resolve()==root/'releases/global-r7', result.stderr
                assert got['containers']==case['containers'] and not got['calls'] and not stabilized.exists(), (got, stabilized.exists())
            elif missing:
                assert result.returncode and current.resolve()==root/'releases/candidate', result.stderr
                assert got['containers']==case['containers'] and not stabilized.exists()
                assert not any('up' in c or c[:2]==['rm','-f'] for c in got['calls']), got
            else:
                assert result.returncode==0 and current.resolve()==root/'releases/global-r7', result.stderr
                ups=[c for c in got['calls'] if 'up' in c]
                assert len(ups)==1 and ups[0][-1]=='ticket_remote_spacetime_sidecar' and '--no-build' in ups[0] and '--no-deps' in ups[0]
                assert got['containers']['ticket_remote']==case['containers']['ticket_remote']
                assert got['containers']['train_bot']==case['containers']['train_bot'] and stabilized.exists()
    config.write_bytes(original)
    current.unlink();current.symlink_to(root/'releases/global-r7')
    state.write_text(json.dumps(initial))
    print('PASS: Tiny-only activation/rollback changes only its pointer; selected main images admit before effects and change only their selected service')


def json_admission():
    # The current Rust decoder rejects malformed ignored fields before transport.
    with tempfile.TemporaryDirectory(prefix='rollback-json-admission.') as raw_root:
        root=Path(raw_root).resolve(); previous=root/'previous'; previous.mkdir()
        sentinel=root/'unchanged'; sentinel.mkdir(); current=root/'current'
        marker=root/'transport-called'; transport=root/'transport.sh'
        transport.write_text('printf invoked > '+__import__('shlex').quote(str(marker))+'\nexec bash -s\n')
        base=json.dumps({'version':1,'previous':str(previous),'current':str(current),'services':[]})[:-1]
        cases=[]
        for opening,closing in (('[',']'),('{"nested":','}')):
            for depth in (127,128,129):
                cases.append((f'nesting-{opening}-{depth}',opening*(depth-1)+'0'+closing*(depth-1),0 if depth==127 else 1))
        cases += [('overflow','1e999',1),('underflow','1e-9999',0),('finite-large-integer','18446744073709551616',0),
                  ('lone-high','"\\ud800"',1),('lone-low','"\\udc00"',1),('paired-surrogates','"\\ud83d\\ude00"',0),
                  ('quoted-delimiters',json.dumps('[{"escaped":"\\\\\\""}]'*128),0)]
        for label,ignored,status in cases:
            if current.is_symlink(): current.unlink()
            current.symlink_to(sentinel)
            marker.unlink(missing_ok=True)
            snapshot=root/'state.json'; payload=base+',"ignored":'+ignored+'}'
            snapshot.write_text(payload); snapshot.chmod(0o600)
            result=subprocess.run([str(CANDIDATE),'restore',str(transport),str(snapshot)],capture_output=True,text=True,timeout=5)
            assert result.returncode==status and snapshot.read_text()==payload,(label,result)
            if status:
                assert not marker.exists() and not result.stdout and current.resolve()==sentinel,(label,'denial reached transport')
            else:
                assert marker.read_text()=='invoked' and current.resolve()==previous,(label,'valid snapshot failed')
    print('PASS: 13 actual rollback JSON boundaries preserve transport and pointer on denial')


def main():
    if 'ARBUZAS_ROLLBACK_BINARY' not in os.environ:
        subprocess.run(['make','--silent','-C',str(ROOT/'tools/example.invalid/go'),'build-compose-rollback'],check=True)
    json_admission()
    source=DEPLOY.read_text().replace("${SCRIPT_DIR}/go/bin/arbuzas-compose-rollback-native", str(CANDIDATE))
    baseline=subprocess.check_output(['git','show','16f37b6c:tools/example.invalid/deploy.sh'],cwd=ROOT,text=True)
    with tempfile.TemporaryDirectory(prefix='arbuzas-rollback-test.') as tmp:
        root=Path(tmp).resolve();bins=root/'bin';bins.mkdir()
        (bins/'docker').write_text(FAKE_DOCKER);(bins/'docker').chmod(0o755)
        for name,contents in [('ssh', '#!/usr/bin/env bash\nprintf ssh >> "${ROLLBACK_FIXTURE_STATE}.ssh"\nexec bash -c "${!#}"\n'),
                              ('id', '#!/usr/bin/env bash\n[[ "$FIXTURE_PRIVILEGE" == root ]] && echo 0 || echo 1000\n'),
                              ('sudo', '#!/usr/bin/env bash\n[[ "$FIXTURE_PRIVILEGE" == sudo ]] || exit 1\nshift; exec "$@"\n')]:
            (bins/name).write_text(contents);(bins/name).chmod(0o755)
        ids={name:'sha256:'+char*64 for name,char in [('go','a'),('side','b'),('train','c'),('rust','d'),('newside','e'),('hdr','f')]}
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
        initial={'containers':{'ticket_remote':container('ticket_remote','ticket-old',ids['go']),'ticket_remote_spacetime_sidecar':container('ticket_remote_spacetime_sidecar','side-old',ids['side']),'train_bot':{'Image':ids['train'],'Config':{'unchanged':'yes'}}},'images':list(ids.values()),'tags':{},'calls':[],'build_image':ids['rust']}
        state=root/'docker.json';state.write_text(json.dumps(initial))
        selected_release_admission(source,root,bins,state,initial)
        frozen=subprocess.check_output(['git','show','bebfb8c:tools/example.invalid/deploy.sh'],cwd=ROOT,text=True)
        for wrapper in ['remote_shell','remote_inline_shell','remote_root_shell','remote_root_command']:
            for privilege in ['root','sudo','docker']:
                for payload,status in [("printf '%s\\n' 'quotes \" $ \\\\ ā'; printf diagnostic >&2",0),('exit 37',1 if wrapper.endswith(('command','inline_shell')) else 37)]:
                    results=[]
                    for owner in [frozen,source]:
                        state.write_text(json.dumps(initial));Path(str(state)+'.ssh').write_text('')
                        result=run_fixture(owner,root,bins,state,wrapper+' '+__import__('shlex').quote(payload),'',False,privilege)
                        calls=json.loads(state.read_text())['calls']
                        if wrapper=='remote_root_command' and privilege=='docker':
                            # Keep the privilege/mount boundary; actual execution below proves script delivery.
                            calls=[call[:call.index('chroot')+3] if call[:1]==['run'] else call for call in calls]
                        results.append((result.returncode,result.stdout,result.stderr,calls,Path(str(state)+'.ssh').read_text()))
                    assert results[0]==results[1] and results[1][0]==status,(wrapper,privilege,results)
                    assert results[1][-1]=='ssh'*(3 if status and wrapper.endswith(('command','inline_shell')) else 1)
                    if not status: assert results[1][1]=='quotes " $ \\\\ ā\n' and 'diagnostic' in results[1][2]
        for attempts,status in [('1',1),('0',2),('-1',2),('invalid',2)]:
            Path(str(state)+'.ssh').write_text('')
            result=run_fixture(source,root,bins,state,"remote_root_command 'exit 37' "+attempts,'',False)
            assert result.returncode==status and Path(str(state)+'.ssh').read_text()==('ssh' if attempts=='1' else '')
        print('PASS: 28 transport cases preserve quoting, delivery, privilege, retries, errors and single-attempt/invalid retry limits')
        # Real SSH also limits its command message; this adapter bounds that boundary.
        (bins/'ssh').write_text('#!/usr/bin/env python3\nimport os,sys\nfrom pathlib import Path\nPath(os.environ["ROLLBACK_FIXTURE_STATE"]+".ssh").open("a").write("ssh")\nif len(sys.argv[-1].encode())>4096: raise SystemExit(90)\nos.execvp("bash",["bash","-c",sys.argv[-1]])\n')
        payload='# '+('Rīga quoted owner '*250)+'\nprintf "%s\\n" "streamed owner: Rīga"\n'
        for owner,status in [(frozen,1),(source,0)]:
            result=run_fixture(owner,root,bins,state,'remote_root_command '+__import__('shlex').quote(payload)+' 1','',False)
            assert result.returncode==status and result.stdout==('streamed owner: Rīga\n' if status==0 else ''),result
        print('PASS: large Unicode root script is streamed; prior encoded command exceeds bounded transport')
        state.write_text(json.dumps(initial))
        # Demonstrated failure on the real old owner: rebuilding the prior global
        # release chooses Rust, even though the actual prior Ticket image is Go.
        run_fixture(baseline,root,bins,state,'restore','')
        before=json.loads(state.read_text())
        assert before['containers']['ticket_remote']['Image']==ids['rust'],before
        assert any('--build' in c for c in before['calls'])
        state.write_text(json.dumps(initial))
        result=run_fixture(source,root,bins,state,'capture','')
        snapshot=Path(next(x.removeprefix('SNAPSHOT=') for x in result.stdout.splitlines() if x.startswith('SNAPSHOT=')))
        assert snapshot.stat().st_mode&0o777==0o700
        assert (snapshot/'state.json').stat().st_mode&0o777==0o600
        assert 'PRIVATE_FIXTURE' not in result.stdout+result.stderr
        captured=json.loads((snapshot/'state.json').read_text())
        # A successful transport must receive the complete rollback script.
        # os/exec's implicit stdin copier suppresses EPIPE from an early exit.
        early_exit=root/'early-exit-transport.sh';early_exit.write_text('exit 0\n')
        large=json.loads(json.dumps(captured))
        large['services'][0]['model']['services']['ticket_remote']['environment']['PRIVATE_FIXTURE']='synthetic-not-for-output-'*65536
        truncated=root/'truncated-transport-state.json';truncated.write_text(json.dumps(large));truncated.chmod(0o600)
        baseline_binary=os.environ.get('ARBUZAS_ROLLBACK_TRANSPORT_BASELINE')
        if baseline_binary:
            before=subprocess.run([baseline_binary,'restore',str(early_exit),str(truncated)],capture_output=True,text=True,timeout=10)
            assert before.returncode==0 and 'Restored selected' in before.stdout, before
        rust_binary=os.environ.get('ARBUZAS_ROLLBACK_TRANSPORT_RUST_BASELINE')
        if rust_binary:
            original=subprocess.run([rust_binary,'restore',str(early_exit),str(truncated)],capture_output=True,text=True,timeout=10)
            assert original.returncode and not original.stdout, original
        failure=subprocess.run([str(CANDIDATE),'restore',str(early_exit),str(truncated)],capture_output=True,text=True,timeout=10)
        assert failure.returncode and not failure.stdout and 'PRIVATE_FIXTURE' not in failure.stderr, failure
        print('PASS: complete-script delivery rejects successful early transport exit')
        assert [x.get('origin') for x in captured['services'][:2]]==['ticket-old','side-old']
        # A supplied transport may omit errexit; the merged hash/image proof
        # must still reject an unavailable selected image without a snapshot.
        nonstrict=root/'capture-no-errexit.sh';nonstrict.write_text('exec bash -s\n')
        missing=json.loads(json.dumps(initial));missing['images'].remove(ids['go']);missing['calls']=[]
        state.write_text(json.dumps(missing))
        rejected=root/'missing-selected-image.json'
        failure=subprocess.run([str(CANDIDATE),'capture',str(nonstrict),str(rejected),str(root/'releases'),str(root/'current'),'ticket_remote'],capture_output=True,text=True,env=dict(os.environ,PATH=str(bins)+os.pathsep+os.environ['PATH'],ROLLBACK_FIXTURE_STATE=str(state)))
        assert failure.returncode and not rejected.exists()
        assert json.loads(state.read_text())['containers']==initial['containers']
        state.write_text(json.dumps(initial))
        deployed=json.loads(state.read_text());deployed['calls']=[]
        deployed['containers']['ticket_remote']=container('ticket_remote','candidate',ids['rust'])
        deployed['containers']['ticket_remote_spacetime_sidecar']=container('ticket_remote_spacetime_sidecar','candidate',ids['newside'])
        deployed['containers']['ticket_hdr_transformer']={'Image':ids['hdr']}
        deployed['tags']['example.invalid/ticket_remote:ticket-old']=ids['rust']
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
        again=run_fixture(source,root,bins,state,'capture','')
        assert 'Captured 3 selected' in again.stdout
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
        # A targeted `up --no-deps` hashes only its selected dependencies on
        # Compose 2.26. Loading the complete config must not reject that owner.
        row=models['ticket-old']['services']['ticket_remote']
        row['depends_on']={'train_bot':{'condition':'service_started','required':True}}
        cfg=root/'releases/ticket-old/infra/example.invalid/docker/compose.yml'
        cfg.write_text(json.dumps(models['ticket-old']))
        initial['containers']['ticket_remote']=container('ticket_remote','ticket-old',ids['go'])
        labels=initial['containers']['ticket_remote']['Config']['Labels']
        labels['com.docker.compose.depends_on']=''
        labels['com.docker.compose.config-hash']=__import__('hashlib').sha256(json.dumps({k:v for k,v in row.items() if k not in ['build','depends_on']},sort_keys=True).encode()).hexdigest()
        state.write_text(json.dumps(initial))
        (root/'current').unlink();(root/'current').symlink_to(root/'releases/global-r7')
        selection=run_fixture(source,root,bins,state,'capture','')
        selected=Path(next(x.removeprefix('SNAPSHOT=') for x in selection.stdout.splitlines() if x.startswith('SNAPSHOT=')))
        assert 'depends_on' not in json.loads((selected/'state.json').read_text())['services'][0]['model']['services']['ticket_remote']
        # The actual qbit image outlived its original release directory. Fixed
        # live state permits the retained current model only after the original
        # image reference gives the exact running configuration hash.
        fixed=root/'fixed-state';fixed.write_text('unchanged payload')
        current_row=json.loads(json.dumps(models['global-r7']['services']['ticket_remote']))
        current_row['volumes']=[{'type':'bind','source':str(fixed),'target':'/fixed-state'}]
        models['global-r7']['services']['ticket_remote']=current_row
        current_config=root/'releases/global-r7/infra/example.invalid/docker/compose.yml'
        current_config.write_text(json.dumps(models['global-r7']))
        expired_image='example.invalid/ticket_remote:expired'
        running_row=json.loads(json.dumps(current_row));running_row['image']=expired_image
        running_hash=__import__('hashlib').sha256(json.dumps({k:v for k,v in running_row.items() if k!='build'},sort_keys=True).encode()).hexdigest()
        expired=container('ticket_remote','global-r7',ids['go'])
        expired['Config']['Image']=expired_image
        expired['Config']['Labels']['com.docker.compose.config-hash']=running_hash
        expired['Config']['Labels']['com.docker.compose.project.working_dir']=str(root/'current/infra/example.invalid/docker')
        expired['Mounts']=[{'Type':'bind','Source':str(fixed),'Destination':'/fixed-state'}]
        fallback_initial=json.loads(json.dumps(initial));fallback_initial['containers']['ticket_remote']=expired
        state.write_text(json.dumps(fallback_initial))
        baseline_binary=os.environ.get('ARBUZAS_ROLLBACK_BASELINE')
        if baseline_binary:
            transport=root/'baseline-transport.sh';transport.write_text('exec bash -s\n')
            old_state=root/'old-expired-state.json'
            old=subprocess.run([baseline_binary,'capture',str(transport),str(old_state),str(root/'releases'),str(root/'current'),'ticket_remote'],capture_output=True,text=True,env=dict(os.environ,PATH=str(bins)+os.pathsep+os.environ['PATH'],ROLLBACK_FIXTURE_STATE=str(state)))
            assert old.returncode and not old_state.exists()
            assert not any('up' in call for call in json.loads(state.read_text())['calls'])
            print('PASS: frozen native binary rejects the expired image origin before the repair')
        result=run_fixture(source,root,bins,state,'capture','')
        fallback=Path(next(x.removeprefix('SNAPSHOT=') for x in result.stdout.splitlines() if x.startswith('SNAPSHOT=')))
        saved=json.loads((fallback/'state.json').read_text())['services'][0]
        assert saved['origin']=='global-r7' and saved['originalImage']==expired_image
        assert saved['image']==ids['go'] and saved['model']['services']['ticket_remote']['image']==ids['go']
        assert saved['model']['services']['ticket_remote']['volumes'][0]['source']==str(fixed)
        deployed=json.loads(json.dumps(fallback_initial));deployed['containers']['ticket_remote']=container('ticket_remote','candidate',ids['rust'])
        deployed['calls']=[];state.write_text(json.dumps(deployed))
        (root/'current').unlink();(root/'current').symlink_to(root/'releases/candidate')
        run_fixture(source,root,bins,state,'restore',fallback)
        restored=json.loads(state.read_text())
        assert restored['containers']['ticket_remote']['Image']==ids['go']
        assert restored['containers']['ticket_remote']['Config']['Env']==expired['Config']['Env']
        assert restored['containers']['train_bot']==fallback_initial['containers']['train_bot']
        assert fixed.read_text()=='unchanged payload' and (root/'current').resolve()==root/'releases/global-r7'
        run_fixture(source,root,bins,state,'capture','')
        alias=root/'release-alias';alias.symlink_to(root/'releases/global-r7')
        controls=[
            ('missing mounts',lambda item:item.pop('Mounts')),
            ('malformed mounts',lambda item:item.update(Mounts=None)),
            ('unknown mount type',lambda item:item.update(Mounts=[{'Type':'unknown'}])),
            ('relative bind',lambda item:item.update(Mounts=[{'Type':'bind','Source':'relative'}])),
            ('missing fixed bind',lambda item:item.update(Mounts=[{'Type':'bind','Source':str(root/'missing-state')}])),
            ('release bind alias',lambda item:item.update(Mounts=[{'Type':'bind','Source':str(alias)}])),
            ('config drift',lambda item:item['Config']['Labels'].update({'com.docker.compose.config-hash':'drift'})),
            ('outside project',lambda item:item['Config']['Labels'].update({'com.docker.compose.project.working_dir':'/outside'})),
        ]
        for label,mutate in controls:
            case=json.loads(json.dumps(fallback_initial));mutate(case['containers']['ticket_remote']);case['calls']=[]
            state.write_text(json.dumps(case))
            failure=run_fixture(source,root,bins,state,'capture','',False)
            assert failure.returncode,label
            assert (root/'current').resolve()==root/'releases/global-r7'
            assert not any('up' in call or call[:2]==['rm','-f'] for call in json.loads(state.read_text())['calls']),label
        # Partial or symlinked original source is not absence and cannot cause
        # the current-model path to silently replace that provenance.
        original_release=root/'releases/expired'
        for kind in ('partial','symlink'):
            if kind=='partial':original_release.mkdir()
            else:original_release.symlink_to(root/'missing-release')
            case=json.loads(json.dumps(fallback_initial));case['calls']=[];state.write_text(json.dumps(case))
            failure=run_fixture(source,root,bins,state,'capture','',False)
            assert failure.returncode,kind
            assert not any('up' in call for call in json.loads(state.read_text())['calls'])
            if kind=='partial':original_release.rmdir()
            else:original_release.unlink()
        # Supplied transports need not enable errexit. An absent final path is
        # accepted by GNU readlink -f, so independent guard failures must stop
        # before either Compose configuration or its hash is requested.
        nonstrict=root/'no-errexit-transport.sh';nonstrict.write_text('exec bash -s\n')
        direct_env=dict(os.environ,PATH=str(bins)+os.pathsep+os.environ['PATH'],ROLLBACK_FIXTURE_STATE=str(state))
        guard_baseline=os.environ.get('ARBUZAS_ROLLBACK_GUARD_BASELINE')
        for guard in ('missing bind','missing env'):
            guarded_model=json.loads(json.dumps(models['global-r7']))
            guarded_case=json.loads(json.dumps(fallback_initial));guarded_case['calls']=[]
            if guard=='missing bind':
                missing=str(root/'missing-final-state')
                guarded_model['services']['ticket_remote']['volumes'][0]['source']=missing
                guarded_case['containers']['ticket_remote']['Mounts'][0]['Source']=missing
            guarded_row=json.loads(json.dumps(guarded_model['services']['ticket_remote']));guarded_row['image']=expired_image
            guarded_case['containers']['ticket_remote']['Config']['Labels']['com.docker.compose.config-hash']=__import__('hashlib').sha256(json.dumps({k:v for k,v in guarded_row.items() if k!='build'},sort_keys=True).encode()).hexdigest()
            current_config.write_text(json.dumps(guarded_model))
            env_file=root/'releases/global-r7/release.env'
            if guard=='missing env':env_file.unlink()
            try:
                if guard_baseline and guard=='missing env':
                    state.write_text(json.dumps(guarded_case))
                    old_state=root/('unguarded-'+guard.replace(' ','-')+'.json')
                    old=subprocess.run([guard_baseline,'capture',str(nonstrict),str(old_state),str(root/'releases'),str(root/'current'),'ticket_remote'],env=direct_env,capture_output=True)
                    assert old.returncode==0 and old_state.exists(),guard
                state.write_text(json.dumps(guarded_case))
                rejected=root/('guarded-'+guard.replace(' ','-')+'.json')
                result=subprocess.run([str(CANDIDATE),'capture',str(nonstrict),str(rejected),str(root/'releases'),str(root/'current'),'ticket_remote'],env=direct_env,capture_output=True)
                assert result.returncode and not rejected.exists(),guard
                assert not any(call[:1]==['compose'] for call in json.loads(state.read_text())['calls']),guard
            finally:
                if guard=='missing env':env_file.write_text('')
        print('PASS: no-errexit supplied transport rejects missing bind/env before configuration or hash; pre-guard binary admitted missing env') if guard_baseline else print('PASS: no-errexit supplied transport rejects missing bind/env before configuration or hash')
        print('PASS: exact current-model capture/rollback/recapture with original image receipt and unchanged fixed payload; ten malformed/drift/source/ownership controls fail before effects')
        print('PASS: baseline reproduced wrong global rebuild; exact mixed-service rollback, prior configuration, unchanged peer, new-service removal, tag drift, missing-image/config-drift fail-closed, selected dependencies and private snapshots')
if __name__=='__main__':main()
