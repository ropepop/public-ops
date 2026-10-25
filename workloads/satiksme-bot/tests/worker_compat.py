#!/usr/bin/env python3
"""Current collection, scheduler, health and batch lifecycle."""
import json,os,subprocess,tempfile
from contextlib import contextmanager
from datetime import datetime,timedelta,timezone
from zoneinfo import ZoneInfo
from pathlib import Path
from effects_compat import command
ROOT=Path(__file__).resolve().parents[1]
def build(prepared=None):
 if prepared is not None:return Path(prepared).resolve(strict=True)
 from build_probes import build as current
 return current('worker')
def invoke(executable,query,env=None):
 args=[str(executable),'-test.run=^TestWorkerProbe$']
 return json.loads(command(args,input=(json.dumps(query)+'\n').encode(),env=env))

@contextmanager
def collection_fixture():
 from effects_database import fixture
 from effects_compat import env
 with fixture() as state:
  source=state['directory']/'collection-input.json';trace=state['directory']/'collection-history.json';adapter=state['directory']/'satiksme-mtproto'
  adapter.write_text('''#!/usr/bin/env python3
import json,os,sys
from pathlib import Path
assert not any(k.startswith('SATIKSME_') or k=='BOT_TOKEN' for k in os.environ),'credentials leaked into collection peer'
case=json.loads(Path(FIXTURE_SOURCE).read_text());pages=case['pages'];index=0;calls=[]
for line in sys.stdin:
 q=json.loads(line);operation=q['operation']
 if operation=='configure':
  assert q['peer']=={'kind':'channel','id':55,'accessHash':999} and not q['inputError']
  reply={'configured':True}
 elif operation=='start':reply={'peer':{'kind':'channel','id':55}}
 elif operation=='history':
  calls.append([q['minId'],q['limit']]);Path(FIXTURE_TRACE).write_text(json.dumps(calls))
  page=pages[index] if index<len(pages) else [];index+=1
  if isinstance(page,dict):reply={'error':'SYNTHETIC-PRIVATE-REMOTE-DETAIL','code':'collection_failed'}
  else:
   # The actual MTProto adapter omits nil Telegram constructors before IPC.
   reply={'messages':[item for item in page if item is not None]}
 elif operation=='finish':reply={'finished':True}
 else:break
 print(json.dumps(reply),flush=True)
'''.replace('FIXTURE_SOURCE',repr(str(source))).replace('FIXTURE_TRACE',repr(str(trace))));adapter.chmod(0o755)
  environment=env(state['host'],state['database'],state['key'],state['issuer'])|{'SATIKSME_CHAT_ANALYZER_CHAT_ID':'channel:55:999'}
  def collect(executable,query):
   source.write_text(json.dumps({'pages':[query['messages']] if query['operation']=='filter' else query['pages']}));trace.write_text('[]')
   value=invoke(executable,query|{'fixtureAdapter':str(adapter),'fixtureHistory':str(trace)},environment)
   assert 'SYNTHETIC-PRIVATE-REMOTE-DETAIL' not in json.dumps(value),value
   return value
  yield collect

