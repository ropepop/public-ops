#!/usr/bin/env python3
"""Compare actual Go/native bot operations using disposable loopback peers only.
Build the Go probe with support/go_bot_probe.txt as a Go added-file overlay,
and pass the Rust lib test executable. No live credentials or messages.
"""
import argparse,copy,datetime as dt,http.server,json,os,pathlib,re,subprocess,tempfile,threading,time,urllib.parse
from zoneinfo import ZoneInfo
p=argparse.ArgumentParser();p.add_argument('--go',required=True);p.add_argument('--rust',required=True);p.add_argument('--key',required=True);p.add_argument('--only',default='');a=p.parse_args()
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
def normalize(v):
 if isinstance(v,dict) and 'routeId' in v and 'checkedInAt' in v and 'expiresAt' in v:
  v=dict(v,expiresAt=f"<generated-route-expiry:+{seconds_between(v['checkedInAt'],v['expiresAt'])}s>")
 if isinstance(v,dict):return {k:normalize(x) for k,x in v.items() if not (k=='reply_markup' and x is None)}
 if isinstance(v,list):return [normalize(x) for x in v]
 if isinstance(v,str):
  if v.startswith('{'):
   try:return normalize(json.loads(v))
   except ValueError:pass
  if re.fullmatch(r'[0-9a-f]{24}',v):return '<random-id>'
  if re.fullmatch(r'\d{4}-\d\d-\d\dT.*(?:Z|[+-]\d\d:\d\d)',v):
   try:
    t=dt.datetime.fromisoformat(v.replace('Z','+00:00'))
    if abs((t-dt.datetime.now(dt.timezone.utc)).total_seconds())<60:return '<current-clock>'
    return t.astimezone(dt.timezone.utc).isoformat()
   except ValueError:pass
 return v
