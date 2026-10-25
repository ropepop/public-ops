#!/usr/bin/env python3
"""Current command, retry, detach and interruption contracts, synthetic CLI only."""
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

PACKAGE=Path(__file__).resolve().parents[1]
REPO=PACKAGE.parents[2]
BASE=['run-start','--run-id','fixture-run','--source','ops','--action','deploy']
COMPLETE=['run-complete','--run-id','fixture-run','--source','pixel','--action','redeploy_component','--status','ok','--phase-bundle','build=ok=12=15@verify=skipped=0=15','--total-duration-ms','15']

FAKE='''#!/usr/bin/env python3
import json,os,signal,sys,time
from pathlib import Path
capture=Path(os.environ['REPORTER_FIXTURE_CAPTURE'])
with capture.open('a') as out:out.write(json.dumps(sys.argv[1:])+'\\n')
capture.with_suffix('.pid').write_text(str(os.getpid()))
time.sleep(float(os.environ.get('REPORTER_FIXTURE_DELAY','0')))
count=len(capture.read_text().splitlines())
mode=os.environ.get('REPORTER_FIXTURE_MODE','ok')
if mode=='lost_ack':
 effect=capture.with_suffix('.effect')
 if not effect.exists():effect.write_text(json.dumps(sys.argv[1:]));sys.exit(7)
 assert effect.read_text()==json.dumps(sys.argv[1:]),'retry mutated event'
if mode=='fail' or (mode=='retry' and count<3):sys.exit(7)
capture.with_suffix('.done').write_text('done')
print('synthetic CLI output')
'''

def wait(predicate):
    until=time.monotonic()+5
    while time.monotonic()<until:
        if predicate():return
        time.sleep(.01)
    raise AssertionError('fixture deadline')

