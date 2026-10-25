#!/usr/bin/env python3
"""Run the actual deploy cache helper inside an owned disposable Linux root.

The uploaded artifact input is the already-built real ELF pair. Real source
hashes, install, ownership, modes, hardlinks, replacement and signal cleanup
protect caller/build behavior independently from the manager's DB proof.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time

ROOT=Path('/releases/cache-fixture')
SOURCE=ROOT/'infra/example.invalid/tiny-vless'
NATIVE=ROOT/'generated/native'
COUNTER=Path('/cache-builder-events.jsonl')
FIXTURE=Path('/fixture')


def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()


def adapter(program,args):
    if program=='sudo':
        assert args.pop(0)=='-n'
        os.execvp(args[0],args)
    if program=='install':
        if args[-1].endswith('/tiny-vless-host-policy'):
            with COUNTER.open('a') as out:out.write('install\n')
            fault=os.environ.get('TINY_CACHE_FIXTURE_FAULT')
            if fault=='install':return 69
            if fault=='hold':
                Path('/cache-held-parent.pid').write_text(str(os.getppid()))
                time.sleep(2)
                return 69
        os.execv('/usr/bin/install',['install',*args])
    raise AssertionError('unexpected adapter')


def calls():return len(COUNTER.read_text().splitlines()) if COUNTER.exists() else 0


def seed():
    """Independent receipt construction for the finite uploaded program pair."""
    NATIVE.mkdir(parents=True,exist_ok=True)
    go=ROOT/'tools/example.invalid/go'
    directories=[go/'cmd'/name for name in ('tiny-vless-manager','tiny-vless-host-policy')]+[go/'internal/configutil']
    paths=[go/name for name in ('go.mod','go.sum','Makefile')]
    for directory in directories:paths += [p for p in directory.iterdir() if p.suffix=='.go' and not p.name.endswith('_test.go')]
    identity=hashlib.sha256()
    for path in sorted(paths):
        identity.update(('go/'+path.relative_to(go).as_posix()).encode()+b'\0')
        identity.update(hashlib.sha256(path.read_bytes()).digest())
    (NATIVE/'tiny-vless-source.sha256').write_text(identity.hexdigest()+'\n')
    for name in ('tiny-vless-manager','tiny-vless-host-policy'):
        incoming=NATIVE/(name+'.upload')
        shutil.copy2(FIXTURE/'go-release/generated/native'/name,incoming)
        incoming.chmod(0o755);os.chown(incoming,1001,1001);incoming.replace(NATIVE/name)
    (NATIVE/'tiny-vless-binaries.sha256').write_text(''.join(digest(NATIVE/name)+'  '+name+'\n' for name in ('tiny-vless-manager','tiny-vless-host-policy')))


def snapshot():
    return {p.name:(digest(p),p.stat().st_mode&0o777,p.stat().st_uid,p.stat().st_gid) for p in NATIVE.iterdir() if p.is_file()}


def clean():
    assert not list(Path('/tmp').glob('tiny-vless-native.*'))
    assert not list(NATIVE.glob('.tiny-vless-install.*'))


def invoke(helper,fault=None,wait=True,source=SOURCE):
    # remote_shell executes the exact same stdin body locally in this fixture.
    script='''set -euo pipefail
shell_quote() { printf '%q' "$1"; }
remote_shell() { { printf '%s\\n' 'set -euo pipefail'; printf '%s\\n' "$1"; } | bash -s; }
source "$1"
prepare_remote_tiny_vless_native_at_source "$2"
'''
    environment=os.environ.copy()
    if fault:environment['TINY_CACHE_FIXTURE_FAULT']=fault
    else:environment.pop('TINY_CACHE_FIXTURE_FAULT',None)
    process=subprocess.Popen(['bash','-c',script,'fixture',str(helper),str(source)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=environment)
    if not wait:return process
    out,err=process.communicate(timeout=10)
    clean()
    return process.returncode,out,err



def packed_go_release(helper, deploy):
    """Exercise the real archive and receiver with the producer's public Go pair."""
    producer=Path('/fixture/go-release')
    packed=Path('/releases/packed-go-fixture');packed.mkdir()
    script=deploy.read_text()
    start=script.index('archive_tar() {')
    end=script.index('\nrun_ssh() {',start)
    archive=script[start:end]
    start=script.index('pack_runtime_release() {')
    end=script.index('\ncopy_release_to_remote() {',start)
    harness=archive+'\n'+script[start:end]+'\npack_runtime_release "$1"\n'
    environment=dict(os.environ,ARBUZAS_RELEASE_DIR=str(producer))
    bundle=Path('/packed-go-fixture.tar.gz')
    subprocess.run(['bash','-eu','-c',harness,'fixture',str(bundle)],env=environment,check=True,capture_output=True,timeout=10)
    subprocess.run(['tar','--no-same-owner','-xzf',str(bundle),'-C',str(packed)],check=True,capture_output=True,timeout=10)
    native=packed/'generated/native'
    for name in ('tiny-vless-manager','tiny-vless-host-policy'):
        os.chown(native/name,1001,1001)
    before=calls()
    code,out,err=invoke(helper,source=packed/'infra/example.invalid/tiny-vless')
    assert code==0,err.decode()
    assert {p.name for p in native.iterdir()}=={'tiny-vless-manager','tiny-vless-host-policy','tiny-vless-source.sha256','tiny-vless-binaries.sha256'}
    go=packed/'tools/example.invalid/go'
    files=[p for p in go.rglob('*') if p.is_file()]
    assert files and not any(p.name.endswith('_test.go') for p in files), 'packed release must carry the finite public Go receipt context'
    assert {p.relative_to(go) for p in files}=={p.relative_to(producer/'tools/example.invalid/go') for p in (producer/'tools/example.invalid/go').rglob('*') if p.is_file() and not p.name.endswith('_test.go')}
    assert calls()==before+1
    assert all((native/name).stat().st_uid==0 and (native/name).stat().st_gid==0 and (native/name).stat().st_mode&0o777==0o755 for name in ('tiny-vless-manager','tiny-vless-host-policy'))
    assert not list(native.glob('.tiny-vless-install.*'))
    assert invoke(helper,source=packed/'infra/example.invalid/tiny-vless')[0]==0 and calls()==before+1
    assert (native/'tiny-vless-source.sha256').read_bytes()==(producer/'generated/native/tiny-vless-source.sha256').read_bytes()
    assert (native/'tiny-vless-binaries.sha256').read_bytes()==(producer/'generated/native/tiny-vless-binaries.sha256').read_bytes()


