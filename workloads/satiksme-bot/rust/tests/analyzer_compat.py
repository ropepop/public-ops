"""Compare the active analyzer core against its retained Go implementation.
Synthetic messages only; optional second argument is a public catalog snapshot.
"""
import json,random,subprocess,time,sys,re
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
from analyzer_baseline import build
build()
old=ROOT/'rust/target/analyzer-go-baseline';new=Path(sys.argv[1]).resolve()
processes=[subprocess.Popen([str(p)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) for p in [old,new]]
count=0;timings=[[],[]]
def compare(q,errors=False):
 global count
 result=[]
 for index,p in enumerate(processes):
  start=time.monotonic();p.stdin.write(json.dumps(q,ensure_ascii=True,separators=(',',':'))+'\n');p.stdin.flush();result.append(json.loads(p.stdout.readline()));timings[index].append(time.monotonic()-start)
 a,b=result
 if isinstance(a,dict) and 'error' in a:
  assert 'error' in b,(q,a,b)
  for marker in ['invalid batch decision JSON','decode model response','model response had no choices','model output was truncated']:
   assert (marker in a['error'])==(marker in b['error']),(q,a,b)
  if 'finish_reason=' in a['error']:assert a['error'].split(' (finish_reason=')[1]==b['error'].split(' (finish_reason=')[1],(q,a,b)
  a=a.copy();b=b.copy();a.pop('error');b.pop('error')
 if a!=b:
  (ROOT/'rust/target/analyzer-mismatch.json').write_text(json.dumps({'q':q,'old':a,'new':b},ensure_ascii=True,indent=2))
  raise AssertionError((q.get('operation'),count,str(ROOT/'rust/target/analyzer-mismatch.json')))
 count+=1;return a
try:
 catalog={'stops':[{'id':'0167','liveId':'3426','name':'Inženieru iela','latitude':56.95122,'longitude':24.11682,'modes':['bus'],'routeLabels':['57']},{'id':'0730','liveId':'18040','name':'Matrožu iela','latitude':56.96335,'longitude':24.07984,'modes':['bus'],'routeLabels':['57']},{'id':'3011','name':'Centrāltirgus','latitude':56.94572,'longitude':24.11878},{'id':'3012','name':'Centrāltirgus','latitude':56.94541,'longitude':24.11514},{'id':'0','name':'Ķīpsala','latitude':56.94476,'longitude':24.12039},{'id':'auto','name':'Autoosta'},{'id':'station','name':'Centrālā stacija'},{'id':'other','name':'Alfa'}], 'routes':[{'label':'57','mode':'bus','name':'Abrenes iela - Ķīpsala'},{'label':'57','mode':'bus','name':'Ķīpsala - Abrenes iela'}]}
 vehicles=[{'id':'private-'+str(i),'vehicleCode':'secret-'+str(i),'mode':'bus','routeLabel':'57' if i<2 else '22','direction':'b-a' if i==0 else 'a-b','latitude':56.95118,'longitude':24.11686,'liveRowId':str(i),'stopId':'03426' if i==2 else ''} for i in range(3)]
 incidents=[{'id':'stop:3011','scope':'stop','subjectId':'3011','subjectName':'Centrāltirgus','stopId':'3011','lastReportName':'Centrāltirgus','lastReportAt':'2026-09-29T13:00:00Z','active':True},{'id':'area:other','scope':'area','subjectName':'near Alfa','lastReportName':'Alfa','lastReportAt':'2026-09-29T12:45:00+03:00','active':True}]
 texts=['','kontrole pie centralajas staacijas','стоят на центральном рынке под мостом','На инжиниеру сели в 57 в сторону кипсалы','Ķīpsala kontrole no centra','starp Inženieru un Centrāltirgus','between centraltirgus and kipsala','central market aut. 2 gaida','from center kontrole','tira cisto chisto clean','dvojke semerka devjatke','<hello> & \u2028雪','😀'*170,'ĒĀČŠŽāčēģīķļņšūž','ß ı İ ﬃ Ⅳ ² ١٢ \u0345','\u001c autoosta','контроль на вокзале','автовокзал ждут']
 for c in [None,{},catalog,{'stops':catalog['stops']+[catalog['stops'][0]],'routes':catalog['routes']}]:
  for text in texts:
   compare({'operation':'candidates','catalog':c,'vehicles':vehicles,'incidents':incidents,'text':text})
 for name in ['Ⅳ Station','²²²² stop','\u0345\u0345\u0345\u0345 stop','Straße','İstanbul','ﬃﬃﬃ Station','ϴ station']:
  compare({'operation':'candidates','catalog':{'stops':[{'id':str(i),'name':name if i==0 else 'Elsewhere'} for i in range(9)]},'text':name})
 # Independent generated public inputs cover cap/ties/matching/distance and aliases.
 random.seed(534)
 for i in range(80):
  stops=[{'id':str(j),'liveId':str(j+20),'name':random.choice(['Market','Alpha','Beta','Gamma','Centrāltirgus','Autoosta']),'latitude':56.95+random.random()/100,'longitude':24.11+random.random()/100,'modes':['bus'],'routeLabels':[str(random.randrange(1,10))]} for j in range(random.randrange(1,25))]
  compare({'operation':'candidates','catalog':{'stops':stops},'text':random.choice(texts),'vehicles':vehicles*3,'incidents':incidents})
 result=compare({'operation':'candidates','catalog':catalog,'vehicles':vehicles,'incidents':incidents,'text':'Centrāltirgus kontrole under bridge'})
 items=[{'Message':{'id':'private-id','chatId':'private-chat','senderId':9223372036854775807,'senderStableId':'private-stable','senderNickname':'private-name','messageId':9007199254740993,'replyToMessageId':9007199254740992,'messageDate':'2026-09-29T12:23:45.123456789+03:00','text':'Centrāltirgus <kontrole> & \u2028雪','analysisJson':'PRIVATE-ANALYSIS','lastError':'PRIVATE-ERROR'},'Candidates':result['candidates'],'StopDirectory':result['directory']}]
 for q in [{'operation':'prompt'},{'operation':'prompt','items':items,'incidents':incidents,'recheck':[9007199254740993]},{'operation':'prompt','items':items*2,'incidents':[],'recheck':[],'initial':{'reports':[],'ignored':[{'messageId':9007199254740993,'reason':'private reason'}]}}]:
  output=compare(q)
  for key in ('batch','location'):
   for private in ['private-chat','private-stable','private-name','PRIVATE-ANALYSIS','PRIVATE-ERROR']:
    assert private not in output[key]
 for provider in ['openrouter','google','openai','']:
  for recheck in [[],[9007199254740993]]:
   body=compare({'operation':'request','policy':provider,'items':items,'incidents':incidents,'recheck':recheck})
   assert json.loads(body)['max_tokens']==8192
 # Ranked directory clipping and duplicate name/id selection.
 many=[{'id':str(i),'name':'Alpha '+str(i),'score':i%4} for i in range(150)]
 compare({'operation':'prompt','items':[{'Message':{'messageId':1,'text':'Alpha'},'Candidates':{'stops':many},'StopDirectory':many}]})
 good={'reports':[{'id':'r1','action':'sighting','targetType':'stop','targetId':'3011','confidence':.99,'reason':'grounded','sourceMessageIds':[9007199254740993]}],'votes':[],'ignored':[],'modelMeta':{'provider':'google'}}
 raws=[json.dumps(good),'prefix ```json\n'+json.dumps(good)+'\n``` suffix','null','{}','{"reports":null,"votes":null,"ignored":null,"modelMeta":null}', '{"reports":[null],"ignored":[null],"votes":[null]}','{"ignored":[{"messageId":9223372036854775807}]}','{"ignored":[{"messageId":-9223372036854775808}]}','{"reports":[{"confidence":0.10000000000000002}]}','{"reports":[],"reports":null}','{"modelMeta":{"provider":"one"},"modelMeta":{"selectedModel":"two"}}','{"reports":[{"targetId":"one","targetId":null,"confidence":.1}]}','{"modelMeta":{"provider":"one","provider":null}}','{"unknown":1e999999}','{"ignored":[{"MeSSageID":42}]}','{"reports":[{"reason":"\\ud800"}]}','{"reports":[{"reason":"\\ud800\\udc00"}]}','{"REPORTS":[],"Votes":[],"MODELMeta":{"PROVIDER":"google"}}','{"ignored":[{"messageId":1e0}]}','{"reports":[{"confidence":"PRIVATE-SENTINEL"}]}','{"reports":[{"confidence":"bad","confidence":1}]}','{"ignored":[{"messageId":9223372036854775808}]}','{"reports":{}}','{"reports":[1]}','{"votes":[{"sourceMessageIds":[null,5]}]}','{"reports":[{"confidence":1e999}]}','[]','1','"private"','','{','{} {}','```JSON\n{}\n```','{"reports":[] trailing}']
 for raw in raws:
  compare({'operation':'decode','raw':raw})
  for finish in ['stop','length','PRIVATE-SENTINEL']:
   compare({'operation':'completion','raw':json.dumps({'model':' chosen ','usage':{'completion_tokens':8192},'choices':[{'message':{'role':'assistant','content':raw},'finish_reason':finish}]}),'requestedModel':'fallback'})
 for raw in ['null','{}','{"choices":[]}','{"choices":[null]}','{"model":null,"choices":[{"message":{"content":"null"}}]}','{"choices":[{"message":{"content":1}}]}','{"usage":{"completion_tokens":1e0}}','{"unknown":1e999}','{"choices":[],"choices":[{"message":{"content":"{}"}}]}','{"model":"A","model":null,"choices":[{"message":{"content":"{}"}}]}']:
  compare({'operation':'completion','raw':raw,'requestedModel':'fallback'})
 model_names=['models/gemma-4-31b-it','gemma-4-26b-a4b-it','gemini-2.5-pro','gemini-2.5-flash','gemini-3.0-flash-lite','gemini-pro-latest','Gemini-4-pro','models/google:auto','gemma-3-1.5b','gemma-3-1e8b','gemma-3-2147483649b','gemma-999999999999999999999-1b','gemma-5-31b_foo','gemma-5-31bfoo','gemma-5-31b漢','gemma-4-31b-live','gemma-4-31b-native audio','gemma-4-31b-tts']
 models=[{'name':name,'description':'Gem language model','supportedGenerationMethods':[' generateContent '],'inputTokenLimit':32768,'outputTokenLimit':8192,'freeTierEligible':i%3==0} for i,name in enumerate(model_names)]
 for policy in ['','gemma_parameter','gemini','verified_free','gemma_verified_free','free_rpd_parameter']:
  for i in range(30):
   compare({'operation':'models','policy':policy,'models':random.sample(models,random.randrange(len(models)+1))})
 catalog_path=Path(sys.argv[2]) if len(sys.argv)>2 else None
 if catalog_path is not None:
  actual=json.loads(catalog_path.read_text())
  for text in texts:compare({'operation':'candidates','catalog':actual,'text':text,'vehicles':vehicles,'incidents':incidents})
 print('PASS',count,'Go/native analyzer comparisons')
 print('warm median seconds',*[sorted(v)[len(v)//2] for v in timings])
finally:
 for p in processes:p.stdin.close();p.wait(timeout=5)
