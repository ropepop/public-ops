#!/usr/bin/env python3
"""Actual Satiksme runtime cancellation over the existing disposable TS database."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys
import time
ROOT=Path(__file__).resolve().parents[4]

def run_cancel_fixture(d,env,launch,request,ready,catalog,sql):
 root=d/'bundles';root.mkdir();lock=root/'.bundle-publication.lock';lock.write_bytes(b'');lock.chmod(0o644)
 with lock.open('rb') as guard:
  fcntl.flock(guard,fcntl.LOCK_EX)
  child=launch([str(BINARY)],'held-lock',env)
  if BLOCKING:
   deadline=time.monotonic()+25
   while True:
    assert child.poll() is None, (d/'held-lock.log').read_text()
    opened=subprocess.run(['lsof','-p',str(child.pid),'-Fn'],capture_output=True,text=True)
    if any(line in ('n'+str(lock),'n'+str(lock.resolve())) for line in opened.stdout.splitlines()):break
    assert time.monotonic()<deadline,'actual runtime never opened publication lock'
    time.sleep(.1)
  if BLOCKING:
   started=time.monotonic();child.terminate()
   try:child.wait(timeout=3)
   except subprocess.TimeoutExpired:pass
   else:raise AssertionError('expected blocking-lock cancellation regression was not reproduced')
   assert not (root/'active.json').exists()
   fcntl.flock(guard,fcntl.LOCK_UN)
   child.wait(timeout=10)
   assert (root/'active.json').is_file(),'original blocked publication did not continue after cancellation'
   print(json.dumps({'original_candidate_failure':'blocking lock ignores runtime cancellation, then publishes after SIGTERM','seconds_still_blocked':round(time.monotonic()-started,3),'exit':child.returncode}),flush=True)
  else:
   ready(child,int(env['SATIKSME_WEB_PORT']),'/api/v1/livez','held-lock')
   assert 'initial bundle publish failed' in (d/'held-lock.log').read_text()
   assert not (root/'active.json').exists() and not (root/'bundles').exists()
   assert 'Fixture Rīga' not in sql('satiksmebot_stop_catalog')
   started=time.monotonic();child.terminate();assert child.wait(timeout=3)==0
   assert not (root/'active.json').exists()
   print(json.dumps({'passed':'held publisher lock skips filesystem/database effects and actual runtime SIGTERM completes normally','seconds':round(time.monotonic()-started,3)}),flush=True)
   child=launch([str(BINARY)],'existing-retry',env)
   ready(child,int(env['SATIKSME_WEB_PORT']),'/api/v1/livez','existing-retry')
   assert not (root/'active.json').exists()
   released=time.monotonic();fcntl.flock(guard,fcntl.LOCK_UN)
   while not (root/'active.json').exists():
    assert child.poll() is None and time.monotonic()-released<22
    time.sleep(.05)
   deadline=time.monotonic()+3
   while 'Fixture Rīga' not in sql('satiksmebot_stop_catalog'):
    assert time.monotonic()<deadline;time.sleep(.05)
   print(json.dumps({'passed':'existing running jobs::catalog retry published complete filesystem and TS catalog after guard release','seconds':round(time.monotonic()-released,3)}),flush=True)
   child.terminate();assert child.wait(timeout=3)==0
 if not BLOCKING:
  child=launch([str(BINARY)],'restart-after-lock',env)
  ready(child,int(env['SATIKSME_WEB_PORT']),'/api/v1/livez','restart-after-lock')
  active=json.loads((root/'active.json').read_text());version=root/'bundles'/active['version']
  assert all((version/name).is_file() for name in ('manifest.json','stops.json','routes.json'))
  status,payload=request(int(env['SATIKSME_WEB_PORT']),'/api/v1/public/catalog')
  assert status==200 and 'Fixture Rīga' in json.dumps(payload,ensure_ascii=False)
  child.terminate();assert child.wait(timeout=3)==0
  print('PASS actual runtime restart after guard release: complete served bundle and populated TS catalog',flush=True)

if __name__=='__main__':
 parser=argparse.ArgumentParser();parser.add_argument('binary',type=Path);parser.add_argument('--blocking',action='store_true');args=parser.parse_args()
 BINARY=args.binary.resolve();BLOCKING=args.blocking
 fixture=ROOT/'workloads/satiksme-bot/rust/tests/runtime_database.py';sys.path.insert(0,str(fixture.parent));source=fixture.read_text()
 source='\n'.join(line for line in source.split('\n') if not ('command([' in line and ("'go'" in line or "'cargo'" in line or ("'spacetime'" in line and "'build'" in line))) and 'legacy = materialize_legacy' not in line)
 start=source.index("            owner = launch([str(go)], 'go', env)");end=source.index('        finally:',start)
 source=source[:start]+'            run_cancel_fixture(d,env,launch,request,ready,catalog,sql)\n'+source[end:]
 exec(compile(source,str(fixture),'exec'),globals()|{'__name__':'__main__','__file__':str(fixture)})
