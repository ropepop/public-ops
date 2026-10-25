#!/usr/bin/env python3
"""Current TLS Bot API and durable HTTP queue contracts; all state and credentials disposable.

Protects provider response/timeout/cancel contracts, offset ownership and outbox
acknowledgements that the HTTP request fixture cannot reach. No production seam.
"""
import copy,json,os,socket,socketserver,ssl,subprocess,sys,tempfile,threading,time,urllib.parse
from datetime import datetime,timezone
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
from build_probes import build
def cmd(args,**kw):return subprocess.run(args,check=True,capture_output=True,**kw).stdout
def main():
 native=Path(sys.argv[sys.argv.index('--program')+1] if '--program' in sys.argv else sys.argv[1]).resolve() if len(sys.argv)>1 else build('telegram')
 with tempfile.TemporaryDirectory(prefix='satiksme-telegram-') as directory:
  p=Path(directory);cert=p/'ca.pem';key=p/'key.pem';leaf=p/'leaf.pem';request=p/'leaf.csr'
  cmd(['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(p/'ca.key'),'-out',str(cert),'-days','1','-subj','/CN=Fixture CA','-addext','basicConstraints=critical,CA:TRUE']);(p/'ca.key').chmod(0o600)
  cmd(['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(key),'-out',str(request),'-subj','/CN=api.telegram.org']);key.chmod(0o600)
  (p/'extensions').write_text('subjectAltName=DNS:api.telegram.org,DNS:www.saraksti.lv\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
  cmd(['openssl','x509','-req','-in',str(request),'-CA',str(cert),'-CAkey',str(p/'ca.key'),'-CAcreateserial','-out',str(leaf),'-days','1','-extfile',str(p/'extensions')])
  tls=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);tls.load_cert_chain(leaf,key)
  scenario={};requests=[];db_calls=[];queue=[];deletes=0
  class Provider(BaseHTTPRequestHandler):
   def log_message(self,*args):pass
   def do_GET(self):self.respond()
   def do_POST(self):self.respond()
   def respond(self):
    raw=self.rfile.read(int(self.headers.get('Content-Length','0')));method=self.path.split('?',1)[0].rsplit('/',1)[-1];requests.append({'method':self.command,'path':self.path,'body':json.loads(raw) if raw else None});index=sum(x['path'].split('?')[0].endswith('/'+method)for x in requests)
    if self.path.startswith('/gpsdata.ashx'):requests[-1]['headers']={k:self.headers[k]for k in ['Connection','Pragma','Cache-Control','Origin-Custom']}
    status=scenario.get('status',200);body=scenario.get('body',b'{"ok":true,"result":true}')
    if scenario.get('bot'):
     if method=='getUpdates':
      if index==1:body=json.dumps({'ok':True,'result':[{'update_id':11},{'update_id':13,'message':{'message_id':31,'chat':{'id':87}}},{'update_id':12,'message':{'message_id':32,'chat':{'id':88},'from':{'id':77}}}]}).encode()
      else:time.sleep(2);body=b'{"ok":true,"result":[]}'
    if scenario.get('drop') or scenario.get('drop_first') and index==1:
     self.close_connection=True;return
    if scenario.get('hold'):time.sleep(2)
    self.send_response(status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(body)+(100 if scenario.get('partial') or scenario.get('tail') else 0)));self.end_headers()
    try:self.wfile.write(body);self.wfile.flush()
    except (BrokenPipeError,ConnectionResetError,ssl.SSLError):return
    if scenario.get('tail'):time.sleep(2)
  class Proxy(socketserver.BaseRequestHandler):
   def handle(self):
    raw=b''
    while not raw.endswith(b'\r\n\r\n'):
     part=self.request.recv(1)
     if not part:return
     raw+=part
    assert raw.startswith((b'CONNECT api.telegram.org:443 ',b'CONNECT www.saraksti.lv:443 ')),raw
    self.request.sendall(b'HTTP/1.1 200 Connection established\r\n\r\n')
    try:
     with tls.wrap_socket(self.request,server_side=True) as stream:Provider(stream,self.client_address,self.server)
    except (BrokenPipeError,ConnectionResetError,ssl.SSLError):pass
  class TCP(socketserver.ThreadingTCPServer):allow_reuse_address=True;daemon_threads=True
  proxy=TCP(('127.0.0.1',0),Proxy);threading.Thread(target=proxy.serve_forever,daemon=True).start()
  class DB(BaseHTTPRequestHandler):
   def log_message(self,*args):pass
   def do_POST(self):
    nonlocal deletes
    name=urllib.parse.unquote(self.path.rsplit('/',1)[1]).removeprefix('satiksmebot_');args=json.loads(self.rfile.read(int(self.headers['Content-Length'])));db_calls.append([name,args]);value={}
    if name=='service_pending_report_dump_count':value={'pending':len(queue)}
    elif name in ('service_next_report_dump','service_peek_report_dump'):
     cooldown=max((row.get('retryAfterUntil','') for row in queue),default='')
     rows=sorted(queue,key=lambda x:x['nextAttemptAt']);rows=[x for x in rows if name=='service_peek_report_dump' or max(x['nextAttemptAt'],cooldown)<=args[0]]
     value={'item':dict(rows[0],nextAttemptAt=max(rows[0]['nextAttemptAt'],cooldown)) if rows else None}
    elif name in ('service_update_report_dump_failure','service_update_report_dump_retry'):
     if scenario.get('retry_write_fails'):
      self.send_response(503);self.end_headers();return
     for row in queue:
      if row['id']==args[0]:
       row.update(attempts=args[1],nextAttemptAt=args[2],lastAttemptAt=args[3],lastError=args[4])
       if name=='service_update_report_dump_retry':row['retryAfterUntil']=args[5]
    elif name=='service_delete_report_dump':
     deletes+=1
     if not scenario.get('delete_no_commit') or deletes>1:queue[:]=[row for row in queue if row['id']!=args[0]]
     if (scenario.get('delete_lost_ack') or scenario.get('delete_no_commit')) and deletes==1:self.close_connection=True;return
    else:raise AssertionError(name)
    raw=json.dumps(value).encode();self.send_response(200);self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  db=ThreadingHTTPServer(('127.0.0.1',0),DB);db.daemon_threads=True;threading.Thread(target=db.serve_forever,daemon=True).start()
  proxy_url=f'http://127.0.0.1:{proxy.server_address[1]}';db_url=f'http://127.0.0.1:{db.server_port}'
  env={'PATH':os.environ['PATH'],'SSL_CERT_FILE':str(cert),'HTTPS_PROXY':proxy_url,'HTTP_PROXY':proxy_url,'NO_PROXY':'127.0.0.1,localhost','SATIKSME_LIVE_EXECUTABLE':str(ROOT/'bin/satiksme-live'),'SATIKSME_WEB_ENABLED':'false','BOT_TOKEN':'123:disposable-secret','SATIKSME_RUNTIME_SPACETIME_ENABLED':'true','SATIKSME_RUNTIME_SPACETIME_HOST':db_url,'SATIKSME_RUNTIME_SPACETIME_DATABASE':'fixture','SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE':str(key),'SATIKSME_RUNTIME_SPACETIME_OIDC_ISSUER':'fixture'}
  def invoke(binary,q,case):
   nonlocal scenario,deletes
   scenario=case;requests.clear();db_calls.clear();queue.clear();deletes=0
   if q['operation'] in ('dump','dump-status'):
    for index in range(case.get('queue_count',1)):
     queue.append({'id':str(index),'payload':case.get('queue_payload','Synthetic report'),'attempts':case.get('attempts',0),'createdAt':'2026-01-01T00:00:00Z','nextAttemptAt':'2026-01-01T00:00:00Z','lastAttemptAt':'','lastError':'','retryAfterUntil':''})
   q=q|{'proxy':proxy_url,'certificate':str(cert)};start=time.monotonic();result=subprocess.run([str(binary)],input=json.dumps(q),text=True,capture_output=True,cwd=p,env=env,timeout=6);assert result.returncode==0,result.stderr
   value=json.loads(result.stdout);assert requests or case.get('no_provider'), ('provider was not reached',value,result.stderr);elapsed=time.monotonic()-start
   assert '123:disposable-secret' not in str(value.get('error',''))+result.stderr,(value,result.stderr)
   trace=copy.deepcopy(requests);state=copy.deepcopy(queue);calls=copy.deepcopy(db_calls)
   if 'error'in value:
    message=value['error'];value={'error':message if message.startswith('telegram ') else 'transport/decode'}
   return value,trace,state,calls,elapsed
  count=0
  def rejected(code,description,**extra):return {'status':code,'body':json.dumps({'ok':False,'error_code':code,'description':description,**extra}).encode()}
  for case,delivered,pending in [({},True,0),({'queue_count':0,'no_provider':True},False,0),
   (rejected(403,'Forbidden: bot was blocked by the user'),False,0),({'delete_no_commit':True},True,1)]:
   began=time.time()
   result=invoke(native,{'operation':'dump-status','cancelMs':350,'timeoutMs':300},case)
   status=result[0]['value'];at=status['LastDeliveryAt']
   assert status['Pending']==pending and len(result[2])==pending,(case,result)
   assert (at!='0001-01-01T00:00:00Z')==delivered,(case,result)
   if delivered:assert began<=datetime.fromisoformat(at.replace('Z','+00:00')).timestamp()<=time.time(),(case,result)
   if case.get('delete_no_commit'):
    assert len(result[1])==1 and status['LastSuccessAt']=='0001-01-01T00:00:00Z' and status['LastError'],result
   count+=1
  cases=[{}, {'body':b'{"ok":false,"description":"denied"}'},{'status':429,'body':b'x'*2100},{'status':429,'body':b'\xe2\x82'},{'body':b'null'},{'body':b''},{'body':b'[]'},{'body':b'{"ok":true'},{'body':b'{"ok":true,"result":null}'},{'body':b'{"ok":true,"result":true} garbage'},{'body':b'{"ok":true,"result":true}','tail':True},{'body':b'{"ok":true,"result":','partial':True},{'drop':True},{'hold':True}]
  for case in cases:
   result=invoke(native,{'operation':'send','timeoutMs':300},case)
   good=case=={} or case.get('body') in [b'{"ok":true,"result":null}',b'{"ok":true,"result":true} garbage'] or case.get('tail',False)
   assert ('value'in result[0])==good and result[4]<1.3,(case,result)
   assert result[1]==[{'method':'POST','path':'/bot123:disposable-secret/sendMessage','body':{'chat_id':'@fixture','text':'Synthetic <&> 雪','reply_markup':{'inline_keyboard':[]}}}],result
   count+=1
  update_bodies=[b'{"ok":true,"result":[]}',b'{"ok":true,"result":null}',b'{"ok":true,"result":[null,{}, {"update_id":9,"message":{"message_id":1,"from":{"id":2},"chat":{"id":3}}}]}',b'{"ok":true,"result":[{"update_id":1.5}]}',b'{"ok":true,"result":[{"message":{"date":"bad"}}]}',b'{"ok":true,"result":[{"message":{"from":{"is_bot":"bad"}}}]}',b'{"ok":true,"result":[{"message":{"chat":{"type":3}}}]}',b'{"ok":true,"result":[{"update_id":7,"update_id":8}]}',b'{"ok":true,"result":[{"update_id":7,"update_id":null}]}',b'{"ok":true,"ok":true,"result":[]}',b'{"ok":false,"ok":true,"result":[]}',b'{"ok":true,"result":[],"ignored":1e999}']
  update_bodies += [b'{"OK":true,"RESULT":[{"UPDATE_ID":5,"MESSAGE":{"CHAT":{"ID":3}}}]}',b'{"ok":true,"result":[{"update_id":4,"message":{"message_id":7,"chat":{"id":9}},"message":{"from":{"id":11}}}]}',b'{"ok":true,"result":[{"update_id":4,"message":{"chat":{"id":9},"chat":null,"text":null}}]}',b'{"ok":true,"result":[{"update_id":"bad","update_id":5}]}',b'{"ok":true,"result":[{"update_id":5,"ignored":1e999}]}']
  empty=[];blank={'id':0,'message':None}
  expected_updates=[empty,empty,[blank,blank,{'id':9,'message':{'id':1,'user':2,'chat':3}}],None,None,None,None,[{'id':8,'message':None}],[{'id':7,'message':None}],empty,empty,empty,[{'id':5,'message':{'id':0,'user':None,'chat':3}}],[{'id':4,'message':{'id':7,'user':11,'chat':9}}],[{'id':4,'message':{'id':0,'user':None,'chat':9}}],None,[{'id':5,'message':None}]]
  for body,expected in zip(update_bodies,expected_updates,strict=True):
   for offset in [0,999]:
    result=invoke(native,{'operation':'updates','offset':offset},{'body':body})
    assert result[0]==({'error':'transport/decode'} if expected is None else {'value':expected}),(body,result)
    query='offset=999&timeout=17' if offset else 'timeout=17'
    assert result[1]==[{'method':'GET','path':'/bot123:disposable-secret/getUpdates?'+query,'body':None}],result
    count+=1
  for url in ['', ' https://kontrole.example.test/app ']:
   result=invoke(native,{'operation':'bot','url':url,'cancelMs':350,'timeoutMs':1000},{'bot':True})
   assert result[0]=={'value':{'update':13}},result
   reads=[r for r in result[1]if '/getUpdates?' in r['path']]
   assert [r['path'].split('?')[1]for r in reads]==['timeout=17','offset=14&timeout=17'],result
   sends=[r for r in result[1]if r['path'].endswith('/sendMessage')]
   assert len(sends)==1 and sends[0]['body']['chat_id']==88,result
   clean_url=url.strip()
   configs=[('setMyCommands',{'commands':[{'command':'start','description':'Atvērt Kontroli'},{'command':'menu','description':'Parādīt saites'}]})]
   if clean_url:configs.append(('setChatMenuButton',{'menu_button':{'type':'web_app','text':'Atvērt Kontroli','web_app':{'url':clean_url}}}))
   configs += [('setMyName',{'name':'Kontrole'}),('setMyShortDescription',{'short_description':'Satiksmes karte un kontroles ziņojumi Rīgā.'}),('setMyDescription',{'description':'Kontrole parāda Rīgas satiksmes karti, aktīvo transportu un kontroles ziņojumus. Telegram sesija ļauj anonīmi ziņot, balsot un komentēt.'})]
   assert result[1][:len(configs)]==[{'method':'POST','path':'/bot123:disposable-secret/'+name,'body':body}for name,body in configs],result
   text='Kontrole — satiksmes karte un kontroles ziņojumi Rīgā.\nAtver Kontroli, lai redzētu pieturas, aktīvo transportu un ziņojumus vienuviet.'
   markup={'keyboard':[],'resize_keyboard':True}
   if clean_url:text+='\nKontrole: '+clean_url;markup={'inline_keyboard':[[{'text':'Atvērt Kontroli','web_app':{'url':clean_url}}]]}
   assert sends==[{'method':'POST','path':'/bot123:disposable-secret/sendMessage','body':{'chat_id':88,'text':text,'reply_markup':markup}}],result
   count+=1
  for case,sends in [({},1),({'drop_first':True},2),({'delete_lost_ack':True},1),({'delete_no_commit':True},2)]:
   result=invoke(native,{'operation':'dump','cancelMs':2200,'timeoutMs':400},case)
   assert result[0]=={'value':{'pending':0}} and result[2]==[] and len(result[1])==sends,(case,result)
   count+=1
  for case in [rejected(400,'Bad Request: chat not found'),rejected(403,'Forbidden: bot was blocked by the user'),
               rejected(403,'Forbidden: user is deactivated')]:
   for fault,sends in [({},1),({'delete_lost_ack':True},1),({'delete_no_commit':True},2)]:
    result=invoke(native,{'operation':'dump','cancelMs':2200,'timeoutMs':400},case|fault)
    assert result[2]==[] and result[0]=={'value':{'pending':0}} and len(result[1])==sends,result
    count+=1
  for case in [rejected(401,'Unauthorized'),rejected(500,'Internal Server Error'),rejected(400,'Bad Request: unknown'),
               rejected(403,'Forbidden: not enough rights to send text messages to the chat'),
               {'status':403,'body':b'{"ok":false,"description":"Forbidden: bot was blocked by the user"}'},
               {'status':503,'body':rejected(403,'Forbidden: user is deactivated')['body']}]:
   result=invoke(native,{'operation':'dump','cancelMs':350,'timeoutMs':300},case|{'attempts':1000})
   assert len(result[2])==1 and result[2][0]['attempts']==1001 and len(result[1])==1,result
   count+=1
  for retry in [2,'invalid',-1]:
   began=time.time()
   result=invoke(native,{'operation':'dump','cancelMs':900,'timeoutMs':300},rejected(429,'Too Many Requests',parameters={'retry_after':retry})|{'queue_count':2})
   assert len(result[2])==2,result
   if retry==2:
    assert len(result[1])==1,result
    saved=next(row for row in result[2]if row['retryAfterUntil'])
    assert datetime.fromisoformat(saved['retryAfterUntil'].replace('Z','+00:00')).timestamp()>=began+2,saved
   else:assert all(not row['retryAfterUntil'] for row in result[2]),result
   count+=1
  result=invoke(native,{'operation':'dump','cancelMs':1400,'timeoutMs':300},rejected(429,'Too Many Requests',parameters={'retry_after':2})|{'queue_count':2,'retry_write_fails':True})
  assert len(result[1])==1 and len(result[2])==2,result
  assert len([call for call in result[3]if call[0]=='service_update_report_dump_retry'])>=2,result
  count+=1
  for fields,expected in [
   ({'kind':'stop','stopId':'1','stopName':'Fixture'},'Kontroles novērojums | 2026-01-01 02:00:00\nPietura: Fixture (1)\nTips: pietura'),
   ({'kind':'vehicle','mode':'bus','routeLabel':'3','direction':'out','destination':'Fixture'},'Kontroles novērojums | 2026-01-01 02:00:00\nTips: autobuss 3\nVirziens: out\nGalamērķis: Fixture'),
   ({'kind':'area','latitude':56.95,'longitude':24.12,'radiusMeters':100,'description':'Fixture'},'Kontroles novērojums | 2026-01-01 02:00:00\nTips: vieta kartē\nApgabals: 56.95000, 24.12000 (100 m)\nApraksts: Fixture')]:
   result=invoke(native,{'operation':'dump','cancelMs':350}, {'queue_payload':json.dumps({'notification':'satiksme-report','version':1,**fields})})
   assert result[2]==[] and result[1][0]['body']['text']==expected,result
   count+=1
  result=invoke(native,{'operation':'dump','cancelMs':350},{'queue_payload':'{"notification":"satiksme-report","version":99,"kind":"stop","stopId":"1","stopName":"Fixture"}','no_provider':True})
  assert not result[1] and len(result[2])==1,result
  count+=1
  feed=b'2,3,24123450,56945670,0,1,L,20,out,1\n'
  for case in [{'body':feed},{'body':feed+b'\xff\xfe invalid row\n'},{'body':feed,'status':503},{'body':feed,'partial':True},{'body':feed+b'\n'*(1<<20)},{'body':feed,'hold':True}]:
   q={'operation':'live','timeoutMs':300,'catalog':{'stops':[{'id':'1','liveId':'1','name':'Riga','latitude':56.9,'longitude':24.1}]}}
   result=invoke(native,q,case)
   assert result[1][0]['headers']=={'Connection':'close','Pragma':'no-cache','Cache-Control':'no-cache','Origin-Custom':'saraksti.lv'}
   if case.get('status',200)==200 and not case.get('partial') and not case.get('hold'):
    assert len(result[0]['value'])==1,result
    assert result[0]['value']==[{'id':'bus:3:20','vehicleCode':'20','mode':'bus','routeLabel':'3','direction':'out','latitude':56.94567,'longitude':24.12345,'updatedAt':'2026-09-29T12:00:00Z','heading':1,'stopId':'1','stopName':'Riga','lowFloor':True,'liveRowId':'20'}],result
   else:assert 'error'in result[0],result
   count+=1
  for op in ['updates','send']:
   result=invoke(native,{'operation':op,'cancelMs':80},{'hold':True});assert 'error'in result[0] and result[4]<.7,result;count+=1
  proxy.shutdown();db.shutdown();print(f'{count} current actual TLS provider, bot offset, cancellation and durable outbox acknowledgement journeys passed')
if __name__=='__main__':main()
