"""Actual old/native model HTTP comparison; synthetic text and loopback only."""
import copy, json, subprocess, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from analyzer_baseline import build
ROOT=Path(__file__).resolve().parents[2]
OLD=build();NEW=Path(sys.argv[1]).resolve()
GOOD={'reports':[],'votes':[],'ignored':[],'modelMeta':{}}
MODELS={'models':[{'name':'models/gemma-4-31b-it','supportedGenerationMethods':['generateContent']},{'name':'models/gemma-4-26b-it','supportedGenerationMethods':['generateContent']}]}
def completion(content=None,model=''):
 return {'model':model,'choices':[{'message':{'content':json.dumps(GOOD) if content is None else content},'finish_reason':'stop'}]}
COUNT=0

def compare(name, steps, settings=None, location=False, expected=None, min_gap=0):
 global COUNT
 outcomes=[];observed=[];durations=[]
 for executable in [OLD,NEW]:
  calls=[];lock=threading.Lock();index=0
  class Handler(BaseHTTPRequestHandler):
   def log_message(self,*args):pass
   def do_GET(self):self.respond()
   def do_POST(self):self.respond()
   def respond(self):
    nonlocal index
    body=self.rfile.read(int(self.headers.get('Content-Length','0')))
    with lock:
     i=index;index+=1
     calls.append({'method':self.command,'path':self.path,'body':body.decode(),'key':self.headers.get('x-goog-api-key'),'authorization':self.headers.get('Authorization'),'contentType':self.headers.get('Content-Type'),'at':time.monotonic()})
    action=steps[min(i,len(steps)-1)]
    if callable(action):action=action(self.command,self.path,body)
    if action.get('delay'):time.sleep(action['delay'])
    if action.get('disconnect'):
     self.connection.close();return
    status=action.get('status',200);self.send_response(status)
    for key,value in action.get('headers',{}).items():self.send_header(key,value)
    body=action.get('body',MODELS if self.command=='GET' else completion())
    raw=body.encode() if isinstance(body,str) else json.dumps(body).encode()
    self.send_header('Content-Length',str(len(raw)+action.get('partial',0)));self.end_headers()
    try:self.wfile.write(raw);self.wfile.flush()
    except (BrokenPipeError,ConnectionResetError):pass
  class TestServer(ThreadingHTTPServer): request_queue_size=128
  server=TestServer(('127.0.0.1',0),Handler)
  server.daemon_threads=True;thread=threading.Thread(target=server.serve_forever,kwargs={'poll_interval':.01},daemon=True);thread.start()
  opts={'endpoint':f'http://127.0.0.1:{server.server_port}','provider':'google','model':'auto','auto':True,'apiKey':'synthetic-secret','timeoutMs':400,'attempts':1,'retryMs':10,'retryMaxMs':20}
  opts.update(settings or {})
  q={'operation':'network','network':opts,'items':[{'Message':{'messageId':1,'text':'synthetic harmless message'}}]}
  if location:q.update(initial=GOOD,recheck=[1])
  start=time.monotonic()
  try:
   p=subprocess.run([str(executable)],input=json.dumps(q)+'\n',text=True,capture_output=True,timeout=8,check=True)
   outcomes.append(json.loads(p.stdout));durations.append(time.monotonic()-start)
   with lock: captured=copy.deepcopy(calls)
   gaps=[b['at']-a['at'] for a,b in zip(captured,captured[1:])]
   if min_gap:assert all(gap>=min_gap for gap in gaps),(name,executable,gaps)
   for call in captured:call.pop('at')
   observed.append(captured)
  finally:server.shutdown();server.server_close();thread.join()
 normalized=copy.deepcopy(outcomes)
 for result in normalized:
  for item in result:
   if 'error' in item:
    # Different standard HTTP/JSON libraries retain the same typed failure boundary.
    if item.get('code','')=='model_request_failed':
     item['errorCategory']=next((p for p in ['refresh Google model selection','model name is not configured','model endpoint request failed','read model endpoint response'] if p in item['error']),'other')
    item.pop('error')
 assert normalized[0]==normalized[1],(name,outcomes)
 assert observed[0]==observed[1],(name,observed)
 if expected:expected(outcomes,observed,durations)
 COUNT+=1
 print('PASS',name,len(observed[0]),'requests',','.join(f'{v:.3f}s' for v in durations))

