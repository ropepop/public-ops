#!/usr/bin/env python3
"""Current decision admission, source ownership, location and retry-state contracts."""
import copy,json,select,subprocess,sys
from pathlib import Path
from build_probes import build

def main():
 binary=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else build('decision')
 process=subprocess.Popen([str(binary)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True);count=0
 def call(operation,**q):
  nonlocal count
  process.stdin.write(json.dumps(dict(operation=operation,**q))+'\n');process.stdin.flush();assert select.select([process.stdout],[],[],10)[0],operation
  line=process.stdout.readline();assert line,(operation,process.poll());count+=1;return json.loads(line)
 try:
  for text,clear in [('clean',True),('tīrs',True),('nav kontrolieru',True),('нет контроля',True),('dirty clean',False),('clean netīrs',False),('nothing',False),('',False)]:
   value=call('text',text=text,base=100,confidence=.9,decision={'action':'cleared','targetType':'area'},clean=True)
   assert value['clear']==clear and value['actionThreshold']==.94 and value['reportThreshold']==.8 and value['radius']==250,(text,value)
  for confidence,wanted in [(.879999,500),(.88,250),(.939999,250),(.94,100)]:assert call('text',base=100,confidence=confidence)['radius']==wanted
  for base,wanted in [(-1,250),(0,250),(999,500)]:assert call('text',base=base,confidence=1)['radius']==wanted
  value=call('text',text='  A  B\nSnow ',area={'anchors':[' A  B ','','雪']},decision={'action':'denial','targetType':'report'},clean=True)
  assert value['description']=='A B Snow' and value['public']=='near A B / 雪' and value['voteThreshold']==.9
  assert call('text',text='🧪'*162)['description']=='🧪'*157+'...'
  for minimum,action,kind,clean,wanted in [(.7,'sighting','stop',False,(.7,.7,.7)),(.95,'sighting','stop',False,(.95,.95,.95)),(.7,'cleared','stop',False,(.94,.94,.94)),(.95,'cleared','stop',False,(.95,.95,.95)),(.95,'cleared','area',False,(.95,.8,.95)),(.95,'denial','report',True,(.95,.95,.9))]:
   row=call('text',minimum=minimum,decision={'action':action,'targetType':kind},clean=clean)
   assert tuple(row[k] for k in ('actionThreshold','reportThreshold','voteThreshold'))==wanted,(minimum,row)
  c={'stops':[{'id':'s1','name':'Market','score':20}], 'vehicles':[{'id':'scope:bus57','mode':'bus','score':22}], 'areas':[{'id':'area1','label':'Market area','latitude':56.95,'longitude':24.12,'radiusMeters':100,'description':'PRIVATE-MESSAGE','score':23}], 'incidents':[{'id':'stop:s1','score':1}]}
  for kind,identifier in [('stop','s1'),('vehicle','scope:bus57'),('area','area1'),('incident','stop:s1')]:
   value=call('normalize',decision={'action':' SIGHTING ','targetType':' '+kind.upper()+' ','targetId':' '+identifier+' ','confidence':.85},candidates=c)
   assert value['decision']=={'action':'sighting','targetType':kind,'targetId':identifier,'confidence':.85} and 'value' in value['target'],value
   assert 'PRIVATE-MESSAGE' not in value['target']['value']['dedupeKey']
   assert json.loads(value['wire'])==value['decision']
  for decision,marker in [({'action':'bad'},'unsupported action'),({'action':'sighting','targetType':'bad'},'unsupported target type'),({'action':'sighting','targetType':'stop'},'missing target id')]:assert marker in call('normalize',decision=decision)['error']
  assert 'error' in call('normalize',decision={'action':'sighting','targetType':'stop','targetId':'absent'},candidates=c)['target']
  assert call('normalize',decision={'action':'ignore','targetType':'stop','targetId':'s1'})['decision']['targetType']=='none'
  items=[{'Message':{'messageId':10+i,'senderId':77,'text':text,'messageDate':'2026-09-29T13:00:00Z'},'Candidates':copy.deepcopy(c)}for i,text in enumerate(['kontrole','clean','57 bus kontrole'])]
  for ids,expected in [([10],[10]),([10,10,12],[10,12])]:
   value=call('context',items=items,sourceIds=ids);assert [row['Message']['messageId'] for row in value['sources']['value']['sources']]==expected
  for ids in ([],[99]):assert 'error' in call('context',items=items,sourceIds=ids)['sources']
  for batch,valid in [({},True),({'reports':[{'sourceMessageIds':[10]}],'votes':[{'sourceMessageIds':[11]}],'ignored':[{'messageId':12}]},True),({'reports':[{'sourceMessageIds':[]}]},False),({'votes':[{'sourceMessageIds':[]}]},False),({'reports':[{'sourceMessageIds':[10,10]}]},False),({'reports':[{'sourceMessageIds':[10]}],'ignored':[{'messageId':10}]},False),({'ignored':[{'messageId':99}]},False)]:
   assert ('value' in call('context',items=items,batch=batch)['valid'])==valid,batch
  assert 'error' in call('context',items=items+[items[0]])['valid']
  for left,right,reply,wanted in [(1,1,0,True),(0,1,0,False),(1,-1,0,False),(0,0,8,True)]:
   sources=[{'Message':{'messageId':9,'replyToMessageId':reply},'Candidates':{'stops':[{'id':' shared ','score':left}]}}]
   value=call('context',items=sources,decision={'action':'cleared','targetType':'report','targetId':'r'},refs={'r':{'sourceMessageIds':[8],'SourceCandidates':{'stops':[{'id':'shared','score':right}]}}})
   assert value['grounded']==wanted,(left,right,reply,value)
  for field,kind,identifier in [('vehicles','vehicle','v'),('areas','area','a'),('stops','stop','s')]:
   for score,wanted in [(19,None),(20,{'action':'sighting','targetType':kind,'targetId':identifier,'confidence':.9,'reason':'fallback for omitted transport signal'})]:
    source={'Message':{'messageId':1,'text':'kontrole'},'Candidates':{field:[{'id':identifier,'name':'Market','score':score}]}}
    assert call('context',items=[source])['fallbacks']==[wanted],(field,score)
   source['Message']['text']='clean';assert call('context',items=[source])['fallbacks']==[None]
  for status,other,wanted in [('applied',15,True),('dry_run',15,True),('applied',16,False),('failed',15,False),('ignored',15,False)]:
   neighborhood=[{'Message':{'messageId':10}},{'Message':{'messageId':other}}]
   assert call('context',items=neighborhood,outcomes={str(other):{'status':status}})['omitted']==[wanted,False],(status,other)
  for at,wanted in [('2026-09-29T13:15:00Z',True),('2026-09-29T13:15:00.000000001Z',False)]:
   neighborhood=[{'Message':{'messageId':10,'messageDate':'2026-09-29T13:00:00Z'}},{'Message':{'messageId':1000,'messageDate':at}}]
   assert call('context',items=neighborhood,outcomes={'1000':{'status':'applied'}})['omitted']==[wanted,False],at
  neighborhood[0]['Message']['replyToMessageId']=1000
  assert call('context',items=neighborhood,outcomes={'1000':{'status':'applied'}})['omitted']==[True,False]
  batch={'reports':[{'id':'r1','action':'sighting','targetType':'stop','targetId':'s1','confidence':.85,'sourceMessageIds':[10]}],'ignored':[{'messageId':11,'reason':'location unclear'}],'modelMeta':{'provider':'fixture'}}
  reasoned={'reports':[{'id':'r2','action':'sighting','targetType':'area','targetId':'area1','sourceMessageIds':[10,10,12,999]}],'votes':[{'action':'confirmation','targetType':'incident','targetId':'stop:s1','sourceMessageIds':[11]}],'ignored':[{'messageId':12,'reason':'unclear'},{'messageId':999,'reason':'outside'}]}
  value=call('location',items=items,batch=batch,reasoned=reasoned,recheck=[10,11,12]);merged=value['merged']
  assert value['ids']==[10,11,12] and value['recheck']==[10,11,12],value
  assert [v['id'] for v in merged['reports']]==['r2'] and merged['reports'][0]['sourceMessageIds']==[10,12] and merged['reports'][0]['reason']=='location deduction'
  assert merged['votes'][0]['sourceMessageIds']==[11] and merged['ignored']==[{'messageId':12,'reason':'location deduction: unclear'}] and merged['modelMeta']==batch['modelMeta']
  assert 'more than once' in call('context',items=items,batch=merged)['valid']['error'],'merged conflicting decisions must be rejected before effects'
  many=copy.deepcopy(items[:1]);many[0]['Candidates']={field:[dict(template,id=str(i))for i in range(30)]for field,template in [('stops',c['stops'][0]),('vehicles',c['vehicles'][0]),('areas',c['areas'][0]),('incidents',c['incidents'][0])]}
  selected=call('location',items=many,batch={})['items'][0]['Candidates'];assert {field:len(selected[field])for field in ('stops','vehicles','areas','incidents')}=={'stops':12,'vehicles':12,'areas':10,'incidents':12}
  for raw,wanted in [('',{'processingAttempt':2}),('{}',{'processingAttempt':2}),('{"x":1}',{'x':1,'processingAttempt':2})]:assert json.loads(call('state',raw=raw,attempt=2)['attemptJson'])==wanted
  for raw in ('null','[]','bad private input'):assert call('state',raw=raw,attempt=2)['attemptJson']==raw
  for attempts,wanted in [(0,0),(1,1),(3,2),(4,2)]:
   value=call('state',message={'senderId':77,'attempts':attempts,'appliedActionId':' chat-action-legacy '});assert value['attempts']==wanted and value['next']==wanted+1 and value['user']=={'value':77}
  assert call('state',message={'senderId':77,'attempts':9,'analysisJson':'{"processingAttempt":3}'})['attempts']==3
  for sender in (0,-1):assert 'error' in call('state',message={'senderId':sender})['user']
  print(f'PASS {count} current decision admission, source ownership, location and persisted retry contracts')
 finally:
  process.stdin.close();process.wait(timeout=5);assert process.returncode==0 and not process.stderr.read()
if __name__=='__main__':main()
