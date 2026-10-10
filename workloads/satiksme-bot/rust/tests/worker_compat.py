#!/usr/bin/env python3
"""Actual retained Go/native collection, scheduler, health and batch lifecycle."""
import io,json,os,random,subprocess,tarfile,tempfile
from datetime import datetime,timedelta,timezone
from zoneinfo import ZoneInfo
from pathlib import Path
from effects_compat import command
ROOT=Path(__file__).resolve().parents[2]
BASELINE='1e5b09bd'
def build():
 old=ROOT/'rust/target/worker-go-baseline'
 with tempfile.TemporaryDirectory(prefix='satiksme-worker-oracle-') as tmp:
  directory=Path(tmp)
  archive=command(['git','archive',BASELINE,'workloads/satiksme-bot','workloads/shared-go'],cwd=ROOT.parents[1])
  with tarfile.open(fileobj=io.BytesIO(archive)) as tar:tar.extractall(directory,filter='data')
  source=directory/'workloads/satiksme-bot'
  (source/'internal/chatanalyzer/worker_probe_test.go').write_text((ROOT/'rust/tests/support/worker_probe.go.txt').read_text())
  command(['go','test','-c','-vet=off','-o',str(old),'./internal/chatanalyzer'],cwd=source,env=os.environ|{'GOARCH':'amd64','CGO_ENABLED':'0'})
 command(['cargo','build','--locked','--manifest-path',str(ROOT/'rust/Cargo.toml'),'--features','server','--example','worker_probe','--bin','satiksme-analyzer','-j1'])
 return old,Path(os.environ.get('SATIKSME_WORKER_PROBE',ROOT/'rust/target/debug/examples/worker_probe'))
def invoke(executable,query,env=None):
 args=[str(executable)]+(['-test.run=^TestWorkerProbe$'] if 'go-baseline' in str(executable) else [])
 return json.loads(command(args,input=(json.dumps(query)+'\n').encode(),env=env))
def main():
 old,new=build();checks=0
 def compare(q):
  nonlocal checks
  a,b=[invoke(exe,q) for exe in (old,new)]
  assert a==b,(q,a,b);checks+=1;return b
 at=datetime(2026,9,29,13,tzinfo=timezone.utc);now=at.isoformat().replace('+00:00','Z');age=1800_000_000_000
 base={'now':now,'chat':'channel:55','age':age,'last':10}
 for messages in [[],[None],[{'id':11}],[{'id':11,'text':' '},{'id':12,'text':'synthetic','date':0,'senderId':42,'replyToMessageId':7}], [{'id':12,'text':'fresh','date':int(at.timestamp())},{'id':11,'text':'old','date':int(at.timestamp())-1801}],[{'id':11,'text':'edge','date':int(at.timestamp())-1800,'senderId':-1}], [{'id':9,'text':'before'},{'id':11,'text':'a'},{'id':11,'text':'duplicate'},{'id':12,'text':'b'}]]:
  compare(base|{'operation':'filter','messages':messages})
 stale=lambda n:[{'id':n,'text':'stale','date':int(at.timestamp())-3600}]
 for pages in [[stale(n) for n in range(11,18)],[stale(11),[{'id':12,'text':'fresh','date':int(at.timestamp())}],stale(13)],[[{'id':11}],stale(12),[]],[stale(11),{'error':'failed'}],[[{'id':9,'text':'old'}]],[[{'id':11,'text':'fresh','date':0}]]]:
  for limit in [-1,1,25,100,150]:compare(base|{'operation':'forward','pages':pages,'limit':limit,'maxPages':4})
 compare(base|{'operation':'forward','pages':[stale(11),stale(12)],'limit':25,'maxPages':4,'delayMs':100,'cancelMs':20})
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
