#!/usr/bin/env python3
"""Three real operator CLIs over one disposable populated Spacetime database.

Frozen cb713 commands are the oracle. Real database procedures, SQLite, signing
and frozen legacy HTTP login consumption execute without production state.
The ordinary loopback proxy observes calls and can lose an acknowledgement or
delay a request; it supplies no schedule, auth or persistence behavior.
"""
import base64
import hashlib
import hmac
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
import os
import re
from pathlib import Path
import shutil
import signal
import sqlite3
import subprocess
import tempfile
import threading
import time
import urllib.parse
from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo
from legacy_go import materialize
from runtime_journey import Browser, command, port, wait

ROOT = Path(__file__).resolve().parents[1]
WORKLOAD = ROOT.parent
REPO = WORKLOAD.parents[1]
ORACLE = 'cb71307f943eaac3250cb4099dd2ebd5a09c6f74'
NATIVE = ROOT / 'target/debug/train-bot'


def main():
    directory = Path(tempfile.mkdtemp(prefix='train-operator-journey-'))
    (REPO / 'output/rust-migration/train-operators-fixture-path.txt').write_text(str(directory) + '\n')
    children, servers, logs = [], [], []
    succeeded = False
    checks = 0
    def check(condition, message):
        nonlocal checks
        assert condition, message
        checks += 1
    def launch(args, env=None, name='process'):
        log = (directory / (name + '.log')).open('w+')
        logs.append(log)
        child = subprocess.Popen(args, env=env, stdout=log, stderr=log)
        children.append(child)
        return child
    try:
        legacy = materialize(directory / 'oracle', ORACLE)
        old = {}
        for action in ('spacetime-sync', 'spacetime-profile', 'test-login-link'):
            old[action] = directory / action
            command(['go', 'build', '-p=1', '-o', str(old[action]), './cmd/' + action], cwd=legacy,
                    env=os.environ | {'GOMAXPROCS': '1'})
        command(['cargo', 'build', '--locked', '--manifest-path', str(ROOT/'Cargo.toml'), '--bins', '-j1'])
        command(['spacetime', 'build', '--module-path', str(WORKLOAD/'spacetimedb')])
        key = directory/'key.pem'
        command(['openssl', 'genpkey', '-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:2048', '-out', str(key)])
        key.chmod(0o600)
        der = command(['openssl', 'rsa', '-in', str(key), '-RSAPublicKey_out', '-outform', 'DER'])
        modulus = bytes.fromhex(command(['openssl', 'rsa', '-in', str(key), '-noout', '-modulus']).decode().strip().split('=',1)[1])
        encode = lambda raw: base64.urlsafe_b64encode(raw).decode().rstrip('=')
        jwk = {'kty':'RSA','alg':'RS256','use':'sig','kid':hashlib.sha256(der).hexdigest()[:16],'n':encode(modulus),'e':'AQAB'}
        class Provider(BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def do_GET(self):
                if self.path.endswith('/keys'): value={'keys':[jwk]}
                elif self.path.endswith('/getUpdates') or '/getUpdates?' in self.path:
                    time.sleep(.1);value={'ok':True,'result':[]}
                elif self.path.endswith('/getMe'):value={'ok':True,'result':{'id':123,'is_bot':True,'first_name':'Fixture','username':'fixture_bot'}}
                else:value={'issuer':issuer,'jwks_uri':issuer+'/keys','id_token_signing_alg_values_supported':['RS256']}
                self.respond(value)
            def do_POST(self):
                self.rfile.read(int(self.headers.get('Content-Length',0)))
                self.respond({'ok':True,'result':{'message_id':900}})
            def respond(self,value):
                body=json.dumps(value).encode();self.send_response(200);self.send_header('Content-Length',str(len(body)));self.end_headers()
                try:self.wfile.write(body)
                except (BrokenPipeError,ConnectionResetError):pass
        provider=ThreadingHTTPServer(('127.0.0.1',0),Provider);provider.daemon_threads=True;servers.append(provider)
        issuer=f'http://127.0.0.1:{provider.server_port}/issuer'
        threading.Thread(target=provider.serve_forever,daemon=True).start()
        # Compile the retained consumer before any database fixtures; subsequent
        # phases use pinned binaries and release the shared compiler lane.
        consumer=materialize(directory/'legacy-consumer')
        original=consumer/'internal/bot/client.go';literal='fmt.Sprintf("https://api.telegram.org/bot%s", token)'
        source=original.read_text();check(source.count(literal)==1,'legacy upstream boundary changed')
        overlay_source=directory/'client.go';overlay_source.write_text(source.replace(literal,json.dumps(issuer.rsplit('/issuer',1)[0]+'/botfixture')))
        overlay=directory/'overlay.json';overlay.write_text(json.dumps({'Replace':{str(original):str(overlay_source)}}))
        server_binary=directory/'legacy-server'
        command(['go','build','-p=1','-overlay',str(overlay),'-o',str(server_binary),'./cmd/bot'],cwd=consumer,env=os.environ|{'GOMAXPROCS':'1'})
        print('PASS compiler setup complete; all remaining phases use pinned binaries',flush=True)
        db_port=port();database=f'http://127.0.0.1:{db_port}';db_name='train-operator-fixture'
        db=launch(['spacetime','start','--listen-addr',f'127.0.0.1:{db_port}','--data-dir',str(directory/'database'),'--non-interactive'],name='database')
        wait(lambda:Browser(db_port).request('/v1/ping')[0]==200 and db.poll() is None)
        command(['spacetime','publish','--server',database,'--no-config','--anonymous','--yes','--js-path',str(WORKLOAD/'spacetimedb/dist/bundle.js'),'--delete-data=never',db_name],cwd=directory)
        calls=[];mode=['normal'];held=threading.Event();release=threading.Event()
        class Proxy(BaseHTTPRequestHandler):
            def log_message(self,*_):pass
            def do_POST(self):
                raw=self.rfile.read(int(self.headers.get('Content-Length',0)));args=json.loads(raw);name=self.path.rsplit('/',1)[-1]
                calls.append((name,args))
                if mode[0]=='fail-append' and name.endswith('append_service_day_chunk') and args[1]=='trips':
                    mode[0]='normal';self.send_response(503);self.send_header('Content-Length','0');self.end_headers();return
                upstream=http.client.HTTPConnection('127.0.0.1',db_port,timeout=5)
                try:
                    upstream.request('POST',self.path,raw,{'Authorization':self.headers.get('Authorization',''),'Content-Type':'application/json'})
                    response=upstream.getresponse();body=response.read()
                    if mode[0]=='lose-commit' and name.endswith('commit_service_day_import') and response.status==200:
                        mode[0]='normal';self.close_connection=True;return
                    if mode[0]=='hold-append' and name.endswith('append_service_day_chunk') and args[1]=='trips' and response.status==200:
                        held.set();release.wait(10)
                    self.send_response(response.status);self.send_header('Content-Length',str(len(body)));self.end_headers()
                    try:self.wfile.write(body)
                    except (BrokenPipeError,ConnectionResetError):pass
                finally:upstream.close()
        proxy=ThreadingHTTPServer(('127.0.0.1',0),Proxy);proxy.daemon_threads=True;servers.append(proxy)
        threading.Thread(target=proxy.serve_forever,daemon=True).start()
        origin=f'http://127.0.0.1:{proxy.server_port}'
        now=datetime.now(ZoneInfo('Europe/Riga'));date=now.date().isoformat()
        schedules=directory/'schedules';schedules.mkdir()
        def snapshot(source='owned-source',prefix=''):
            values=[]
            for i,departure in enumerate((now-timedelta(hours=2),now+timedelta(minutes=10),now+timedelta(minutes=40),now.replace(hour=23,minute=40,second=0,microsecond=0))):
                arrival=departure+timedelta(minutes=35)
                values.append({'id':prefix+f'train-{i}','service_date':date,'from_station':'Rīga','to_station':'Ogre' if i%2 else 'Jelgava','departure_at':departure.isoformat(),'arrival_at':arrival.isoformat(),'stops':[{'station_name':'Rīga','seq':1,'departure_at':departure.isoformat(),'latitude':56.943,'longitude':24.118},{'station_name':'Ogre' if i%2 else 'Jelgava','seq':2,'arrival_at':arrival.isoformat()}]})
            return {'source_version':source,'trains':values}
        initial=snapshot();(schedules/(date+'.json')).write_text(json.dumps(initial))
        secret=directory/'session-secret';secret.write_text('disposable-session-secret-longer-than32');secret.chmod(0o600)
        ticket_secret=directory/'ticket-secret';ticket_secret.write_text('different-disposable-ticket-secret-longer-than32');ticket_secret.chmod(0o600)
        env={'PATH':os.environ['PATH'],'TZ':'Europe/Riga','BOT_TOKEN':'123:disposable','HTTP_TIMEOUT_SEC':'3','HTTP_PROXY':'http://127.0.0.1:1','HTTPS_PROXY':'http://127.0.0.1:1','NO_PROXY':'127.0.0.1,localhost','SCHEDULE_DIR':str(schedules),'TRAIN_RUNTIME_CACHE_PATH':str(directory/'cache.db'),'TRAIN_RUNTIME_SPACETIME_HOST':origin,'TRAIN_RUNTIME_SPACETIME_DATABASE':db_name,'TRAIN_RUNTIME_SPACETIME_OIDC_ISSUER':issuer,'TRAIN_RUNTIME_SPACETIME_OIDC_AUDIENCE':'train-bot-web','TRAIN_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE':str(key)}
        def args(owner,action):return [str(old[action])] if owner=='go' else [str(NATIVE),action]
        def execute(owner,action,flags=(),extra=None,expected=0):
            before=len(calls);result=subprocess.run(args(owner,action)+list(flags),env=env|(extra or {}),capture_output=True,timeout=15)
            check(result.returncode==expected,(owner,action,flags,result.returncode,result.stderr.decode()))
            if flags==('-help',):
                check(not result.stdout,'help moved from stderr to stdout')
                text=result.stderr.decode()
                required=('spacetime-host','spacetime-database','spacetime-key-file','token-ttl-sec','http-timeout-sec','service-date','timezone')
                check(all('-'+name in text for name in required),'help omitted a public option')
                check('SpacetimeDB' in text and 'seconds' in text and 'YYYY-MM-DD' in text,'help lost useful option descriptions')
            return result.stdout.decode(),calls[before:]
        def token():
            at=int(time.time());payload=encode(json.dumps({'iss':issuer,'sub':'service:train-bot','aud':['train-bot-web'],'iat':at,'nbf':at,'exp':at+300,'roles':['train_service']},separators=(',',':')).encode())
            header=encode(json.dumps({'alg':'RS256','typ':'JWT','kid':jwk['kid']},separators=(',',':')).encode());raw=(header+'.'+payload).encode()
            signature=command(['openssl','dgst','-sha256','-sign',str(key)],input=raw)
            return header+'.'+payload+'.'+encode(signature)
        def db_call(name,values):
            status,_,data=Browser(db_port).request('/v1/database/'+db_name+'/call/trainbot_'+name,'POST',values,{'Authorization':'Bearer '+token()})
            check(status==200,(name,status,data))
            return json.loads(data) if isinstance(data,str) and data else data
        def state():
            data=db_call('service_get_schedule',[date]);data['serviceDay'].pop('importedAt',None) if data.get('serviceDay') else None
            return data
        def canonical_calls(values):
            result=[]
            for name,args_ in values:
                args_=list(args_)
                if any(name.endswith(v) for v in ('begin_service_day_import','append_service_day_chunk','commit_service_day_import','abort_service_day_import')):args_[0]='<import>'
                if name.endswith('append_service_day_chunk'):args_[2]=json.loads(args_[2])
                result.append((name,args_))
            return result
        for action in ('spacetime-sync','spacetime-profile'):
            for flags,expected in [(('-help',),0),(('-unknown',),2),(('-token-ttl-sec','x'),2),(('-spacetime-host',),2)]:
                for owner in ('go','native'):
                    _,observed=execute(owner,action,flags,expected=expected);check(not observed,'flag validation contacted database')
            for value in ('08','0b102','0x','0x_','0x__1','1__0','1_','_1','+','-',' 3','9223372036854775808','-9223372036854775809'):
                for owner in ('go','native'):
                    _,observed=execute(owner,action,('-token-ttl-sec',value),expected=2)
                    check(not observed,'invalid base-0 integer contacted database')
            for value in ('0','+0x384','-0x1','0X_384','0O_1604','0B_1110000100','0_7','-9223372036854775808','9223372036854775807'):
                for owner in ('go','native'):
                    _,observed=execute(owner,action,('-token-ttl-sec',value,'-help'))
                    check(not observed,'base-0 integer help contacted database')
        for owner in ('go','native'):
            _,observed=execute(owner,'spacetime-sync',('-dry-run','-scraper-daily-hour','7'))
            check([n for n,_ in observed]==['trainbot_service_set_runtime_config','trainbot_service_get_schedule'],'dry-run ordering/effect contract')
            check(state().get('serviceDay') is None,'dry-run imported schedule')
        print('PASS actual dry-run runtime-config publication and no schedule replacement',flush=True)
        execute('go','spacetime-sync')
        expected_state=state();previous=None
        for owner in ('go','native','go'):
            output,observed=execute(owner,'spacetime-sync')
            check(state()==expected_state,'stored schedule changed across owner')
            check('stations=3 trains=4 stops=8' in output and 'spacetime before: stations=0 trains=1 stops=0' in output,'summary counts/presence shape')
            value=(output,canonical_calls(observed))
            if previous is not None:check(value==previous,'old/native CLI stdout or real publication sequence differs')
            previous=value
        check(len(expected_state['trips'])==4,'populated database trip count')
        for value in ('0x384','0X_384','01604','0o1604','0O_1604','0b1110000100','0B_1110000100','9_00','+0x384'):
            previous=None
            for owner in ('go','native','go'):
                output,observed=execute(owner,'spacetime-sync',('-token-ttl-sec',value,'-http-timeout-sec','0x3','-scraper-daily-hour','0o3'))
                result=(output,canonical_calls(observed))
                if previous is not None:check(result==previous,'base-0 flags changed actual publication')
                previous=result;check(state()==expected_state,'base-0 flags changed stored schedule identity')
        print('PASS populated actual Go/native/Go sync readbacks, SQLite, stdout and transaction sequence',flush=True)
        for owner in ('go','native'):
            _,observed=execute(owner,'spacetime-sync',('-dry-run=invalid',),expected=2)
            check(not observed,'invalid boolean contacted database')
        # Loaded SQLite data takes precedence over a changed snapshot. Explicit
        # flag whitespace and invalid integer environment defaults match Go.
        (schedules/(date+'.json')).write_text('{')
        previous=None
        try:
            for owner in ('go','native','go'):
                output,observed=execute(owner,'spacetime-sync',('--service-date',' '+date+' ','-schedule-dir',' '+str(schedules)+' ','--dry-run=false'),{'HTTP_TIMEOUT_SEC':'bad','TRAIN_RUNTIME_SPACETIME_TOKEN_TTL_SEC':'bad'})
                value=(output,canonical_calls(observed))
                if previous is not None:check(value==previous,'trimmed flags or default integer environment differed')
                previous=value;check(state()==expected_state,'cached schedule did not retain source identity')
        finally:(schedules/(date+'.json')).write_text(json.dumps(initial))
        for trailing in ('','/'):
            source=directory/('default-cache-'+str(len(trailing)))/'schedules';source.mkdir(parents=True)
            (source/(date+'.json')).write_text(json.dumps(initial))
            cache=Path(os.path.dirname(str(source)+trailing))/'train-runtime-cache.db'
            for owner in ('go','native'):
                execute(owner,'spacetime-sync',('-schedule-dir',str(source)+trailing,'-cache-path',''),{'TRAIN_RUNTIME_CACHE_PATH':''})
                check(cache.is_file(),'default cache path changed for trailing separator')
                check(state()==expected_state,'default cache path changed stored identities')
        print('PASS exact CLI exits/help, whitespace/defaults, cached source precedence and default cache paths',flush=True)
        activity={'id':'train:train-1:'+date,'scopeType':'train','subjectId':'train-1','subjectName':'Rīga -> Ogre','serviceDate':date,'timeline':[{'id':'fixture-report','kind':'report','stableId':'telegram:7002','nickname':'Fixture','name':'Inspection started','createdAt':now.isoformat(),'signal':'INSPECTION_STARTED','trainInstanceId':'train-1'}],'comments':[],'votes':[]}
        db_call('service_put_activity',[json.dumps(activity)])
        def normalize_profile(value,zone):
            for key in ('generatedAtUtc','nowLocal'):
                check(abs(datetime.fromisoformat(value[key].replace('Z','+00:00')).timestamp()-time.time())<15,'profile clock not actual current time')
                value.pop(key)
            expected_window=sum(now-timedelta(minutes=30)<=datetime.fromisoformat(t['departure_at'])<=datetime.now(ZoneInfo(zone)).replace(hour=23,minute=59,second=59,microsecond=0) for t in initial['trains'])
            check(value['schedule']['windowTrips']==expected_window,'timezone dashboard window')
            groups=[value['schedule'],*(value['dashboardFanout'] or []),*(value['dashboardProcedures'] or [])]
            for row in groups:
                for key in ('durationMs','avgCallMs'):
                    if key in row:check(math.isfinite(row[key]) and row[key]>=0,'invalid measured latency');row.pop(key)
            return value
        for zone in ('Europe/Riga','Asia/Tokyo','UTC'):
            previous=None
            for owner in ('go','native','go'):
                output,observed=execute(owner,'spacetime-profile',('-limits','2,1,2,9','-timezone',zone))
                value=(normalize_profile(json.loads(output),zone),observed)
                if previous is not None:check(value==previous,'profile output/call fanout differs')
                previous=value
            check(any(row['activitiesReturned']>0 for row in previous[0]['dashboardFanout']),'profile did not read actual populated activity')
        previous=None
        for owner in ('go','native','go'):
            output,observed=execute(owner,'spacetime-profile',('-limits','1','-token-ttl-sec','0x384','-http-timeout-sec','0b11'))
            value=(normalize_profile(json.loads(output),'Europe/Riga'),observed)
            if previous is not None:check(value==previous,'base-0 profile flags changed populated procedure calls')
            previous=value
        previous=None
        for owner in ('go','native','go'):
            output,observed=execute(owner,'spacetime-profile',('-service-date','2000-01-01','-timezone','Local'))
            value=json.loads(output)
            check(value['dashboardFanout'] is None and value['dashboardProcedures'] is None,'empty profile arrays changed from null')
            check(value['schedule']['tripsReturned']==0 and value['schedule']['windowTrips']==0,'absent historical date populated a window')
            for clock_field in ('generatedAtUtc','nowLocal'):value.pop(clock_field)
            value['schedule'].pop('durationMs')
            if previous is not None:check((value,observed)==previous,'empty/Local profile changed shape or calls')
            previous=(value,observed)
        print('PASS actual populated profile procedure/fanout counts, ordering, duplicate limits and three timezones',flush=True)
        for owner in ('go','native'):
            for action,flags,extra in [
                ('spacetime-profile',('-limits','0'),{}),('spacetime-profile',('-limits',' , '),{}),
                ('spacetime-profile',('-timezone','unknown/place'),{}),
                ('spacetime-sync',('-spacetime-key-file',str(directory/'missing-key')),{}),
                ('spacetime-sync',('-service-roles','unauthorized'),{}),
            ]:
                execute(owner,action,flags,extra,expected=1)
            for kind in ('malformed','duplicate-sequence','wrong-date'):
                source=directory/(owner+'-'+kind);source.mkdir();value=snapshot()
                if kind=='malformed':raw='{'
                else:
                    if kind=='duplicate-sequence':value['trains'][0]['stops'][1]['seq']=1
                    if kind=='wrong-date':value['trains'][0]['service_date']='2020-01-01'
                    raw=json.dumps(value)
                (source/(date+'.json')).write_text(raw)
                _,observed=execute(owner,'spacetime-sync',('-schedule-dir',str(source),'-cache-path',str(source/'cache.db')),expected=1)
                check(not observed,'malformed local source reached database')
            blocked=directory/(owner+'-readonly');blocked.mkdir();blocked.chmod(0o500)
            try:
                _,observed=execute(owner,'spacetime-sync',('-cache-path',str(blocked/'cache.db')),expected=1)
                check(not observed,'cache permission denial reached database')
            finally:blocked.chmod(0o700)
            with sqlite3.connect(directory/'cache.db') as connection:
                connection.execute('BEGIN EXCLUSIVE')
                _,observed=execute(owner,'spacetime-sync',expected=1)
                check(not observed,'SQLite writer denial reached remote publication')
        print('PASS malformed/authorization/permission/actual SQLite writer-denial CLI controls',flush=True)
        for owner in ('go','native','go'):
            before=state();mode[0]='fail-append'
            _,observed=execute(owner,'spacetime-sync',expected=1)
            check(state()==before,'failed import exposed partial schedule')
            check(observed[-1][0]=='trainbot_abort_service_day_import','failed import was not aborted')
            execute(owner,'spacetime-sync');check(state()==before,'retry duplicated stored schedule')
        print('PASS actual failed import abort and old/native/old retry with stable stored identities',flush=True)
        for owner in ('go','native'):
            before=state();mode[0]='lose-commit'
            _,observed=execute(owner,'spacetime-sync',expected=1)
            check(state()==before,'lost acknowledgement duplicated or corrupted committed data')
            execute(owner,'spacetime-sync');check(state()==before,'lost acknowledgement retry duplicated data')
            held.clear();release.clear();mode[0]='hold-append';call_start=len(calls)
            child=launch(args(owner,'spacetime-sync'),env,owner+'-interrupted')
            check(held.wait(10),'actual append not reached for interruption')
            child.terminate();check(child.wait(3)==-signal.SIGTERM,'operator signal exit differs')
            mode[0]='normal';release.set();check(state()==before,'terminated partial import became served schedule')
            import_id=next(values[0] for name,values in calls[call_start:] if name.endswith('begin_service_day_import'))
            db_call('abort_service_day_import',[import_id])
            execute(owner,'spacetime-sync');check(state()==before,'interruption retry duplicated data')
        print('PASS actual lost database commit acknowledgement, interruption and retry without duplicate served state',flush=True)
        # The ticket's existing consumer is the retained full legacy server.
        web_port=port()
        web_env=env|{'LONG_POLL_TIMEOUT':'1','SINGLE_INSTANCE_LOCK_PATH':str(directory/'runtime.lock'),'SCRAPER_EXECUTABLE':'/usr/bin/false','TRAIN_BUNDLE_EXECUTABLE':str(ROOT/'target/debug/train-bundle'),'TRAIN_WEB_ENABLED':'true','TRAIN_WEB_BIND_ADDR':'127.0.0.1','TRAIN_WEB_PORT':str(web_port),'TRAIN_WEB_PUBLIC_BASE_URL':f'http://127.0.0.1:{web_port}','TRAIN_WEB_SESSION_SECRET_FILE':str(secret),'TRAIN_WEB_BUNDLE_DIR':str(directory/'bundles'),'TRAIN_WEB_TEST_LOGIN_ENABLED':'true','TRAIN_WEB_TEST_USER_ID':'7001','TRAIN_WEB_TEST_TICKET_SECRET_FILE':str(ticket_secret),'TRAIN_WEB_TEST_TICKET_TTL_SEC':'60'}
        for prefix in ('TRAIN_WEB_',):
            web_env.update({prefix+'SPACETIME_HOST':origin,prefix+'SPACETIME_DATABASE':db_name,prefix+'SPACETIME_OIDC_ISSUER':issuer,prefix+'SPACETIME_OIDC_AUDIENCE':'train-bot-web',prefix+'SPACETIME_JWT_PRIVATE_KEY_FILE':str(key)})
        server=launch([str(server_binary)],web_env,'legacy-login-consumer');anonymous=Browser(web_port)
        wait(lambda:server.poll() is None and anonymous.request('/api/v1/ready')[0]==200)
        clients=[]
        nonces=set()
        for owner in ('go','native','go'):
            output,_=execute(owner,'test-login-link',extra=web_env)
            ticket=urllib.parse.parse_qs(urllib.parse.urlsplit(output.strip()).query)['test_ticket'][0]
            payload,signature=(base64.urlsafe_b64decode(part+'='*(-len(part)%4)) for part in ticket.split('.'))
            claims=json.loads(payload)
            check(list(claims)==['iat','exp','nonce'],'ticket payload field order changed')
            check(abs(claims['iat']-time.time())<3 and claims['exp']-claims['iat']==60,'ticket clock/lifetime changed')
            check(bool(re.fullmatch('[0-9a-f]{32}',claims['nonce'])) and claims['nonce'] not in nonces,'ticket nonce identity changed or repeated')
            nonces.add(claims['nonce'])
            check(hmac.compare_digest(signature,hmac.digest(ticket_secret.read_bytes().strip(),payload,'sha256')),'ticket signature changed')
            client=Browser(web_port);status,_,_=client.request('/api/v1/auth/test','POST',{'ticket':ticket});check(status==200,'actual legacy consumer rejected minted ticket')
            check(client.request('/api/v1/session')[0]==200,'legacy session missing')
            check(client.request('/api/v1/auth/test','POST',{'ticket':ticket})[0]==401,'ticket replay accepted')
            check(client.request('/api/v1/session')[0]==200,'ticket replay broke existing session');clients.append(client)
        server.terminate();check(server.wait(7)==0,'legacy consumer normal stop failed')
        server=launch([str(NATIVE)],web_env,'native-session-consumer')
        wait(lambda:server.poll() is None and anonymous.request('/api/v1/ready')[0]==200)
        for client in clients:
            check(client.request('/api/v1/session')[0]==200,'native did not reuse the same existing authenticated cookie')
            check(client.request('/api/v1/auth/test','POST',{})[0]==404,'native legacy auth route unexpectedly enabled')
        server.terminate();check(server.wait(7)==0,'native consumer normal stop failed')
        for owner in ('go','native'):
            execute(owner,'test-login-link',extra=web_env|{'TRAIN_WEB_TEST_LOGIN_ENABLED':'false'},expected=1)
            execute(owner,'test-login-link',extra=web_env|{'TRAIN_WEB_ENABLED':'false'},expected=1)
            execute(owner,'test-login-link',extra=web_env|{'TRAIN_WEB_TEST_TICKET_SECRET_FILE':str(directory/'missing-secret')},expected=1)
            execute(owner,'test-login-link',extra=web_env|{'TRAIN_WEB_TEST_TICKET_TTL_SEC':'0'},expected=1)
            ticket_secret.write_text('too-short')
            try:execute(owner,'test-login-link',extra=web_env,expected=1)
            finally:ticket_secret.write_text('different-disposable-ticket-secret-longer-than32')
            ticket_secret.chmod(0)
            try:execute(owner,'test-login-link',extra=web_env,expected=1)
            finally:ticket_secret.chmod(0o600)
        print('PASS actual old/native/old login tickets consumed once by retained HTTP owner, same cookies reused by native runtime, disabled native route retained',flush=True)
        source_files=('operators.rs','bin_runtime.rs','config.rs','runtime.rs','lib.rs')
        source_hashes={name:hashlib.sha256((ROOT/'src'/name).read_bytes()).hexdigest() for name in source_files}
        print(json.dumps({'passedChecks':checks,'oracle':ORACLE,'nativeSha256':hashlib.sha256(NATIVE.read_bytes()).hexdigest(),'sourceHashes':source_hashes,'fixture':'real populated SQLite and Spacetime; ordinary proxy failures only'}),flush=True)
        succeeded=True
    finally:
        if 'release' in locals():release.set()
        for child in reversed(children):
            if child.poll() is None:
                child.terminate()
                try:child.wait(7)
                except subprocess.TimeoutExpired:child.kill();child.wait(3)
        for server in servers:server.shutdown();server.server_close()
        for log in logs:log.close()
        if succeeded:
            shutil.rmtree(directory)
            print('PASS all owned CLI/runtime/database/HTTP processes, sockets, keys and state removed',flush=True)
        else:print('Failed owned fixture retained:',directory,file=__import__('sys').stderr)


if __name__=='__main__':main()
