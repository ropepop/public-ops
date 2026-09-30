#!/usr/bin/env python3
"""Actual frozen deployment decisions versus existing native helper commands."""
import base64
import copy
import hashlib
import json
import os
from pathlib import Path
import re
import resource
import shlex
import subprocess
import sys
import tempfile

REPO = Path(__file__).resolve().parents[4]
BINS = Path(os.environ.get('POLICY_BINS', REPO / 'tools/arbuzas/rust/target/release'))
FROZEN = (Path(os.environ['POLICY_FROZEN']).read_text() if 'POLICY_FROZEN' in os.environ
    else subprocess.check_output(['git', '-C', str(REPO), 'show', '2cb5a137:tools/arbuzas/deploy.sh']).decode())
PORT = '19999'
DNS = 'netdata.fixture'
EXACT = {'TCP': {PORT: {'HTTPS': True}}, 'Web': {DNS+':'+PORT: {'Handlers': {'/': {'Proxy': 'http://127.0.0.1:'+PORT}}}}}

def capture(root, name):
    function = re.search(r'^'+name+r'\(\) \{\n.*?(?=^[A-Za-z_][A-Za-z0-9_]*\(\) \{|\Z)', FROZEN, re.M|re.S).group()
    path = root / (name+'.sh')
    # Capture the actual shell-expanded command, including its real quoting.
    script = '''set -e
out=$1
ARBUZAS_NETDATA_PORT=19999
ARBUZAS_RELEASE_ID=fixture
REMOTE_RELEASES_ROOT=/owned/releases
log() { :; }
remote_root_command() { printf '%s\n' "$1" > "$out"; }
remote_inline_shell() { printf '%s\n' "$1" > "$out"; printf '1001:1001\n'; }
remote_shell() { :; }
run_host_mirror() { return 99; }
'''+function+'\n'+name+' /owned/fixture 1\n'
    result = subprocess.run(['/bin/bash', '-c', script, 'capture', str(path)], capture_output=True)
    assert result.returncode == 0, (name, result.stderr)
    return re.findall(r"<<'PY'\n(.*?)\nPY", path.read_text(), re.S)

