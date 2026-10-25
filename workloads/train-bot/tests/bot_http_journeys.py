#!/usr/bin/env python3
"""Check current Go bot operations using disposable loopback peers only.
Build bin/train-bot-probe with support/go_bot_probe.txt as an added-file overlay.
No live credentials, Telegram messages, or production database state.
"""
import argparse,copy,datetime as dt,http.server,json,os,pathlib,subprocess,tempfile,threading,time,urllib.parse
from zoneinfo import ZoneInfo
from runtime_journey import prepared_program
ROOT=pathlib.Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser();p.add_argument('--probe',type=pathlib.Path,default=ROOT/'bin/train-bot-probe');p.add_argument('--key',type=pathlib.Path);p.add_argument('--only',default='');a=p.parse_args()
a.probe=prepared_program(a.probe)
now=dt.datetime.now(ZoneInfo('Europe/Riga')).replace(second=0,microsecond=0);date=now.date().isoformat()
def stamp(t):return t.isoformat()
old=stamp(now-dt.timedelta(hours=1));future=stamp(now+dt.timedelta(hours=2))
def rider(user=77,lang='EN'):
 return dict(stableId=f'telegram:{user}',telegramUserId=str(user),nickname='Fixture',createdAt=old,updatedAt=old,lastSeenAt=old,settings=dict(alertsEnabled=True,alertStyle='DETAILED',language=lang,updatedAt=old),favorites=[],mutes=[],subscriptions=[])
def message(text,user=77):return {'update':{'update_id':1,'message':{'message_id':55,'from':{'id':user},'chat':{'id':user,'type':'private'},'text':text}}}
def callback(data,user=77):return {'update':{'update_id':1,'callback_query':{'id':'ack','from':{'id':user},'message':{'message_id':55,'chat':{'id':user,'type':'private'}},'data':data}}}
def train(id,names,minutes=10):
 stops=[dict(station_name=name,seq=i+1,departure_at=stamp(now+dt.timedelta(minutes=minutes+i*8)),arrival_at=stamp(now+dt.timedelta(minutes=minutes-1+i*8))) for i,name in enumerate(names)]
 return dict(id=id,service_date=date,from_station=names[0],to_station=names[-1],departure_at=stamp(now+dt.timedelta(minutes=minutes)),arrival_at=future,stops=stops)
