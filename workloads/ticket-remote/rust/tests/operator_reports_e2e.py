#!/usr/bin/env python3
"""Frozen shell/native reports over actual private, populated disposable tables.

The fixture copies the six production table declarations unchanged and adds
only synthetic seeding. The real CLI owns authentication, SQL and formatting.
An ordinary loopback proxy observes queries and supplies transport failures.
"""
import hashlib
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from datetime import datetime, timedelta, timezone

ROOT=Path(__file__).resolve().parents[1]
WORKLOAD=ROOT.parent
REPO=WORKLOAD.parents[1]
ORACLE='d07a4763ca0531b29eaf78b3a1abd7c411eb05e3'
NATIVE=ROOT/'target/debug/ticket-remote'
TABLES={
 'TicketremoteActivationHistory':'ticketremote_activation_history',
 'TicketremoteStreamDesiredState':'ticketremote_stream_desired_state',
 'TicketremoteRelayCurrentReport':'ticketremote_relay_current_report',
 'TicketremotePhoneCurrentReport':'ticketremote_phone_current_report',
 'TicketremoteStreamCommand':'ticketremote_stream_command',
 'OperationallogEvent':'operationallog_event',
}

def main():
 stage=Path(tempfile.mkdtemp(prefix='ticket-reports-journey-'));children=[];logs=[];success=False;checks=0
 (REPO/'output/rust-migration/ticket-reports-fixture-path.txt').write_text(str(stage)+'\n')
 def check(value,message):
  nonlocal checks
  assert value,message
  checks+=1
 def run(args,**kw):
  result=subprocess.run(args,capture_output=True,timeout=120,**kw)
  if result.returncode:raise RuntimeError(str(args[:2])+': '+result.stderr.decode()[-1800:])
  return result.stdout
 def wait(action,seconds=25):
  end=time.monotonic()+seconds
  while time.monotonic()<end:
   try:
    if action():return
   except (OSError,ValueError):pass
   time.sleep(.05)
  raise AssertionError('owned fixture did not become ready')
 def request(path,data=None,token=None):
  headers={'Content-Type':'application/json'}
  if token:headers['Authorization']='Bearer '+token
  with urllib.request.urlopen(urllib.request.Request(origin+path,data=data,headers=headers),timeout=5) as response:
   body=response.read();return json.loads(body) if body else None
 def ping():
  with urllib.request.urlopen(origin+'/v1/ping',timeout=1) as response:return response.status==200
 try:
  old={}
  for action,name in [('activation-report','report-activation-ledger.sh'),('trace-spacetime','trace-spacetime.sh')]:
   p=stage/name;p.write_bytes(subprocess.check_output(['git','-C',str(REPO),'show',ORACLE+':workloads/ticket-remote/scripts/'+name]));p.chmod(0o700);old[action]=p
  if '--skip-build' not in sys.argv:run(['cargo','build','--locked','--manifest-path',str(ROOT/'Cargo.toml'),'--bin','ticket-remote','-j1'])
  module=stage/'module';(module/'src').mkdir(parents=True)
  for name in ('Cargo.toml','Cargo.lock'):shutil.copy2(WORKLOAD/'spacetimedb'/name,module/name)
  declarations=[];fields={};arms=[]
  for typename,table in TABLES.items():
   workload=WORKLOAD if typename!='OperationallogEvent' else REPO/'workloads/operational-logging'
   source=(workload/'spacetimedb/src/lib.rs').read_text();pos=source.index('pub struct '+typename+' {');end=source.index('\n}',pos)+2;start=source.rfind('#[spacetimedb::table',0,pos)
   declaration=source[start:end];declarations.append(declaration)
   members=re.findall(r'^\s*pub (\w+): ([^,\n]+),',source[pos:end],re.M);fields[table]=members
   values=[]
   for field,kind in members:
    if kind=='String':value=f'v["{field}"].as_str().unwrap_or("").to_owned()'
    elif kind=='bool':value=f'v["{field}"].as_bool().unwrap_or(false)'
    elif kind=='Timestamp':value=f'Timestamp::from_micros_since_unix_epoch(v["{field}"].as_i64().unwrap_or(0))'
    elif kind=='Option<String>':value=f'v["{field}"].as_str().map(str::to_owned)'
    elif kind in ('u16','u32','u64'):value=f'v["{field}"].as_u64().unwrap_or(0) as {kind}'
    else:raise AssertionError((typename,field,kind))
    values.append(field+': '+value)
   arms.append('"'+table+'" => { ctx.db.'+table+'().insert('+typename+' { '+', '.join(values)+' }); },')
  source='#![allow(non_snake_case)]\nuse spacetimedb::{CaseConversionPolicy,ReducerContext,Table,Timestamp};\n#[spacetimedb::settings]\nconst CASE_CONVERSION_POLICY:CaseConversionPolicy=CaseConversionPolicy::None;\n'+'\n'.join(declarations)+'\n#[spacetimedb::reducer]\npub fn fixture_seed(ctx:&ReducerContext,table:String,payload:String){ let v:serde_json::Value=serde_json::from_str(&payload).unwrap();match table.as_str(){'+''.join(arms)+'_=>panic!("unknown fixture table")}}\n'
  (module/'src/lib.rs').write_text(source)
  target=ROOT/'target/operator-report-module'
  if '--skip-build' not in sys.argv:run(['spacetime','build','--module-path',str(module)],env=os.environ|{'CARGO_TARGET_DIR':str(target),'CARGO_BUILD_JOBS':'1'},cwd=stage)
  wasm=target/'wasm32-unknown-unknown/release/ticket_remote_spacetimedb.wasm'
  check(NATIVE.is_file() and wasm.is_file(),'pinned report or table module artifact missing')
  print('PASS pinned report/table artifacts ready' if '--skip-build' in sys.argv else 'PASS native and copied private table fixture compiler setup complete',flush=True)
  with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
  origin=f'http://127.0.0.1:{port}';log=(stage/'server.log').open('w');logs.append(log)
  server=subprocess.Popen(['spacetime','start','--listen-addr',f'127.0.0.1:{port}','--data-dir',str(stage/'data'),'--non-interactive'],stdout=log,stderr=log);children.append(server)
  wait(ping)
  # A generated loopback identity stays only in an owned private CLI config;
  # the user's existing login/config is never read, copied or modified.
  token=request('/v1/identity',b'')['token'];config=stage/'cli.toml'
  real=shutil.which('spacetime')
  # Only installed public executable files are shared. CLI login/config/data
  # all belong to this private root, including the real version launcher's
  # selected child. No user login or CLI configuration is opened or copied.
  installed=Path.home()/'.local/share/spacetime/bin'
  selected=(installed/'current').resolve(strict=True)
  cli_root=stage/'cli-root';(cli_root/'bin').mkdir(parents=True)
  (cli_root/'bin'/selected.name).symlink_to(selected,target_is_directory=True)
  (cli_root/'bin/current').symlink_to(selected.name,target_is_directory=True)
  (cli_root/'spacetime').symlink_to(real)
  # The installed version launcher requires equals-form global arguments.
  cli=[real,'--root-dir='+str(cli_root),'--config-path='+str(config)]
  versions=run(cli+['version','list'])
  check(selected.name.encode() in versions,'owned CLI root did not retain installed version')
  login=subprocess.run(cli+['login','--token',token],capture_output=True,timeout=15)
  check(login.returncode==0,'local identity could not initialize the owned CLI config: '+login.stderr.decode().replace(token,'[owned token]'));config.chmod(0o600)
  for db in ('ticket-reports-fixture','logging-reports-fixture'):
   run(cli+['publish','--server',origin,'--no-config','--yes','--bin-path',str(wasm),'--delete-data=never',db],cwd=stage)
  now=datetime.now(timezone.utc).replace(microsecond=0);ticket="fixture'quoted";iso=lambda at:at.isoformat().replace('+00:00','Z')
  since=iso(now-timedelta(hours=1));records=[]
  def seed(table,values,db='ticket-reports-fixture'):
   request('/v1/database/'+db+'/call/fixture_seed',json.dumps([table,json.dumps(values)]).encode(),token);records.append((db,table,values))
  for i,(count,reason,ticket_id,backend,age) in enumerate([(1,'healthy',ticket,'pixel',5),(2,'healthy',ticket,'pixel',6),(4,'cold',ticket,'pixel',7),(8,'healthy','other','pixel',8),(16,'healthy',ticket,'other',9),(32,'expired',ticket,'pixel',120)]):
   seed('ticketremote_activation_history',{'id':str(i),'ticketId':ticket_id,'backendId':backend,'flow':'ordinary','admission':'admitted','outcome':'succeeded','reason':reason,'occurredAt':iso(now-timedelta(minutes=age)),'occurrenceDay':now.date().isoformat(),'occurrenceCount':count})
  for i in range(2):seed('ticketremote_activation_history',{'id':f'max-{i}','ticketId':ticket,'backendId':'pixel','flow':'ordinary','admission':'admitted','outcome':'succeeded','reason':'ž test','occurredAt':iso(now),'occurrenceDay':now.date().isoformat(),'occurrenceCount':4294967295})
  base={'ticketId':ticket,'backendId':'pixel','updatedAt':iso(now),'id':'current','reason':'healthy','revision':'fixture-revision'}
  seed('ticketremote_stream_desired_state',base|{'desiredActive':False,'viewerCount':0,'updatedBy':'fixture'})
  seed('ticketremote_relay_current_report',base|{'videoClients':0,'streamVerdict':'healthy_idle','lastFrameAgoMillis':0,'framesForwarded':'5'})
  seed('ticketremote_phone_current_report',base|{'streamState':'inactive','desiredActive':False,'lastCommandId':'owned-only','lastCommandRevision':'1'})
  for i in range(5):seed('ticketremote_stream_command',base|{'id':f'command-{i}','commandType':'fixture','status':'succeeded','createdAt':iso(now),'expiresAt':iso(now+timedelta(hours=1))})
  for i,minutes in enumerate((5,1,3,2,120)):
   at=now-timedelta(minutes=minutes)
   seed('operationallog_event',{'id':str(i),'domain':'ticket','scopeId':ticket,'occurredAt':int(at.timestamp()*1e6),'recordedAt':int(at.timestamp()*1e6)+100,'source':'fixture','level':'info','event':f'event-{i}','correlationId':'owned-correlation','detailJson':'{"fixture":true}','expiresAt':int((now+timedelta(days=1)).timestamp()*1e6)},'logging-reports-fixture')
  def database_readback():
   return [run(cli+['sql','-s',origin,'logging-reports-fixture' if table=='operationallog_event' else 'ticket-reports-fixture','SELECT * FROM '+table+';','--no-config']) for table in TABLES.values()]
  stored_before=database_readback()
  queries=[];mode=['normal'];held=threading.Event();release=threading.Event()
  class Proxy(BaseHTTPRequestHandler):
   def log_message(self,*_):pass
   def do_GET(self):self.do_POST()
   def do_POST(self):
    body=self.rfile.read(int(self.headers.get('Content-Length',0)))
    if self.path.endswith('/sql'):
     queries.append((self.path,body.decode()))
     if mode[0]=='deny':self.send_response(403);self.send_header('Content-Length','0');self.end_headers();return
    upstream=http.client.HTTPConnection('127.0.0.1',port,timeout=5)
    try:
     headers={name:self.headers[name] for name in ('Authorization','Content-Type') if name in self.headers}
     upstream.request(self.command,self.path,body,headers);response=upstream.getresponse();data=response.read()
     if mode[0]=='hold' and self.path.endswith('/sql'):held.set();release.wait(15)
     self.send_response(response.status);self.send_header('Content-Length',str(len(data)))
     if response.getheader('Content-Type'):self.send_header('Content-Type',response.getheader('Content-Type'))
     self.end_headers()
     try:self.wfile.write(data)
     except (BrokenPipeError,ConnectionResetError):pass
    finally:upstream.close()
  proxy=ThreadingHTTPServer(('127.0.0.1',0),Proxy);proxy.daemon_threads=True
  threading.Thread(target=proxy.serve_forever,daemon=True).start();endpoint=f'http://127.0.0.1:{proxy.server_port}'
  bindir=stage/'bin';bindir.mkdir();pidfile=stage/'cli-pids';wrapper=bindir/'spacetime'
  wrapper.write_text('#!/usr/bin/env python3\nimport os,sys\nwith open('+repr(str(pidfile))+',"a") as f:f.write(str(os.getpid())+"\\n")\nextra=["--anonymous"] if os.environ.get("TICKET_REPORT_FIXTURE_ANON") else []\nos.execv('+repr(real)+','+repr(cli)+'+sys.argv[1:]+["--no-config"]+extra)\n');wrapper.chmod(0o700)
  env={k:os.environ[k] for k in ('PATH','HOME') if k in os.environ}
  env.update({'PATH':str(bindir)+':'+env['PATH'],'LC_ALL':'C','TICKET_REMOTE_SPACETIME_HOST':endpoint,'TICKET_REMOTE_SPACETIME_DATABASE':'ticket-reports-fixture','TICKET_REMOTE_OPERATIONAL_LOGGING_HOST':endpoint,'TICKET_REMOTE_OPERATIONAL_LOGGING_DATABASE':'logging-reports-fixture','TICKET_REMOTE_TICKET_ID':ticket,'ACTIVATION_REPORT_SINCE':since,'TRACE_SINCE':since,'TRACE_LIMIT':'2'})
  def execute(owner,action,extra=None,args=(),expected=0):
   values=env|(extra or {});values['TICKET_REPORT_PROGRAM']=str(old[action]);before=len(queries)
   command=[str(old[action])] if owner=='shell' else [str(WORKLOAD/'scripts'/old[action].name)] if owner=='launcher' else ['make','--no-print-directory','-s','-C',str(WORKLOAD),'activation-report'] if owner=='make' else [str(NATIVE),action]
   result=subprocess.run(command+list(args),env=values,capture_output=True,timeout=20,cwd=stage)
   check(result.returncode==expected,(owner,action,result.returncode,result.stderr.decode()[-500:]));return result.stdout,queries[before:]
  for action in old:
   previous=None
   for owner in ('shell','native','shell'):
    value=execute(owner,action)
    if previous is not None:check(value==previous,'actual CLI output or SQL changed across owner')
    previous=value
   text=previous[0].decode()
   if action=='activation-report':check('healthy | 3' in text and 'cold | 4' in text and 'ž test | 8589934590' in text and 'expired' not in text and 'fixture-revision' not in text,'aggregate projection leaked or miscounted')
   else:check('## desired state' in text and 'event-1' in text and 'event-3' in text and 'event-0' not in text,'trace ordering/window/limit changed')
   for owner in (('launcher','make') if action=='activation-report' else ('launcher',)):
    check(execute(owner,action)==previous,'actual launcher/Make caller changed SQL or output')
  print('PASS real private SQL authorization, populated shell/native/shell outputs, quote escaping, aggregate privacy and trace ordering',flush=True)
  for overrides in ({'TRACE_LIMIT':'0'},{'TRACE_LIMIT':'a1x'},{'TRACE_LIMIT':'bad'},{'TICKET_REMOTE_TICKET_ID':'absent'}):
   for action in old:
    previous=None
    for owner in ('shell','native','shell'):
     value=execute(owner,action,overrides)
     if previous is not None:check(value==previous,'limit/empty shape changed')
     previous=value
  for action in old:
   age=timedelta(days=30) if action=='activation-report' else timedelta(minutes=30)
   setting='ACTIVATION_REPORT_SINCE' if action=='activation-report' else 'TRACE_SINCE'
   for owner in ('shell','native'):
    before=datetime.now(timezone.utc)-age
    output,calls=execute(owner,action,{setting:''})
    timestamp=re.search(r"occurredAt >= '([^']+)'",calls[-1][1]).group(1)
    parsed=datetime.fromisoformat(timestamp.replace('Z','+00:00'))
    check(before-timedelta(seconds=1)<=parsed<=datetime.now(timezone.utc)-age,'default UTC report window changed')
  for owner in ('shell','native'):
   output,calls=execute(owner,'activation-report',args=('--help',));check(not calls and b'trailing 30-day' in output,'help contacted database or lost purpose')
   mode[0]='deny'
   for action in old:execute(owner,action,expected=1)
   mode[0]='normal';config.chmod(0)
   try:
    for action in old:execute(owner,action,expected=1)
   finally:config.chmod(0o600)
   for action in old:execute(owner,action,{'TICKET_REPORT_FIXTURE_ANON':'1'},expected=1)
  print('PASS actual empty/limit/help and SQL authorization/config permission-denial controls',flush=True)
  # Ordinary SQL response delay proves cancellation of this command's CLI
  # group. The old shell child is explicitly cleaned by the fixture afterward.
  for owner in ('shell','native'):
   held.clear();release.clear();mode[0]='hold';before=set(pidfile.read_text().splitlines())
   command=[str(old['activation-report'])] if owner=='shell' else [str(NATIVE),'activation-report']
   child=subprocess.Popen(command,env=env,cwd=stage,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True);children.append(child)
   check(held.wait(10),'real CLI SQL not reached for interruption')
   pids=set(pidfile.read_text().splitlines())-before
   groups={os.getpgid(int(pid)) for pid in pids}
   census=subprocess.check_output(['ps','-axo','pid=,pgid='],text=True)
   owned={line.split()[0] for line in census.splitlines() if len(line.split())==2 and int(line.split()[1]) in groups}
   check(bool(owned),'owned CLI process group was absent before interruption')
   child.terminate();code=child.wait(3)
   check(code==(-signal.SIGTERM if owner=='shell' else 143),'interruption exit changed')
   if owner=='shell':
    try:os.killpg(child.pid,signal.SIGKILL)
    except ProcessLookupError:pass
   mode[0]='normal';release.set()
   for pid in owned:
    def gone():
     result=subprocess.run(['ps','-p',pid,'-o','stat='],capture_output=True,text=True)
     return not result.stdout.strip() or result.stdout.strip().startswith('Z')
    wait(gone,5);check(gone(),'owned CLI child remained after interruption')
  print('PASS real SQL interruption, owned CLI group cancellation/reaping and explicit legacy fixture cleanup',flush=True)
  check(database_readback()==stored_before,'read-only report changed populated private database state')
  check(config.stat().st_mode & 0o777==0o600,'owned CLI configuration permissions changed')
  print(json.dumps({'checks':checks,'oracle':ORACLE,'nativeSha256':hashlib.sha256(NATIVE.read_bytes()).hexdigest(),'productionEffects':False,'privateTables':len(TABLES)}),flush=True)
  success=True
 finally:
  if 'release' in locals():release.set()
  for child in reversed(children):
   if child.poll() is None:
    child.terminate()
    try:child.wait(7)
    except subprocess.TimeoutExpired:child.kill();child.wait(3)
  if 'proxy' in locals():proxy.shutdown();proxy.server_close()
  for log in logs:log.close()
  if success:shutil.rmtree(stage);print('PASS all owned processes, local identities/config, source/state and sockets removed',flush=True)
  else:print('Failed owned fixture retained:',stage)

if __name__=='__main__':main()
