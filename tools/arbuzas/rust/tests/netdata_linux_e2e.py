#!/usr/bin/env python3
"""Real Linux ownership, interrupted publication and configured Netdata proof.

Only disposable roots are written. Both public CLIs face the same real kernel
permissions/signals; the configured upstream copy must survive remove/apply.
Run as root inside a capped, owned transient service with the three paths below.
"""
import hashlib,json,os,pathlib,shutil,signal,stat,subprocess,sys,tempfile,time

assert sys.platform=='linux' and os.geteuid()==0
NATIVE=pathlib.Path(os.environ['NETDATA_NATIVE'])
ORACLE=pathlib.Path(os.environ['NETDATA_ORACLE_SOURCE'])
CONFIGURED=pathlib.Path(os.environ['NETDATA_CONFIGURED_ROOT'])
COMMANDS=[[sys.executable,'-B',str(ORACLE)],[str(NATIVE)]]
ENTRIES=['index.html','v3/agent.html','v3/index.html','v3/local-agent.html']
BASE='<html><head><title>upstream stays</title></head><body>native dashboard</body></html>'
SCRIPT='native-mobile.ABCDEF12.js';CSS='native-mobile.ABCDEF12.css'
VIEWPORT='width=device-width, initial-scale=1, viewport-fit=cover'
BLOCK='<!-- arbuzas-native-mobile:start --><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><link rel="stylesheet" href="/example.invalid/native-mobile.ABCDEF12.css" data-kitty-netdata-mobile="stylesheet"><script defer src="/example.invalid/native-mobile.ABCDEF12.js" data-kitty-netdata-mobile="script"></script><!-- arbuzas-native-mobile:end -->'

def setup(root,document=BASE):
    (root/'example.invalid').mkdir(parents=True)
    (root/'example.invalid/build.json').write_text(json.dumps({'assets':[SCRIPT,CSS],'nativeMobile':{'script':SCRIPT,'stylesheet':CSS,'viewport':VIEWPORT}}))
    for name in [SCRIPT,CSS]:(root/'example.invalid'/name).write_text('real asset')
    for name in ENTRIES:
        p=root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(document);p.chmod(0o644)

def state(root):
    return {p:{'sha256':hashlib.sha256((root/p).read_bytes()).hexdigest(),'owner':[m.st_uid,m.st_gid],'mode':stat.S_IMODE(m.st_mode)} for p in ENTRIES for m in [(root/p).stat()]}

def run(command,root,action='apply',prefix=()):
    return subprocess.run([*prefix,*command,action,'--web-root',str(root)],capture_output=True,timeout=30)

passed=[]
with tempfile.TemporaryDirectory(prefix='netdata-linux-owned-') as temporary:
    base=pathlib.Path(temporary);base.chmod(0o755)
    native=base/'native';oracle=base/'oracle.py'
    shutil.copy2(NATIVE,native);shutil.copy2(ORACLE,oracle)
    native.chmod(0o755);oracle.chmod(0o644)
    COMMANDS=[[sys.executable,'-B',str(oracle)],[str(native)]]
    configured=[]
    for index,command in enumerate(COMMANDS):
        root=base/f'configured-{index}';shutil.copytree(CONFIGURED,root)
        for p in ENTRIES:os.chown(root/p,0,0)
        before=state(root);results=[]
        for action in ['check','apply','remove','remove','apply','check']:
            result=run(command,root,action);assert result.returncode==0,(action,result.stderr)
            results.append(result.stdout.replace(os.fsencode(root),b'<ROOT>'))
        assert state(root)==before,'actual configured HTML bytes/metadata must return exactly'
        configured.append(results)
    assert configured[0]==configured[1]
    passed.append('actual v2.11 configured entrypoints remove/apply exact recovery')

    for index,command in enumerate(COMMANDS):
        for mode in [0o640,0o6755,0o2640]:
            root=base/f'owner-{index}-{mode:o}';setup(root)
            for p in ENTRIES:os.chown(root/p,0,987);(root/p).chmod(mode)
            result=run(command,root);assert result.returncode==0,result.stderr
            actual=state(root)
            expected=mode&~0o4000
            if mode&0o010:expected&=~0o2000
            assert all(v['owner']==[0,987] and v['mode']==expected for v in actual.values()),actual
            assert run(command,root,'check').returncode==0
        passed.append(f'owner {index}: root/group and kernel special-mode parity')

        for denial in ['chown','parent','read']:
            root=base/f'denied-{index}-{denial}';setup(root)
            before=state(root)
            if denial=='chown':
                for p in [root,root/'v3']:os.chown(p,65534,65534)
            elif denial=='read':
                (root/ENTRIES[-1]).chmod(0o600);before=state(root)
            result=run(command,root,prefix=['setpriv','--reuid=65534','--regid=65534','--clear-groups'])
            assert result.returncode==1 and result.stderr and not result.stdout,(denial,result)
            assert state(root)==before,'failed preparation must preserve every destination'
            assert not list(root.rglob('.*html.*')),'handled write failure must clean temporary files'
        passed.append(f'owner {index}: real chown/parent/read denial preserves all destinations')

        root=base/f'interrupted-{index}'
        document=BASE.replace('<body>','<body>'+('x'*(32*1024*1024)))
        updated=document.replace('<head>','<head>'+BLOCK)
        setup(root,document)
        process=subprocess.Popen([*command,'apply','--web-root',str(root)],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        deadline=time.monotonic()+30;observed=False
        try:
            while time.monotonic()<deadline and process.poll() is None:
                if list(root.glob('.index.html.*')):
                    os.kill(process.pid,signal.SIGSTOP);observed=True;break
                time.sleep(0.001)
            assert observed,'must observe actual staged publication before interrupting'
            os.kill(process.pid,signal.SIGTERM);os.kill(process.pid,signal.SIGCONT)
            process.communicate(timeout=15)
            assert process.returncode==-signal.SIGTERM,process.returncode
            contents=[(root/p).read_text() for p in ENTRIES]
            assert all(text in [document,updated] for text in contents),'no partial HTML may be published'
            assert document in contents,'termination must interrupt the complete call'
            for action in ['apply','check','apply','remove']:
                result=run(command,root,action);assert result.returncode==0,(action,result.stderr)
            assert all((root/p).read_text()==document for p in ENTRIES)
        finally:
            if process.poll() is None:process.kill();process.wait()
        passed.append(f'owner {index}: real SIGTERM during staging, atomic files, retry and rollback')

print(json.dumps({'linuxActualCases':len(passed),'passed':passed},indent=2))