def main():
    assert Path('/tiny-vless-manager-fixture-only').is_file(), 'requires marked disposable root'
    helper=Path(sys.argv[1])
    bindir=Path('/cache-fixture-bin');bindir.mkdir()
    for name in ('sudo','install'):(bindir/name).symlink_to(Path(__file__).resolve())
    os.environ['PATH']=str(bindir)+':'+os.environ['PATH']
    SOURCE.mkdir(parents=True,exist_ok=True)
    go=ROOT/'tools/example.invalid/go'
    shutil.copytree(FIXTURE/'go-release/tools/example.invalid/go',go)
    COUNTER.write_text('')
    count=0
    seed()
    assert invoke(helper)[0]==0 and calls()==1
    assert all(p.stat().st_uid==0 and p.stat().st_gid==0 and p.stat().st_mode&0o777==0o755 for p in (NATIVE,NATIVE/'tiny-vless-manager',NATIVE/'tiny-vless-host-policy'))
    assert subprocess.run([NATIVE/'tiny-vless-manager','--help'],capture_output=True).returncode==0
    assert invoke(helper)[0]==0 and calls()==1;count+=2
    (NATIVE/'tiny-vless-manager').unlink()
    before=snapshot();assert invoke(helper)[0]!=0 and calls()==1 and snapshot()==before;count+=1
    seed()
    with (NATIVE/'tiny-vless-host-policy').open('ab') as f:f.write(b'corrupt')
    before=snapshot();assert invoke(helper)[0]!=0 and calls()==1 and snapshot()==before;count+=1
    seed()
    # An incomplete receipt must not waive validation of the omitted binary.
    lines=(NATIVE/'tiny-vless-binaries.sha256').read_text().splitlines()
    (NATIVE/'tiny-vless-binaries.sha256').write_text(lines[1]+'\n')
    before=snapshot();assert invoke(helper)[0]!=0 and calls()==1 and snapshot()==before;count+=1
    seed()
    # Even a matching hash receipt cannot make a non-ELF executable valid.
    p=NATIVE/'tiny-vless-manager';p.write_bytes(b'not-ELF');p.chmod(0o755)
    receipts=''.join(f'{digest(NATIVE/name)}  {name}\n' for name in ('tiny-vless-manager','tiny-vless-host-policy'))
    (NATIVE/'tiny-vless-binaries.sha256').write_text(receipts)
    before=snapshot();assert invoke(helper)[0]!=0 and calls()==1 and snapshot()==before;count+=1
    seed()
    (NATIVE/'tiny-vless-manager').chmod(0o777)
    assert invoke(helper)[0]==0 and calls()==2;count+=1
    # Stale artifacts fail; a fresh upload replaces files without changing hardlinks.
    previous=Path('/releases/previous/generated/native');previous.mkdir(parents=True)
    for name in ('tiny-vless-manager','tiny-vless-host-policy'):os.link(NATIVE/name,previous/name)
    prior={p.name:(digest(p),p.stat().st_ino) for p in previous.iterdir()}
    with (go/'cmd/tiny-vless-manager/main.go').open('a') as f:f.write('\n// fixture source checkpoint\n')
    old_receipt=(NATIVE/'tiny-vless-source.sha256').read_bytes()
    before=snapshot();assert invoke(helper)[0]!=0 and calls()==2 and snapshot()==before;count+=1
    seed()
    assert invoke(helper)[0]==0 and calls()==3
    assert (NATIVE/'tiny-vless-source.sha256').read_bytes()!=old_receipt
    assert {p.name:(digest(p),p.stat().st_ino) for p in previous.iterdir()}==prior
    assert all((NATIVE/p.name).stat().st_ino!=p.stat().st_ino for p in previous.iterdir())
    assert invoke(helper)[0]==0 and calls()==3;count+=2
    # Installation failures preserve the complete uploaded artifacts/receipts.
    with (go/'cmd/tiny-vless-manager/main.go').open('a') as f:f.write('// fixture failed candidate\n')
    seed();before=snapshot()
    assert invoke(helper,'install')[0]!=0 and calls()==4 and snapshot()==before;count+=1
    child=invoke(helper,'hold',wait=False)
    deadline=time.monotonic()+5
    while not Path('/cache-held-parent.pid').exists() and time.monotonic()<deadline:time.sleep(.01)
    assert Path('/cache-held-parent.pid').exists()
    os.kill(int(Path('/cache-held-parent.pid').read_text()),signal.SIGTERM)
    out,err=child.communicate(timeout=7)
    assert child.returncode!=0 and snapshot()==before
    clean();count+=1
    assert invoke(helper)[0]==0 and calls()==6;count+=1
    # Symlinked generated artifacts and malformed modern bundles fail closed.
    saved=ROOT/'saved-native';NATIVE.rename(saved);NATIVE.symlink_to(saved)
    assert invoke(helper)[0]!=0 and calls()==6
    NATIVE.unlink();saved.rename(NATIVE);count+=1
    lock=go/'go.sum';saved_lock=lock.read_bytes();lock.unlink();lock.symlink_to(FIXTURE/'go-release/tools/example.invalid/go/go.sum')
    assert invoke(helper)[0]!=0 and calls()==6
    lock.unlink();lock.write_bytes(saved_lock);count+=1
    packed_go_release(helper,Path(sys.argv[2]));count+=1
    print(f'manager_cache_journeys={count} all_passed=true exact_uploaded_pair_source_receipts=true atomic_replacement_signal_cleanup=true live_vpn_mutated=false')


if __name__=='__main__':
    program=Path(sys.argv[0]).name
    if program in ('sudo','install'):sys.exit(adapter(program,sys.argv[1:]))
    main()
