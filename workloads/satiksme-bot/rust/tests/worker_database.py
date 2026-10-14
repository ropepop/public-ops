#!/usr/bin/env python3
"""Private worker finalization, retry and restart against the unchanged real module."""
import argparse,http.client,json,os,socket,subprocess,threading,time
from datetime import datetime,timedelta,timezone
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
from effects_compat import ROOT,build as effects_build,command,env,invoke as effect_call
from effects_database import fixture,stop
from worker_compat import build,invoke

def main():
 parser=argparse.ArgumentParser();parser.add_argument('--prepared',type=Path);prepared=parser.parse_args().prepared
 if prepared is None:command([str(ROOT/'scripts/build.sh'),'native',str(ROOT/'bin'),'satiksme-analyzer'])
 old,native=build(prepared/'worker-go-baseline' if prepared else None,prepared/'worker-go-current' if prepared else None)
 _,effects=effects_build(prepared/'effects-go-baseline' if prepared else None,prepared/'effects-go-current' if prepared else None);checks=0;model_calls=[];plan=[]
 class Model(BaseHTTPRequestHandler):
  def log_message(self,*_):pass
  def do_POST(self):
   payload=json.loads(self.rfile.read(int(self.headers['Content-Length'])));model_calls.append(payload)
   reply=plan.pop(0) if plan else {'reports':[],'votes':[],'ignored':[]}
   if isinstance(reply,float):time.sleep(reply);reply={'reports':[],'votes':[],'ignored':[]}
   raw=json.dumps({'model':'synthetic','choices':[{'message':{'content':json.dumps(reply)},'finish_reason':'stop'}]}).encode()
   self.send_response(200);self.send_header('Content-Length',str(len(raw)));self.end_headers()
   try:self.wfile.write(raw)
   except (BrokenPipeError,ConnectionResetError):pass
 model=ThreadingHTTPServer(('127.0.0.1',0),Model);model.daemon_threads=True;thread=threading.Thread(target=model.serve_forever,daemon=True);thread.start()
 try:
  with fixture() as state:
   environment=env(state['host'],state['database'],state['key'],state['issuer'])|{'SATIKSME_CHAT_ANALYZER_MODEL_PROVIDER':'openai','SATIKSME_CHAT_ANALYZER_MODEL_BASE_URL':f'http://127.0.0.1:{model.server_port}/v1','SATIKSME_CHAT_ANALYZER_MODEL_NAME':'synthetic','SATIKSME_CHAT_ANALYZER_GOOGLE_MODEL_AUTO':'false','SATIKSME_CHAT_ANALYZER_MODEL_CALL_DELAY':'0','SATIKSME_CHAT_ANALYZER_MAX_MESSAGE_AGE':'30m','SATIKSME_CHAT_ANALYZER_RETRY_BASE_DELAY':'1s','SATIKSME_CHAT_ANALYZER_RETRY_MAX_DELAY':'10s','SATIKSME_LIVE_VEHICLES_SOURCE_URL':'http://127.0.0.1:1/unavailable'}
   def effect(query,override=None):
    nonlocal checks
    result=effect_call(effects,query,override or environment);assert 'error' not in result,(query,result);checks+=1;return result['value']
   def worker(executable,query,override=None,error=False):
    nonlocal checks
    result=invoke(executable,query,override or environment)
    assert ('error' in result)==error,(query,result);checks+=1;return result
   at=datetime.now(timezone.utc).replace(microsecond=0)
   stamp=lambda value:value.isoformat().replace('+00:00','Z')
   now=stamp(at)
   def message(id,date=None,text='hello synthetic'):
    return {'id':f'channel:55:{id}','chatId':'channel:55','messageId':id,'senderId':77,'senderStableId':'telegram:77','text':text,'messageDate':date or now,'receivedAt':now}
   def enqueue(item):assert effect({'operation':'enqueue','item':item})
   def pending():return effect({'operation':'pending'})
   for id in (1,2):enqueue(message(id,stamp(at-timedelta(minutes=31))))
   head=message(3);enqueue(head)
   effect({'operation':'mark','outcome':{'id':head['id'],'status':'pending','analysisJson':'{"processingAttempt":3}','processedAt':now,'lastError':'synthetic model failure'}})
   enqueue(message(4));plan.append({'ignored':[{'messageId':4,'reason':'ordinary conversation'}]})
   first=worker(old,{'operation':'pending','now':now})
   assert first['processed'] and first['batch']['messageCount']==1 and first['batch']['ignoredCount']==1
   assert len(model_calls)==1 and [m['messageId'] for m in pending()]==[3]
   first_calls=len(model_calls)
   second=worker(native,{'operation':'pending','now':now})
   assert not second['processed'] and second['retryAt']==stamp(at+timedelta(seconds=4)) and len(model_calls)==first_calls
   assert pending()[0]['analysisJson']=='{"processingAttempt":3}'
   plan.append({'ignored':[{'messageId':3,'reason':'ordinary conversation'}]})
   retried=worker(native,{'operation':'pending','now':stamp(at+timedelta(seconds=4))})
   assert retried['processed'] and retried['batch']['messageCount']==1 and not pending()
   quiet=worker(old,{'operation':'pending','now':stamp(at+timedelta(seconds=4))})
   assert not quiet['processed'] and len(model_calls)==2
   # Create a real public action and leave only its durable private claim pending.
   claimed=message(5);enqueue(claimed)
   action='chat-action-worker-lost-finalization'
   effect({'operation':'submitStop','stop':'worker-recovery','user':77,'now':now,'options':{'source':'telegram_chat','idempotencyId':action}})
   effect({'operation':'mark','outcome':{'id':claimed['id'],'status':'pending','analysisJson':'{"processingAttempt":1}','appliedActionId':action,'appliedTargetKey':'sighting:stop:worker-recovery','batchId':'interrupted','processedAt':now}})
   before=len(model_calls);reconciled=worker(native,{'operation':'pending','now':now})
   assert reconciled['processed'] and reconciled['batch'] is None and not pending() and len(model_calls)==before
   # Once committed receipts survive process/database restart, Go stays quiet.
   stop(state['process']);state['start']()
   assert not worker(old,{'operation':'pending','now':now})['processed']
   assert effect({'operation':'committed','ids':[action]})==[action]
   # A real model cancellation leaves one failed terminal batch, no running row
   # and the source available for its next owner. Completion bypasses cancellation.
   cancelled=message(6);enqueue(cancelled);plan.append(.2);batches=[]
   class BatchProxy(BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_POST(self):
     raw=self.rfile.read(int(self.headers['Content-Length']));connection=http.client.HTTPConnection('127.0.0.1',state['db_port'],timeout=5)
     connection.request('POST',self.path,raw,{'Authorization':self.headers['Authorization'],'Content-Type':self.headers['Content-Type']});response=connection.getresponse();body=response.read();connection.close()
     if self.path.endswith('save_chat_analyzer_batch'):
      assert response.status==200,body;batches.append(json.loads(json.loads(raw)[0]))
     self.send_response(response.status);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
   batch_proxy=ThreadingHTTPServer(('127.0.0.1',0),BatchProxy);batch_proxy.daemon_threads=True;batch_thread=threading.Thread(target=batch_proxy.serve_forever,daemon=True);batch_thread.start()
   try:
    override=environment|{'SATIKSME_RUNTIME_SPACETIME_HOST':f'http://127.0.0.1:{batch_proxy.server_port}'}
    worker(native,{'operation':'batch','now':stamp(at+timedelta(seconds=5)),'messages':[cancelled],'cancelMs':20},override,error=True)
    assert pending()[0]['messageId']==6
    assert len(batches)==1 and batches[0]['status']=='failed' and batches[0]['errorCount']==1,batches
   finally:batch_proxy.shutdown();batch_proxy.server_close();batch_thread.join()
   # A finalization mutation commits but its acknowledgement is lost. Rust
   # retries no mutation; the next Go pass observes a terminal source and is quiet.
   mutations=[]
   class Proxy(BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_POST(self):
     raw=self.rfile.read(int(self.headers['Content-Length']));connection=http.client.HTTPConnection('127.0.0.1',state['db_port'],timeout=5)
     connection.request('POST',self.path,raw,{'Authorization':self.headers['Authorization'],'Content-Type':self.headers['Content-Type']});response=connection.getresponse();body=response.read();connection.close()
     if self.path.endswith('mark_chat_analyzer_message_processed') and 'ignored' in raw.decode():
      assert response.status==200,body;mutations.append(json.loads(raw));self.close_connection=True;return
     self.send_response(response.status);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
   proxy=ThreadingHTTPServer(('127.0.0.1',0),Proxy);proxy.daemon_threads=True;proxy_thread=threading.Thread(target=proxy.serve_forever,daemon=True);proxy_thread.start()
   try:
    override=environment|{'SATIKSME_RUNTIME_SPACETIME_HOST':f'http://127.0.0.1:{proxy.server_port}'}
    plan.append({'ignored':[{'messageId':6,'reason':'ordinary conversation'}]})
    worker(native,{'operation':'batch','now':stamp(at+timedelta(seconds=6)),'messages':[cancelled]},override,error=True)
    assert len(mutations)==1 and not pending()
    before=len(model_calls);assert not worker(old,{'operation':'pending','now':stamp(at+timedelta(seconds=7))})['processed'];assert len(model_calls)==before
   finally:proxy.shutdown();proxy.server_close();proxy_thread.join()
   # Actual model -> candidate -> claim -> report keeps the same public vehicle and its saved position.
   vehicle_message=message(70,text='kontrole 3 autobusā');enqueue(vehicle_message)
   plan.append({'reports':[{'id':'r1','action':'sighting','targetType':'vehicle','targetId':'live:bus:3:out:fixture-private','confidence':.99,'sourceMessageIds':[70]}]})
   vehicle_batch=worker(native,{'operation':'batch','now':stamp(at+timedelta(seconds=8)),'messages':[vehicle_message],
      'vehicles':[{'id':'bus:3:fixture-private','mode':'bus','routeLabel':'3','direction':'out','liveRowId':'fixture-private','latitude':56.95123,'longitude':24.12345}]},environment|{'SATIKSME_CHAT_ANALYZER_DRY_RUN':'false'})
   assert vehicle_batch['appliedCount']==1,vehicle_batch
   vehicle_event=next(row for row in effect({'operation':'events','since':now})if row['incidentId'].startswith('vehicle:'))
   connection=http.client.HTTPConnection('127.0.0.1',state['db_port'],timeout=5)
   try:
    connection.request('POST',f'/v1/database/{state["database"]}/call/satiksmebot_get_public_incident_detail',json.dumps([vehicle_event['incidentId']]),{'Content-Type':'application/json'})
    response=connection.getresponse();raw=response.read();assert response.status==200,raw
    detail=json.loads(json.loads(raw))
   finally:connection.close()
   assert detail['summary']['vehicle']['publicVehicleId']=='vehicle:pub-6b53b8cf',detail
   assert detail['summary']['sightingLocation']['latitude']==56.951 and detail['summary']['sightingLocation']['longitude']==24.123,detail
   assert not pending()
   checks+=1
   # Run the actual inactive binary through its IPC collector, health listener,
   # scheduler and canonical database, with only Telegram's encrypted RPC peer
   # substituted. Initial history establishes a checkpoint; the next poll is fresh.
   adapter=state['directory']/'satiksme-mtproto';pid_file=state['directory']/'adapter.pid';stall=state['directory']/'stall';fault=state['directory']/'fault';history_log=state['directory']/'history.jsonl';peer_log=state['directory']/'peer.jsonl'
   adapter.write_text('''#!/usr/bin/env python3
import json,os,sys,time
from pathlib import Path
assert not any(k.startswith('SATIKSME_') or k=='BOT_TOKEN' for k in os.environ),'worker credentials leaked into helper environment'
Path(FIXTURE_PID_FILE).write_text(str(os.getpid()))
for line in sys.stdin:
 q=json.loads(line);op=q['operation']
 if op=='configure':
  invalid=q['chatId']=='channel:bad:0'
  assert q['peer']==({'kind':'invalid'} if invalid else {'kind':'channel','id':55,'accessHash':999}),'collector did not prepare the exact SDK peer'
  assert q['inputError']==('invalid Telegram channel id' if invalid else ''),'collector lost the exact prepared descriptor error'
  with Path(FIXTURE_PEER_FILE).open('a') as output:output.write(json.dumps(q['peer'])+'\\n')
  reply={'configured':True}
 elif op=='start':
  if invalid:reply={'error':'SYNTHETIC-PRIVATE-REMOTE-DETAIL','code':'session_unauthorized'}
  elif Path(FIXTURE_FAULT_FILE).exists():
   reply={'error':'SYNTHETIC-PRIVATE-REMOTE-DETAIL','code':Path(FIXTURE_FAULT_FILE).read_text()};Path(FIXTURE_FAULT_FILE).unlink()
  else:reply={'peer':{'kind':'channel','id':55}}
 elif op=='history':
  with Path(FIXTURE_HISTORY_FILE).open('a') as output:output.write(json.dumps(q)+'\\n')
  if Path(FIXTURE_STALL_FILE).exists():
   if q['minId']>=102:Path(FIXTURE_STALL_FILE).unlink();sys.stdin.read();break
   reply={'messages':[{'id':102,'date':int(time.time())-31*60,'senderId':77,'text':'stale synthetic'}]}
  else:
   n=100 if q['minId']==0 else 101
   reply={'messages':[] if q['minId']>=101 else [{'id':n,'date':int(time.time()),'senderId':77,'text':'hello synthetic'}]}
 elif op=='finish':reply={'finished':True}
 else:break
 print(json.dumps(reply),flush=True)
'''.replace('FIXTURE_PID_FILE',repr(str(pid_file))).replace('FIXTURE_HISTORY_FILE',repr(str(history_log))).replace('FIXTURE_PEER_FILE',repr(str(peer_log))).replace('FIXTURE_STALL_FILE',repr(str(stall))).replace('FIXTURE_FAULT_FILE',repr(str(fault))));adapter.chmod(0o755)
   catalog=state['directory']/'catalog.json';catalog.write_text('{}')
   lock=state['directory']/'worker.lock'
   runtime_env=environment|{'PATH':str(state['directory'])+os.pathsep+environment['PATH'],'SATIKSME_CATALOG_OUTPUT_PATH':str(catalog),'SINGLE_INSTANCE_LOCK_PATH':str(lock),'TZ':'UTC','SATIKSME_CHAT_ANALYZER_CHAT_ID':'channel:55:999','SATIKSME_CHAT_ANALYZER_PROCESS_START':'00:00','SATIKSME_CHAT_ANALYZER_PROCESS_END':'23:59','SATIKSME_CHAT_ANALYZER_POLL_INTERVAL':'50ms'}
   runtime_env.pop('SATIKSME_MTPROTO_EXECUTABLE',None)
   binary=prepared/'satiksme-analyzer' if prepared else ROOT/'bin/satiksme-analyzer'
   def start_worker():return subprocess.Popen([str(binary)],env=runtime_env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
   def health():
    connection=http.client.HTTPConnection('127.0.0.1',9319,timeout=1);connection.request('GET','/health');response=connection.getresponse();value=json.loads(response.read());connection.close();return response.status,value
   plan.append({'ignored':[{'messageId':101,'reason':'ordinary conversation'}]});process=start_worker()
   try:
    deadline=time.monotonic()+10
    while time.monotonic()<deadline:
     if process.poll() is not None:raise AssertionError(process.communicate())
     try:
      status,value=health()
      if status==200 and value['LastBatchStatus']=='completed':break
     except (OSError,json.JSONDecodeError):pass
     time.sleep(.05)
    else:raise AssertionError('native worker never finalized fresh IPC collection')
    assert value['SessionState']=='authorized' and value['LastCollectSuccess']!='0001-01-01T00:00:00Z' and not pending()
    lock_inode=lock.stat().st_ino
    duplicate=subprocess.run([str(binary)],env=runtime_env,capture_output=True,timeout=3)
    assert duplicate.returncode==1 and b'disposable' not in duplicate.stderr
    # Preserve the retained adapter's bounded codes without forwarding private
    # remote error text. Each failed read gets one fresh child, no model replay.
    for code in ('timeout','canceled','session_unauthorized'):
     previous_pid=int(pid_file.read_text());before=len(model_calls);fault.write_text(code);deadline=time.monotonic()+5
     while time.monotonic()<deadline:
      status,value=health()
      if status==503 and value['LastErrorCode']==code:break
      assert 'SYNTHETIC-PRIVATE-REMOTE-DETAIL' not in json.dumps(value)
      time.sleep(.05)
     else:raise AssertionError(('adapter error code was lost',code,value))
     assert 'SYNTHETIC-PRIVATE-REMOTE-DETAIL' not in json.dumps(value)
     deadline=time.monotonic()+5
     while time.monotonic()<deadline:
      status,value=health()
      if status==200 and int(pid_file.read_text())!=previous_pid:break
      time.sleep(.05)
     else:raise AssertionError(('adapter error did not recover',code,value))
     assert not pending() and len(model_calls)==before
     checks+=1
    # Exercise the production 180s watchdog after health was successful. There
    # is no test-only deadline knob: a blocked read must report timeout, reap
    # its child, leave checkpoints/model work quiet and collect again safely.
    print('Checking actual production180s pipe deadline after a successful collection; no deadline override',flush=True)
    child_pid=int(pid_file.read_text());before=len(model_calls);history_count=len(history_log.read_text().splitlines());stall.touch();began=time.monotonic();deadline=began+190
    while time.monotonic()<deadline:
     status,value=health()
     if status==503 and value['LastErrorCode']=='timeout':break
     assert process.poll() is None,'worker exited instead of owning recovery'
     time.sleep(.05)
    else:raise AssertionError('native pipe watchdog never marked stalled collection unhealthy')
    assert 179<=time.monotonic()-began<190 and not pending() and len(model_calls)==before
    after_stall=[json.loads(row)['minId'] for row in history_log.read_text().splitlines()[history_count:]]
    assert 102 in after_stall,'fixture never advanced to a blocked partial page'
    try:os.kill(child_pid,0)
    except ProcessLookupError:pass
    else:raise AssertionError('adapter survived response deadline')
    deadline=time.monotonic()+5
    while time.monotonic()<deadline:
     status,value=health()
     if status==200 and value['ConsecutiveCollectErrors']==0 and int(pid_file.read_text())!=child_pid:break
     time.sleep(.05)
    else:raise AssertionError('native worker failed to recover collection after deadline')
    assert not pending() and len(model_calls)==before
    after_stall=[json.loads(row)['minId'] for row in history_log.read_text().splitlines()[history_count:]]
    resumed=after_stall[after_stall.index(102)+1:]
    assert resumed and all(min_id==101 for min_id in resumed),'timeout incorrectly committed partial checkpoint102'
    child_pid=int(pid_file.read_text());process.terminate();process.wait(timeout=3)
    try:__import__('os').kill(child_pid,0)
    except ProcessLookupError:pass
    else:raise AssertionError('adapter survived worker shutdown')
    # During a blocked history RPC, cancellation closes stdin and reaps the child.
    stall.touch();process=start_worker();deadline=time.monotonic()+3
    while time.monotonic()<deadline:
     try:
      status,value=health()
      if value['SessionState']=='unchecked' and pid_file.exists() and not stall.exists():break
     except OSError:pass
     time.sleep(.05)
    time.sleep(.1);child_pid=int(pid_file.read_text());began=time.monotonic();process.terminate();process.wait(timeout=3)
    assert time.monotonic()-began<2
    try:__import__('os').kill(child_pid,0)
    except ProcessLookupError:pass
    else:raise AssertionError('blocked adapter survived worker shutdown')
    # A partially received health request previously kept the process and lock
    # alive indefinitely. Use the actual socket while the saved checkpoint and
    # idle helper remain owned by the worker; no test-only timeout knob.
    before=len(model_calls);process=start_worker();deadline=time.monotonic()+3
    while time.monotonic()<deadline:
     try:
      status,value=health()
      if status==200:break
     except OSError:pass
     time.sleep(.05)
    else:raise AssertionError('worker could not reacquire ownership after blocked-helper shutdown')
    assert lock.stat().st_ino==lock_inode and not pending() and len(model_calls)==before
    child_pid=int(pid_file.read_text())
    with socket.create_connection(('127.0.0.1',9319),timeout=1) as peer:
     peer.sendall(b'GET /health HTTP/1.1\r\nHost: localhost\r\nX-Stall: ');time.sleep(.1)
     began=time.monotonic();process.terminate();process.wait(timeout=7)
     assert process.returncode==0 and time.monotonic()-began<7
     try:os.kill(child_pid,0)
     except ProcessLookupError:pass
     else:raise AssertionError('adapter survived bounded health drain')
     try:socket.create_connection(('127.0.0.1',9319),timeout=.2).close()
     except OSError:pass
     else:raise AssertionError('health listener survived bounded drain')
    # The replacement uses the same lock inode/checkpoint without replaying a
    # model decision or committed action, then takes the normal shutdown path.
    process=start_worker();deadline=time.monotonic()+3
    while time.monotonic()<deadline:
     try:
      status,value=health()
      if status==200:break
     except OSError:pass
     time.sleep(.05)
    else:raise AssertionError('replacement could not reacquire ownership after stalled-health shutdown')
    assert lock.stat().st_ino==lock_inode and not pending() and len(model_calls)==before
    child_pid=int(pid_file.read_text());began=time.monotonic();process.terminate();process.wait(timeout=3)
    assert process.returncode==0 and time.monotonic()-began<2
    try:os.kill(child_pid,0)
    except ProcessLookupError:pass
    else:raise AssertionError('replacement adapter survived normal shutdown')
    # Invalid descriptors still reach SDK authorization before rejection. The
    # existing collector must preserve that error and keep state/model quiet.
    process=subprocess.Popen([str(binary)],env=runtime_env|{'SATIKSME_CHAT_ANALYZER_CHAT_ID':'channel:bad:0'},stdout=subprocess.PIPE,stderr=subprocess.PIPE);deadline=time.monotonic()+3
    while time.monotonic()<deadline:
     try:
      status,value=health()
      if status==503 and value['LastErrorCode']=='session_unauthorized':break
     except OSError:pass
     time.sleep(.05)
    else:raise AssertionError('descriptor admission changed SDK authorization priority')
    assert json.loads(peer_log.read_text().splitlines()[-1])=={'kind':'invalid'}
    assert lock.stat().st_ino==lock_inode and not pending() and len(model_calls)==before
    child_pid=int(pid_file.read_text());process.terminate();process.wait(timeout=3);assert process.returncode==0
    try:os.kill(child_pid,0)
    except ProcessLookupError:pass
    else:raise AssertionError('invalid-descriptor adapter survived normal shutdown')
    checks+=1
    checks+=2
    checks+=5
   finally:
    if process.poll() is None:process.terminate();process.wait(timeout=5)
    process.communicate()
   print('PASS',checks,'actual database worker journeys: expiry, retry-head progression, Go/native handoff, committed claims, cancellation finalization, lost replies, restart, PATH adapter, sanitized adapter codes/recovery, IPC checkpoint/model/health, duplicate-owner rejection, actual 180s response deadline/recovery, child shutdown, stalled-health drain and same-lock restart')
 finally:model.shutdown();model.server_close();thread.join()
 print('PASS disposable model/database/issuer/proxy/key cleanup')
if __name__=='__main__':main()
