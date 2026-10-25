#!/usr/bin/env python3
"""Compare real config executables and their disposable filesystem effects."""
import configparser
import json
import os
from pathlib import Path
import resource
import signal
import stat
import subprocess
import tempfile
import time

REPO = Path(__file__).resolve().parents[3]
BIN = REPO / 'tools/example.invalid/go/bin'
UID, GID = os.getuid() or 1001, os.getgid() or 1001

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
    with tempfile.TemporaryDirectory(prefix='config-current-e2e-') as tmp:
        base = Path(tmp).resolve()
        count=0
        for owner,cases in [('qbittorrent',qb),('cloudflared',cloud)]:
            native=BIN/f'arbuzas-{owner}-config-native'
            for index,case in enumerate(cases):
                right=base/f'{owner}-{index}'
                target,args,preexec=setup(right,owner,case)
                before=snapshot(right)
                b=subprocess.run([str(native),*args],capture_output=True,preexec_fn=preexec,timeout=20)
                allowed=index in set(range(10))|{14,18} if owner=='qbittorrent' else index in set(range(8))|{12,13,14,15,18,19,21,22,23}
                assert (b.returncode==0)==allowed and bool(b.stderr)==(not allowed), (owner,index,case,b.stderr)
                assert not b.stdout or owner=='qbittorrent', (owner,index,b.stdout)
                if owner=='cloudflared' and allowed:
                    ids=['upper','lower','fallback','True','12','1.5',"[1, 'é']","{'x': True}"]
                    identity=ids[index] if index<8 else '1000000.0' if index==23 else 'fixture-tunnel'
                    expected='tunnel: '+identity+'\ncredentials-file: /run/example.invalid/cloudflared/credentials.json\ningress:\n  - hostname: '+case.get('hostname',' fixture.example ').strip()+'\n    service: '+case.get('upstream',' http://fixture:8080 ').strip()+'\n  - service: http_status:404\n'
                    assert target.read_text()==expected, (index,target.read_text(),expected)
                if not allowed and not (owner=='qbittorrent' and index==15):
                    assert snapshot(right)==before, (owner,index,'denial changed files')
                if owner=='qbittorrent' and b.returncode==0:
                    config=configparser.ConfigParser(interpolation=None,strict=False);config.optionxform=str;config.read(target)
                    for key in ('WebUI\\CSRFProtection','WebUI\\ClickjackingProtection','WebUI\\HostHeaderValidation','WebUI\\SecureCookie'):
                        assert config['Preferences'][key]=='true',(index,key)
                    assert config['Preferences']['WebUI\\LocalHostAuth']=='false'
                    assert target.stat().st_mode&0o777==0o640 and target.stat().st_uid==UID and target.stat().st_gid==GID
                    before=snapshot(right)
                    checked=subprocess.run([str(native),*args,'--check'],capture_output=True,timeout=20)
                    assert checked.returncode==0 and snapshot(right)==before,(index,checked.stderr)
                    repeated=subprocess.run([str(native),*args],capture_output=True,timeout=20)
                    assert repeated.returncode==0 and snapshot(right)==before,(index,repeated.stderr)
                count+=1
        def short_write():
            signal.signal(signal.SIGXFSZ,signal.SIG_IGN);resource.setrlimit(resource.RLIMIT_FSIZE,(32,32))
        for owner in ['qbittorrent','cloudflared']:
            for implementation in ['native']:
                root=base/f'{owner}-{implementation}-short-write'
                case={'kind':'final-link'} if owner=='cloudflared' else {}
                target,args,_=setup(root,owner,case)
                before=snapshot(root)
                command=[str(BIN/f'arbuzas-{owner}-config-native')]
                result=subprocess.run([*command,*args],capture_output=True,preexec_fn=short_write,timeout=20)
                assert result.returncode!=0,result.stdout
                assert snapshot(root)==before,(owner,implementation,result.stderr)
                assert not list(root.glob('.config.yml.*')) and not list(root.glob('.qBittorrent.conf.*'))
        # Retain the current JSON boundary before any file publication.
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
    print(f'PASS: {count} current process contracts; qBittorrent check/reapply; denied ownership and symlink policies; atomic short-write preservation; actual staged-write interruption/retry')

if __name__=='__main__':main()