def jellyfin_callers(candidate):
    """Real shell-expanded setup, with upstream media preparation as an adapter."""
    assert os.uname().sysname == 'Linux' and os.geteuid() == 0
    current=Path(candidate).read_text()
    results=[]
    with tempfile.TemporaryDirectory(prefix='jellyfin-policy-caller-') as temporary:
        root=Path(temporary)
        def setup(name):
            directory=root/name;directory.mkdir()
            release=directory/'releases/fixture';(release/'infra/arbuzas/qbittorrent').mkdir(parents=True)
            storage=release/'infra/arbuzas/qbittorrent/install-storage.sh'
            storage.write_text('#!/bin/sh\nprintf "storage %s\\n" "$*" >> "$CALLER_EFFECTS"\n')
            release_env=release/'release.env';release_env.write_text('KEEP=owned\nARBUZAS_JELLYFIN_PUID=9\n');release_env.chmod(0o600)
            return directory,release_env
        def invoke(owner,directory,bootstrap=None,validator=None):
            source=FROZEN if owner=='old' else current
            function=re.search(r'^prepare_remote_jellyfin_runtime\(\) \{\n.*?(?=^[A-Za-z_][A-Za-z0-9_]*\(\) \{|\Z)',source,re.M|re.S).group()
            values={'ARBUZAS_HOST':'owned','ARBUZAS_USER':'owned','ARBUZAS_RELEASE_ID':'fixture',
                'REMOTE_RELEASES_ROOT':str(directory/'releases'),'JELLYFIN_REMOTE_ROOT':str(directory/'runtime'),
                'JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE':str(directory/'secrets/password'),
                'JELLYFIN_BOOTSTRAP_REMOTE_TOOL':str(bootstrap or BINS/'arbuzas-jellyfin-bootstrap'),
                'DEPLOYMENT_VALIDATE_REMOTE_TOOL':str(validator or BINS/'arbuzas-deployment-validate'),
                'RELEASE_ENV_REMOTE_TOOL':str(BINS/'arbuzas-release-env')}
            script='set -euo pipefail\n'+''.join(key+'='+shlex.quote(value)+'\n' for key,value in values.items())+'''
log() { :; }
jellyfin_deployment_selected() { return 0; }
remote_inline_shell() { printf '1001:1001\\n'; }
remote_shell() { bash -euo pipefail -c "$1"; }
remote_root_command() { remote_shell "$1"; }
run_host_mirror() { printf 'mirror %s\\n' "$*" >> "$CALLER_EFFECTS"; }
'''+function+'\nprepare_remote_jellyfin_runtime fixture 1\n'
            return subprocess.run(['/bin/bash','-c',script],env=dict(os.environ,CALLER_EFFECTS=str(directory/'effects'),PYTHONDONTWRITEBYTECODE='1'),capture_output=True,timeout=10)
        for owner in ['old','native']:
            directory,release_env=setup(owner+'-create')
            result=invoke(owner,directory);assert result.returncode==0,result.stderr
            password=directory/'secrets/password';raw=password.read_bytes()
            assert re.fullmatch(rb'[A-Za-z0-9_-]{64}\n',raw)
            assert (password.stat().st_uid,password.stat().st_gid,password.stat().st_mode&0o777)==(0,0,0o600)
            assert (password.parent.stat().st_uid,password.parent.stat().st_mode&0o777)==(0,0o700)
            for name in ['', 'config','cache','tmp','transcodes']:
                metadata=(directory/'runtime'/name).stat()
                assert (metadata.st_uid,metadata.st_gid,metadata.st_mode&0o777)==(1001,1001,0o750)
            assert (directory/'effects').read_text()=='storage prepare-media --uid 1001 --gid 1001\nmirror pull\n'
            expected=b'KEEP=owned\n'+b''.join(key+b'=1001\n' for key in [b'ARBUZAS_QBITTORRENT_PUID',b'ARBUZAS_QBITTORRENT_PGID',b'ARBUZAS_JELLYFIN_PUID',b'ARBUZAS_JELLYFIN_PGID'])
            assert release_env.read_bytes()==expected and release_env.stat().st_mode&0o777==0o600
            assert invoke(owner,directory).returncode==0 and password.read_bytes()==raw
            assert (directory/'effects').read_text().count('mirror pull\n')==1
            results.append({'case':owner+' actual create and retained retry','rootSecretMode':'0600','runtimeOwner':'1001:1001','mirrorPulls':1})
            for fault in ['short','space','permissions','symlink','directory']:
                directory,release_env=setup(owner+'-'+fault)
                secret=directory/'secrets/password';secret.parent.mkdir(mode=0o700)
                if fault=='directory':secret.mkdir()
                elif fault=='symlink':
                    target=directory/'target';target.write_bytes(b'A'*32);secret.symlink_to(target)
                else:
                    secret.write_bytes(b'A'*31 if fault=='short' else b'A'*32+b' B' if fault=='space' else b'A'*32)
                    secret.chmod(0o644 if fault=='permissions' else 0o600)
                baseline=release_env.read_bytes();result=invoke(owner,directory)
                assert result.returncode!=0 and not (directory/'runtime').exists() and release_env.read_bytes()==baseline
                assert 'mirror' not in (directory/'effects').read_text()
                if fault=='symlink':assert target.read_bytes()==b'A'*32
                results.append({'case':owner+' actual denial '+fault,'runtimeAndEnvUnchanged':True})
            directory,release_env=setup(owner+'-late-env-fault');release_env.write_bytes(b'\xff')
            assert invoke(owner,directory).returncode!=0
            password=directory/'secrets/password';raw=password.read_bytes();assert re.fullmatch(rb'[A-Za-z0-9_-]{64}\n',raw)
            release_env.write_text('KEEP=owned\n')
            assert invoke(owner,directory).returncode==0 and password.read_bytes()==raw
            assert 'mirror' not in (directory/'effects').read_text()
            results.append({'case':owner+' actual late-env fault and retry','completePasswordPreserved':True,'mirrorPulls':0})
        for role,wrong in [('bootstrap',root/'missing'),('bootstrap',BINS/'arbuzas-release-env'),('validator',root/'missing')]:
            directory,release_env=setup('native-preflight-'+role+'-'+wrong.name)
            baseline=release_env.read_bytes()
            result=invoke('native',directory,bootstrap=wrong if role=='bootstrap' else None,validator=wrong if role=='validator' else None)
            assert result.returncode!=0 and b'run install-config-tools first' in result.stderr
            assert not (directory/'effects').exists() and not (directory/'secrets').exists() and not (directory/'runtime').exists() and release_env.read_bytes()==baseline
            results.append({'case':'actual preflight '+role+' '+wrong.name,'writes':0})
    print(json.dumps({'actualShellExpandedCallerCases':len(results),'passed':results,'liveEffects':False},indent=2))

