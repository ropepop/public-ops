#!/usr/bin/env python3
"""Exercise real database HTTP, signed identities, failures and publication order."""
import base64
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time

ROOT=Path(__file__).resolve().parents[2]
from legacy_source import materialize_legacy
BASELINE='9251f53f'

def unbase(value):
    return base64.urlsafe_b64decode(value+'='*((-len(value))%4))


def main():
    native=Path(sys.argv[1]).resolve()
    legacy=materialize_legacy(ROOT/'rust/target/database-oracle-source',BASELINE)
    probe=legacy/'rust/target/databaseprobe';probe.mkdir(parents=True,exist_ok=True)
    # Keep the old executable reproducible after its implementation is removed.
    prefix='workloads/satiksme-bot/internal/'
    paths=subprocess.check_output(['git','ls-tree','-r','--name-only',BASELINE,'--',*[prefix+p for p in ('config','model','store','spacetime','reports')]],cwd=ROOT.parents[1]).decode().splitlines()
    baseline=legacy/'rust/target/databasebaseline'
    for name in paths:
        if not name.endswith(('.go','.sql')) or name.endswith('_test.go'):continue
        destination=baseline/name.removeprefix(prefix);destination.parent.mkdir(parents=True,exist_ok=True)
        source=subprocess.check_output(['git','show',f'{BASELINE}:{name}'],cwd=ROOT)
        destination.write_bytes(source.replace(b'satiksmebot/internal/',b'satiksmebot/rust/target/databasebaseline/'))
    (probe/'main.go').write_bytes((ROOT/'rust/tests/support/database_probe.go.txt').read_bytes().replace(b'satiksmebot/internal/',b'satiksmebot/rust/target/databasebaseline/'))
    old=ROOT/'rust/target/database-go-baseline'
    subprocess.run(['go','build','-o',old,str(probe/'main.go')],cwd=legacy,check=True)
    requests=[];plan=[]
    class Handler(BaseHTTPRequestHandler):
        def log_message(self,*args):pass
        def do_POST(self):
            length=int(self.headers.get('Content-Length','0'))
            raw=self.rfile.read(length).decode()
            requests.append({'path':self.path,'body':raw,'type':self.headers.get('Content-Type'),'authorization':self.headers.get('Authorization')})
            status,body,delay=plan.pop(0) if plan else (200,b'{}',0)
            if delay:time.sleep(delay)
            if status==0:self.close_connection=True;return
            self.send_response(status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(body)));self.end_headers()
            try:self.wfile.write(body)
            except (BrokenPipeError,ConnectionResetError):pass
    server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    count=0
    try:
      with tempfile.TemporaryDirectory(prefix='satiksme-database-e2e-') as temporary:
        directory=Path(temporary);key=directory/'signer.pem';public=directory/'public.pem'
        subprocess.run(['openssl','genrsa','-out',str(key),'2048'],capture_output=True,check=True);key.chmod(0o600)
        subprocess.run(['openssl','rsa','-in',str(key),'-pubout','-out',str(public)],capture_output=True,check=True)
        env={'BOT_TOKEN':'123:test','SATIKSME_WEB_ENABLED':'false','LONG_POLL_TIMEOUT':'-10','HTTP_TIMEOUT_SEC':'1','SATIKSME_RUNTIME_SPACETIME_ENABLED':'true','SATIKSME_RUNTIME_SPACETIME_HOST':f'http://127.0.0.1:{server.server_port}','SATIKSME_RUNTIME_SPACETIME_DATABASE':'db +@/雪','SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE':str(key),'SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE':'test-audience','SATIKSME_RUNTIME_SPACETIME_OIDC_ISSUER':'test-issuer','SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC':'300'}
        def token_claims(token):
            header,payload,signature=token.split('.')
            (directory/'message').write_bytes((header+'.'+payload).encode());(directory/'signature').write_bytes(unbase(signature))
            verified=subprocess.run(['openssl','dgst','-sha256','-verify',str(public),'-signature',str(directory/'signature'),str(directory/'message')],capture_output=True)
            assert verified.returncode==0,verified.stderr
            assert json.loads(unbase(header))['alg']=='RS256'
            return json.loads(unbase(payload))
        def call(executable,query,replies):
            requests.clear();plan[:]=replies
            started=time.monotonic()
            result=subprocess.run([str(executable)],input=json.dumps(query,ensure_ascii=False).encode(),env=env,capture_output=True,timeout=5,check=True)
            duration=time.monotonic()-started
            captured=[]
            for req in requests:
                req=dict(req);claims=token_claims(req.pop('authorization').removeprefix('Bearer '))
                assert claims['iss']=='test-issuer' and claims['aud']==['test-audience']
                assert claims['exp']-claims['iat']==300 and claims['nbf']==claims['iat']
                assert len(claims['jti'])==32
                for k in ['exp','iat','nbf','jti']:claims.pop(k)
                req['claims']=claims
                if req['type']=='application/json':req['body']=json.loads(req['body'])
                captured.append(req)
            return json.loads(result.stdout),captured,duration
        def compare(query,replies,success=True):
            nonlocal count
            a,ar,at=call(old,query,replies)
            b,br,bt=call(native,query,replies)
            assert ar==br,(query,ar,br)
            if success:assert a==b,(query,a,b)
            else:
                assert 'error' in a and 'error' in b,(query,a,b)
                prefix='decode spacetime' if 'decode spacetime' in a['error'] else None
                if prefix:assert prefix in b['error'],(a,b)
                elif 'failed:' in a['error']:assert a==b,(a,b)
            count+=1
            return a,ar,at,bt
        for name in ('ping','  satiksmebot_ping  ','a+b/雪:@'):
            _,calls,_,_=compare({'operation':'procedure','name':name,'args':['<雪>',True,None, {'é':'line\u2028next'}]},[(200,b'{"ok":true}',0)])
            assert calls[0]['claims']['roles']==['satiksme_service'] and calls[0]['claims']['sub']=='service:satiksme-bot'
        compare({'operation':'procedure','name':' ','args':[]},[],False)
        for body,ok in ((b'',True),(b'  \n',True),(b'null',True),(b'123',True),(b'{"x":18446744073709551615}',True),(b'{"x":1} {"trailing":2}',True),(b'"{\\"x\\":1} trailing"',True),(b'"not JSON"',False),(b'""',False),(b'broken',False),(b'{',False)):
            compare({'operation':'procedure','name':'ping','args':[]},[(200,body,0)],ok)
        for status in (400,401,404,500,503):compare({'operation':'procedure','name':'ping','args':[]},[(status,b' rejected \n',0)],False)
        for body,ok in ((b'',True),(b'null',True),(b'[]',True),(b'[{"schema":{},"rows":[["snow",123,null]],"stats":{"rows_inserted":1}}]',True),(b'{}',False),(b'["bad"]',False),(b'[{}] garbage',True)):
            compare({'operation':'sql','query':'  SELECT x FROM table  '},[(200,body,0)],ok)
        for op in ('procedure','sql'):
            _,calls,old_time,new_time=compare({'operation':op,'name':'commit','args':[], 'query':'SELECT x','cancelMs':30},[(200,b'{}',.2)],False)
            assert len(calls)==1 and old_time<.18 and new_time<.18
            _,calls,_,_=compare({'operation':op,'name':'commit','args':[], 'query':'SELECT x'},[(0,b'',0)],False)
            assert len(calls)==1,'lost acknowledgement must not retry a mutation'
        # Viewer reads must carry the restricted role, including when called anonymously.
        for user in (0,-1,123):
            _,calls,_,_=compare({'operation':'publicIncidents','user':user,'limit':-1},[(200,b'{"incidents":[]}',0)])
            assert calls[0]['claims']['roles']==['satiksme_viewer']
            assert calls[0]['claims']['sub']==(f'telegram:{user}' if user>0 else 'anonymous:satiksme-public')
        for query in ({'operation':'token','now':'2026-09-29T01:02:03.456+03:00'}, {'operation':'token','now':'2026-09-29T01:02:03Z','subject':' telegram:77 ','roles':['satiksme_viewer'],'claims':{'custom':'☃','sub':'explicit'}}):
            values=[]
            for executable in (old,native):
                out,_,_=call(executable,query,[]);claims=token_claims(out['value']);assert len(claims.pop('jti'))==32;values.append(claims)
            assert values[0]==values[1],values;count+=1
        # The report owner talks to the same transactional procedures and preserves privacy.
        def normalized(value, identities=None):
            if identities is None: identities={}
            if isinstance(value,dict):return {k:normalized(v,identities) for k,v in value.items()}
            if isinstance(value,list):return [normalized(v,identities) for v in value]
            if isinstance(value,str):
                if re.fullmatch(r'[0-9a-f]{24}',value):return identities.setdefault(value,f'<event-{len(identities)}>')
                if value.startswith('{'):
                    try:return {'<JSON string>':normalized(json.loads(value),identities)}
                    except json.JSONDecodeError:pass
                if re.fullmatch(r'incident-comment:pub-[0-9a-f]{8}',value):return '<public-comment>'
            return value
        def report(query,values,success=True,wire_status=None):
            nonlocal count
            replies=[(200,json.dumps(v,ensure_ascii=False).encode(),0) for v in values]
            if wire_status is not None:replies[-1]=wire_status
            results=[]
            for executable in (old,native):
                out,calls,duration=call(executable,query,replies)
                assert ('error' not in out)==success,(query,out)
                results.append(normalized({'calls':calls,'out':out}))
            assert results[0]==results[1],(query,results)
            count+=1
            return results[0]
        empty_votes={'votes':[]};zero={'count':0};ok={'deduped':False}
        report({'operation':'submitStop','user':123,'stop':' 0007 '},[empty_votes,zero,empty_votes,ok])
        report({'operation':'submitStop','user':123,'stop':'0007'},[empty_votes,zero,empty_votes,{'deduped':True}])
        current={'incidentId':'stop:0007','userId':123,'nickname':'old','value':'ONGOING','createdAt':'2026-09-28T01:01:00Z','updatedAt':'2026-09-29T01:01:00Z'}
        report({'operation':'submitStop','user':123,'stop':'0007'},[{'votes':[current]},{'votes':[current]},ok])
        current=dict(current,updatedAt='2026-09-29T01:00:00Z')
        limited=report({'operation':'submitStop','user':123,'stop':'0007'},[{'votes':[current]}])
        assert limited['out']['value']['result']['reason']=='same_vote' and len(limited['calls'])==1
        report({'operation':'submitStop','user':123,'stop':'0007'},[empty_votes,{'count':5}])
        for source in ('0','雪 / Ü','İ 🚌','x'*100):
            vehicle={'mode':' BUS ','routeLabel':'15','direction':'a>b','destination':'Center','departureSeconds':123,'liveRowId':source}
            report({'operation':'submitVehicle','user':123,'input':vehicle},[{'sightings':[]},empty_votes,zero,empty_votes,ok])
        area={'latitude':56.123456,'longitude':24.987654,'radiusMeters':1,'description':'  Near  Snow 🚌 / İ  '}
        for changes in ({},{'radiusMeters':900},{'description':'invalid','latitude':91},{'description':'  '},{'description':'🚌'*161}):
            valid=changes.get('latitude',0)!=91 and changes.get('description','x').strip() and len(changes.get('description','x'))<=160
            report({'operation':'submitArea','user':123,'input':dict(area,**changes)},[{'reports':[]},empty_votes,zero,empty_votes,ok] if valid else [],bool(valid))
        # Only an explicit pre-mutation incident mismatch permits one compatibility write.
        for executable in (old,native):
            replies=[(200,json.dumps(v).encode(),0) for v in [{'reports':[]},empty_votes,zero,empty_votes]]+[(500,b'report and vote incident mismatch',0),(200,b'{"deduped":false}',0)]
            out,calls,_=call(executable,{'operation':'submitArea','user':123,'input':area},replies)
            assert out['value']['result']['accepted'] and len(calls)==6
            first,second=[json.loads(c['body'][0]) for c in calls[-2:]]
            assert first['id']==second['id'] and first['scopeKey']!=second['scopeKey'] and second['scopeKey'].startswith('pub-')
            count+=1
        failed=[]
        for executable in (old,native):
            replies=[(200,json.dumps(v).encode(),0) for v in [{'reports':[]},empty_votes,zero,empty_votes]]+[(500,b'report and vote incident mismatch',0)]*2
            out,calls,_=call(executable,{'operation':'submitArea','user':123,'input':area},replies)
            assert 'error' in out and len(calls)==6
            failed.append(out)
        assert failed[0]==failed[1],failed
        count+=1
        # An uncertain write never invokes that retry branch, even when it may have committed.
        for executable in (old,native):
            replies=[(200,json.dumps(v).encode(),0) for v in [{'reports':[]},empty_votes,zero,empty_votes]]+[(0,b'',0)]
            out,calls,_=call(executable,{'operation':'submitArea','user':123,'input':area},replies)
            assert 'error' in out and len(calls)==5
            count+=1
        at='2026-09-29T01:02:03.999999999+03:00'
        summary={'id':'vehicle:private-row','scope':'vehicle','subjectId':'PRIVATE','subjectName':'Bus','lastReportName':'seen','lastReportAt':at,'lastReporter':'PRIVATE','commentCount':1,'votes':{'ongoing':1,'cleared':0},'active':True,'resolved':False,'vehicle':{'scopeKey':'PRIVATE','stopId':'7','mode':'bus','routeLabel':'15','liveRowId':'PRIVATE'}}
        area_summary=dict(summary,id='area:raw',scope='AREA',vehicle=None,area=dict(area,scopeKey='PRIVATE'))
        for scope in (summary,area_summary):
            result=report({'operation':'incidents','user':123},[{'incidents':[scope]}])
            assert 'PRIVATE' not in json.dumps(result['out'])
            report({'operation':'mapIncidents'},[{'incidents':[scope,dict(scope,resolved=True)]}])
        detail={'summary':summary,'events':[{'id':'private-event','kind':'telegram_chat','name':'seen','nickname':'PRIVATE','createdAt':at}],'comments':[{'id':'private-comment','incidentId':'vehicle:private-row','userId':123,'nickname':'PRIVATE','body':'public comment','createdAt':at}]}
        result=report({'operation':'detail','incident':'vehicle:pub-12345678','user':123},[detail])
        assert 'PRIVATE' not in json.dumps(result['out']) and 'private-event' not in json.dumps(result['out'])
        sightings={'stopSightings':[{'id':'private','stopId':'7','stopName':'Stop','createdAt':at}], 'vehicleSightings':[{'id':'private','mode':'bus','routeLabel':'15','direction':'a>b','destination':'Center','departureSeconds':10,'liveRowId':'PRIVATE','createdAt':at}], 'areaReports':[dict(area,id='private',incidentId='',createdAt=at)]}
        result=report({'operation':'visible'},[sightings]);assert 'PRIVATE' not in json.dumps(result['out'])
        report({'operation':'visible'},[{}])
        # Existing reports from other people stay out of the signed-in history.
        report({'operation':'mine','user':123,'catalog':{'stops':[{'id':'0007','liveId':'7','name':'Stop'}]},'limit':1},[{'sightings':[{'id':'own','stopId':'7','userId':123,'hidden':True,'createdAt':at},{'id':'other','stopId':'7','userId':999,'createdAt':at}]},{'sightings':[]},{'reports':[]}])
        for body in ('','🚌'*281,'public comment'):
            report({'operation':'comment','incident':'stop:7','user':123,'body':body},[{'summary':dict(summary,id='stop:7',scope='stop')},zero,zero,{}] if body=='public comment' else [{'summary':summary}],body=='public comment')
        report({'operation':'comment','incident':'stop:7','user':123,'body':'public'},[{'summary':summary},{'count':10}],False)
        report({'operation':'comment','incident':'stop:7','user':123,'body':'public'},[{'summary':summary},zero,{'count':50}],False)
        report({'operation':'vote','incident':'stop:7','user':123,'value':'CLEARED'},[{'summary':summary},empty_votes,zero,zero,empty_votes,{}, {'votes':[dict(current,value='CLEARED')]}])
        report({'operation':'vote','incident':'stop:7','user':123,'value':'ONGOING'},[{'summary':summary},{'votes':[current]}],False)
        report({'operation':'vote','incident':'stop:7','user':123,'value':'CLEARED'},[{'summary':summary},empty_votes,{'count':10},{'count':10}],False)
        # Startup privacy repair must preserve old activity and effect order across partial runs.
        legacy='vehicle:live-bus-22-outbound-private-row-42';public_id='vehicle:pub-63b763c0'
        sight={'id':'retained','userId':42,'scopeKey':'live:bus:22:outbound:private-row-42','mode':'bus','routeLabel':'22','direction':'outbound','liveRowId':'private-row-42','createdAt':'2026-09-29T00:00:00Z'}
        vote={'incidentId':legacy,'userId':41,'nickname':'  Person  ','value':'ONGOING','createdAt':'2026-09-28T00:00:00Z','updatedAt':'2026-09-29T00:00:00Z'}
        event={'id':'event-old','incidentId':legacy,'userId':41,'nickname':'Person','value':'ONGOING','source':'map_report','createdAt':'2026-09-29T00:00:00Z'}
        comment={'id':'comment-old','incidentId':legacy,'userId':42,'nickname':'Commenter','body':'retain me','createdAt':'2026-09-29T00:00:00Z'}
        repairs=[{'sightings':[sight]},{'votes':[vote]},empty_votes,{'events':[event]},{'events':[]},{},{},{'comments':[comment]},{'comments':[]},{}]
        repaired=report({'operation':'repairVehicle'},repairs)
        assert repaired['out']['value']==1
        names=[c['path'].rsplit('/',1)[-1] for c in repaired['calls']]
        assert not any('put_vehicle' in n for n in names), 'retained raw vehicle scope must not be rewritten'
        assert names[-5:]==['satiksmebot_service_record_incident_vote','satiksmebot_service_upsert_incident_vote','satiksmebot_service_list_incident_comments','satiksmebot_service_list_incident_comments','satiksmebot_service_put_incident_comment']
        # Restart after the first event moved: do not insert that event or comment again.
        migrated_vote=dict(vote,incidentId=public_id);migrated_event=dict(event,incidentId=public_id);migrated_comment=dict(comment,incidentId=public_id)
        partial=[{'sightings':[sight]},{'votes':[vote]},{'votes':[migrated_vote]},{'events':[event]},{'events':[migrated_event]},{},{'comments':[comment]},{'comments':[migrated_comment]}]
        repaired=report({'operation':'repairVehicle'},partial)
        assert all(not c['path'].endswith(('record_incident_vote','put_incident_comment')) for c in repaired['calls'])
        # Equal-time contradictory identities must stop before any mutation.
        for change in ({'value':'CLEARED'},{'nickname':'Different'}):
            result=report({'operation':'repairVehicle'},[{'sightings':[sight]},{'votes':[vote]},{'votes':[dict(migrated_vote,**change)]},{'events':[]},{'events':[]}],False)
            assert len(result['calls'])==5
        for change in ({'userId':0},{'incidentId':'wrong'},{'value':'INVALID'},{'createdAt':None,'updatedAt':None}):
            report({'operation':'repairVehicle'},[{'sightings':[sight]},{'votes':[dict(vote,**change)]},empty_votes,{'events':[]},{'events':[]}],False)
        # Event-only state recovers its current vote; missing one vote time is normalized.
        report({'operation':'repairVehicle'},[{'sightings':[sight]},empty_votes,empty_votes,{'events':[event]},{'events':[]},{},{},{'comments':[]},{'comments':[]}])
        for missing in ('createdAt','updatedAt'):
            report({'operation':'repairVehicle'},[{'sightings':[sight]},{'votes':[dict(vote,**{missing:None})]},empty_votes,{'events':[]},{'events':[]},{},{'comments':[]},{'comments':[]}])
        for change in ({'source':''},{'id':' '},{'userId':0},{'incidentId':'wrong'},{'createdAt':None}):
            report({'operation':'repairVehicle'},[{'sightings':[sight]},empty_votes,empty_votes,{'events':[dict(event,**change)]},{'events':[]}],False)
        for change in ({'body':' '},{'id':''},{'userId':0},{'incidentId':'wrong'},{'createdAt':None}):
            report({'operation':'repairVehicle'},[{'sightings':[sight]},empty_votes,empty_votes,{'events':[]},{'events':[]},{'comments':[dict(comment,**change)]},{'comments':[]}],False)
        # An acknowledged partial failure retains completed writes; an uncertain write is never replayed inline.
        for failure in range(len(repairs)):
            replies=[(200,json.dumps(v).encode(),0) for v in repairs]
            replies[failure]=(500,b'stop here',0)
            for executable in (old,native):
                out,calls,_=call(executable,{'operation':'repairVehicle'},replies)
                assert 'error' in out and len(calls)==failure+1,(failure,out,calls)
            count+=1
        for executable in (old,native):
            replies=[(200,json.dumps(v).encode(),0) for v in repairs]
            replies[5]=(0,b'',0)
            out,calls,_=call(executable,{'operation':'repairVehicle'},replies)
            assert 'error' in out and len(calls)==6
            count+=1
        # Known FNV collision and inconsistent opaque rows fail before any state is changed.
        collision=[dict(sight,scopeKey='fallback:bus:22:out:'+tail) for tail in ('91mwkf1443bn0bcqzjp','1oousxzm915islowj8d')]
        report({'operation':'repairVehicle'},[{'sightings':collision}],False)
        report({'operation':'repairVehicle'},[{'sightings':[dict(sight,scopeKey='pub-00000000')]}],False)
        report({'operation':'repairVehicle'},[{'sightings':[dict(sight,scopeKey='PUB-63B763C0')]}])
        # Area repair rewrites the old scope only after activity moves, and verifies the final read.
        area_row={'id':'retained-area','userId':42,'latitude':56.95,'longitude':24.11,'radiusMeters':500,'description':'near stop','scopeKey':'56950:24110:500:near-stop','createdAt':'2026-09-29T00:00:00Z'}
        area_replies=[{'reports':[area_row]},empty_votes,empty_votes,{'events':[]},{'events':[]},{'comments':[]},{'comments':[]},{},{'reports':[]}]
        repaired=report({'operation':'repairArea'},area_replies)
        rewritten=repaired['calls'][-2]['body'][0]['<JSON string>']
        assert rewritten['scopeKey'].startswith('pub-') and rewritten['id']=='retained-area'
        opaque_area=dict(area_row,scopeKey=rewritten['scopeKey'])
        report({'operation':'repairArea'},[{'reports':[opaque_area]},{'reports':[opaque_area]}])
        report({'operation':'repairArea'},area_replies[:-1]+[{'reports':[area_row]}],False)
        report({'operation':'repairArea'},[{'reports':[dict(area_row,scopeKey='pub-00000000')]}],False)
        # Begin -> bounded chunks -> commit; any failed chunk or uncertain commit gets one abort, never replay.
        stops=[{'id':str(i),'liveId':'','name':'Stop','latitude':56.9,'longitude':24.1,'modes':['bus'],'routeLabels':['1']} for i in range(401)]
        routes=[{'label':str(i),'mode':'bus','name':'Line','stopIds':['0']} for i in range(51)]
        query={'operation':'publish','version':' v1 ','generatedAt':' now ','stops':stops,'routes':routes}
        for failure in (None,0,1,3,6):
            results=[]
            replies=[(500,b'failed',0) if i==failure else (200,b'{}',0) for i in range(8)]
            for executable in (old,native):
                out,calls,_=call(executable,query,replies)
                assert ('error' in out)==(failure is not None),(failure,out)
                import_id=calls[0]['body'][0]
                assert import_id.startswith('bundle-') and len(import_id)==39
                for c in calls:
                    assert c['body'][0]==import_id
                    c['body'][0]='<import>'
                    if c['path'].endswith('append_bundle_chunk'):c['body'][2]=json.loads(c['body'][2])
                results.append(calls)
            assert results[0]==results[1],(failure,results)
            names=[c['path'].rsplit('/',1)[-1] for c in results[0]]
            if failure is None:
                assert names==['satiksmebot_begin_bundle_import']+['satiksmebot_append_bundle_chunk']*5+['satiksmebot_commit_bundle_import']
                assert [len(c['body'][2]) for c in results[0][1:6]]==[200,200,1,50,1]
            elif failure==0:assert len(names)==1
            else:assert names[-1]=='satiksmebot_abort_bundle_import' and names.count('satiksmebot_abort_bundle_import')==1
            count+=1
        print(f'{count} Go/Rust database HTTP and publication checks passed')
    finally:
        server.shutdown();server.server_close();thread.join()

if __name__=='__main__':main()
