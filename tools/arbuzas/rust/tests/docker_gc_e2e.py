#!/usr/bin/env python3
"""Run both real cleanup executables against the established Docker CLI fixture."""
import json
import os
from pathlib import Path
import resource
import shutil
import signal
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[4]
NATIVE = Path(os.environ.get("DOCKER_GC_EXECUTABLE", ROOT / "tools/example.invalid/go/bin/arbuzas-docker-gc-native"))
fixture = (ROOT / "test_arbuzas_docker_gc.sh").read_text().split('cat > "${FAKE_DOCKER_BIN}/docker" <<\'PY\'\n', 1)[1].split('\nPY\n', 1)[0]
fixture = fixture.replace('args = sys.argv[1:]', '''args = sys.argv[1:]
if args[:2] == ["image", "rm"] and os.environ.get("GC_FAIL_DELETE"):
    print("fixture removal failure", file=sys.stderr); sys.exit(1)
if args[:2] == ["image", "rm"] and os.environ.get("GC_BLOCK_DELETE"):
    import time
    Path(os.environ["GC_BLOCK_DELETE"]).touch()
    while True: time.sleep(1)
if args[:2] == ["builder", "prune"] and os.environ.get("GC_FAIL_PRUNE"):
    print("fixture prune failure", file=sys.stderr); sys.exit(1)
if args[:1] == ["inspect"] and os.environ.get("GC_FAIL_INSPECT"):
    print("fixture inspect failure", file=sys.stderr); sys.exit(1)
''')
fixture = fixture.replace('    write_images(kept)', '''    write_images(kept)
    if os.environ.get("GC_LOST_ACK"):
        log(f"LOST_ACK {target}")
        print("fixture lost acknowledgement", file=sys.stderr); sys.exit(1)
''')

def setup(root, case):
    docker = root / "docker-state"; docker.mkdir(parents=True)
    binary = root / "bin"; binary.mkdir()
    (binary / "docker").write_text(fixture); (binary / "docker").chmod(0o755)
    (docker / "images.tsv").write_text("".join(f"sha256:{i}\t{repo}\t{tag}\n" for i, repo, tag in case.get("images", [
        ("current", "example.invalid/train-bot", "current"), ("rollback", "example.invalid/train-bot", "rollback"),
        ("used", "other/image", "latest"), ("candidate", "external/image", "latest"),
        ("fresh", "external/new", "latest")
    ])))
    (docker / "containers.tsv").write_text("\n".join(case.get("containers", ["sha256:used"])))
    (docker / "commands.log").touch()
    releases = root / "releases"; releases.mkdir()
    for name, stamp in case.get("releases", [("old", 100), ("rollback", 200), ("current", 300)]):
        (releases / name).mkdir(); (releases / name / "sentinel").write_text(name)
        os.utime(releases / name, (stamp, stamp))
    if (releases / "current").exists():
        (releases / "current" / "release.env").write_text("# retained\n ARBUZAS_RELEASE_ID = current\n")
        (root / "current").symlink_to(releases / "current")
        os.utime(releases / "current", (300, 300))
    if case.get("symlink"):
        (releases / "linked-rollback").symlink_to(releases / "rollback")
    state = root / "state.json"
    state.write_text(case.get("raw", json.dumps({"version":1,"images":case.get("state", {"sha256:candidate":{"first_seen_unused_at":1},"sha256:used":{"first_seen_unused_at":1}})})))
    state.chmod(0o640)
    if case.get("state_symlink"):
        state.rename(root / "state-target.json"); state.symlink_to(root / "state-target.json")
    if "inspect" in case:
        payload = case["inspect"]
        text = payload if isinstance(payload, str) else json.dumps(payload)
        (docker / "inspect.json").write_text(text.replace("{ROOT}", str(root)))
    if case.get("missing_current"):
        (root / "current").unlink()
    args = ["--current-link",str(root / "current"),"--releases-root",str(releases),"--state-file",str(state),"--now","700000",*case.get("args",[])]
    env = dict(os.environ, PATH=str(binary)+os.pathsep+os.environ["PATH"], FAKE_DOCKER_ROOT=str(docker), **case.get("env",{}))
    return args, env