def main():
 current=build();checks=0
 def call(query):
  nonlocal checks
  value=invoke(current,query);checks+=1;return value
 now='2026-09-29T13:00:00Z'
 with collection_fixture() as collect:
  base={'operation':'filter','now':now,'chat':'channel:55','age':1800_000_000_000,'last':10}
  stamp=int(datetime.fromisoformat(now.replace('Z','+00:00')).timestamp())
  for messages,ids,checkpoint,stale in [([],[],{},0),([None],[],{},0),([{'id':11}],[],{'channel:55':11},0),([{'id':11,'text':' '},{'id':12,'text':'synthetic','senderId':42,'replyToMessageId':7}],[12],{'channel:55':12},0),([{'id':12,'text':'fresh','date':stamp},{'id':11,'text':'stale','date':stamp-1801}],[12],{'channel:55':12},1),([{'id':11,'text':'edge','date':stamp-1800,'senderId':-1}],[11],{'channel:55':11},0),([{'id':9,'text':'before'},{'id':11,'text':'a'},{'id':11,'text':'duplicate'},{'id':12,'text':'b'}],[11,11,12],{'channel:55':12},0)]:
   result=collect(current,base|{'messages':messages})
   assert [row['messageId'] for row in result['messages']]==ids and result['checkpointMessageIds']==checkpoint and result['skippedStale']==stale,(messages,result)
   for row in result['messages']:
    assert row['id']==f"channel:55:{row['messageId']}" and row['chatId']=='channel:55' and row['status']=='pending' and row['receivedAt']==now,row
   checks+=1
  for limit in (-1,1,25,100,150):
   result=collect(current,base|{'operation':'forward','pages':[[{'id':11,'text':'old','date':stamp-1801}],[{'id':12,'text':'fresh','date':stamp}]],'limit':limit,'maxPages':4})
   assert result['calls']==[[10,25 if limit<=0 else min(limit,100)],[11,25 if limit<=0 else min(limit,100)]],result
   assert [row['messageId'] for row in result['result']['messages']]==[12] and result['result']['skippedStale']==1 and result['result']['checkpointMessageIds']=={'channel:55':12},result
   checks+=1
  result=collect(current,base|{'operation':'forward','pages':[[{'id':11,'text':'old','date':stamp-1801}],{'error':'failed'}],'limit':25,'maxPages':4})
  assert result=={'error':'Telegram collection failed','calls':[[10,25],[11,25]]},result;checks+=1
  result=collect(current,base|{'operation':'forward','pages':[[{'id':11,'text':'old','date':stamp-1801}]],'limit':25,'maxPages':4,'cancelMs':20})
  assert result=={'error':'context canceled','calls':[[10,25]]},result;checks+=1
 for at,scheduled,opening in [('2026-09-29T07:59:00Z','2026-09-29T08:00:00Z','2026-09-29T08:00:00Z'),('2026-09-29T08:00:00Z','2026-09-29T08:00:00Z','2026-09-29T08:00:00Z'),('2026-09-29T08:00:01Z','2026-09-29T08:05:00Z','2026-09-29T08:00:01Z'),('2026-09-29T20:00:01Z','2026-09-30T08:00:00Z','2026-09-30T08:00:00Z')]:
  result=call({'operation':'schedule','zone':'UTC','now':at,'start':480,'end':1200})
  assert result['scheduled']==scheduled and result['window']==opening,(at,result)
 for attempts,delay in ((0,0),(1,60),(2,120),(6,1800),(9223372036854775807,1800)):
  result=call({'operation':'schedule','now':now,'attempts':attempts});assert result['retryDelay']==delay*1_000_000_000,(attempts,result)
 events=[{'operation':'collect','now':now,'session':'unauthorized','error':'session_unauthorized'},{'operation':'collect','now':now,'session':'authorized','count':4,'stale':3},{'operation':'process','now':now,'batch':{'id':'batch','status':'failed','selectedModel':'synthetic'},'error':'timeout'},{'operation':'maintenance','now':now,'error':'pending_list_failed'},{'operation':'maintenance','now':now},{'operation':'process','now':now,'batch':{'id':'ok','status':'completed','selectedModel':'synthetic'}}]
 for n in range(len(events)+1):
  result=call({'operation':'health','now':now,'events':events[:n]})
  assert result['Enabled'] is True and result['SessionState']==('unchecked' if n==0 else 'unauthorized' if n==1 else 'authorized'),(n,result)
  assert result['ConsecutiveCollectErrors']==int(n==1) and result['SkippedStaleTotal']==(0 if n<2 else 3),(n,result)
  assert result['ConsecutiveProcessErrors']==int(3<=n<6) and result['ConsecutiveMaintenanceErrors']==int(n==4),(n,result)
  if n>=3:assert result['SelectedModel']=='synthetic' and result['LastBatchStatus']==('completed' if n==6 else 'failed'),(n,result)
 print('PASS',checks,'current collection, scheduler and health contracts')
if __name__=='__main__':main()
