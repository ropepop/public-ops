#!/usr/bin/env python3
"""Actual old/new command, retry, detach and interruption contracts, synthetic CLI only."""
import hashlib
import json
import os
from pathlib import Path
import signal
import statistics
import subprocess
import sys
import tempfile
import time

PACKAGE=Path(__file__).resolve().parents[1]
REPO=PACKAGE.parents[2]
BASELINE_BLOB='3beff75066537afc37fa4ab6043560e265481900'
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
        root=Path(temp);old=root/'baseline.sh';old.write_bytes(subprocess.check_output(['git','cat-file','blob',BASELINE_BLOB],cwd=REPO));old.chmod(0o755)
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
        cases=[([],{}),(['--help'],{}),(['run-start','--help'],{}),(BASE+['--strict'],{}),(COMPLETE+['--strict'],{}),
            (BASE+['--wait','--spacetime-root',str(root/'auth fixture'),'--database','db-1','--server','https://fixture.invalid'],{}),
            (BASE+['--wait','--status','running','--event-id','custom:identity'],{}),
            (BASE+['--wait'],{'REPORTER_FIXTURE_MODE':'retry'}),(BASE+['--wait'],{'REPORTER_FIXTURE_MODE':'lost_ack'}),
            (COMPLETE+['--wait'],{'REPORTER_FIXTURE_MODE':'fail'}),(COMPLETE+['--strict'],{'REPORTER_FIXTURE_MODE':'retry'}),
            (BASE+['--wait','--spacetime',str(root/'missing')],{}),(BASE+['--strict','--spacetime',str(root/'missing')],{}),(BASE+['--wait','--spacetime',str(denied)],{}),(BASE+['--strict','--spacetime',str(denied)],{})]
        for flag in ['--run-id','--source','--action','--status','--release-id','--profile','--target','--total-duration-ms','--event-id','--database','--server','--spacetime','--spacetime-root','--phase-bundle','--unknown']:
            cases.append((BASE+[flag],{}))
        for flag in ['--run-id','--source','--action','--release-id','--profile','--target','--database','--event-id']:
            for value in ['', 'bad value','😀','-unsafe','ok;echo','a"b','a\nb','a'*181]:cases.append((BASE+['--strict',flag,value],{}))
        for value in ['0','00001','604800000','604800001','9999999999','-1','1.0','NaN','', '0000000000']:
            cases.append((COMPLETE+['--strict','--total-duration-ms',value],{}))
        for value in ['-', '', 'a=ok=0=0','a=ok=0=0=','a=ok=0=0==','a=ok=0=0===','a=ok=0=0=x=','a=ok=0=0\ntrailing','a=ok=0=0\n','a=bad=0=0','a=ok=0','a=ok=-1=0','a=ok=0=0@','@a=ok=0=0','a=ok=0=0@@b=ok=0=0','@'.join(['a=ok=0=0']*64),'@'.join(['a=ok=0=0']*65)]:
            cases.append((COMPLETE+['--strict','--phase-bundle',value],{}))
        for key in ['OPERATIONAL_LOGGING_RETRY_ATTEMPTS','OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS']:
            for value in ['0','1','10','11','30','31','-1','wat','01','08','']:
                cases.append((BASE+['--strict'],{key:value}))
        for args,settings in cases:
            a=execute(old,args,settings);b=execute(native,args,settings)
            assert (a[0],a[1],a[3])==(b[0],b[1],b[3]),{'args':args,'settings':settings,'old':a,'new':b}
            # Shell's own octal syntax diagnostic contains source path/line.
            if settings.get('OPERATIONAL_LOGGING_RETRY_ATTEMPTS')!='08' and settings.get('OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS')!='08':
                assert a[2]==b[2],{'args':args,'settings':settings,'stderrOld':a[2],'stderrNew':b[2]}
        for binary in (old,native):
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
        fake_bin=root/'build-failure';fake_bin.mkdir();cargo=fake_bin/'cargo';cargo.write_text('#!/bin/sh\nexit 7\n');cargo.chmod(0o755)
        for strict in (False,True):
            p=subprocess.run([str(launcher),*BASE,*(['--strict'] if strict else [])],env={**env,'PATH':str(fake_bin)+os.pathsep+env['PATH']},capture_output=True,timeout=5)
            assert p.returncode==int(strict) and b'native build unavailable' in p.stderr
        # Spawn + validation + actual CLI invocation on the same idle host.
        samples=[]
        for binary in (old,native,launcher,old):
            times=[];cpu=[];rss=[]
            for _ in range(31):
                start=time.monotonic_ns();p=subprocess.Popen([str(binary),*COMPLETE,'--strict','--spacetime','/usr/bin/true'],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE)
                _,status,usage=os.wait4(p.pid,0);p.returncode=os.waitstatus_to_exitcode(status);assert p.returncode==0,p.stderr.read();p.stderr.close()
                times.append((time.monotonic_ns()-start)/1e6);cpu.append(1000*(usage.ru_utime+usage.ru_stime));rss.append(usage.ru_maxrss/(1024 if sys.platform=='darwin' else 1))
            ordered=sorted(times[1:]);samples.append({'binary':binary.name,'coldMs':round(times[0],3),'warm30MedianMs':round(statistics.median(times[1:]),3),'warmP95Ms':round(ordered[28],3),'warmP99Ms':round(ordered[-1],3),'success':31,'cpuTotalMs':round(sum(cpu),3),'rssMedianKiB':round(statistics.median(rss),3)})
        print(json.dumps({'commandComparisons':len(cases),'signals':'both detach/SIGHUP and interrupted foreground pass','retry':'same arguments and ID after lost receipt, bounded3, strict1, failure isolated','measurements':samples,'nativeSha256':hashlib.sha256(native.read_bytes()).hexdigest(),'baselineGitBlob':BASELINE_BLOB}))
        print('PASS: all synthetic CLI processes finished or terminated; owned temporary files removed')

if __name__=='__main__':main()
