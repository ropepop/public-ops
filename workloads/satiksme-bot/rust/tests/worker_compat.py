#!/usr/bin/env python3
"""Actual retained Go/native collection, scheduler, health and batch lifecycle."""
import io,json,os,random,shutil,subprocess,tarfile,tempfile
from contextlib import contextmanager
from datetime import datetime,timedelta,timezone
from zoneinfo import ZoneInfo
from pathlib import Path
from effects_compat import command
ROOT=Path(__file__).resolve().parents[2]
BASELINE='1e5b09bd'
def build(old=None,native=None):
 if old is not None or native is not None:
  if old is None or native is None:raise ValueError('both prepared worker programs are required')
  old,native=Path(old).resolve(strict=True),Path(native).resolve(strict=True)
  if old.samefile(native):raise ValueError('worker comparison requires independent programs')
  return old,native
 old=ROOT/'rust/target/worker-go-baseline'
 with tempfile.TemporaryDirectory(prefix='satiksme-worker-oracle-') as tmp:
  directory=Path(tmp)
  archive=command(['git','archive',BASELINE,'workloads/satiksme-bot','workloads/shared-go'],cwd=ROOT.parents[1])
  with tarfile.open(fileobj=io.BytesIO(archive)) as tar:tar.extractall(directory,filter='data')
  source=directory/'workloads/satiksme-bot'
  (source/'internal/chatanalyzer/worker_probe_test.go').write_text((ROOT/'rust/tests/support/worker_probe.go.txt').read_text())
  command(['go','test','-c','-vet=off','-mod=readonly','-o',str(old),'./internal/chatanalyzer'],cwd=source,env=os.environ|{'GOTOOLCHAIN':'go1.26.7','GOARCH':'amd64','CGO_ENABLED':'0'})
 native=ROOT/'rust/target/worker-go-current'
 with tempfile.TemporaryDirectory(prefix='satiksme-worker-current-') as tmp:
  directory=Path(tmp);source=directory/'satiksme-bot';source.mkdir()
  for name in ('go.mod','go.sum'):shutil.copy2(ROOT/name,source/name)
  shutil.copytree(ROOT/'internal',source/'internal')
  shutil.copytree(ROOT.parent/'shared-go',directory/'shared-go')
  (source/'internal/chatanalyzer/worker_probe_test.go').write_bytes((ROOT/'rust/tests/support/worker_current_probe.go.txt').read_bytes())
  command(['go','test','-c','-vet=off','-mod=readonly','-trimpath','-tags=timetzdata','-o',str(native),'./internal/chatanalyzer'],cwd=source,env=os.environ|{'GOTOOLCHAIN':'go1.27.2','CGO_ENABLED':'0','GOOS':'','GOARCH':''})
 return old,native
def invoke(executable,query,env=None):
 args=[str(executable)]+(['-test.run=^TestWorkerProbe$'] if 'worker-go-' in str(executable) else [])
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
 old,new=build();checks=0;collection=None
 def compare(q):
  nonlocal checks
  a=invoke(old,q);b=collection(new,q) if collection else invoke(new,q)
  if a.get('error')=='history failed':
   assert b.get('error')=='Telegram collection failed' and a['calls']==b['calls'],(q,a,b)
   a=a|{'error':'Telegram collection failed'}
  assert a==b,(q,a,b);checks+=1;return b
 at=datetime(2026,9,29,13,tzinfo=timezone.utc);now=at.isoformat().replace('+00:00','Z');age=1800_000_000_000
 base={'now':now,'chat':'channel:55','age':age,'last':10}
 stale=lambda n:[{'id':n,'text':'stale','date':int(at.timestamp())-3600}]
 with collection_fixture() as collection:
  for messages in [[],[None],[{'id':11}],[{'id':11,'text':' '},{'id':12,'text':'synthetic','date':0,'senderId':42,'replyToMessageId':7}], [{'id':12,'text':'fresh','date':int(at.timestamp())},{'id':11,'text':'old','date':int(at.timestamp())-1801}],[{'id':11,'text':'edge','date':int(at.timestamp())-1800,'senderId':-1}], [{'id':9,'text':'before'},{'id':11,'text':'a'},{'id':11,'text':'duplicate'},{'id':12,'text':'b'}]]:
   compare(base|{'operation':'filter','messages':messages})
  for pages in [[stale(n) for n in range(11,18)],[stale(11),[{'id':12,'text':'fresh','date':int(at.timestamp())}],stale(13)],[[{'id':11}],stale(12),[]],[stale(11),{'error':'failed'}],[[{'id':9,'text':'old'}]],[[{'id':11,'text':'fresh','date':0}]]]:
   for limit in [-1,1,25,100,150]:compare(base|{'operation':'forward','pages':pages,'limit':limit,'maxPages':4})
  compare(base|{'operation':'forward','pages':[stale(11),stale(12)],'limit':25,'maxPages':4,'delayMs':100,'cancelMs':20})
 collection=None
 random.seed(2309)
 for zone in ['UTC','Europe/Riga','America/New_York','Australia/Sydney']:
  for day in ['2026-09-29','2026-03-29','2026-10-25','2026-11-01','2026-03-08']:
   for start,end in [(480,1200),(1200,480),(150,240),(0,1439)]:
    for hour in [0,1,2,3,7,8,12,19,20,23]:
     at=datetime.fromisoformat(day).replace(tzinfo=timezone.utc)+timedelta(hours=hour,seconds=random.choice([0,1,59]),microseconds=random.choice([0,123456]))
     q={'operation':'schedule','now':at.isoformat().replace('+00:00','Z'),'zone':zone,'start':start,'end':end,'interval':300_000_000_000,'candidate':(at+timedelta(seconds=1)).isoformat(),'lastProcess':at.isoformat(),'attempts':random.randrange(0,15),'nextCollect':(at+timedelta(seconds=45)).isoformat(),'nextProcess':(at+timedelta(seconds=10)).isoformat(),'item':{'attempts':3,'processedAt':(at-timedelta(seconds=random.choice([239,240,241]))).isoformat()}}
     midnight=at.astimezone(ZoneInfo(zone)).replace(hour=0,minute=0,second=0,microsecond=0)
     # The old implementation's transition-day clock shift is deliberately fixed; Rust's clock-time regression owns those days.
     if midnight.utcoffset()==(midnight+timedelta(days=1)).utcoffset():compare(q)
 events=[{'operation':'collect','now':now,'session':'unauthorized','error':'session_unauthorized'},{'operation':'collect','now':now,'session':'authorized','count':4,'stale':3},{'operation':'process','now':now,'batch':{'id':'batch','status':'failed','selectedModel':'synthetic'},'error':'timeout'},{'operation':'maintenance','now':now,'error':'pending_list_failed'},{'operation':'maintenance','now':now},{'operation':'process','now':now,'batch':{'id':'ok','status':'completed','selectedModel':'synthetic'}}]
 for n in range(len(events)+1):compare({'operation':'health','now':now,'events':events[:n]})
 print('PASS',checks,'actual Go/native collector, scheduler and health comparisons')
if __name__=='__main__':main()
