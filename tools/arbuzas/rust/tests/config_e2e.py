#!/usr/bin/env python3
"""Compare real config executables and their disposable filesystem effects."""
import hashlib
import json
import os
from pathlib import Path
import resource
import signal
import stat
import subprocess
import tempfile
import time

REPO = Path(__file__).resolve().parents[4]
BIN = REPO / 'tools/example.invalid/go/bin'
BASELINE = os.environ.get('CONFIG_BASELINE', '8589d879')
UID, GID = os.getuid(), os.getgid()

def snapshot(root):
    result = {}
    for path in sorted(root.rglob('*')):
        metadata = path.lstat()
        record = [stat.S_IMODE(metadata.st_mode), metadata.st_uid, metadata.st_gid]
        if path.is_symlink(): record += ['link', os.readlink(path).replace(str(root), '{ROOT}')]
        elif path.is_file(): record += ['file', path.read_bytes()]
        elif path.is_dir(): record += ['dir']
        else: record += ['other']
        result[str(path.relative_to(root))] = record
    return result

def setup(root, owner, case):
    root.mkdir()
    preexec = None
    if owner == 'qbittorrent':
        target = root / 'qBittorrent.conf'
        content = case.get('content', '[Extra]\nkeep=original\n')
        if content is not None: target.write_bytes(content if isinstance(content, bytes) else content.encode())
        if target.exists(): target.chmod(0o660)
        if case.get('fallback') is not None: (root/'qBittorrent_new.conf').write_text(case['fallback'])
        if case.get('kind') == 'parent-link':
            (root/'actual').mkdir(); (root/'alias').symlink_to(root/'actual', target_is_directory=True)
            target = root/'alias'/'qBittorrent.conf'; target.write_text('[Extra]\nkeep=original\n')
        if case.get('kind') == 'final-link':
            target.rename(root/'actual.conf'); target.symlink_to(root/'actual.conf')
        if case.get('kind') == 'dangling-link':
            target.unlink(); target.symlink_to(root/'absent.conf')
        if case.get('kind') == 'directory': target.unlink(); target.mkdir()
        if case.get('kind') == 'missing-parent': target = root/'missing'/'qBittorrent.conf'
        args = ['--path',str(target),'--uid',str(UID),'--gid',str(GID),*case.get('args',[])]
    else:
        credentials = root/'credentials.json'
        payload = case.get('payload', {'TunnelID':'fixture-tunnel'})
        credentials.write_text(payload if isinstance(payload,str) else json.dumps(payload), encoding='utf-8')
        if case.get('credential_link'):
            actual = root/'actual-credentials.json'
            if case['credential_link']=='existing': credentials.rename(actual)
            else: credentials.unlink()
            credentials.symlink_to(actual)
        target = root/'config.yml'
        if case.get('kind') not in ['new', 'parent-link']:
            target.write_text('old complete output\n'); target.chmod(case.get('mode',0o640))
        if case.get('kind') in ['final-link','dangling-link']:
            actual = root/'actual.yml' if case['kind']=='final-link' else root/'missing'/'actual.yml'
            if case['kind']=='final-link': target.rename(actual)
            else: target.unlink()
            target.symlink_to(actual)
        if case.get('kind') == 'parent-link':
            (root/'actual').mkdir(); (root/'alias').symlink_to(root/'actual',target_is_directory=True)
            target = root/'alias'/'config.yml'
        if case.get('kind') == 'directory': target.unlink();target.mkdir()
        if case.get('kind') == 'loop':
            target.unlink();target.symlink_to(root/'other.yml');(root/'other.yml').symlink_to(target)
        args = ['--credentials-file',str(credentials),'--hostname',case.get('hostname',' fixture.example '),
                '--upstream',case.get('upstream',' http://fixture:8080 '),'--out',str(target)]
    if 'umask' in case: preexec=lambda:os.umask(case['umask'])
    return target,args,preexec

def execute(command, root, owner, case):
    target,args,preexec = setup(root,owner,case)
    result = subprocess.run([*command,*args],capture_output=True,preexec_fn=preexec,timeout=20)
    return result,snapshot(root),target,args