trains=[train(f'train-{i}',['Rīga','Šķirotava','Salaspils','Ogre'],10+i) for i in range(12)]
trains += [train('reverse',['Ogre','Salaspils','Šķirotava','Rīga'],15),train('branch',['Rīga','Olaine','Jelgava'],27),train('search',[f'Priedes {i:02}' for i in range(12)],30)]
class Server(http.server.ThreadingHTTPServer):daemon_threads=True
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*args):pass
 def reply(self,value,status=200):
  b=json.dumps(value,ensure_ascii=False).encode();self.send_response(status);self.send_header('Content-Length',str(len(b)));self.send_header('Content-Type','application/json');self.end_headers()
  try:self.wfile.write(b)
  except (BrokenPipeError,ConnectionResetError):pass
 def do_GET(self):
  s=self.server;s.telegram.append(['getUpdates',urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query)])
  if s.client_mode:
   mode=s.client_mode
   if mode=='disconnect':self.close_connection=True;return
   if mode=='false':return self.reply({'ok':False,'description':'provider rejected'})
   if mode=='null':return self.reply({'ok':True,'result':None})
   if mode=='wrong-result':return self.reply({'ok':True,'result':'bad'})
   if mode=='unknown':return self.reply({'ok':True,'result':[],'future_field':{'x':1}})
   raw,status={'malformed':(b'{"ok":',200),'status':(b'x'*10000,503),'trailing':(b'{"ok":true,"result":[]} trailing',200),'partial-tail':(b'{"ok":true,"result":[]}',200)}[mode]
   self.send_response(status);self.send_header('Content-Length',str(len(raw)+(100 if mode=='partial-tail' else 0)));self.end_headers();self.wfile.write(raw);self.wfile.flush()
   if mode=='partial-tail':time.sleep(3)
   return
  if len([t for t in s.telegram if t[0]=='getUpdates'])==1:self.reply({'ok':True,'result':s.updates})
  else:time.sleep(.6);self.reply({'ok':True,'result':[]})
 def do_POST(self):
  s=self.server;body=json.loads(self.rfile.read(int(self.headers.get('Content-Length','0'))));name=urllib.parse.unquote(self.path.rsplit('/',1)[1])
  if not name.startswith('trainbot_'):
   s.telegram.append([name,body]);error=s.telegram_error.get(name)
   if error=='disconnect':self.close_connection=True;return
   if error:return self.reply({'ok':False,'description':error})
   return self.reply({'ok':True,'result':True})
  name=name.removeprefix('trainbot_');s.db_calls.append([name,copy.deepcopy(body)]);result={}
  if name==s.fail:return self.reply(s.fail_text,500)
  if name=='service_get_rider':result={'rider':s.riders.get(body[0])}
  elif name=='service_put_rider':row=json.loads(body[0]);s.riders[row['stableId']]=row
  elif name=='service_list_riders':result={'riders':list(s.riders.values())}
  elif name=='service_get_trip':result={'trip':{'id':body[0],'serviceDate':date}}
  elif name=='service_get_schedule':result={'serviceDay':{'stations':[{'id':'riga','name':'Rīga'},{'id':'ogre','name':'Ogre'}]},'trips':[]}
  elif name=='service_upsert_route_checkin':
   user,route,title,ids,at,expires=body;s.routes[user]=dict(stableId=user,userId=user.removeprefix('telegram:'),routeId=route,routeName=title,stationIds=json.loads(ids),checkedInAt=at,expiresAt=expires,isActive=True)
  elif name=='service_checkout_route_checkin':s.routes.pop(body[0],None)
  elif name=='service_get_route_checkin':result={'routeCheckIn':s.routes.get(body[0])}
  elif name=='service_list_active_route_checkins':result={'routeCheckIns':list(s.routes.values())}
  elif name=='service_list_active_checkin_users':result={'userIds':[str(r['telegramUserId']) for r in s.riders.values() if r.get('currentRide',{}).get('trainInstanceId')==body[0]]}
  elif name=='service_list_active_subscription_users':result={'userIds':[]}
  elif name=='service_list_activities':result={'activities':s.activities}
  elif name=='service_submit_report':s.submitted.append(body)
  else:s.unknown.append(name)
  self.reply(result)
