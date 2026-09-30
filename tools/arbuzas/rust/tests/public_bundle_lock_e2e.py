#!/usr/bin/env python3
"""Actual publisher processes and Train HTTP owner over disposable owned files."""
import argparse
import fcntl
import http.client
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import tempfile
import time

TRAIN={'serviceDate':'2026-09-30','sourceVersion':'owned-source','stations':[{'id':'riga','name':'Fixture Rīga','normalizedKey':'riga'}],'trains':[],'stops':[]}
SAT={'generatedAt':'2026-09-30T05:00:00Z','stops':[{'id':'1','liveId':'private','name':'Fixture Rīga','latitude':56.95,'longitude':24.12}],'routes':[]}

def argv(binary,workload,root):
 return [str(binary),str(root)]+(['2026-09-30T05:00:00Z'] if workload=='train' else [])

def body(workload):return json.dumps(TRAIN if workload=='train' else SAT).encode()

def publish(binary,workload,root):
 result=subprocess.run(argv(binary,workload,root),input=body(workload),capture_output=True,timeout=8)
 assert result.returncode==0,result.stderr
 active=json.loads((root/'active.json').read_text());parent=root/'bundles' if workload=='satiksme' else root
 assert (parent/active['version']/'manifest.json').is_file()
 return active['version']

def snapshot(root):
 return {str(p.relative_to(root)):p.read_bytes() for p in root.rglob('*') if p.is_file() and p.name!='.bundle-publication.lock'}

def wait_open(child,lock):
 deadline=time.monotonic()+5
 while child.poll() is None:
  if Path('/proc/self/fd').is_dir():
   try:opened=[os.readlink(p) for p in Path(f'/proc/{child.pid}/fd').iterdir()]
   except FileNotFoundError:opened=[]
   if str(lock.resolve()) in opened:return
  else:
   try:result=subprocess.run(['lsof','-p',str(child.pid),'-Fn'],capture_output=True,text=True,timeout=1)
   except subprocess.TimeoutExpired:result=None
   if result and any(line in ('n'+str(lock),'n'+str(lock.resolve())) for line in result.stdout.splitlines()):return
  assert time.monotonic()<deadline,'publisher never opened real OS lock';time.sleep(.02)
 raise AssertionError('publisher did not remain alive at held lock')

def http_assets(pre,fixed,root,directory):
 key=directory/'key.pem';subprocess.run(['openssl','genrsa','-out',str(key),'2048'],check=True,capture_output=True);key.chmod(0o600)
 secret=directory/'secret';secret.write_text('disposable-cookie-secret-longer-than32');secret.chmod(0o600)
 for binary,expected in ((pre,200),(fixed,404)):
  with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
  env=os.environ|{'BOT_TOKEN':'123:disposable','TRAIN_RUNTIME_SPACETIME_DATABASE':'owned-fixture','TRAIN_RUNTIME_SPACETIME_HOST':'http://127.0.0.1:1','TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE':str(key),'TRAIN_WEB_SPACETIME_HOST':'http://127.0.0.1:1','TRAIN_WEB_SPACETIME_DATABASE':'owned-fixture','TRAIN_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE':str(key),'TRAIN_WEB_SESSION_SECRET_FILE':str(secret),'TRAIN_WEB_PUBLIC_BASE_URL':f'http://127.0.0.1:{port}','TRAIN_WEB_BIND_ADDR':'127.0.0.1','TRAIN_WEB_PORT':str(port),'TRAIN_WEB_ENABLED':'true','TRAIN_WEB_BUNDLE_DIR':str(root),'TRAIN_WEB_PUBLIC_EDGE_CACHE_ENABLED':'false','HTTP_PROXY':'http://127.0.0.1:1','HTTPS_PROXY':'http://127.0.0.1:1','NO_PROXY':'127.0.0.1,localhost'}
  env.update({'TRAIN_RUNTIME_CACHE_PATH':str(directory/f'cache-{expected}.db'),'SINGLE_INSTANCE_LOCK_PATH':str(directory/f'owner-{expected}.lock'),'SCHEDULE_DIR':str(directory/'schedules'),'SCRAPER_VIVI_GTFS_URL':''})
  with (directory/('asset-'+str(expected)+'.log')).open('wb') as log:
   child=subprocess.Popen([str(binary),str(directory/f'cache-{expected}.db'),'serve'],env=env,stdout=log,stderr=log)
  try:
   deadline=time.monotonic()+8
   while True:
    assert child.poll() is None,(directory/('asset-'+str(expected)+'.log')).read_text()
    try:
     conn=http.client.HTTPConnection('127.0.0.1',port,timeout=1);conn.request('GET','/assets/bundles/active.json');response=conn.getresponse();data=response.read();conn.close()
     assert response.status==200 and json.loads(data)['version'];break
    except ConnectionError:
     assert time.monotonic()<deadline;time.sleep(.03)
   for method in ('GET','HEAD'):
    for path in ('.bundle-publication.lock','%2ebundle-publication.lock','%2Ebundle-publication%2elock','.bundle-publication%2Elock'):
     conn=http.client.HTTPConnection('127.0.0.1',port,timeout=2);conn.request(method,'/assets/bundles/'+path);response=conn.getresponse();data=response.read();conn.close()
     assert response.status==expected,(method,path,response.status)
     if method=='HEAD':assert not data
   print(f'PASS actual Train HTTP8 lock-name GET/HEAD/encoded requests: {expected}; active pointer remains200',flush=True)
  finally:
   if child.poll() is None:child.send_signal(signal.SIGINT);child.wait(timeout=5)