def main():
    native=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else PACKAGE/'target/release/operational-deployment-report'
    assert native.is_file(),'build release reporter first'
    with tempfile.TemporaryDirectory(prefix='operational-reporter-compat-') as temp:
        root=Path(temp)
        fake=root/'spacetime';fake.write_text(FAKE);fake.chmod(0o755)
        denied=root/'not-executable';denied.write_text(FAKE);denied.chmod(0o644)
        launcher=PACKAGE.parent/'scripts/report-deployment.sh'
        env={k:v for k,v in os.environ.items() if not k.startswith('OPERATIONAL_LOGGING_')}
        env.update(OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS='0',OPERATIONAL_LOGGING_RETRY_ATTEMPTS='3')
        checks=0
        def execute(binary,args,settings=None):
            nonlocal checks
            capture=root/f'capture-{checks}';checks+=1
            configured={**env,'REPORTER_FIXTURE_CAPTURE':str(capture),'OPERATIONAL_LOGGING_SPACETIME_BIN':str(fake),**(settings or {})}
            process=subprocess.run([str(binary),*args],env=configured,capture_output=True,timeout=8)
            calls=[json.loads(row) for row in capture.read_text().splitlines()] if capture.exists() else []
            return process.returncode,process.stdout,process.stderr,calls
        # These expectations are public CLI contracts, independent of retired code.
        for args in (['run-start','--help'], ['run-complete','--help']):
            code,out,err,calls=execute(native,args)
            assert code==0 and b'run-start' in out and not err and not calls
        invalid=[[], ['--help'], BASE+['--unknown'], COMPLETE+['--total-duration-ms','604800001'],
            COMPLETE+['--phase-bundle','a=bad=0=0'], COMPLETE+['--phase-bundle','@'.join(['a=ok=0=0']*65)]]
        for flag in ['--run-id','--source','--action','--status','--release-id','--profile','--target','--total-duration-ms','--event-id','--database','--server','--spacetime','--spacetime-root','--phase-bundle']:
            invalid.append(BASE+[flag])
        for flag in ['--run-id','--source','--action','--release-id','--profile','--target','--database','--event-id']:
            for value in ['', 'bad value','😀','-unsafe','ok;echo','a"b','a\nb','a'*181]:
                if flag=='--event-id' and not value:continue
                invalid.append(BASE+['--strict',flag,value])
        for value in ['-1','1.0','NaN','']:
            invalid.append(COMPLETE+['--strict','--total-duration-ms',value])
        for value in ['','a=bad=0=0','a=ok=0','a=ok=-1=0','a=ok=0=0@','@a=ok=0=0','a=ok=0=0@@b=ok=0=0']:
            invalid.append(COMPLETE+['--strict','--phase-bundle',value])
        for args in invalid:
            code,out,err,calls=execute(native,args)
            assert code==2 and not out and err and not calls,(args,code,out,err,calls)
        for key,values in [('OPERATIONAL_LOGGING_RETRY_ATTEMPTS',['0','11','-1','wat','08']),('OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS',['31','-1','wat','08'])]:
            for value in values:
                code,out,err,calls=execute(native,BASE+['--strict'],{key:value})
                assert code==2 and not out and err and not calls,(key,value,code,calls)
        expected=['call','--no-config','-y','--server','https://maincloud.spacetimedb.com','operational-logging-prod',
            'operationallog_append_deployment_run','"fixture-run:run:started:0"','"fixture-run"','"ops"','"deploy"','"started"','"running"','"none"','"none"','"none"','0']
        auth_root=root/'auth fixture'
        code,out,err,calls=execute(native,BASE+['--wait','--status','running','--event-id','custom:identity',
            '--spacetime-root',str(auth_root),'--database','db-1','--server','https://fixture.invalid'])
        routed=['--root-dir',str(auth_root),'call','--no-config','-y','--server','https://fixture.invalid','db-1',
            'operationallog_append_deployment_run','"custom:identity"','"fixture-run"','"ops"','"deploy"','"started"','"running"','"none"','"none"','"none"','0']
        assert code==0 and calls==[routed] and out==b'synthetic CLI output\n' and not err,(code,calls,out,err)
        for mode,strict,attempts,status in [('ok',False,1,0),('retry',False,3,0),('lost_ack',False,2,0),('fail',False,3,0),('retry',True,1,1),('fail',True,1,1)]:
            code,out,err,calls=execute(native,BASE+(['--strict'] if strict else ['--wait']),{'REPORTER_FIXTURE_MODE':mode})
            assert code==status and len(calls)==attempts and all(call==expected for call in calls),(mode,strict,code,calls)
            assert out==(b'synthetic CLI output\n' if mode in ('ok','lost_ack') or mode=='retry' and not strict else b''),(mode,out)
        code,out,err,calls=execute(native,COMPLETE+['--strict'])
        assert code==0 and len(calls)==1 and calls[0][6]=='operationallog_append_deployment_completed_run',calls
        assert calls[0][-2:]==['15','"build=ok=12=15@verify=skipped=0=15"'],calls
        for program in (root/'missing',denied):
            for strict in (False,True):
                code,out,err,calls=execute(native,BASE+['--spacetime',str(program)]+(['--strict'] if strict else ['--wait']))
                assert code==int(strict) and not calls and not out and err,(program,strict,code,calls)
        for binary in (native,):
            capture=root/f'detach-{binary.name}';settings={**env,'REPORTER_FIXTURE_CAPTURE':str(capture),'REPORTER_FIXTURE_DELAY':'.7','OPERATIONAL_LOGGING_SPACETIME_BIN':str(fake)}
            started=time.monotonic();p=subprocess.Popen([str(binary),*BASE],env=settings,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
            out,err=p.communicate(timeout=2);elapsed=time.monotonic()-started
            assert p.returncode==0 and not out and not err and elapsed<.5,(p.returncode,elapsed,out,err)
            wait(capture.with_suffix('.pid').exists);pid=int(capture.with_suffix('.pid').read_text());os.kill(pid,signal.SIGHUP)
            wait(capture.with_suffix('.done').exists);assert len(capture.read_text().splitlines())==1
            capture=root/f'interrupt-{binary.name}';settings.update(REPORTER_FIXTURE_CAPTURE=str(capture),REPORTER_FIXTURE_DELAY='3')
            p=subprocess.Popen([str(binary),*BASE,'--wait'],env=settings,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
            wait(capture.with_suffix('.pid').exists);os.killpg(p.pid,signal.SIGTERM);assert p.wait(3) in (-15,143)
            time.sleep(.1);assert len(capture.read_text().splitlines())==1 and not capture.with_suffix('.done').exists()
        # A compiler failure also remains isolated from the deployment.
        fake_bin=root/'build-failure';fake_bin.mkdir();go=fake_bin/'go';go.write_text('#!/bin/sh\nexit 7\n');go.chmod(0o755)
        for strict in (False,True):
            p=subprocess.run([str(launcher),*BASE,*(['--strict'] if strict else [])],env={**env,'PATH':str(fake_bin)+os.pathsep+env['PATH']},capture_output=True,timeout=5)
            assert p.returncode==int(strict) and b'native build unavailable' in p.stderr
        print(json.dumps({'commandContracts':checks,'signals':'detach/SIGHUP and interrupted foreground pass','retry':'same arguments and ID after lost receipt, bounded3, strict1, failure isolated','nativeSha256':hashlib.sha256(native.read_bytes()).hexdigest()}))
        print('PASS: all synthetic CLI processes finished or terminated; owned temporary files removed')

if __name__=='__main__':main()