with tempfile.TemporaryDirectory(prefix='train-bot-e2e-') as temp:
 temp=pathlib.Path(temp);snapshot=temp/'schedule.json';snapshot.write_text(json.dumps({'source_version':'fixture-v1','trains':trains},ensure_ascii=False))
 base={k:v for k,v in os.environ.items() if not k.startswith(('TRAIN_','SCRAPER_','EXTERNAL_TRAINMAP','FEATURE_','REPORT_','LONG_POLL','HTTP_TIMEOUT','DATA_RETENTION','BOT_TOKEN','SINGLE_INSTANCE_LOCK','SCHEDULE_DIR'))}
 base.update(BOT_TOKEN='disposable:fixture',TRAIN_RUNTIME_SPACETIME_DATABASE='fixture',TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE=a.key,LONG_POLL_TIMEOUT='0',HTTP_TIMEOUT_SEC='2',TRAIN_WEB_ENABLED='false')
 def invoke(binary,ops,*,lang='EN',web='https://example.test/train',available=True,enabled=True,riders=None,routes=None,telegram_error=None,fail='',poll_updates=None,dump_chat=0,client_mode=None,fail_text='disposable database failure'):
  server=Server(('127.0.0.1',0),Handler);threading.Thread(target=lambda:server.serve_forever(poll_interval=.02),daemon=True).start()
  server.telegram=[];server.db_calls=[];server.riders=copy.deepcopy(riders if riders is not None else {'telegram:77':rider(lang=lang)});server.routes=copy.deepcopy(routes or {});server.activities=[];server.submitted=[];server.unknown=[];server.telegram_error=telegram_error or {};server.fail=fail;server.updates=poll_updates or [];server.client_mode=client_mode;server.fail_text=fail_text
  url=f'http://127.0.0.1:{server.server_port}';inp=temp/'input.json';out=temp/'output.json';cache=temp/'cache.db';cache.unlink(missing_ok=True);out.unlink(missing_ok=True)
  inp.write_text(json.dumps(dict(base=url+'/botfixture',cache=str(cache),snapshot=str(snapshot),web=web,available=available,station_enabled=enabled,operations=ops,dump_chat=dump_chat)))
  env=dict(base,TRAIN_RUNTIME_SPACETIME_HOST=url,TRAIN_BOT_PROBE_INPUT=str(inp),TRAIN_BOT_PROBE_OUTPUT=str(out))
  command=[binary,'-test.run=^TestNativeBotProbe$'] if binary==a.go else [binary,'--exact','bot::tests::probe','--nocapture']
  started=time.monotonic()
  try:
   proc=subprocess.run(command,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=15)
   if proc.returncode or not out.exists():raise AssertionError(proc.stdout.decode()+proc.stderr.decode())
   result=json.loads(out.read_text());assert not server.unknown,server.unknown
   if 'error' in result:raise AssertionError(result)
   writes=[c for c in server.db_calls if c[0] in ('service_put_rider','service_upsert_route_checkin','service_checkout_route_checkin','service_submit_report')]
   for name,args in writes:
    if name=='service_upsert_route_checkin':
     clock=dt.datetime.fromisoformat(args[-1].replace('Z','+00:00')).astimezone(ZoneInfo('Europe/Riga')).strftime('%H:%M')
     expected=[result['catalog'][lang]['route_checkin_started']%(args[2],clock) for lang in ('EN','LV')]
     matches=[call[1] for call in server.telegram if call[0]=='editMessageText' and call[1]['text'] in expected]
     assert len(matches)==1,('route expiry presentation',server.telegram)
     matches[0]['text']=matches[0]['text'].replace(clock,'<verified-expiry-clock>')
     args[-1]=f"<generated-route-expiry:+{seconds_between(args[-2],args[-1])}s>"
   return normalize(dict(result=result,telegram=server.telegram,writes=writes,riders=server.riders,routes=server.routes)),time.monotonic()-started
  finally:server.shutdown();server.server_close()
 count=0
 def check(name,ops,**kw):
  global count
  if a.only and a.only not in name:return
  g,gt=invoke(a.go,ops,**kw);r,rt=invoke(a.rust,ops,**kw)
  if g!=r:
   destination=pathlib.Path('/tmp/train-bot-parity/diff.json');destination.parent.mkdir(exist_ok=True);destination.write_text(json.dumps(dict(case=name,go=g,rust=r),ensure_ascii=False,indent=2));raise AssertionError(f'{name}: {destination}')
  if name=='client response partial-tail':assert gt<1 and rt<1,(gt,rt)
  if name=='poll offset cancellation':assert gt<3 and rt<1,(gt,rt)
  count+=1;print(f'PASS {name}',flush=True);return g
 for lang in ('EN','LV'):
  for text in ['/start','/start@fixture hello','/menu','/help','/health','/info','/incidents','','unknown']:check(f'{lang} message {text!r}',[message(text)],lang=lang)
  for data in ['broken','onboarding:agree','onboarding:how','settings:menu','settings:alerts','settings:style','settings:lang:lv','settings:lang:en','checkin:start','checkin:find:time','checkin:window:now','checkin:window_page:today:999','checkin:prompt_station','checkin:prompt_route_origin','checkin:prompt_route_dest','checkin:cancel','checkin:route_pick:missing','checkin:route_checkout','ride:refresh','report:prompt:train-0']:check(f'{lang} callback {data}',[callback(data)],lang=lang)
 for term in ['Rīga','ri','Priedes','Priedes 03','absent','']:check(f'station search {term!r}',[callback('checkin:prompt_station'),message(term)])
 check('search pagination',[callback('checkin:prompt_station'),message('Priedes'),callback('checkin:results_page:8'),callback('checkin:results_page:999'),callback('checkin:results_page:-1')])
 check('route search and favorite toggle',[callback('checkin:prompt_route_origin'),message('Rīga'),message('Ogre'),callback('checkin:favorite_toggle:riga:ogre'),callback('checkin:find:favorites'),callback('checkin:favorite_open:riga:ogre'),callback('checkin:favorite_toggle:riga:ogre')])
 check('train checkin checkout undo',[callback('checkin:train:train-0'),callback('ride:refresh'),callback('ride:checkout'),callback('ride:undo')])
 check('station checkin',[callback('checkin:station_train:train-0:riga'),callback('ride:mute:30:train-0')])
 check('route train checkin',[callback('checkin:route_origin:riga'),callback('checkin:route_train:train-0')])
 for data in ['checkin:station_train:missing:riga','checkin:station_train:train-0:missing','checkin:train:missing','checkin:route_train:missing','checkin:results_page:9','checkin:favorite_toggle']:check(data,[callback(data)])
 check('station feature disabled',[callback('checkin:prompt_station'),message('Rīga')],enabled=False)
 check('unavailable timetable',[callback('checkin:start'),callback('checkin:window:today'),callback('checkin:prompt_station'),message('Rīga')],available=False)
 check('no web base',[message('/start'),message('/menu')],web='')
 check('edit unchanged no duplicate send',[callback('checkin:cancel')],telegram_error={'editMessageText':'Bad Request: message is not modified'})
 check('edit failed sends fallback',[callback('checkin:cancel')],telegram_error={'editMessageText':'Bad Request: message not found'})
 check('new rider initialized',[message('/start')],riders={})
 check('configure bot commands',[{'kind':'configure'}])
 for items,limit in [(["  one  ","two"],8),(["", "\u2003"],7),(["ā🙂"*30],13),(["First line\nsecond line\n"*10],22),(["ā"*1750+"\u2003🙂next"],3500)]:
  check(f'split dump {limit} {len(items[0])}',[dict(kind='split',items=items,limit=limit)])
 check('dump batching',[dict(kind='ride',train='train-0',signal='INSPECTION_STARTED',now=stamp(now),reporter=84),dict(kind='ride',train='train-1',signal='INSPECTION_ENDED',now=stamp(now),reporter=84),dict(kind='dump_run')],dump_chat=-500)
 result=check('dump lost acknowledgement no retry',[dict(kind='ride',train='train-0',signal='INSPECTION_STARTED',now=stamp(now),reporter=84),dict(kind='dump_run')],dump_chat=-500,telegram_error={'sendMessage':'disconnect'})
 if result:assert len([c for c in result['telegram'] if c[0]=='sendMessage'])==1
 for mode in ('malformed','status','false','wrong-result','null','unknown','trailing','partial-tail','disconnect'):
  check(f'client response {mode}',[dict(kind='client')],client_mode=mode)
 entry=check('route watch choose',[callback('checkin:start')])
 if entry:
  route_id=entry['telegram'][0][1]['reply_markup']['inline_keyboard'][0][0]['callback_data'].split(':',2)[2]
  for duration,expected in [('120',7200),('1',1800),('999',28800),('bad',7200)]:
   result=check(f'route watch duration {duration}',[callback(f'checkin:route_pick:{route_id}'),callback(f'checkin:route_watch:{route_id}:{duration}')])
   assert result['writes'][-1][1][-1]==f'<generated-route-expiry:+{float(expected)}s>'
 active=rider();active['currentRide']=dict(trainInstanceId='train-0',boardingStationId='riga',checkedInAt=old,autoCheckoutAt=future)
 check('report active confirmation',[callback('ride:report'),callback('report:confirm:train-0:INSPECTION_STARTED')],riders={'telegram:77':active})
 check('report wrong active train rejected',[callback('report:confirm:reverse:INSPECTION_STARTED')],riders={'telegram:77':active})
 for failure in ['duplicate report ignored','report cooldown active','disposable database failure']:
  check(f'report rejection {failure}',[callback('report:confirm:train-0:INSPECTION_STARTED')],riders={'telegram:77':active},fail='service_submit_report',fail_text=failure)
 check('settings partial write failure',[callback('settings:alerts')],fail='service_put_rider')
 # Notifications exercise recipient priorities and suppressions, through actual HTTP.
 people={f'telegram:{i}':rider(i,'LV' if i==83 else 'EN') for i in range(77,89)}
 for i,tid in [(77,'train-0'),(78,'reverse'),(81,'train-0'),(82,'train-0'),(83,'train-0'),(84,'train-0'),(85,'branch')]:people[f'telegram:{i}']['currentRide']=dict(trainInstanceId=tid,boardingStationId='',checkedInAt=old,autoCheckoutAt=future)
 people['telegram:81']['mutes']=[dict(trainInstanceId='train-0',mutedUntil=future,createdAt=old)]
 people['telegram:82']['settings']['alertsEnabled']=False
 people['telegram:83']['settings']['alertStyle']='DISCREET'
 for i,destination in [(79,'ogre'),(87,'ogre'),(88,'jelgava')]:people[f'telegram:{i}']['favorites']=[dict(fromStationId='riga',fromStationName='Rīga',toStationId=destination,toStationName=destination,createdAt=old)]
 people['telegram:86']['subscriptions']=[dict(trainInstanceId='train-0',expiresAt=future,createdAt=old)]
 watched={f'telegram:{i}':dict(stableId=f'telegram:{i}',userId=str(i),routeId='ogre',routeName='Ogre',stationIds=['riga','skirotava','salaspils','ogre'],checkedInAt=old,expiresAt=future,isActive=True) for i in (80,87)}
 for signal in ('INSPECTION_STARTED','INSPECTION_IN_MY_CAR','INSPECTION_ENDED','unknown'):
  result=check(f'notification ride {signal}',[dict(kind='ride',train='train-0',signal=signal,now=stamp(now),reporter=84)],riders=people,routes=watched)
  if result:assert [call[1]['chat_id'] for call in result['telegram'] if call[0]=='sendMessage']==[77,78,79,80,83,87]
 event=dict(id='fixture-sighting',stationId='riga',stationName='Rīga',createdAt=stamp(now),matchedTrainInstanceId='train-0')
 for tid in ('train-0','missing',None):
  candidate=dict(event,matchedTrainInstanceId=tid)
  check(f'notification sighting {tid}',[dict(kind='sighting',event=candidate,now=stamp(now),reporter=84)],riders=people,routes=watched)
 check('notification muted/database read failure',[dict(kind='ride',train='train-0',signal='INSPECTION_STARTED',now=stamp(now),reporter=84)],riders=people,routes=watched,fail='service_get_rider')
 check('notification lost acknowledgement no retry',[dict(kind='ride',train='train-0',signal='INSPECTION_STARTED',now=stamp(now),reporter=84)],riders=people,routes=watched,telegram_error={'sendMessage':'disconnect'})
 check('notification no web base',[dict(kind='ride',train='train-0',signal='INSPECTION_STARTED',now=stamp(now),reporter=84)],riders=people,routes=watched,web='')
 # Real poll loop advances offset before dispatch, handles duplicate/out-of-order
 # updates as before, and cancellation stops an outstanding second long poll.
 updates=[message('/health')['update'],callback('broken')['update']]
 updates[0]['update_id']=40;updates[1]['update_id']=42
 result=check('poll offset cancellation',[dict(kind='poll')],poll_updates=updates)
 if result:
  polls=[call[1] for call in result['telegram'] if call[0]=='getUpdates'];assert polls==[{'timeout':['1']},{'offset':['43'],'timeout':['1']}]
 print(json.dumps(dict(cases=count,actual_go_native_parity=True,catalog_entries_per_language=435,live_effects=False)))