if __name__=='__main__':
 parser=argparse.ArgumentParser();parser.add_argument('--train',type=Path,required=True);parser.add_argument('--satiksme',type=Path,required=True);parser.add_argument('--cleanup',type=Path,required=True);parser.add_argument('--train-http-pre',type=Path,required=True);parser.add_argument('--train-http-fixed',type=Path,required=True);args=parser.parse_args()
 with tempfile.TemporaryDirectory(prefix='public-bundle-actual-lock-') as raw:
  directory=Path(raw).resolve()
  for workload,binary in (('train',args.train),('satiksme',args.satiksme)):
   root=directory/workload;version=publish(binary,workload,root);lock=root/'.bundle-publication.lock'
   assert lock.is_file() and not lock.is_symlink() and lock.stat().st_mode&0o777==0o644
   before=snapshot(root)
   # Lost stdout receipt is after the real publication; unchanged-input retry
   # retains complete identity and no external side effect is involved.
   read,write=os.pipe();os.close(read)
   child=subprocess.Popen(argv(binary,workload,root),stdin=subprocess.PIPE,stdout=write,stderr=subprocess.PIPE);os.close(write)
   _,error=child.communicate(body(workload),timeout=8);assert child.returncode!=0 and (b'Broken pipe' in error or b'broken pipe' in error),error
   assert publish(binary,workload,root)==version and snapshot(root)==before
   print('PASS actual lost publisher stdout acknowledgement and same-input restart:',workload,flush=True)
   with lock.open('rb') as guard:
    fcntl.flock(guard,fcntl.LOCK_EX)
    child=subprocess.Popen(argv(binary,workload,root),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    child.stdin.write(body(workload));child.stdin.close();child.stdin=None
    if workload=='train':
     wait_open(child,lock);child.terminate();child.communicate(timeout=3);assert child.returncode==-signal.SIGTERM
    else:
     _,error=child.communicate(timeout=3);assert child.returncode!=0 and b'would block' in error.lower(),error
    assert snapshot(root)==before
    cleaner=subprocess.Popen([str(args.cleanup),'bundle-cleanup',workload,str(root)],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    wait_open(cleaner,lock);cleaner.terminate();cleaner.communicate(timeout=3);assert cleaner.returncode==-signal.SIGTERM
    assert snapshot(root)==before
   assert publish(binary,workload,root)==version
   print('PASS OS guard/restart and bounded actual publisher/cleanup interruption:',workload,flush=True)
  http_assets(args.train_http_pre,args.train_http_fixed,directory/'train',directory)
 print('PASS all owned publisher/HTTP processes, files, keys and sockets removed',flush=True)
