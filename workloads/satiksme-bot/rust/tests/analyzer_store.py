"""Private state wire/identity parity, disposable HTTP service and synthetic messages only."""
import base64,json,os,subprocess,sys,tempfile,threading,time
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from analyzer_baseline import build
OLD=build();NEW=Path(sys.argv[1]).resolve();COUNT=0
requests=[];reply={}
class Handler(BaseHTTPRequestHandler):
 def log_message(self,*args):pass
 def do_POST(self):
  body=self.rfile.read(int(self.headers.get('Content-Length','0')))
  requests.append({'path':self.path,'body':json.loads(body),'token':self.headers['Authorization'].removeprefix('Bearer ')})
  if reply.get('delay'):time.sleep(reply['delay'])
  if reply.get('disconnect'):self.close_connection=True;return
  body=reply.get('body',{})
  body=(json.dumps(body) if not isinstance(body,str) else body).encode()
  self.send_response(reply.get('status',200));self.send_header('Content-Length',str(len(body)));self.end_headers()
  try:self.wfile.write(body)
  except (BrokenPipeError,ConnectionResetError):pass
server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True
thread=threading.Thread(target=server.serve_forever,kwargs={'poll_interval':.01},daemon=True);thread.start()
with tempfile.TemporaryDirectory(prefix='analyzer-store-') as temporary:
 directory=Path(temporary);key=directory/'signer.pem';public=directory/'public.pem'
 subprocess.run(['openssl','genrsa','-out',str(key),'2048'],capture_output=True,check=True);key.chmod(0o600)
 subprocess.run(['openssl','rsa','-in',str(key),'-pubout','-out',str(public)],capture_output=True,check=True)
 env={'SATIKSME_WEB_ENABLED':'false','SATIKSME_CHAT_ANALYZER_ENABLED':'true','SATIKSME_CHAT_ANALYZER_API_ID':'123456','SATIKSME_CHAT_ANALYZER_API_HASH':'synthetic-hash','SATIKSME_CHAT_ANALYZER_CHAT_ID':'channel:55:999','SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY':'synthetic-key','LONG_POLL_TIMEOUT':'-10','HTTP_TIMEOUT_SEC':'1','SATIKSME_RUNTIME_SPACETIME_ENABLED':'true','SATIKSME_RUNTIME_SPACETIME_HOST':f'http://127.0.0.1:{server.server_port}','SATIKSME_RUNTIME_SPACETIME_DATABASE':'private +@/雪','SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE':str(key),'SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE':'private-test','SATIKSME_RUNTIME_SPACETIME_OIDC_ISSUER':'private-test-issuer','SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC':'300'}
 def unbase(value):return base64.urlsafe_b64decode(value+'='*((-len(value))%4))
 def compare(query,response=None,error=False):
  global COUNT,reply
  outputs=[];calls=[]
  for executable in (OLD,NEW):
   requests.clear();reply=response or {}
   result=subprocess.run([str(executable)],input=json.dumps({'operation':'store','store':query})+'\n',text=True,env=env,capture_output=True,timeout=4,check=True)
   outputs.append(json.loads(result.stdout));captured=[]
   for request in requests:
    request=dict(request);header,payload,signature=request.pop('token').split('.')
    (directory/'message').write_bytes((header+'.'+payload).encode());(directory/'signature').write_bytes(unbase(signature))
    subprocess.run(['openssl','dgst','-sha256','-verify',str(public),'-signature',str(directory/'signature'),str(directory/'message')],capture_output=True,check=True)
    claims=json.loads(unbase(payload));assert claims['iss']=='private-test-issuer' and claims['aud']==['private-test'] and claims['roles']==['satiksme_service'] and claims['sub']=='service:satiksme-bot',claims
    assert claims['exp']-claims['iat']==300 and claims['nbf']==claims['iat'] and len(claims['jti'])==32
    captured.append(request)
   calls.append(captured)
  assert calls[0]==calls[1],(query,calls)
  assert len(calls[0])==1,(query,calls)
  if error:assert all('error' in output for output in outputs),(query,outputs)
  else:assert outputs[0]==outputs[1],(query,outputs)
  COUNT+=1
  return outputs[0],calls[0]
 try:
  for body in ({'lastMessageId':123,'found':True},{'lastMessageId':0,'found':False},{'lastMessageId':77,'found':False},{},None):compare({'operation':'checkpoint','chat':' channel:55 '},{'body':body})
  for body in ({'lastMessageId':'1','found':True},{'found':1},[]):compare({'operation':'checkpoint','chat':'x'},{'body':body},True)
  for number in (0,9007199254740993,9223372036854775807,-9223372036854775808):compare({'operation':'setCheckpoint','chat':' channel:55 ','messageId':number,'now':'2026-09-29T12:23:45.123456789+03:00'})
  item={'id':'channel:55:42','chatId':'channel:55','messageId':9007199254740993,'senderId':9223372036854775807,'replyToMessageId':-9223372036854775808,'senderStableId':'stable-test','senderNickname':'Synthetic','text':' synthetic <message> & 雪\u2028 ','messageDate':'2026-09-29T12:01:02.123456789+03:00','receivedAt':'2026-09-29T12:01:03+03:00','attempts':3,'analysisJson':'{"processingAttempts":1}','appliedActionId':'claim','appliedTargetKey':'target','batchId':'batch','lastError':'test'}
  for body in ({'inserted':True},{'inserted':False},{},None):compare({'operation':'enqueue','item':item},{'body':body})
  for changed in ({},{'status':'ignored'},{'processedAt':'2026-09-29T12:01:04.999999999+03:00'},{'batchId':''}):compare({'operation':'enqueue','item':dict(item,**changed)},{'body':{'inserted':True}})
  wire=dict(item,messageId=str(item['messageId']),senderId=str(item['senderId']),replyToMessageId=str(item['replyToMessageId']),messageDate='2026-09-29T09:01:02Z',receivedAt='2026-09-29T09:01:03Z',processedAt='',status='pending')
  for changed in ({},{'id':' x ','chatId':' channel:55 ','senderStableId':' s ','senderNickname':' n ','status':' pending ','batchId':' b '},{'messageId':42,'senderId':99,'replyToMessageId':0},{'messageId':9007199254740993},{'processedAt':'2026-09-29T09:01:03.123456789Z'}):compare({'operation':'pending','limit':5000},{'body':{'messages':[dict(wire,**changed)]}})
  for changed in ({'messageId':None},{'senderId':True},{'replyToMessageId':{}},{'messageId':'9223372036854775808'},{'senderId':1.5},{'messageId':9223372036854775808},{'senderId':-9223372036854777856},{'messageDate':''},{'receivedAt':'invalid'},{'processedAt':'invalid'},{'text':3}):compare({'operation':'pending','limit':5000},{'body':{'messages':[dict(wire,**changed)]}},True)
  for body in ({},None,{'messages':None},{'messages':[]}):compare({'operation':'pending','limit':-1},{'body':body})
  outcome={'id':' msg ','status':'pending','analysisJson':' {} ','appliedActionId':' claim ','appliedTargetKey':' target ','batchId':' batch ','lastError':' error ','processedAt':'2026-09-29T12:01:03.111111111+03:00'}
  compare({'operation':'mark','outcome':outcome})
  for batch in ({'id':' batch ','model':' auto ','selectedModel':' gemma-4-31b ','status':'failed','messageCount':5,'errorCount':5,'startedAt':'2026-09-29T12:01:03.111111111+03:00','finishedAt':'2026-09-29T12:01:04.222222222+03:00','error':'timed out'},{}):compare({'operation':'batch','batch':batch})
  for operation in ('countSender','countTarget'):
   for body in ({'count':42},{'count':0},{},None):compare({'operation':operation,'chat':' channel:55 ','sender':9223372036854775807,'target':' target '},{'body':body})
  for operation,extra in [('checkpoint',{'chat':'x'}),('setCheckpoint',{'chat':'x','messageId':42}),('enqueue',{'item':item}),('pending',{'limit':5}),('mark',{'outcome':outcome}),('batch',{'batch':{}}),('countSender',{'chat':'x','sender':42}),('countTarget',{'target':'x'})]:
   for response in ({'status':500,'body':'rejected'},{'disconnect':True},{'body':'broken'}):compare(dict(operation=operation,**extra),response,True)
   compare(dict(operation=operation,cancelMs=40,**extra),{'delay':.12},True)
  print(COUNT,'actual Go/native private state HTTP and signed-identity comparisons passed')
 finally:server.shutdown();server.server_close();thread.join()