def main():
    qb = [
        {'content':None}, {},
        {'content':'[Preferences]\nWebUI\\CSRFProtection=false\nUnmanaged=100% # literal ; exact\n[Extra]\nCASE=x\ncase=y\n'},
        {'content':'[Extra]\nkey=first\nKEY=distinct\nkey=last\n[Extra]\nother=value\n'},
        {'content':'[DEFAULT]\nSession\\Port=45123\nWebUI\\CSRFProtection=true\n[BitTorrent]\n[Preferences]\n'},
        {'content':'[Extra]\nvalue=first\n  second\n# boundary\n  another=indented option\n'},
        {'content':'[Extra]\nempty=\n  continuation\n\nlast=100%;#literal\n'},
        {'content':'\u0085[Extra]\u0085\r\n\u001fkey\u001f=\u00a0value\u00a0\r\n'},
        {'content':'[Extra] trailing accepted\nkey=value\n'},
        {'content':'[Extra]suffix]\nkey=value\n'},
        {'content':'[Extra]\nkey:value\n'}, {'content':'key=value\n'},
        {'content':'[Extra]\nkey\n'}, {'content':b'\xff'},
        {'fallback':'[Extra]\nkeep=fallback\n'}, {'fallback':'malformed without section\n'},
        *[{'kind':kind} for kind in ['parent-link','final-link','dangling-link','directory']],
        {'kind':'missing-parent','args':['--check']},
        {'args':['--check']}, {'args':['--uid','0']},
        {'args':['--uid','1__2']}, {'args':['--uid','invalid']}, {'args':['--uid','-1']},
        {'args':['--unknown']}, {'args':['--path','--check']},
    ]
    if UID != 0: qb.append({'args':['--uid','100001','--gid','100001']})
    cloud = [
        {'payload':payload} for payload in [
            {'TunnelID':' upper ','tunnelID':'lower'}, {'tunnelID':' lower '},
            {'TunnelID':False,'tunnelID':'fallback'}, {'TunnelID':True},
            {'TunnelID':12}, {'TunnelID':1.5}, {'TunnelID':[1,'é']},
            {'TunnelID':{'x':True}}, {}, None, [], '{bad',
        ]
    ] + [
        {'hostname':'  "fixture:host"\nnext  ','upstream':'  http://fixture:8080\nextra  '},
        *[{'kind':kind} for kind in ['final-link','dangling-link','parent-link','directory','loop']],
        {'kind':'new','umask':0o027},
        {'credential_link':'existing'}, {'credential_link':'dangling'},
        {'hostname':'-1'}, {'hostname':'-١'}, {'payload':'{"TunnelID":1e6}'},
    ]
    if UID != 0: cloud.append({'mode':0o400})
    with tempfile.TemporaryDirectory(prefix='config-rust-e2e-') as tmp:
        base = Path(tmp).resolve()
        originals = {}
        for owner,path in [('qbittorrent','infra/example.invalid/qbittorrent/reconcile-config.py'),('cloudflared','tools/example.invalid/render_cloudflared_config.py')]:
            original = base/(owner+'.py')
            original.write_bytes(subprocess.check_output(['git','show',f'{BASELINE}:{path}'],cwd=REPO))
            originals[owner]=original
        count=0
        for owner,cases in [('qbittorrent',qb),('cloudflared',cloud)]:
            native=BIN/f'arbuzas-{owner}-config-native'
            for index,case in enumerate(cases):
                left=base/f'{owner}-old-{index}';right=base/f'{owner}-new-{index}'
                a,old,_,_=execute(['python3',str(originals[owner])],left,owner,case)
                b,new,target,args=execute([str(native)],right,owner,case)
                assert a.returncode==b.returncode,(owner,index,case,a.stderr,b.stderr)
                assert a.stdout==b.stdout and bool(a.stderr)==bool(b.stderr),(owner,index,a.stderr,b.stderr)
                assert old==new,(owner,index,case,old,new)
                if owner=='qbittorrent' and b.returncode==0:
                    before=snapshot(right)
                    checked=subprocess.run([str(native),*args,'--check'],capture_output=True,timeout=20)
                    assert checked.returncode==0 and snapshot(right)==before,(index,checked.stderr)
                    repeated=subprocess.run([str(native),*args],capture_output=True,timeout=20)
                    assert repeated.returncode==0 and snapshot(right)==before,(index,repeated.stderr)
                count+=1
        def short_write():
            signal.signal(signal.SIGXFSZ,signal.SIG_IGN);resource.setrlimit(resource.RLIMIT_FSIZE,(32,32))
        for owner in ['qbittorrent','cloudflared']:
            for implementation in ['old','new']:
                root=base/f'{owner}-{implementation}-short-write'
                case={'kind':'final-link'} if owner=='cloudflared' else {}
                target,args,_=setup(root,owner,case)
                before=snapshot(root)
                command=['python3',str(originals[owner])] if implementation=='old' else [str(BIN/f'arbuzas-{owner}-config-native')]
                result=subprocess.run([*command,*args],capture_output=True,preexec_fn=short_write,timeout=20)
                assert result.returncode!=0,result.stdout
                if owner=='cloudflared' and implementation=='old':
                    assert target.is_symlink() and len(target.read_bytes())==32 and snapshot(root)!=before
                else: assert snapshot(root)==before,(owner,implementation,result.stderr)
                assert not list(root.glob('.config.yml.*')) and not list(root.glob('.qBittorrent.conf.*'))
        # Retain the accepted Rust JSON boundary before any file publication.
        for depth in (127, 128, 129):
            root=base/f'cloud-json-depth-{depth}'
            payload='{"TunnelID":"fixture", "ignored":'+'['*(depth-1)+'null'+']'*(depth-1)+'}'
            target,args,_=setup(root,'cloudflared',{'payload':payload})
            before=snapshot(root)
            result=subprocess.run([str(BIN/'arbuzas-cloudflared-config-native'),*args],capture_output=True,timeout=20)
            assert (result.returncode==0)==(depth<128),(depth,result.stderr)
            if depth>=128: assert snapshot(root)==before,(depth,'invalid JSON changed prior output')
        # Pause a real staged write; the resolved target must retain complete old bytes.
        root=base/'cloud-interrupted';target,args,_=setup(root,'cloudflared',{'kind':'final-link','payload':{'TunnelID':'x'*(32*1024*1024)}})
        before=target.read_bytes();metadata=target.stat()
        proc=subprocess.Popen([str(BIN/'arbuzas-cloudflared-config-native'),*args],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        try:
            deadline=time.monotonic()+10
            while not list(root.glob('.actual.yml.*')) and proc.poll() is None and time.monotonic()<deadline: time.sleep(.0002)
            assert proc.poll() is None and list(root.glob('.actual.yml.*')),'staged-write interruption window not observed'
            os.kill(proc.pid,signal.SIGSTOP)
            assert target.read_bytes()==before and target.is_symlink()
            os.kill(proc.pid,signal.SIGTERM);os.kill(proc.pid,signal.SIGCONT);proc.communicate(timeout=5)
            assert target.read_bytes()==before
        finally:
            if proc.poll() is None: os.kill(proc.pid,signal.SIGKILL);proc.wait()
        retry=subprocess.run([str(BIN/'arbuzas-cloudflared-config-native'),*args],capture_output=True,timeout=20)
        assert retry.returncode==0,retry.stderr
        assert target.is_symlink() and target.read_bytes().startswith(b'tunnel: '+b'x'*1024)
        after=target.stat();assert (after.st_mode,after.st_uid,after.st_gid)==(metadata.st_mode,metadata.st_uid,metadata.st_gid)
    print(f'PASS: {count} old/new complete-process comparisons; qBittorrent check/reapply; denied ownership and symlink policies; old renderer truncation reproduced; atomic short-write preservation; actual staged-write interruption/retry')

if __name__=='__main__':main()