def seconds_between(a,b):return (dt.datetime.fromisoformat(b.replace('Z','+00:00'))-dt.datetime.fromisoformat(a.replace('Z','+00:00'))).total_seconds()
def calls(result,method):return [body for name,body in result['telegram'] if name==method]
def methods(result):return [name for name,_ in result['telegram']]
def write_names(result):return [name for name,_ in result['writes']]
def buttons(body):return [button for row in body.get('reply_markup',{}).get('inline_keyboard',[]) for button in row]
MAIN='Open the app for incidents, departures, station search, map, and settings.'
OPEN_APP='Open the train app to follow incidents, browse departures, search stations, report sightings, and manage alert settings in one place.'
REPORT_REQUIRED='Open the map or a route station to report what you see.'
with tempfile.TemporaryDirectory(prefix='train-bot-e2e-') as temp:
 temp=pathlib.Path(temp);snapshot=temp/'schedule.json';snapshot.write_text(json.dumps({'source_version':'fixture-v1','trains':trains},ensure_ascii=False))
 key=a.key.resolve() if a.key else temp/'synthetic-rsa.pem'
 if not a.key:
  subprocess.run(['openssl','genpkey','-algorithm','RSA','-pkeyopt','rsa_keygen_bits:2048','-out',str(key)],env={'PATH':os.environ['PATH']},check=True,capture_output=True,timeout=30,umask=0o077)
  key.chmod(0o600)
 base=dict(PATH=os.environ['PATH'],TMPDIR=str(temp),GOMAXPROCS='2',HTTP_PROXY='http://127.0.0.1:1',HTTPS_PROXY='http://127.0.0.1:1',NO_PROXY='127.0.0.1,localhost',BOT_TOKEN='disposable:fixture',TRAIN_RUNTIME_SPACETIME_DATABASE='fixture',TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE=str(key),LONG_POLL_TIMEOUT='0',HTTP_TIMEOUT_SEC='2',TRAIN_WEB_ENABLED='false')
 def invoke(ops,*,lang='EN',web='https://example.test/train',available=True,enabled=True,riders=None,routes=None,telegram_error=None,fail='',poll_updates=None,client_mode=None,fail_text='disposable database failure'):
  server=Server(('127.0.0.1',0),Handler)
  server.telegram=[];server.db_calls=[];server.riders=copy.deepcopy(riders if riders is not None else {'telegram:77':rider(lang=lang)});server.routes=copy.deepcopy(routes or {});server.activities=[];server.submitted=[];server.unknown=[];server.telegram_error=telegram_error or {};server.fail=fail;server.updates=poll_updates or [];server.client_mode=client_mode;server.fail_text=fail_text
  threading.Thread(target=lambda:server.serve_forever(poll_interval=.02),daemon=True).start()
  url=f'http://127.0.0.1:{server.server_port}';inp=temp/'input.json';out=temp/'output.json';cache=temp/'cache.db';cache.unlink(missing_ok=True);out.unlink(missing_ok=True)
  inp.write_text(json.dumps(dict(base=url+'/botfixture',cache=str(cache),snapshot=str(snapshot),web=web,available=available,station_enabled=enabled,operations=ops)))
  env=dict(base,TRAIN_RUNTIME_SPACETIME_HOST=url,TRAIN_BOT_PROBE_INPUT=str(inp),TRAIN_BOT_PROBE_OUTPUT=str(out))
  command=[str(a.probe),'-test.run=^TestNativeBotProbe$']
  started=time.monotonic()
  try:
   proc=subprocess.run(command,env=env,cwd=temp,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=15)
   if proc.returncode or not out.exists():raise AssertionError(proc.stdout.decode()+proc.stderr.decode())
   result=json.loads(out.read_text());assert not server.unknown,server.unknown
   if 'error' in result:raise AssertionError(result)
   writes=[c for c in server.db_calls if c[0] in ('service_put_rider','service_upsert_route_checkin','service_checkout_route_checkin','service_submit_report')]
   assert len(result['results'])==len(ops),result
   return dict(result=result,telegram=server.telegram,writes=writes,riders=server.riders,routes=server.routes,submitted=server.submitted),time.monotonic()-started
  finally:server.shutdown();server.server_close()
 count=0
 def check(name,ops,verify,**kw):
  global count
  if a.only and a.only not in name:return
  result,elapsed=invoke(ops,**kw)
  verify(result,elapsed)
  count+=1;print(f'PASS {name}',flush=True)
 def successful(result):assert all(value=='' for value in result['result']['results']),result['result']
 def start(result,elapsed):
  successful(result);assert methods(result)==['sendMessage'] and not result['writes'],result
  body=calls(result,'sendMessage')[0];assert body['chat_id']==77
  assert [b['callback_data'] for b in buttons(body) if 'callback_data' in b]==['onboarding:agree','onboarding:how'],body
  assert [b['web_app']['url'] for b in buttons(body) if 'web_app' in b]==['https://example.test/train/app','https://example.test/train/incidents'],body
 for text in ['/start','/start@fixture hello']:check(f'menu {text}',[message(text)],start)
 def menu(result,elapsed):
  successful(result);assert methods(result)==['sendMessage'] and not result['writes'],result
  body=calls(result,'sendMessage')[0];assert body['chat_id']==77 and body['text']==OPEN_APP,body
  assert [b['web_app']['url'] for b in buttons(body) if 'web_app' in b]==['https://example.test/train/app'],body
  assert [b['url'] for b in buttons(body) if 'url' in b]==['https://t.me/vivi_kontrole_reports'],body
 check('menu opens app',[message('/menu')],menu)
 def configure(result,elapsed):
  successful(result);assert not result['writes']
  assert calls(result,'setMyCommands')==[{'commands':[{'command':'start','description':'Open vivi kontrole'},{'command':'menu','description':'Show vivi kontrole menu'},{'command':'help','description':'How to use the train app'}]}],result
  assert calls(result,'setChatMenuButton')==[{'menu_button':{'type':'web_app','text':'Open app','web_app':{'url':'https://example.test/train/app'}}}],result
  assert methods(result)==['setMyCommands','setChatMenuButton'],result
 check('configure bot commands',[{'kind':'configure'}],configure)
 def no_web(result,elapsed):
  successful(result);assert methods(result)==['setMyCommands'] and not result['writes'],result
 check('configure without web base',[{'kind':'configure'}],no_web,web='')
 def new_rider(result,elapsed):
  successful(result);assert write_names(result)==['service_put_rider'] and methods(result)==['sendMessage'],result
  row=result['riders']['telegram:77'];assert row['stableId']=='telegram:77' and row['telegramUserId']=='77'
  assert {k:row['settings'][k] for k in ('alertsEnabled','alertStyle','language')}==dict(alertsEnabled=True,alertStyle='DETAILED',language='LV'),row
  assert row['favorites']==row['mutes']==row['subscriptions']==[] and not row.get('currentRide'),row
 check('new rider initialized',[message('/start')],new_rider,riders={})
 for action,initial,wanted,texts in [
  ('alerts','EN',dict(alertsEnabled=False,alertStyle='DETAILED',language='EN'),['Settings\nAlerts: ❌ Off\nAlert style: Detailed\nLanguage: EN']),
  ('style','EN',dict(alertsEnabled=True,alertStyle='DISCREET',language='EN'),['Settings\nAlerts: ✅ On\nAlert style: Discreet\nLanguage: EN']),
  ('lang:lv','EN',dict(alertsEnabled=True,alertStyle='DETAILED',language='LV'),['Iestatījumi\nPaziņojumi: ✅ Ieslēgti\nPaziņojumu stils: Detalizēts\nValoda: LV','Iestatījumi atjaunināti.']),
  ('lang:en','LV',dict(alertsEnabled=True,alertStyle='DETAILED',language='EN'),['Settings\nAlerts: ✅ On\nAlert style: Detailed\nLanguage: EN','Settings updated.'])]:
  def settings(result,elapsed,wanted=wanted,texts=texts):
   successful(result);assert write_names(result)==['service_put_rider'],result
   assert {k:result['riders']['telegram:77']['settings'][k] for k in wanted}==wanted,result
   assert [b['text'] for b in calls(result,'sendMessage')]==texts,result
   assert methods(result)==['sendMessage']*len(texts)+['answerCallbackQuery'],result
   assert calls(result,'answerCallbackQuery')==[{'callback_query_id':'ack'}],result
  check('settings '+action,[callback('settings:'+action)],settings,lang=initial)
 def failed_settings(result,elapsed):
  assert len(result['result']['results'])==1 and result['result']['results'][0],result
  assert write_names(result)==['service_put_rider'] and result['riders']['telegram:77']['settings']['alertsEnabled'] is True,result
  assert methods(result)==['answerCallbackQuery'],result
 check('settings partial write failure',[callback('settings:alerts')],failed_settings,fail='service_put_rider')
 for error,expected in [('Bad Request: message is not modified',['editMessageText','answerCallbackQuery']),('Bad Request: message not found',['editMessageText','sendMessage','answerCallbackQuery'])]:
  def edit(result,elapsed,expected=expected):
   successful(result);assert methods(result)==expected and not result['writes'],result
   body=calls(result,'editMessageText')[0];assert body==dict(chat_id=77,message_id=55,text=MAIN),body
   assert [b['text'] for b in calls(result,'sendMessage')]==([MAIN] if 'sendMessage' in expected else []),result
  check('edit '+error,[callback('checkin:cancel')],edit,telegram_error={'editMessageText':error})
 for items,limit,expected in [(['  one  ','two'],8,['one\n\ntwo']),(['','\u2003'],7,[]),(['ā🙂'*5],6,['ā🙂']*5),(['First line\nsecond line\n'*2],22,['First line\nsecond line']*2),(['ā'*1750+'\u2003🙂next'],3500,['ā'*1750,'🙂next'])]:
  def split(result,elapsed,expected=expected):
   assert result['result']['results']==[expected] and not result['telegram'] and not result['writes'],result
  check(f'split dump {limit}',[dict(kind='split',items=items,limit=limit)],split)
 for mode in ('malformed','status','false','wrong-result','null','unknown','trailing','partial-tail','disconnect'):
  def client(result,elapsed,mode=mode):
   expected={'ok':True,'count':0} if mode in ('null','unknown','trailing','partial-tail') else {'ok':False,'bounded':True,'redacted':True}
   assert result['result']['results']==[expected] and not result['writes'],result
   assert result['telegram']==[['getUpdates',{'offset':['17'],'timeout':['1']}]],result
   if mode=='partial-tail':assert elapsed<1,elapsed
  check(f'client response {mode}',[dict(kind='client')],client,client_mode=mode)
 def ride(result,elapsed):
  successful(result);assert write_names(result)==['service_put_rider']*3,result
  rows=[json.loads(args[0]) for _,args in result['writes']]
  assert rows[0]['currentRide']['trainInstanceId']=='train-0' and not rows[1].get('currentRide'),rows
  assert rows[2]['currentRide']==rows[0]['currentRide']==result['riders']['telegram:77']['currentRide'],rows
  assert seconds_between(future,rows[0]['currentRide']['autoCheckoutAt'])==600,rows
  assert methods(result)==['editMessageText','answerCallbackQuery','sendMessage','answerCallbackQuery','sendMessage','answerCallbackQuery'],result
 check('train checkin checkout undo',[callback('checkin:train:train-0'),callback('ride:checkout'),callback('ride:undo')],ride)
 def station(result,elapsed):
  successful(result);assert write_names(result)==['service_put_rider'] and methods(result)==['editMessageText','answerCallbackQuery'],result
  active=result['riders']['telegram:77']['currentRide'];assert active['trainInstanceId']=='train-0' and active['boardingStationId']=='riga',active
 check('station checkin',[callback('checkin:station_train:train-0:riga')],station)
 def missing_train(result,elapsed):
  successful(result);assert methods(result)==['sendMessage','answerCallbackQuery'] and not result['writes'],result
  assert calls(result,'sendMessage')[0]['text']=='Train not found.',result
 check('missing train does not check in',[callback('checkin:train:missing')],missing_train)
 route_id='riga-aizkraukle-east';route_title='Rīga - Aizkraukle - Austrumi'
 for duration,expected in [('120',7200),('1',1800),('999',28800),('bad',7200)]:
  def route(result,elapsed,expected=expected):
   successful(result);assert write_names(result)==['service_upsert_route_checkin'],result
   args=result['writes'][0][1];assert args[:3]==['telegram:77',route_id,route_title],args
   assert set(json.loads(args[3]))=={'riga','skirotava','salaspils','ogre'},args
   assert seconds_between(args[4],args[5])==expected,args
   row=result['routes']['telegram:77'];assert row['routeId']==route_id and row['expiresAt']==args[5] and row['isActive'] is True,row
   clock=dt.datetime.fromisoformat(args[5].replace('Z','+00:00')).astimezone(ZoneInfo('Europe/Riga')).strftime('%H:%M')
   assert calls(result,'editMessageText')[-1]['text']==f'✅ Watching {route_title} until {clock}.',result
   assert methods(result)==['editMessageText','answerCallbackQuery']*2,result
  check(f'route watch duration {duration}',[callback(f'checkin:route_pick:{route_id}'),callback(f'checkin:route_watch:{route_id}:{duration}')],route)
 def route_checkout(result,elapsed):
  successful(result);assert result['writes']==[['service_checkout_route_checkin',['telegram:77']]] and result['routes']=={},result
  assert methods(result)==['editMessageText','answerCallbackQuery'] and calls(result,'editMessageText')[0]['text']=='Stopped watching this route.',result
 check('route checkout',[callback('checkin:route_checkout')],route_checkout,routes={'telegram:77':dict(routeId=route_id,routeName=route_title,stationIds=['riga','ogre'],checkedInAt=old,expiresAt=future,isActive=True,userId='77',stableId='telegram:77')})
 for name,data,text,kw in [('station feature disabled','checkin:prompt_station','Station check-in is disabled.',dict(enabled=False)),('unavailable timetable','checkin:start',"Route watch is temporarily unavailable because today's schedule is not loaded.",dict(available=False))]:
  def unavailable(result,elapsed,text=text):
   successful(result);assert methods(result)==['editMessageText','answerCallbackQuery'] and not result['writes'],result
   assert calls(result,'editMessageText')[0]['text']==text,result
  check(name,[callback(data)],unavailable,**kw)
 active=rider();active['currentRide']=dict(trainInstanceId='train-0',boardingStationId='riga',checkedInAt=old,autoCheckoutAt=future)
 def confirmation(result,elapsed):
  successful(result);assert not result['writes'] and not result['submitted'],result
  assert methods(result)==['sendMessage','answerCallbackQuery'],result
  assert [b['callback_data'] for b in buttons(calls(result,'sendMessage')[0])]==['report:confirm:train-0:INSPECTION_STARTED','ride:report'],result
 check('report confirmation does not submit',[callback('report:type:INSPECTION_STARTED')],confirmation,riders={'telegram:77':active})
 def no_report(result,elapsed):
  successful(result);assert not result['writes'] and not result['submitted'],result
  assert methods(result)==['sendMessage','answerCallbackQuery'] and calls(result,'sendMessage')[0]['text']==REPORT_REQUIRED,result
 check('report wrong active train rejected',[callback('report:confirm:reverse:INSPECTION_STARTED')],no_report,riders={'telegram:77':active})
 check('report requires active checkin',[callback('report:confirm:train-0:INSPECTION_STARTED')],no_report)
 def report_sent(result,elapsed):
  successful(result);assert write_names(result)==['service_submit_report'] and len(result['submitted'])==1,result
  body=result['submitted'][0];assert len(body[0])==24 and set(body[0])<=set('0123456789abcdef'),body
  assert body[1:3]==['train-0','telegram:77'] and body[-1]=='INSPECTION_STARTED',body
  assert methods(result)==['sendMessage','answerCallbackQuery'] and calls(result,'sendMessage')[0]['text']=='✅ Report sent. Thanks.',result
 check('report accepted once',[callback('report:confirm:train-0:INSPECTION_STARTED')],report_sent,riders={'telegram:77':active})
 for failure,text in [('duplicate report ignored','Already captured. No duplicate report sent.'),('report cooldown active','You can report again in 10 minute(s) for this departure.'),('disposable database failure',None)]:
  def report_rejected(result,elapsed,text=text):
   assert write_names(result)==['service_submit_report'] and not result['submitted'],result
   if text is None:
    assert result['result']['results'][0] and 'disposable database failure' in result['result']['results'][0],result
    assert methods(result)==['answerCallbackQuery'],result
   else:
    successful(result);assert methods(result)==['sendMessage','answerCallbackQuery'],result
    assert calls(result,'sendMessage')[0]['text']==text,result
  check('report rejection '+failure,[callback('report:confirm:train-0:INSPECTION_STARTED')],report_rejected,riders={'telegram:77':active},fail='service_submit_report',fail_text=failure)
 # Durable notifications and unchanged recipient priorities are covered by notification_journey.py against the real database.
 # Real poll loop advances offset before dispatch, handles duplicate/out-of-order
 # updates as before, and cancellation stops an outstanding second long poll.
 updates=[message('/health')['update'],callback('broken')['update']]
 updates[0]['update_id']=40;updates[1]['update_id']=42
 def poll(result,elapsed):
  successful(result);assert elapsed<3 and not result['writes'],result
  assert calls(result,'getUpdates')==[{'timeout':['1']},{'offset':['43'],'timeout':['1']}],result
  assert [b['text'] for b in calls(result,'sendMessage')]==['ok','Something went wrong. Please try again.'],result
  assert calls(result,'answerCallbackQuery')==[{'callback_query_id':'ack'}],result
 check('poll offset cancellation',[dict(kind='poll')],poll,poll_updates=updates)
 if not count:p.error('--only matched no bot case')
 print(json.dumps(dict(cases=count,actual_current_go=True,live_effects=False)))
