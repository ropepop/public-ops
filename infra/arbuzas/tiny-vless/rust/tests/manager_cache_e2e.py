#!/usr/bin/env python3
"""Run the actual deploy cache helper inside an owned disposable Linux root.

Docker's compiler receipt is the already-built real ELF pair. Real source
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
    if program=='docker':
        assert args[0]=='run' and '--cpus=1' in args and '--memory=1g' in args and '--memory-swap=1g' in args
        assert '-j1' in args[-1] and '--locked' in args[-1]
        mount=args[args.index('-v')+1]
        assert mount.endswith(':/stage')
        stage=Path(mount.removesuffix(':/stage'))
        assert stage.is_dir() and stage.parent==Path('/tmp') and stage.name.startswith('tiny-vless-native.')
        with COUNTER.open('a') as out:out.write(json.dumps({'source':digest(stage/'rust/src/manager.rs')})+'\n')
        if os.environ.get('TINY_CACHE_FIXTURE_FAULT')=='build':return 67
        for name in ('tiny-vless-manager','tiny-vless-host-policy'):
            shutil.copy2(FIXTURE/'target/release'/name,stage/'native'/name)
        if os.environ.get('TINY_CACHE_FIXTURE_FAULT')=='bad-elf-build':(stage/'native/tiny-vless-manager').write_bytes(b'bad compiler artifact')
        return 0
    if program=='install':
        if args[-1].endswith('/tiny-vless-host-policy'):
            fault=os.environ.get('TINY_CACHE_FIXTURE_FAULT')
            if fault=='install':return 69
            if fault=='hold':
                Path('/cache-held-parent.pid').write_text(str(os.getppid()))
                time.sleep(2)
                return 69
        os.execv('/usr/bin/install',['install',*args])
    raise AssertionError('unexpected adapter')


def calls():return len(COUNTER.read_text().splitlines()) if COUNTER.exists() else 0


def snapshot():
    return {p.name:(digest(p),p.stat().st_mode&0o777,p.stat().st_uid,p.stat().st_gid) for p in NATIVE.iterdir() if p.is_file()}


def clean():
    assert not list(Path('/tmp').glob('tiny-vless-native.*'))
    assert not list(NATIVE.glob('.tiny-vless-install.*'))


def invoke(helper,fault=None,wait=True):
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
    process=subprocess.Popen(['bash','-c',script,'fixture',str(helper),str(SOURCE)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=environment)
    if not wait:return process
    out,err=process.communicate(timeout=10)
    clean()
    return process.returncode,out,err


def main():
    assert Path('/tiny-vless-manager-fixture-only').is_file(), 'requires marked disposable root'
    helper=Path(sys.argv[1])
    bindir=Path('/cache-fixture-bin');bindir.mkdir()
    for name in ('docker','sudo','install'):(bindir/name).symlink_to(Path(__file__).resolve())
    os.environ['PATH']=str(bindir)+':'+os.environ['PATH']
    rust=SOURCE/'rust';rust.mkdir(parents=True)
    for name in ('Cargo.toml','Cargo.lock'):shutil.copy2(FIXTURE/name,rust/name)
    shutil.copytree(FIXTURE/'src',rust/'src')
    COUNTER.write_text('')
    count=0
    assert invoke(helper)[0]==0 and calls()==1
    assert all(p.stat().st_uid==0 and p.stat().st_gid==0 and p.stat().st_mode&0o777==0o755 for p in (NATIVE,NATIVE/'tiny-vless-manager',NATIVE/'tiny-vless-host-policy'))
    assert subprocess.run([NATIVE/'tiny-vless-manager','--help'],capture_output=True).returncode==0
    assert invoke(helper)[0]==0 and calls()==1;count+=2
    (NATIVE/'tiny-vless-manager').unlink()
    assert invoke(helper)[0]==0 and calls()==2;count+=1
    with (NATIVE/'tiny-vless-host-policy').open('ab') as f:f.write(b'corrupt')
    assert invoke(helper)[0]==0 and calls()==3;count+=1
    # An incomplete receipt must not waive validation of the omitted binary.
    lines=(NATIVE/'tiny-vless-binaries.sha256').read_text().splitlines()
    (NATIVE/'tiny-vless-binaries.sha256').write_text(lines[1]+'\n')
    assert invoke(helper)[0]==0 and calls()==4;count+=1
    # Even a matching hash receipt cannot make a non-ELF executable valid.
    p=NATIVE/'tiny-vless-manager';p.write_bytes(b'not-ELF');p.chmod(0o755)
    receipts=''.join(f'{digest(NATIVE/name)}  {name}\n' for name in ('tiny-vless-manager','tiny-vless-host-policy'))
    (NATIVE/'tiny-vless-binaries.sha256').write_text(receipts)
    assert invoke(helper)[0]==0 and calls()==5;count+=1
    (NATIVE/'tiny-vless-manager').chmod(0o777)
    assert invoke(helper)[0]==0 and calls()==6;count+=1
    # Source edits rebuild once. Atomic replacements preserve retained hardlinks.
    previous=Path('/releases/previous/generated/native');previous.mkdir(parents=True)
    for name in ('tiny-vless-manager','tiny-vless-host-policy'):os.link(NATIVE/name,previous/name)
    prior={p.name:(digest(p),p.stat().st_ino) for p in previous.iterdir()}
    with (rust/'src/manager.rs').open('a') as f:f.write('\n// fixture source checkpoint\n')
    old_receipt=(NATIVE/'tiny-vless-source.sha256').read_bytes()
    assert invoke(helper)[0]==0 and calls()==7
    assert (NATIVE/'tiny-vless-source.sha256').read_bytes()!=old_receipt
    assert {p.name:(digest(p),p.stat().st_ino) for p in previous.iterdir()}==prior
    assert all((NATIVE/p.name).stat().st_ino!=p.stat().st_ino for p in previous.iterdir())
    assert invoke(helper)[0]==0 and calls()==7;count+=2
    # Build/install failures preserve all previously published artifacts/receipts.
    with (rust/'src/manager.rs').open('a') as f:f.write('// fixture failed candidate\n')
    before=snapshot()
    assert invoke(helper,'build')[0]!=0 and calls()==8 and snapshot()==before;count+=1
    assert invoke(helper,'bad-elf-build')[0]!=0 and calls()==9 and snapshot()==before;count+=1
    assert invoke(helper,'install')[0]!=0 and calls()==10 and snapshot()==before;count+=1
    child=invoke(helper,'hold',wait=False)
    deadline=time.monotonic()+5
    while not Path('/cache-held-parent.pid').exists() and time.monotonic()<deadline:time.sleep(.01)
    assert Path('/cache-held-parent.pid').exists()
    os.kill(int(Path('/cache-held-parent.pid').read_text()),signal.SIGTERM)
    out,err=child.communicate(timeout=7)
    assert child.returncode!=0 and snapshot()==before
    clean();count+=1
    assert invoke(helper)[0]==0 and calls()==12;count+=1
    # Symlinked generated artifacts and malformed modern bundles fail closed.
    saved=ROOT/'saved-native';NATIVE.rename(saved);NATIVE.symlink_to(saved)
    assert invoke(helper)[0]!=0 and calls()==12
    NATIVE.unlink();saved.rename(NATIVE);count+=1
    lock=rust/'Cargo.lock';saved_lock=lock.read_bytes();lock.unlink();lock.symlink_to(FIXTURE/'Cargo.lock')
    assert invoke(helper)[0]!=0 and calls()==12
    lock.unlink();lock.write_bytes(saved_lock);count+=1
    print(f'manager_cache_journeys={count} all_passed=true exact_pair_source_builder_receipts=true atomic_replacement_signal_cleanup=true live_vpn_mutated=false')


if __name__=='__main__':
    program=Path(sys.argv[0]).name
    if program in ('sudo','docker','install'):sys.exit(adapter(program,sys.argv[1:]))
    main()