def snapshot(root):
    result = {}
    for file in sorted(root.rglob('*')):
        if file.is_file() and not file.is_symlink() and 'bin' not in file.relative_to(root).parts:
            result[str(file.relative_to(root))] = file.read_bytes()
    return result

def run(command, root, case):
    args, env = setup(root, case)
    output = subprocess.run([*command,*args], env=env, capture_output=True, timeout=20)
    return output, snapshot(root)

def main():
    baseline = subprocess.check_output(['git','show','cdad49f8:tools/example.invalid/docker_gc.py'], cwd=ROOT)
    cases = [{}]
    cases += [{"args":flags} for flags in [["--dry-run"],["--list-limit","0"],["--list-limit","1"],["--release-keep-per-family","0"],["--release-keep-per-family","1"],["--grace-seconds","0"],["--grace-seconds","-3"],["--now","0"],["--now","604801"],["--now","604800"],["--now=7_000_00"],["--dry-run","--release-keep-per-family","0"],["--release-keep-per-family","-2"],["--list-limit","-1"]]]
    cases += [{"state":{"sha256:candidate":{"first_seen_unused_at":value}}} for value in [None,"1",0,True,False,1.9,-0.5,-1,700001,1e18]]
    cases += [{"raw":value} for value in ['not-json','{"images":[]}','{"images":null}','{}','{"images":{"sha256:candidate":null}}']]
    cases += [{"images":[]},{"containers":[]},{"releases":[]},{"symlink":True},{"state_symlink":True},{"env":{"GC_FAIL_DELETE":"1"}},{"env":{"GC_FAIL_PRUNE":"1"}},{"env":{"GC_LOST_ACK":"1"}},{"args":["--state-file","--dry-run"]}]
    for prefix in ['20260901T0000', 'ticket-20260929-v', 'ticket-2026-09-29-v', 'unknown-']:
        names=[(prefix+f'{i:02}'+('Z' if prefix.startswith('2026') else ''),i) for i in range(15)]
        cases.append({"releases":[("current",300),*names],"args":["--release-keep-per-family","2"]})
    reference = Path(os.environ['DOCKER_GC_REFERENCE_EXECUTABLE']) if os.environ.get('DOCKER_GC_REFERENCE_EXECUTABLE') else None
    with tempfile.TemporaryDirectory(prefix='rust-docker-gc-') as tmp:
        base=Path(tmp); old=base/'old.py'; old.write_bytes(baseline)
        for index,case in enumerate(cases):
            left=base/f'old-{index}';right=base/f'new-{index}'
            a,astate=run(['python3',str(old)],left,case);b,bstate=run([str(NATIVE)],right,case)
            assert a.returncode==b.returncode,(index,case,a.stderr,b.stderr)
            assert a.stdout==b.stdout,(index,case,a.stdout,b.stdout)
            # Error diagnostics differ by standard library; decisions and effects must match.
            assert bool(a.stderr)==bool(b.stderr),(index,case,a.stderr,b.stderr)
            assert astate==bstate,(index,case,astate,bstate)
            assert (right/'state.json').stat().st_mode & 0o777 == 0o640
        def container_json(ignored):
            return '[{"Id":"sha256:used","Image":"sha256:used","Config":{"Image":"sha256:used","Labels":null},"State":{"Pid":0,"Running":false},"Mounts":[],"ignored":'+ignored+'}]'
        ledger='"images":{"sha256:candidate":{"first_seen_unused_at":1}}'
        wire_cases=[]
        for value in ['0e999','1e-999','0e999999999999999999999','1e-999999999999999999999','18446744073709551616','1e999',r'"\ud800"',r'"\udfff"']:
            wire_cases.append({'raw':'{"ignored":'+value+','+ledger+'}', 'wire_accept':value not in ['1e999',r'"\ud800"',r'"\udfff"']})
            wire_cases.append({'inspect':container_json(value), 'wire_accept':value not in ['1e999',r'"\ud800"',r'"\udfff"']})
        for depth in (127,128,129):
            wire_cases.append({'raw':'{"ignored":'+('['*(depth-1))+'null'+(']'*(depth-1))+','+ledger+'}', 'wire_accept':depth<128})
            wire_cases.append({'inspect':container_json(('['*(depth-2))+'null'+(']'*(depth-2))), 'wire_accept':depth<128})
        wire_cases += [{'inspect':container_json('null').replace('"Pid":0','"Pid":'+v), 'wire_accept':False} for v in ('0.0','0e0','-0','false','"0"')]
        wire_cases += [{'raw':'{"ignored":"literal braces [ ] { }",'+ledger+'}'}, {'raw':'{"ignored":"\\\\ud800",'+ledger+'}'}]
        for index,case in enumerate(wire_cases):
            root=base/f'native-wire-{index}';args,env=setup(root,case);before=snapshot(root)
            result=subprocess.run([str(NATIVE),*args],env=env,capture_output=True,timeout=20)
            accepted=case.get('wire_accept',True)
            if 'inspect' in case and not accepted:
                assert result.returncode==1 and snapshot(root)==before,(index,result.stdout,result.stderr)
            else:
                assert result.returncode==0,(index,result.stderr)
                retained='sha256:candidate\t' in (root/'docker-state/images.tsv').read_text()
                assert retained==(not accepted),(index,result.stdout,result.stderr)
                assert bool(result.stderr)==(not accepted),(index,result.stderr)
            assert (root/'state.json').stat().st_mode & 0o777==0o640
        print(f'PASS {len(wire_cases)} JSON/PID admission effects: invalid inventory has zero effects; invalid ledger starts fresh grace',flush=True)
        if reference is not None:
            assert reference.resolve()!=NATIVE.resolve(),'reference must be an independent retained executable'
            for index,case in enumerate(wire_cases):
                left=base/f'rust-reference-{index}';right=base/f'go-candidate-{index}'
                a,astate=run([str(reference)],left,case);b,bstate=run([str(NATIVE)],right,case)
                assert a.returncode==b.returncode and a.stdout==b.stdout and bool(a.stderr)==bool(b.stderr),(index,case,a.returncode,b.returncode,a.stdout,b.stdout,a.stderr,b.stderr)
                assert astate==bstate,(index,case,astate,bstate)
                assert (right/'state.json').stat().st_mode & 0o777==0o640
            print(f'PASS {len(wire_cases)} current Rust/Go process-effect comparisons, including JSON nesting/UTF16/numeric range and exact unsigned PID admission',flush=True)
        # An unavailable stdout descriptor preserves the original output-sink behavior.
        for label,binary in [('native',NATIVE)]+([('reference',reference)] if reference is not None else []):
            root=base/f'output-failure-{label}';args,env=setup(root,{'images':[],'containers':[]})
            destination=root/'unwritable-output';destination.write_text('preserve')
            with destination.open('rb') as output:
                result=subprocess.run([str(binary),*args],env=env,stdout=output,stderr=subprocess.PIPE,timeout=20)
            assert result.returncode==0 and not result.stderr and destination.read_text()=='preserve'
            assert json.loads((root/'state.json').read_text())['images']=={} and not list(root.glob('.*.tmp'))
        print('PASS unavailable stdout preserves the original output-sink behavior and completed ledger/cache effects',flush=True)
        # A real short write must preserve the complete old age ledger and clean staging.
        root=base/'short-write'; args,env=setup(root,{"images":[],"containers":[]})
        before=(root/'state.json').read_bytes()
        def short_write():
            signal.signal(signal.SIGXFSZ, signal.SIG_IGN);resource.setrlimit(resource.RLIMIT_FSIZE,(32,32))
        result=subprocess.run([str(NATIVE),*args],env=env,capture_output=True,preexec_fn=short_write,timeout=20)
        assert result.returncode==1 and (root/'state.json').read_bytes()==before,result.stderr
        assert not list(root.glob('.*.tmp'))
        # Interrupt while the real child command is pending; retry the same saved ledger.
        root=base/'interrupted'; marker=root/'blocked';args,env=setup(root,{"env":{"GC_BLOCK_DELETE":str(marker)}})
        before=(root/'state.json').read_bytes()
        proc=subprocess.Popen([str(NATIVE),*args],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
        try:
            deadline=time.monotonic()+5
            while not marker.exists() and time.monotonic()<deadline:time.sleep(.02)
            assert marker.exists()
            os.killpg(proc.pid,signal.SIGTERM);proc.communicate(timeout=5)
            assert (root/'state.json').read_bytes()==before
        finally:
            if proc.poll() is None:os.killpg(proc.pid,signal.SIGKILL);proc.wait()
        env.pop('GC_BLOCK_DELETE');result=subprocess.run([str(NATIVE),*args],env=env,capture_output=True,timeout=20)
        assert result.returncode==0,result.stderr
        assert 'sha256:candidate\t' not in (root/'docker-state/images.tsv').read_text()
        # A deleted image with a lost acknowledgement is discovered absent on restart.
        root=base/'lost-ack';args,env=setup(root,{"env":{"GC_LOST_ACK":"1"}})
        result=subprocess.run([str(NATIVE),*args],env=env,capture_output=True,timeout=20)
        assert result.returncode==1 and 'sha256:candidate\t' not in (root/'docker-state/images.tsv').read_text()
        env.pop('GC_LOST_ACK');result=subprocess.run([str(NATIVE),*args],env=env,capture_output=True,timeout=20)
        assert result.returncode==0,result.stderr
        assert 'sha256:candidate' not in json.loads((root/'state.json').read_text())['images']
        assert (root/'docker-state/commands.log').read_text().count('LOST_ACK sha256:candidate')==1
        # More than ten newer bundles must not evict a still-owned component source.
        live = 'ticket-20260929-v00'
        history = [('current', 300), *[(f'ticket-20260929-v{i:02}', i) for i in range(15)]]
        def inspected(original='sha256:used', labels=None, mounts=None, pid=0, running=False):
            return {'Id':'sha256:used', 'Image':'sha256:used',
                    'Config':{'Image':original,'Labels':labels},
                    'State':{'Pid':pid,'Running':running},'Mounts':mounts or []}
        protected_cases = [
            inspected(original=f'example.invalid/component:{live}'),
            inspected(labels={'id.lv.jolkins.compose-rollback.origin':live}),
            inspected(mounts=[{'Type':'bind','Source':f'{{ROOT}}/releases/{live}/sentinel','Destination':'/app/config'}]),
        ]
        for index, container in enumerate(protected_cases):
            case={'releases':history,'inspect':[container], 'images':[
                ('current','example.invalid/train-bot','current'), ('rollback','example.invalid/train-bot','rollback'),
                ('used','other/image','latest'), ('candidate','external/image','latest'),
                ('fresh','external/new','latest'), ('live-peer','example.invalid/peer',live)],
                'state':{'sha256:candidate':{'first_seen_unused_at':1},'sha256:live-peer':{'first_seen_unused_at':1}}}
            left=base/f'unsafe-retention-{index}'; right=base/f'protected-retention-{index}'
            old_result,_=run(['python3',str(old)],left,case)
            new_result,_=run([str(NATIVE)],right,case)
            assert old_result.returncode==0 and not (left/'releases'/live).exists(),old_result.stderr
            assert new_result.returncode==0 and (right/'releases'/live/'sentinel').read_text()==live,new_result.stderr
            assert 'sha256:live-peer\t' not in (left/'docker-state/images.tsv').read_text()
            assert 'sha256:live-peer\t' in (right/'docker-state/images.tsv').read_text()
            # The repair still removes the adjacent genuinely unowned old bundle.
            assert not (right/'releases'/'ticket-20260929-v01').exists()
            assert (right/'state.json').stat().st_mode & 0o777 == 0o640
            retry_args=['--current-link',str(right/'current'),'--releases-root',str(right/'releases'),
                        '--state-file',str(right/'state.json'),'--now','700000']
            if index == 2:
                retry_args=['--current-link','current','--releases-root','releases',
                            '--state-file','state.json','--now','700000']
            retry_env=dict(os.environ,PATH=str(right/'bin')+os.pathsep+os.environ['PATH'],FAKE_DOCKER_ROOT=str(right/'docker-state'))
            retry=subprocess.run([str(NATIVE),*retry_args],cwd=right,env=retry_env,capture_output=True,timeout=20)
            assert retry.returncode==0 and (right/'releases'/live).exists(),retry.stderr
        invalid = [
            'not-json', [], {}, [inspected(), inspected()],
            [dict(inspected(),Id='unlisted')],
            [dict(inspected(),Mounts=None)],
            [dict(inspected(),Image=None)],
            [dict(inspected(),State={'Pid':0})],
            [dict(inspected(),State={'Pid':-1,'Running':False})],
            [dict(inspected(),Config={'Image':'sha256:used'})],
            [inspected(labels=[])],
            [inspected(labels={'id.lv.jolkins.compose-rollback.origin':'../outside'})],
            [inspected(original='example.invalid/component:../outside')],
            [inspected(original='example.invalid/component')],
            [inspected(mounts=[{'Type':'bind','Source':'{ROOT}/current/sentinel','Destination':'/app/config'}])],
            [inspected(mounts=[{'Type':'bind','Source':'{ROOT}/ignored/../current/sentinel','Destination':'/app/config'}])],
            [inspected(mounts=[{'Type':'bind','Source':'{ROOT}/releases/missing/sentinel','Destination':'/app/config'}])],
            [inspected(mounts=[{'Type':'bind','Source':'{ROOT}/current/sentinel','Destination':'/app/config'}],pid=2147483647,running=True)],
        ]
        for index,payload in enumerate(invalid):
            root=base/f'inspection-failure-{index}';args,env=setup(root,{'inspect':payload,'releases':history})
            args[1]='current';args[3]='releases';args[5]='state.json'
            before=snapshot(root);metadata=(root/'state.json').stat()
            result=subprocess.run([str(NATIVE),*args],cwd=root,env=env,capture_output=True,timeout=20)
            assert result.returncode==1 and result.stderr,(index,result.stdout,result.stderr)
            assert snapshot(root)==before,(index,result.stderr)
            after=(root/'state.json').stat()
            assert (after.st_mode,after.st_uid,after.st_gid)==(metadata.st_mode,metadata.st_uid,metadata.st_gid)
        for name,case in [
            ('inspect-command',{'env':{'GC_FAIL_INSPECT':'1'}}),
            ('duplicate-inventory',{'containers':['sha256:used','sha256:used']}),
            ('missing-current-alias',{'missing_current':True,'inspect':[inspected(mounts=[{'Type':'bind','Source':'{ROOT}/current/sentinel','Destination':'/app/config'}])]}),
        ]:
            root=base/name;args,env=setup(root,case);before=snapshot(root)
            args[1]='current';args[3]='releases';args[5]='state.json'
            result=subprocess.run([str(NATIVE),*args],cwd=root,env=env,capture_output=True,timeout=20)
            assert result.returncode==1 and snapshot(root)==before,result.stderr
    print(f'PASS: {len(cases)} old/new process comparisons; short-write preservation; interruption/retry; lost acknowledgement; 3 old-release regressions; {len(invalid)+3} inspection failures with zero effects')

if __name__=='__main__':main()
