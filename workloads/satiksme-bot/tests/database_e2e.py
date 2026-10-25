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

ROOT=Path(__file__).resolve().parents[1]
from build_probes import build

def unbase(value):
    return base64.urlsafe_b64decode(value+'='*((-len(value))%4))


def main():
    native=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else build('database')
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
        def check(query,replies,success=True):
            nonlocal count
            out,calls,elapsed=call(native,query,replies)
            assert ('error' not in out)==success,(query,out)
            if query['operation'] in ('procedure','sql'):
                name=query.get('name','').strip()
                if query['operation']=='procedure' and not name:
                    assert not calls and 'procedure name is required' in out['error']
                else:
                    assert len(calls)==1,(query,calls)
                    request=calls[0]
                    import urllib.parse
                    assert urllib.parse.unquote(request['path']).startswith('/v1/database/db +@/雪/'),request
                    assert request['claims']=={'iss':'test-issuer','aud':['test-audience'],'roles':['satiksme_service'],'sub':'service:satiksme-bot'}
                    if query['operation']=='procedure':
                        import urllib.parse
                        expected=name if name.startswith('satiksmebot_') else 'satiksmebot_'+name
                        assert urllib.parse.unquote(request['path'].split('/call/')[1])==expected
                        assert request['body']==query['args'] and request['type']=='application/json'
                        if success:
                            raw=replies[0][1].decode().lstrip()
                            expected=None if not raw else json.JSONDecoder().raw_decode(raw)[0]
                            if isinstance(expected,str):expected=json.JSONDecoder().raw_decode(expected.lstrip())[0]
                            assert out=={'value':expected},(query,out,expected)
                    else:
                        assert request['path'].endswith('/sql') and request['body']==query['query'].strip() and request['type']=='text/plain'
                        if success:
                            raw=replies[0][1].decode().lstrip();rows=json.JSONDecoder().raw_decode(raw)[0] if raw else None
                            expected=None if rows is None else [dict(schema=row.get('schema'),rows=row.get('rows'),total_duration_micros=row.get('total_duration_micros',0),stats=dict(rows_inserted=row.get('stats',{}).get('rows_inserted',0),rows_deleted=row.get('stats',{}).get('rows_deleted',0),rows_updated=row.get('stats',{}).get('rows_updated',0))) for row in rows]
                            assert out=={'value':expected},out
            count+=1
            return out,calls,elapsed
        for name in ('ping','  satiksmebot_ping  ','a+b/雪:@'):
            _,calls,_=check({'operation':'procedure','name':name,'args':['<雪>',True,None, {'é':'line\u2028next'}]},[(200,b'{"ok":true}',0)])
            assert calls[0]['claims']['roles']==['satiksme_service'] and calls[0]['claims']['sub']=='service:satiksme-bot'
        check({'operation':'procedure','name':' ','args':[]},[],False)
        for body,ok in ((b'',True),(b'  \n',True),(b'null',True),(b'123',True),(b'{"x":18446744073709551615}',True),(b'{"x":1} {"trailing":2}',True),(b'"{\\"x\\":1} trailing"',True),(b'"not JSON"',False),(b'""',False),(b'broken',False),(b'{',False)):
            check({'operation':'procedure','name':'ping','args':[]},[(200,body,0)],ok)
        for status in (400,401,404,500,503):check({'operation':'procedure','name':'ping','args':[]},[(status,b' rejected \n',0)],False)
        for body,ok in ((b'',True),(b'null',True),(b'[]',True),(b'[{"schema":{},"rows":[["snow",123,null]],"stats":{"rows_inserted":1}}]',True),(b'{}',False),(b'["bad"]',False),(b'[{}] garbage',True)):
            check({'operation':'sql','query':'  SELECT x FROM table  '},[(200,body,0)],ok)
        for op in ('procedure','sql'):
            _,calls,elapsed=check({'operation':op,'name':'commit','args':[], 'query':'SELECT x','cancelMs':30},[(200,b'{}',.2)],False)
            assert len(calls)==1 and elapsed<.18
            _,calls,_=check({'operation':op,'name':'commit','args':[], 'query':'SELECT x'},[(0,b'',0)],False)
            assert len(calls)==1,'lost acknowledgement must not retry a mutation'
        # Viewer reads must carry the restricted role, including when called anonymously.
        for user in (0,-1,123):
            out,calls,_=check({'operation':'publicIncidents','user':user,'limit':-1},[(200,b'{"incidents":[]}',0)])
            assert out=={'value':[]} and len(calls)==1 and calls[0]['body']==[0] and calls[0]['path'].endswith('/satiksmebot_list_public_incidents'),(out,calls)
            assert calls[0]['claims']['roles']==['satiksme_viewer']
            assert calls[0]['claims']['sub']==(f'telegram:{user}' if user>0 else 'anonymous:satiksme-public')
        for query in ({'operation':'token','now':'2026-09-29T01:02:03.456+03:00'}, {'operation':'token','now':'2026-09-29T01:02:03Z','subject':' telegram:77 ','roles':['satiksme_viewer'],'claims':{'custom':'☃','sub':'explicit'}}):
            out,_,_=call(native,query,[]);claims=token_claims(out['value']);assert len(claims.pop('jti'))==32
            from datetime import datetime
            issued=int(datetime.fromisoformat(query['now'].replace('Z','+00:00')).timestamp())
            wanted={'iss':'test-issuer','aud':['test-audience'],'sub':query.get('subject','').strip() or 'service:satiksme-bot','roles':query.get('roles') or ['satiksme_service'],'iat':issued,'nbf':issued,'exp':issued+300}|query.get('claims',{})
            assert claims==wanted,(query,claims,wanted);count+=1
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
        def public_summary(actual,source):
            assert actual['id']==('area:pub-a8eac7e4' if source['scope'].lower()=='area' else 'vehicle:pub-c4e0eeac'),actual
            assert actual['scope']==source['scope'].lower() and not actual.get('subjectId')
            assert actual['subjectName']==source['subjectName'] and actual['lastReportName']==source['lastReportName']
            assert actual['lastReportAt']=='2026-09-28T22:02:03Z' and actual['lastReporter']=='anonīmi'
            assert actual['votes']=={'ongoing':1,'cleared':0} and actual['commentCount']==1 and actual['active']==source['active'] and actual['resolved']==source['resolved']
            if source['scope'].lower()=='area':
                assert actual['area']=={'latitude':56.123,'longitude':24.988,'radiusMeters':250,'description':source['area']['description']},actual
            else:assert actual['vehicle']=={'stopId':'7','mode':'bus','routeLabel':'15'},actual
        def report(query,values,success=True,wire_status=None,outcome="accepted",expected_names=None):
            nonlocal count
            replies=[(200,json.dumps(v,ensure_ascii=False).encode(),0) for v in values]
            if wire_status is not None:replies[-1]=wire_status
            out,calls,duration=call(native,query,replies)
            assert ('error' not in out)==success,(query,out)
            operation=query['operation']
            names=[row['path'].rsplit('/',1)[-1].removeprefix('satiksmebot_') for row in calls]
            for name,request in zip(names,calls,strict=True):
                viewer=name in ('list_public_incidents','get_public_incident_detail')
                subject=(f'telegram:{query["user"]}' if query.get('user',0)>0 else 'anonymous:satiksme-public') if viewer else 'service:satiksme-bot'
                assert request['claims']=={'iss':'test-issuer','aud':['test-audience'],'roles':['satiksme_viewer' if viewer else 'satiksme_service'],'sub':subject},(operation,name,request)
            if not success and operation in ('submitStop','submitVehicle','submitArea') and not values:
                assert not calls,'invalid input must be denied before any database effect'
            if not success and operation in ('comment','vote'):
                assert not any(name.startswith(('service_put_','service_record_','service_upsert_'))for name in names),(query,names)
            if operation in ('submitStop','submitVehicle','submitArea') and success:
                value=out['value'];result=value['result']
                read_prefix={'submitStop':[],'submitVehicle':['service_list_vehicle_sightings_since'],'submitArea':['service_list_area_reports_since']}[operation]
                write={'submitStop':'service_record_stop_sighting_with_vote','submitVehicle':'service_record_vehicle_sighting_with_vote','submitArea':'service_record_area_report_with_vote'}[operation]
                default_names=read_prefix+['service_list_incident_votes','service_count_map_reports_by_user_since','service_list_incident_votes',write]
                if outcome=='same_vote':default_names=read_prefix+['service_list_incident_votes']
                if outcome=='map_report_limit':default_names=read_prefix+['service_list_incident_votes','service_count_map_reports_by_user_since']
                assert names==(expected_names if expected_names is not None else default_names),(query,names,outcome)
                expected={'accepted':outcome=='accepted','deduped':outcome=='deduped','incidentId':result['incidentId']}
                if outcome in ('same_vote','map_report_limit'):expected.update(rateLimited=True,reason=outcome,cooldownSeconds=1677 if outcome=='same_vote' else 1800)
                assert result==expected,(query,result,expected)
                if operation=='submitStop':assert result['incidentId']=='stop:'+query['stop'].strip()
                if outcome=='accepted':
                    assert re.fullmatch('[0-9a-f]{24}',value['item']['id']) and value['item']['createdAt']=='2026-09-29T01:02:03Z'
                    payload=json.loads(calls[-1]['body'][0]);assert payload['userId']=='123' and payload['id']==value['item']['id'] and not payload['hidden'],payload
                    vote,event=[json.loads(raw)for raw in calls[-1]['body'][1:3]]
                    assert vote['incidentId']==event['incidentId']==result['incidentId'] and vote['value']==event['value']=='ONGOING' and vote['userId']==event['userId']=='123' and event['source']=='map_report' and event['id']==payload['id'] and calls[-1]['body'][3]==90
                    if operation=='submitStop':assert payload['stopId']==query['stop'].strip()
                    if operation=='submitVehicle':
                        assert {k:payload[k]for k in ('mode','routeLabel','direction','destination','departureSeconds','liveRowId')}=={'mode':'BUS','routeLabel':'15','direction':'a>b','destination':'Center','departureSeconds':123,'liveRowId':query['input']['liveRowId']}
                        wanted={'0':'vehicle:pub-1e111346','雪 / Ü':'vehicle:pub-22bdcc49','İ 🚌':'vehicle:pub-8ec93a63','x'*100:'vehicle:pub-2a0db8d2'}[query['input']['liveRowId']]
                        assert result['incidentId']==wanted and payload['scopeKey']==wanted.removeprefix('vehicle:') and payload.get('sightingLocation') is None,(result,payload)
                    if operation=='submitArea':
                        assert payload['description']==' '.join(query['input']['description'].split()) and payload['radiusMeters']==min(query['input']['radiusMeters'],500)
                        assert payload['latitude']==56.12346 and payload['longitude']==24.98765 and re.fullmatch('area:pub-[0-9a-f]{8}',result['incidentId'])
                else:assert value['item'] is None
            if operation=='mine' and success:
                assert [row['stopName'] for row in out['value']['stopSightings']]==['Stop'],out
                assert 'other' not in json.dumps(out),out
            if operation in ('incidents','mapIncidents','visible','detail') and success:
                assert 'PRIVATE' not in json.dumps(out) and 'private-event' not in json.dumps(out),out
            if operation in ('incidents','mapIncidents') and success:
                assert names==['list_public_incidents'] and len(out['value'])==len(values[0]['incidents'])
                for actual,source in zip(out['value'],values[0]['incidents'],strict=True):public_summary(actual,source)
            if operation=='detail' and success:
                assert names==['get_public_incident_detail']
                value=out['value'];public_summary(value['summary'],values[0]['summary'])
                assert value['events']==[{'id':'','kind':'','name':'seen','nickname':'anonīmi','createdAt':'2026-09-28T22:02:03Z'}],value
                assert len(value['comments'])==1
                comment=value['comments'][0];assert re.fullmatch('incident-comment:pub-[0-9a-f]{8}',comment['id'])
                assert {k:v for k,v in comment.items()if k!='id'}=={'incidentId':'vehicle:pub-c4e0eeac','nickname':'anonīmi','body':'public comment','createdAt':'2026-09-28T22:02:03Z'},comment
            if operation=='visible' and success:
                assert names==['list_public_sightings']
                value=out['value']
                if values[0]:
                    assert len(value['stopSightings'])==len(value['vehicleSightings'])==len(value['areaReports'])==1,value
                    assert value['stopSightings'][0]['id']=='stop-report:pub-62cb0d0c' and value['stopSightings'][0]['stopName']=='Stop'
                    assert value['vehicleSightings'][0]['id']=='vehicle-report:pub-62cb0d0c' and value['vehicleSightings'][0]['mode']=='bus' and value['vehicleSightings'][0]['routeLabel']=='15' and not value['vehicleSightings'][0].get('liveRowId')
                    area=value['areaReports'][0];assert area['id']=='area-report:pub-62cb0d0c' and area['incidentId']=='area:pub-a8eac7e4' and (area['latitude'],area['longitude'],area['radiusMeters'])==(56.123,24.988,250)
                    assert all(row['createdAt']=='2026-09-28T22:02:03Z'for field in ('stopSightings','vehicleSightings','areaReports')for row in value[field])
                else:assert not value['stopSightings'] and not value['vehicleSightings'] and not value.get('areaReports')
            if operation=='comment' and success:
                assert out['value']['body']==query['body'] and names[-1]=='service_put_incident_comment',(query,out,names)
            count+=1
            return normalized({'calls':calls,'out':out})
        empty_votes={'votes':[]};zero={'count':0};ok={'deduped':False}
        report({'operation':'submitStop','user':123,'stop':' 0007 '},[empty_votes,zero,empty_votes,ok])
        report({'operation':'submitStop','user':123,'stop':'0007'},[empty_votes,zero,empty_votes,{'deduped':True}],outcome='deduped')
        current={'incidentId':'stop:0007','userId':123,'nickname':'old','value':'ONGOING','createdAt':'2026-09-28T01:01:00Z','updatedAt':'2026-09-29T01:01:00Z'}
        report({'operation':'submitStop','user':123,'stop':'0007'},[{'votes':[current]},{'votes':[current]},ok],expected_names=['service_list_incident_votes','service_list_incident_votes','service_record_stop_sighting_with_vote'])
        current=dict(current,updatedAt='2026-09-29T01:00:00Z')
        limited=report({'operation':'submitStop','user':123,'stop':'0007'},[{'votes':[current]}],outcome='same_vote')
        assert limited['out']['value']['result']['reason']=='same_vote' and len(limited['calls'])==1
        report({'operation':'submitStop','user':123,'stop':'0007'},[empty_votes,{'count':5}],outcome='map_report_limit')
        for source in ('0','雪 / Ü','İ 🚌','x'*100):
            vehicle={'mode':' BUS ','routeLabel':'15','direction':'a>b','destination':'Center','departureSeconds':123,'liveRowId':source}
            report({'operation':'submitVehicle','user':123,'input':vehicle},[{'sightings':[]},empty_votes,zero,empty_votes,ok])
        area={'latitude':56.123456,'longitude':24.987654,'radiusMeters':1,'description':'  Near  Snow 🚌 / İ  '}
        for changes in ({},{'radiusMeters':900},{'description':'invalid','latitude':91},{'description':'  '},{'description':'🚌'*161}):
            valid=changes.get('latitude',0)!=91 and changes.get('description','x').strip() and len(changes.get('description','x'))<=160
            report({'operation':'submitArea','user':123,'input':dict(area,**changes)},[{'reports':[]},empty_votes,zero,empty_votes,ok] if valid else [],bool(valid))
        # Only an explicit pre-mutation incident mismatch permits one compatibility write.
        replies=[(200,json.dumps(v).encode(),0) for v in [{'reports':[]},empty_votes,zero,empty_votes]]+[(500,b'report and vote incident mismatch',0),(200,b'{"deduped":false}',0)]
        out,calls,_=call(native,{'operation':'submitArea','user':123,'input':area},replies)
        assert out['value']['result']['accepted'] and len(calls)==6
        first,second=[json.loads(c['body'][0]) for c in calls[-2:]]
        assert first['id']==second['id'] and first['scopeKey']!=second['scopeKey'] and second['scopeKey'].startswith('pub-')
        count+=1
        replies=[(200,json.dumps(v).encode(),0) for v in [{'reports':[]},empty_votes,zero,empty_votes]]+[(500,b'report and vote incident mismatch',0)]*2
        out,calls,_=call(native,{'operation':'submitArea','user':123,'input':area},replies)
        assert 'error' in out and len(calls)==6
        count+=1
        # An uncertain write never invokes that retry branch, even when it may have committed.
        replies=[(200,json.dumps(v).encode(),0) for v in [{'reports':[]},empty_votes,zero,empty_votes]]+[(0,b'',0)]
        out,calls,_=call(native,{'operation':'submitArea','user':123,'input':area},replies)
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
        mutations={c['path'].rsplit('/',1)[-1]:[v['<JSON string>']for v in c['body']]for c in repaired['calls']if c['path'].endswith(('record_incident_vote','upsert_incident_vote','put_incident_comment'))}
        wanted_vote={'incidentId':public_id,'stableId':'telegram:41','userId':'41','nickname':'Person','value':'ONGOING','createdAt':'2026-09-28T00:00:00Z','updatedAt':'2026-09-29T00:00:00Z'}
        wanted_event={'id':'event-old','incidentId':public_id,'stableId':'telegram:41','userId':'41','nickname':'Person','value':'ONGOING','source':'map_report','createdAt':'2026-09-29T00:00:00Z'}
        wanted_comment={'id':'comment-old','incidentId':public_id,'stableId':'telegram:42','userId':'42','nickname':'Commenter','body':'retain me','createdAt':'2026-09-29T00:00:00Z'}
        assert mutations=={'satiksmebot_service_record_incident_vote':[wanted_vote,wanted_event],'satiksmebot_service_upsert_incident_vote':[wanted_vote],'satiksmebot_service_put_incident_comment':[wanted_comment]},mutations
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
            out,calls,_=call(native,{'operation':'repairVehicle'},replies)
            assert 'error' in out and len(calls)==failure+1,(failure,out,calls)
            count+=1
        replies=[(200,json.dumps(v).encode(),0) for v in repairs]
        replies[5]=(0,b'',0)
        out,calls,_=call(native,{'operation':'repairVehicle'},replies)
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
            replies=[(500,b'failed',0) if i==failure else (200,b'{}',0) for i in range(8)]
            out,calls,_=call(native,query,replies)
            assert ('error' in out)==(failure is not None),(failure,out)
            import_id=calls[0]['body'][0]
            assert import_id.startswith('bundle-') and len(import_id)==39
            for c in calls:
                assert c['body'][0]==import_id
                c['body'][0]='<import>'
                if c['path'].endswith('append_bundle_chunk'):c['body'][2]=json.loads(c['body'][2])
            names=[c['path'].rsplit('/',1)[-1] for c in calls]
            full_names=['satiksmebot_begin_bundle_import']+['satiksmebot_append_bundle_chunk']*5+['satiksmebot_commit_bundle_import']
            full_args=[['<import>','v1','now']]+[['<import>',kind,records]for kind,records in [('stops',stops[:200]),('stops',stops[200:400]),('stops',stops[400:]),('routes',routes[:50]),('routes',routes[50:])]]+[['<import>']]
            end=7 if failure is None else failure+1
            expected_names=full_names[:end]+(['satiksmebot_abort_bundle_import']if failure not in (None,0) else [])
            expected_args=full_args[:end]+([['<import>']]if failure not in (None,0) else [])
            assert names==expected_names and [c['body']for c in calls]==expected_args,(failure,names,calls)
            assert all(c['claims']=={'iss':'test-issuer','aud':['test-audience'],'roles':['satiksme_service'],'sub':'service:satiksme-bot'}for c in calls)
            count+=1
        print(f'{count} current signed database/report/publication contracts passed')
    finally:
        server.shutdown();server.server_close();thread.join()

if __name__=='__main__':main()