compare('normal batch',[{},{}])
compare('normal location',[{},{}],location=True)
compare('fixed model and blank key',[{}],{'provider':'openai','model':'fixed','auto':False,'apiKey':''})
compare('cache reused across calls',[{},{}],{'calls':3})
compare('cache refresh',[{},{}],{'calls':2,'cacheMs':20,'staleMs':100,'betweenMs':35})
compare('bounded stale cache on discovery503',[{},{},{'status':503},{}],{'calls':2,'cacheMs':20,'staleMs':300,'betweenMs':35})
compare('expired stale cache fails',[{},{},{'status':503}],{'calls':2,'cacheMs':20,'staleMs':40,'betweenMs':65})
compare('discovery pagination',[{'body':{'models':[],'nextPageToken':'second'}},{},{}])
compare('repeated token rejected',[{'body':{'models':[],'nextPageToken':'same'}}])
compare('page budget',[lambda method,path,body:{'body':{'models':[],'nextPageToken':path+'x'}}])
for raw in ['null','{}','{"models":[]}','{"models":[null]}','{"models":1}','{"models":[{"name":42}]}','{"models":[{"inputTokenLimit":1e0}]}','{"models":[],"MODELS":'+json.dumps(MODELS['models'])+'}','{"unknown":1e999,"models":'+json.dumps(MODELS['models'])+'}']:
 compare('discovery decode '+raw[:20],[{'body':raw},{}])
for status in [400,401,403,404,429,500,503]:
 compare('generation status '+str(status),[{}, {'status':status,'headers':{'x-request-id':'test-request'}},{},{}])
compare('400 invalidates next batch',[{},{'status':400},{},{}],{'calls':2})
compare('fallback unavailable restores cache',[{},{'status':429},{'body':{'models':[MODELS['models'][0]]}},{}],{'calls':2})
compare('bad output fallback',[{},{'body':completion('{')},{},{}])
compare('truncated output fallback',[{},{'body':{'choices':[{'message':{'content':'{"reports":['},'finish_reason':'length'}],'usage':{'completion_tokens':8192}}},{},{}])
compare('both outputs invalid',[{},{'body':completion('{')},{},{'body':completion('no JSON')}])
compare('invalid output then failed fallback preserves content',[{},{'body':completion('no JSON')},{},{'status':503}])
compare('stalled model fallback',[{},{'delay':.2},{},{}],{'timeoutMs':80})
compare('both models stalled',[{},{'delay':.2},{},{'delay':.2}],{'timeoutMs':80})
compare('discovery timeout',[{'delay':.2}],{'timeoutMs':60})
compare('cancel discovery',[{'delay':.2}],{'cancelMs':40})
compare('cancel generation',[{},{'delay':.2}],{'cancelMs':40})
compare('cancel fallback discovery',[{},{'body':completion('{')},{'delay':.2}],{'cancelMs':40})
compare('503 retry before fallback',[{},{'status':503},{'status':503},{'status':503},{},{}],{'attempts':3})
compare('every attempt paced',[{},{'status':503},{'status':503},{'status':503},{},{}],{'attempts':3,'delayMs':25},min_gap=.020)
compare('429 immediate fallback even with retries',[{},{'status':429},{},{}],{'attempts':3})
compare('fixed model429 retries',[{'status':429},{'status':503},{}],{'provider':'openai','model':'fixed','auto':False,'attempts':3})
compare('authoritative retryafter bounded by request deadline',[{'status':429,'headers':{'Retry-After':'1'}}],{'provider':'openai','model':'fixed','auto':False,'attempts':3,'timeoutMs':80})
compare('read interruption retries',[{'partial':10},{}],{'provider':'openai','model':'fixed','auto':False,'attempts':2})
compare('lost request transport retries',[{'disconnect':True},{}],{'provider':'openai','model':'fixed','auto':False,'attempts':2})
compare('failed transport bounded',[{'disconnect':True}],{'provider':'openai','model':'fixed','auto':False,'attempts':2})
compare('discovery response size bounded',[{'body':' '*((2<<20)+10)+json.dumps(MODELS)}])
compare('generation response size bounded',[{'body':' '*((4<<20)+10)+json.dumps(completion())}],{'provider':'openai','model':'fixed','auto':False})
compare('concurrent callers share discovery',[{},{}],{'calls':20,'concurrent':True})
compare('cancelled discovery releases owner and recovers',[{'delay':.2},{},{}],{'calls':2,'cancelMs':40,'cancelOnlyFirst':True})
compare('cancelled generation recovers same cached model',[{},{'delay':.2},{}],{'calls':2,'cancelMs':40,'cancelOnlyFirst':True})
compare('cancelled fallback restores prior selection',[{},{'body':completion('{')},{'delay':.2},{}],{'calls':2,'cancelMs':40,'cancelOnlyFirst':True})
print(f'{COUNT} actual Go/native model transport journeys passed')
