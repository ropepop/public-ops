#!/usr/bin/env python3
"""Current analyzer candidates, privacy, typed JSON and model-selection contracts."""
import json,select,subprocess,sys
from pathlib import Path
from build_probes import build

def main():
 binary=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else build('analyzer')
 p=subprocess.Popen([str(binary)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True);count=0
 def call(q):
  nonlocal count
  p.stdin.write(json.dumps(q,ensure_ascii=True)+'\n');p.stdin.flush();assert select.select([p.stdout],[],[],8)[0],q
  line=p.stdout.readline();assert line,(q,p.poll());count+=1;return json.loads(line)
 try:
  catalog={'stops':[{'id':'s2','name':'Centrāltirgus','latitude':56.95,'longitude':24.12},{'id':'s1','name':'Autoosta'},{'id':'s2','name':'Duplicate'},{'id':'','name':'Missing ID'},{'id':'s3','name':'Centrālā stacija'}]}
  value=call({'operation':'candidates','catalog':catalog,'text':'контроль на центральном рынке'})
  assert value['directory']==[{'id':'s1','name':'Autoosta'},{'id':'s2','name':'Centrāltirgus'},{'id':'s3','name':'Centrālā stacija'}],value
  assert value['candidates']['stops'][0]['id']=='s2',value
  for text,wanted in [('bus terminal','s1'),('контроль на вокзале','s3'),('central market kontrole','s2')]:
   assert call({'operation':'candidates','catalog':catalog,'text':text})['candidates']['stops'][0]['id']==wanted,text
  grounding={'stops':[{'id':'a','name':'Market','latitude':56.95,'longitude':24.12},{'id':'b','name':'Station','latitude':56.952,'longitude':24.122}]}
  generated=call({'operation':'candidates','text':'kontrole bus 3 between Market and Station','catalog':grounding,'vehicles':[{'id':'bus:3:77','mode':'bus','routeLabel':'3','direction':'out','stopId':'a','stopName':'Market','liveRowId':'77','latitude':56.95,'longitude':24.12}],'incidents':[{'id':'stop:a','scope':'stop','subjectId':'a','subjectName':'Market','stopId':'a'},{'id':'stop:unrelated','subjectName':'Unrelated'}]})['candidates']
  vehicle=generated['vehicles'][0]
  assert {k:vehicle[k] for k in ('id','mode','routeLabel','matchedStopId','matchedStopName','latitude','longitude')}=={'id':'live:bus:3:out:77','mode':'bus','routeLabel':'3','matchedStopId':'a','matchedStopName':'Market','latitude':56.95,'longitude':24.12}
  areas={row['id']:row for row in generated['areas']};assert set(areas)=={'between:a:b','near:a','near:b'}
  assert areas['between:a:b']['anchors']==['Market','Station'] and areas['between:a:b']['radiusMeters']==250
  assert abs(areas['between:a:b']['latitude']-56.951)<1e-10 and abs(areas['between:a:b']['longitude']-24.121)<1e-10
  assert areas['near:a']['latitude']==56.95 and areas['near:a']['longitude']==24.12 and areas['near:a']['anchors']==['Market']
  assert [{k:row[k] for k in ('id','scope','subjectId','subjectName','stopId')} for row in generated['incidents']]==[{'id':'stop:a','scope':'stop','subjectId':'a','subjectName':'Market','stopId':'a'}]
  many={'stops':[{'id':str(i),'name':'Alpha '+str(i),'latitude':56.95,'longitude':24.12} for i in range(150)]}
  value=call({'operation':'candidates','catalog':many,'text':'Alpha'})
  assert len(value['directory'])==150 and len(value['candidates']['stops'])==8 and len(value['candidates'].get('areas',[]))<=6
  message={'id':'PRIVATE-ID','chatId':'PRIVATE-CHAT','senderId':77,'senderStableId':'PRIVATE-STABLE','senderNickname':'PRIVATE-NAME','messageId':9007199254740993,'replyToMessageId':9007199254740992,'messageDate':'2026-09-29T12:23:45.123456789+03:00','text':'Synthetic <&> 雪','analysisJson':'PRIVATE-ANALYSIS','lastError':'PRIVATE-ERROR'}
  items=[{'Message':message,'Candidates':{'stops':[{'id':'s2','name':'Centrāltirgus','score':20}]},'StopDirectory':value['directory']}]
  prompts=call({'operation':'prompt','items':items,'recheck':[message['messageId']]})
  for key in ('batch','location'):
   assert not any(secret in prompts[key] for secret in ('PRIVATE-ID','PRIVATE-CHAT','PRIVATE-STABLE','PRIVATE-NAME','PRIVATE-ANALYSIS','PRIVATE-ERROR'))
   payload=json.loads(prompts[key]);actual=payload['messages'][0]
   assert actual['messageId']==message['messageId'] and actual['replyToMessageId']==message['replyToMessageId'] and actual['text']==message['text']
   assert set(actual)==({'messageId','replyToMessageId','text','candidates'} if key=='batch' else {'messageId','replyToMessageId','text','candidates','messageDate','recheck'}),actual
   assert len(payload['stopDirectory'])<=120
  location=json.loads(prompts['location']);assert location['messages'][0]['messageDate']=='2026-09-29T09:23:45Z' and location['messages'][0]['recheck'] is True
  for provider in ('openrouter','google','openai',''):
   for recheck in ([],[message['messageId']]):
    request=json.loads(call({'operation':'request','policy':provider,'items':items,'recheck':recheck}))
    assert request['model']=='configured' and request['max_tokens']==8192 and request['temperature']==0
    assert [v['role'] for v in request['messages']]==['system','user']
    schema=request['response_format'];assert schema['type']=='json_schema' and schema['json_schema']['strict'] is True
    assert schema['json_schema']['name']==('satiksme_location_deduction' if recheck else 'satiksme_chat_analyzer_batch')
    assert request.get('provider')==({'require_parameters':True} if provider=='openrouter' else None)
  empty={'reports':[],'votes':[],'ignored':[],'modelMeta':{}}
  for raw in ('{}','null','{"reports":null,"votes":null,"ignored":null,"modelMeta":null}','prefix ```json\n{}\n``` suffix'):
   assert call({'operation':'decode','raw':raw})==empty,raw
  good={'reports':[{'id':'r1','action':'sighting','targetType':'stop','targetId':'s2','confidence':.99,'reason':'grounded','sourceMessageIds':[9007199254740993]}],'votes':[],'ignored':[],'modelMeta':{'provider':'google'}}
  assert call({'operation':'decode','raw':json.dumps(good)})==good
  assert call({'operation':'decode','raw':'{"reports":[],"REPORTS":null}'})==empty
  for raw in ('[]','1','"private"','','{','{"reports":{}}','{"reports":[1]}','{"reports":[{"confidence":"PRIVATE-SENTINEL"}]}','{"reports":[{"confidence":"bad","confidence":1}]}','{"ignored":[{"messageId":1e0}]}','{"ignored":[{"messageId":9223372036854775808}]}','{"reports":[{"confidence":1e999}]}'):
   value=call({'operation':'decode','raw':raw});assert value=={'error':'invalid batch decision JSON: invalid JSON or field type'},(raw,value)
  for finish in ('stop','length','PRIVATE-SENTINEL'):
   body={'model':' chosen ','usage':{'completion_tokens':8192},'choices':[{'message':{'content':json.dumps(good)},'finish_reason':finish}]}
   value=call({'operation':'completion','raw':json.dumps(body),'requestedModel':'fallback'})
   assert value['selected']=='chosen' and value['decision']==(good|{'modelMeta':{'provider':'google','selectedModel':'chosen'}}) and 'error' not in value
   body['choices'][0]['message']['content']='{'
   value=call({'operation':'completion','raw':json.dumps(body),'requestedModel':'fallback'})
   assert value['content']=='{' and value['selected']=='chosen' and 'content_bytes=1 completion_tokens=8192' in value['error']
   assert ('model output was truncated' in value['error'])==(finish=='length') and 'PRIVATE-SENTINEL' not in value['error']
  for raw,marker in [('null','model response had no choices'),('{}','model response had no choices'),('{"choices":[]}','model response had no choices'),('{"choices":[{"message":{"content":1}}]}','decode model response')]:
   value=call({'operation':'completion','raw':raw,'requestedModel':'fallback'});assert marker in value['error'] and value['selected']=='fallback'
  models=[{'name':name,'supportedGenerationMethods':[' generateContent '],'freeTierEligible':free} for name,free in [('models/gemma-4-31b-it',True),('gemma-4-26b-it',True),('gemini-2.5-pro',False),('gemma-4-99b-live',True),('gemma-4-99b-tts',True)]]
  for policy,wanted in [('gemma_parameter','models/gemma-4-31b-it'),('gemini','gemini-2.5-pro'),('gemma_verified_free','models/gemma-4-31b-it')]:
   for rows in (models,list(reversed(models))):
    value=call({'operation':'models','policy':policy,'models':rows});assert value['ok'] and value['model']['name']==wanted,(policy,value)
  assert call({'operation':'models','policy':'gemini_verified_free','models':models})['ok'] is False
  print(f'PASS {count} current analyzer candidate, prompt privacy, typed decode and selection contracts')
 finally:
  p.stdin.close();p.wait(timeout=5);assert p.returncode==0 and not p.stderr.read()
if __name__=='__main__':main()
