#!/usr/bin/env python3
"""Actual old/new analyzer decision rules; synthetic private inputs, no network."""
import copy,io,json,os,random,select,subprocess,sys,tarfile,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
BASELINE='1e5b09bd'
def command(args,**kw):
 r=subprocess.run(args,capture_output=True,**kw)
 if r.returncode:raise AssertionError(r.stderr.decode()[-4000:])
 return r.stdout

def main():
 processes=[];count=0
 with tempfile.TemporaryDirectory(prefix='satiksme-decisions-') as temporary:
  p=Path(temporary).resolve();archive=command(['git','archive',BASELINE,'workloads/satiksme-bot','workloads/shared-go'],cwd=ROOT.parents[1])
  with tarfile.open(fileobj=io.BytesIO(archive))as tar:tar.extractall(p,filter='data')
  oldroot=p/'workloads/satiksme-bot';overlay=p/'overlay.json';overlay.write_text(json.dumps({'Replace':{str(oldroot/'internal/chatanalyzer/decision_probe_test.go'):str(ROOT/'rust/tests/support/decision_probe.go.txt')}}))
  command(['go','test','-c','-vet=off','-overlay',str(overlay),'-o',str(p/'old'),'./internal/chatanalyzer'],cwd=oldroot,env=os.environ|{'GOARCH':'amd64','CGO_ENABLED':'0'})
  command(['cargo','build','--locked','--manifest-path',str(ROOT/'rust/Cargo.toml'),'--features','server','--example','decision_probe','-j1'])
  env={'PATH':os.environ['PATH'],'HTTP_PROXY':'http://127.0.0.1:1','HTTPS_PROXY':'http://127.0.0.1:1','NO_PROXY':'127.0.0.1,localhost'}
  processes=[subprocess.Popen(args,cwd=p,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)for args in [[str(p/'old'),'-test.run=^TestDecisionProbe$'],[str(ROOT/'rust/target/debug/examples/decision_probe')]]]
  def normalize(result):
   # Go ranges a map when appending new ignored decisions. Their order is not
   # defined; the surrounding selected reports/votes and source order are exact.
   if isinstance(result,dict)and'merged'in result and result['merged'].get('ignored'):
    result['merged']['ignored'].sort(key=lambda x:x['messageId'])
   return result
  def compare(q):
   nonlocal count
   replies=[]
   for proc in processes:
    proc.stdin.write(json.dumps(q,ensure_ascii=True,separators=(',',':'))+'\n');proc.stdin.flush()
    assert select.select([proc.stdout],[],[],20)[0],('helper timeout',q['operation'])
    line=proc.stdout.readline()
    if not line:raise AssertionError(proc.stderr.read())
    try:replies.append(normalize(json.loads(line)))
    except ValueError:raise AssertionError(line)
   if replies[0]!=replies[1]:
    path=ROOT/'rust/target/decision-mismatch.json';path.write_text(json.dumps({'query':q,'go':replies[0],'rust':replies[1]},ensure_ascii=True,indent=2))
    raise AssertionError((count,q['operation'],str(path)))
   count+=1;return replies[0]
  try:
   texts=['','kontrole pie tirgus','dirty clean','нет контроля','чисто','nav kontrolieru','tīrs','izkāpa','nothing','2e rpp waiting','🧪'*162,'  <private>\t<&> 雪\u2028\u2029 ','\u001c control','Straße İ Ⅳ','clean netīrs']
   for text in texts:
    for confidence in [0,.879999,.88,.939999,.94,1]:
     q={'operation':'text','text':text,'fallback':' fallback ','base':100,'confidence':confidence,'minimum':0,'decision':{'action':'cleared','targetType':'area'},'area':{'anchors':[' A  B ','','雪']},'clean':True}
     value=compare(q);assert value['reportThreshold']==.8 and value['actionThreshold']==.94
   for base in [-1,0,1,249,250,499,500,999]:
    for minimum in [-1,.7,.82,.9,.94,1]:compare({'operation':'text','base':base,'confidence':minimum,'minimum':minimum,'decision':{'action':' DENIAL ','targetType':' REPORT '},'clean':True})
   c={'stops':[{'id':'s1','name':'Centrāltirgus','modes':['bus'],'routeLabels':['57'],'score':20,'latitude':56.95,'longitude':24.12},{'id':'s2','name':'Centrāltirgus','modes':['tram'],'routeLabels':['3'],'score':21,'latitude':56.951,'longitude':24.121}], 'vehicles':[{'id':'secret:vehicle','mode':'bus','score':22}], 'areas':[{'id':'name:centraltirgus','label':'Centrāltirgus area','latitude':56.95,'longitude':24.12,'radiusMeters':100,'description':'PRIVATE-MESSAGE','score':23}], 'incidents':[{'id':'stop:s1','score':1}]}
   for action in ['sighting','notice','cleared','confirmation','denial','ignore',' SIGHTING ','bad','"\n\x01<雪>','\u00a0\u200b']:
    for kind,id in [('stop','s1'),('vehicle','secret:vehicle'),('area','name:centraltirgus'),('incident','stop:s1'),('none',''),('report','r1'),('',''),('stop','absent')]:
     value=compare({'operation':'normalize','decision':{'action':action,'targetType':kind,'targetId':id,'confidence':.85,'language':'lv','reason':'private'},'candidates':c})
     if action=='sighting'and kind=='area':assert 'PRIVATE-MESSAGE'not in value['target']['value']['dedupeKey']
   items=[{'Message':{'messageId':10+i,'senderId':77,'text':text,'messageDate':'2026-09-29T13:00:00Z'},'Candidates':copy.deepcopy(c),'StopDirectory':[{'id':'directory','name':'Known'}]}for i,text in enumerate(['kontrole Centrāltirgus','clean','57 bus kontrole'])]
   batch={'reports':[{'id':'r1','action':'sighting','targetType':'stop','targetId':'s1','confidence':.85,'reason':'ambiguous','sourceMessageIds':[10]}],'votes':[],'ignored':[{'messageId':11,'reason':'location unclear'}],'modelMeta':{'provider':'fixture','selectedModel':'local'}}
   reasoned={'reports':[{'id':'r2','action':'sighting','targetType':'area','targetId':'name:centraltirgus','reason':'near market','sourceMessageIds':[10,10,12,999]}],'votes':[{'action':'confirmation','targetType':'incident','targetId':'stop:s1','sourceMessageIds':[11]}],'ignored':[{'messageId':12,'reason':'unclear'},{'messageId':999,'reason':'outside'}]}
   for variant in [[],items,items[:1],items+[items[0]],None]:
    qitems=variant or []
    compare({'operation':'location','items':qitems,'batch':batch,'reasoned':reasoned,'recheck':[10,11,12]})
    for ids in [[],[10],[10,10,12],[99]]:compare({'operation':'context','items':qitems,'candidates':c,'other':c,'sourceIds':ids,'batch':batch,'outcomes':{'11':{'status':'applied'}}})
   rng=random.Random(717)
   for _ in range(180):
    current=copy.deepcopy(items)
    for i,item in enumerate(current):
     item['Message']['text']=rng.choice(texts+['bus57 kontrole','tram3 kontrole','kontrole near Centrāltirgus'])
     item['Message']['replyToMessageId']=rng.choice([0,10,11,99]);item['Message']['messageId']=rng.choice([10,11,12,13]);item['Message']['messageDate']=rng.choice(['0001-01-01T00:00:00Z','2026-09-29T13:00:00Z','2026-09-29T13:15:00Z','2026-09-29T13:15:00.000000001Z'])
     for field in ['stops','vehicles','areas','incidents']:
      if rng.random()<.25:item['Candidates'][field]=rng.choice([None,[]])
      elif rng.random()<.3:item['Candidates'][field]*=2
    b=copy.deepcopy(batch);b['reports'][0]['confidence']=rng.choice([0,.8,.88,.95]);b['reports'][0]['reason']=rng.choice(['','vague','exact','between']);b['reports'][0]['targetType']=rng.choice(['area','stop','vehicle']);b['reports'][0]['sourceMessageIds']=rng.choice([[10],[11,12],[10,10],[]]);b['ignored'][0]['reason']=rng.choice(['not a report','no location','ignored','unclear'])
    compare({'operation':'location','items':current,'batch':b,'reasoned':reasoned,'recheck':[10,12]})
    compare({'operation':'context','items':current,'batch':b,'sourceIds':[10,11],'candidates':current[0]['Candidates'],'other':current[-1]['Candidates'],'outcomes':{'10':{'status':'applied'},'11':{'status':'dry_run'}},'decision':{'action':'cleared','targetType':'report','targetId':'r1'},'refs':{'r1':{'sourceMessageIds':[10],'sourceCandidates':c}}})
   for raw in ['', '{}',' {"n":1e0,"x":"<snow> 雪"} ','bad private input','[]','"private"','{"a":9007199254740993}','{"a":1e999}','{"processingAttempt":2,"processingAttempt":null}','{"ProcessingAttempt":3}','{"processingAttempt":1e0}','{"processingAttempt":"bad","processingAttempt":4}','{"processingAttempt":9223372036854775807}','{"x":"\\ud800"}']:
    for attempt in [0,2]:
     for oldattempt in [0,1,2,7]:
      compare({'operation':'state','raw':raw,'reasoningRaw':' {"b":"<&>\\n"} ','attempt':attempt,'message':{'analysisJson':raw,'senderId':77,'attempts':oldattempt,'appliedActionId':' chat-action-legacy '},'decision':{'action':' CONFIRMATION ','targetId':' stop:s1 '},'incidents':[{'id':'stop:s1'}]})
   # Candidate ceilings and report grounding protect action scope, not just parsing.
   many=copy.deepcopy(items[:1]);many[0]['Candidates']={field:[dict(template,id=str(i))for i in range(30)]for field,template in [('stops',c['stops'][0]),('vehicles',c['vehicles'][0]),('areas',c['areas'][0]),('incidents',c['incidents'][0])]}
   value=compare({'operation':'location','items':many,'batch':{},'reasoned':{},'recheck':[]})
   selected=value['items'][0]['Candidates'];assert len(selected['stops'])==12 and len(selected['areas'])==10 and len(selected['vehicles'])==12 and len(selected['incidents'])==12
   for score,reply,expected in [(1,0,True),(0,0,False),(0,8,True),(-1,0,False)]:
    candidate={'stops':[{'id':' shared ','score':score}]};sources=[{'Message':{'messageId':9,'replyToMessageId':reply},'Candidates':candidate}]
    value=compare({'operation':'context','items':sources,'decision':{'action':'cleared','targetType':'report','targetId':'ref'},'refs':{'ref':{'sourceMessageIds':[8],'sourceCandidates':candidate}}});assert value['grounded']==expected
   for raw in ['{"x":-0.0}','{"x":[9007199254740993,{"y":1e-7}]}','{"x":1e21,"duplicate":1,"duplicate":2}','{"raw":"\\u2028 literal\u2028"}','{"raw":"\\\\<"}']:
    compare({'operation':'state','raw':raw,'reasoningRaw':raw,'attempt':2})
   for ids in [(-9223372036854775808,0),(9223372036854775807,-1),(10,16),(10,15)]:
    near=[{'Message':{'messageId':i,'text':'kontrole'},'Candidates':c}for i in ids]
    compare({'operation':'context','items':near,'outcomes':{str(ids[1]):{'status':'applied'}}})
   malformed=json.dumps({'operation':'state','raw':'null','attempt':2})+'\n'
   old_null=subprocess.run([str(p/'old'),'-test.run=^TestDecisionProbe$'],input=malformed,text=True,capture_output=True,cwd=p,env=env,timeout=10)
   new_null=subprocess.run([str(ROOT/'rust/target/debug/examples/decision_probe')],input=malformed,text=True,capture_output=True,cwd=p,env=env,timeout=10)
   assert old_null.returncode!=0 and 'assignment to entry in nil map' in old_null.stdout+old_null.stderr
   assert new_null.returncode==0 and json.loads(new_null.stdout)['attemptJson']=='null'
   print(json.dumps({'passed':count,'baseline':BASELINE,'goArchitecture':'amd64','malformedNullDifference':'Go panics; Rust retains null without a retry marker','scope':'pure decision, source ownership, location recheck, private target IDs and persisted retry markers','liveActions':0}))
  finally:
   for proc in processes:
    if proc.poll() is None:proc.stdin.close()
    try:proc.wait(timeout=5)
    except subprocess.TimeoutExpired:proc.kill();proc.wait()
if __name__=='__main__':main()