def main():
    results=[]
    with tempfile.TemporaryDirectory(prefix='config-policy-') as temporary:
        root=Path(temporary)
        install=capture(root,'install_remote_netdata')
        previous=capture(root,'restore_remote_netdata_rollback')[0]
        tail=capture(root,'resolve_remote_tailnet_self_name')[0]
        secret=capture(root,'prepare_remote_jellyfin_runtime')
        assert len(install)==3 and len(secret)==2
        oracles={name:root/(name+'.py') for name in ['state','previous','post','assets','tail','create','password']}
        for name,body in zip(oracles,[install[0],previous,install[2],install[1],tail,secret[0],secret[1]]):
            oracles[name].write_text(body+'\n')
        (root/'bin').mkdir()
        adapter=root/'bin/tailscale'
        adapter.write_text('#!/bin/sh\n[ "$*" = "status --json" ] || exit 91\n[ "${STATUS_FAIL:-0}" = 0 ] || exit 92\ncat "$STATUS_PATH"\n')
        adapter.chmod(0o755)
        status=root/'status.json'
        env=dict(os.environ, PATH=str(root/'bin')+':'+os.environ['PATH'], STATUS_PATH=str(status), PYTHONDONTWRITEBYTECODE='1')
        status.write_text(json.dumps({'Self':{'DNSName':DNS+'.'}}))
        def compare(name, mode, payload=None, before=None, status_value=None, fail=False):
            if status_value is not None: status.write_text(json.dumps(status_value))
            else: status.write_text(json.dumps({'Self':{'DNSName':DNS+'.'}}))
            old_env=dict(env,NETDATA_PORT=PORT,STATUS_FAIL='1' if fail else '0')
            path=root/'payload.json';path.write_text(json.dumps(payload))
            old_args=[]
            if mode in ['state','previous']:
                old_env['NETDATA_SERVE_JSON']=path.read_text()
                args=['netdata-route-'+mode,str(path),PORT]
            elif mode=='post':
                first=root/'before.json';first.write_text(json.dumps(before))
                old_env['NETDATA_SERVE_BEFORE']=base64.b64encode(first.read_bytes()).decode()
                old_env['NETDATA_SERVE_AFTER']=base64.b64encode(path.read_bytes()).decode()
                args=['netdata-route-post',str(first),str(path),PORT]
            elif mode=='assets':
                old_args=[str(path)];args=['active-assets',str(path)]
            else: args=['tailnet-self-name']
            old=subprocess.run(['python3','-B',str(oracles[mode]),*old_args],env=old_env,capture_output=True,timeout=5)
            native=subprocess.run([str(BINS/('arbuzas-netdata-dashboard' if mode=='assets' else 'arbuzas-deployment-validate')),*args],env=old_env,capture_output=True,timeout=5)
            assert (old.returncode==0)==(native.returncode==0),(name,old.stderr,native.stderr)
            if old.returncode==0:
                expected=old.stdout.split(b'|',1)[0]+b'\n' if mode=='state' else old.stdout
                # The real asset caller uses exact-line membership, so object
                # key order is immaterial; arrays retain order and duplicates.
                if mode=='assets' and isinstance(payload,dict) and isinstance(payload.get('assets'),dict):
                    assert sorted(expected.splitlines())==sorted(native.stdout.splitlines()),name
                else: assert expected==native.stdout,(name,expected,native.stdout)
            results.append({'case':name,'oldAllowed':old.returncode==0,'nativeAllowed':native.returncode==0})
        routes=[{},EXACT,{'TCP':{PORT:{'TCPForward':'127.0.0.1:'+PORT}}}, {'TCP':{PORT:None}},
            {'TCP':{PORT:{'HTTPS':1}},'Web':EXACT['Web']}, {'TCP':{PORT:{'HTTPS':'true'}},'Web':EXACT['Web']},
            {'TCP':None},{'Web':None},{'TCP':[]},{'Web':False},[],None]
        for index,payload in enumerate(routes):
            for mode in ['state','previous']: compare('route '+mode+' '+str(index),mode,payload)
        for extra in [None,False,0,[],{},'invalid',{'unrelated:10000':True},{DNS+':'+PORT:False}]:
            payload=copy.deepcopy(EXACT);payload['AllowFunnel']=extra
            for mode in ['state','previous']:compare('funnel '+mode+' '+repr(extra),mode,payload)
        payload=copy.deepcopy(EXACT);payload['Web'][DNS+':'+PORT]['Handlers']['/extra']={'Proxy':'http://127.0.0.1:1'}
        compare('extra handler is conflict','state',payload)
        for status_value in [{},{'Self':{}},{'Self':None},{'Self':{'DNSName':None}},{'Self':{'DNSName':''}},{'Self':{'DNSName':' '+DNS+'. \t'}},[],None]:
            if status_value is None:status_value={'Self':{'DNSName':42}}
            for mode in ['state','previous','tail']:compare('status '+mode+' '+repr(status_value),mode,EXACT,status_value=status_value)
        for mode in ['state','previous','tail']:compare('status command fails '+mode,mode,EXACT,fail=True)
        before=copy.deepcopy(EXACT);before['TCP']['10000']={'HTTPS':True}
        before['Web'][DNS+':10000']={'Handlers':{'/':{'Proxy':'http://127.0.0.1:12053'}}}
        for index,after in enumerate([before,EXACT,dict(before,Other=True),dict(before,TCP={PORT:{'HTTPS':1},'10000':{'HTTPS':1}}),{},None]):
            compare('post peer preservation '+str(index),'post',after,before)
        compare('post preserves absent map distinction','post',EXACT,{})
        good=['app.ABCDEF12.js','native-mobile.1234ABCD.css']
        for index,value in enumerate([{}, {'assets':good}, {'assets':good+good}, {'assets':good+['app.ABCDEF12.js\n','app.abcdef12.js','../app.ABCDEF12.js',True,32,None]}, {'assets':None},{'assets':True},{'assets':42},{'assets':'app.ABCDEF12.js'}, {'assets':dict.fromkeys(reversed(good))},[],None]):
            compare('asset selection '+str(index),'assets',value)
        password=root/'password'
        for index,raw in enumerate([b'A'*32,b'A'*31,b'A'*300,b'\n'+b'A'*32+b'\r\n',b'A'*32+b' B',('Ä'*32).encode(),('\x1c'+'A'*32+'\x1f').encode(),b'\xff',b'']):
            password.write_bytes(raw)
            old=subprocess.run(['python3','-B',str(oracles['password']),str(password)],capture_output=True)
            native=subprocess.run([str(BINS/'arbuzas-deployment-validate'),'jellyfin-password',str(password)],capture_output=True)
            assert (old.returncode==0)==(native.returncode==0),(index,old.stderr,native.stderr)
            assert password.read_bytes()==raw
            results.append({'case':'password validation '+str(index),'allowed':old.returncode==0})
        def creator(owner,path,short=False):
            command=(['python3','-B',str(oracles['create']),str(path)] if owner=='old'
                else [str(BINS/'arbuzas-jellyfin-bootstrap'),'create-password',str(path)])
            def limit(): resource.setrlimit(resource.RLIMIT_FSIZE,(16,16))
            return subprocess.run(command,capture_output=True,preexec_fn=limit if short else None)
        for owner in ['old','native']:
            directory=root/owner;directory.mkdir();path=directory/'password'
            result=creator(owner,path)
            assert result.returncode==0 and result.stdout==b''
            raw=path.read_bytes();metadata=path.stat()
            assert re.fullmatch(rb'[A-Za-z0-9_-]{64}\n',raw) and metadata.st_mode&0o777==0o600
            assert (metadata.st_uid,metadata.st_gid)==(os.getuid(),os.getgid())
            before_hash=hashlib.sha256(raw).hexdigest()
            assert creator(owner,path).returncode!=0 and path.read_bytes()==raw
            results.append({'case':owner+' exclusive retry','passwordDigestPreserved':before_hash==hashlib.sha256(path.read_bytes()).hexdigest()})
            path.unlink();(directory/'target').write_bytes(b'owned untouched')
            path.symlink_to(directory/'target')
            assert creator(owner,path).returncode!=0 and (directory/'target').read_bytes()==b'owned untouched'
            path.unlink()
            failed=creator(owner,path,short=True);assert failed.returncode!=0
            if owner=='old':assert path.is_file() and len(path.read_bytes())==16
            else:
                assert not path.exists() and not list(directory.glob('.jellyfin-password.*'))
                assert creator(owner,path).returncode==0 and re.fullmatch(rb'[A-Za-z0-9_-]{64}\n',path.read_bytes())
            results.append({'case':owner+' real short-write','invalidFinalLeft':owner=='old','retrySucceeded':owner=='native'})
    print(json.dumps({'actualFrozenNativeCases':len(results),'passed':results,'liveEffects':False},indent=2))

if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--jellyfin-callers':jellyfin_callers(sys.argv[2])
    else:main()
