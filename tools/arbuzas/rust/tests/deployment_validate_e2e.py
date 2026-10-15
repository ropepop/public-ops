"""Frozen former deployment owners versus the actual native CLI; no live effects."""
import argparse
import copy
import http.server
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile
import threading
import time

BASELINE = 'e51fae56'
HOST = 'example.invalid'
TUNNEL_IMAGE = 'cloudflare/cloudflared@sha256:12ff5c6992a9863db4da270746af7c244bcaee49353039af8104268a18d6c4f0'
UNSET = 'CHAT_ID PHONE PASSWORD SESSION_FILE API_ID API_ID_FILE API_HASH API_HASH_FILE GOOGLE_API_KEY GOOGLE_API_KEY_FILE MODEL_API_KEY MODEL_API_KEY_FILE MODEL_PROVIDER MODEL_BASE_URL MODEL_NAME MODEL_TIMEOUT GOOGLE_MODEL_AUTO GOOGLE_MODELS_URL GOOGLE_MODEL_POLICY MODEL_NATIVE_OLLAMA MODEL_CALL_DELAY RETRY_BASE_DELAY RETRY_MAX_DELAY DRY_RUN PROCESS_START PROCESS_END POLL_INTERVAL PROCESS_INTERVAL COLLECTION_PAGE_SIZE BATCH_LIMIT MAX_MESSAGE_AGE MIN_CONFIDENCE'.split()

def frozen_oracles(root, source, capture_only=False, native=''):
    names = ['validate_remote_public_app_container_boundary', 'validate_remote_release_identity',
             'validate_remote_qbittorrent_workload_health', 'validate_remote_jellyfin_workload_health']
    functions = []
    for name in names:
        match = re.search(r'^' + name + r'\(\) \{\n.*?(?=^[A-Za-z_][A-Za-z0-9_]*\(\) \{|\Z)', source, re.M | re.S)
        assert match, name
        functions.append(match.group())
    driver = root / 'capture.sh'
    driver.write_text('''set -eu
output=$1
DEPLOYMENT_VALIDATE_REMOTE_TOOL=$2
capture() { printf '%s\n' "$3" >> "$output/$2"; }
validate_remote_probe() { capture "$@"; }
validate_remote_host_probe() { capture "$@"; }
validate_remote_running_services() { :; }
ARBUZAS_QBITTORRENT_TAILSCALE_HOSTNAME=example.invalid
ARBUZAS_QBITTORRENT_INTERNAL_WEBUI_PORT=24680
ARBUZAS_QBITTORRENT_WEBUI_PORT=18080
ARBUZAS_QBITTORRENT_PEER_PORT=45123
ARBUZAS_QBITTORRENT_TAILSCALE_HTTPS_PORT=24680
ARBUZAS_JELLYFIN_HOST_PORT=18096
ARBUZAS_JELLYFIN_INTERNAL_PORT=8096
ARBUZAS_JELLYFIN_TAILSCALE_HOSTNAME=example.invalid
ARBUZAS_JELLYFIN_TAILSCALE_HTTPS_PORT=29096
QBITTORRENT_REMOTE_CONFIG_FILE=/fixture/config
QBITTORRENT_REMOTE_ROOT=/srv/example.invalid/qbittorrent
QBITTORRENT_REMOTE_CONFIG_TOOL=/fixture/qbit-config
JELLYFIN_REMOTE_ROOT=/srv/example.invalid/jellyfin
JELLYFIN_REMOTE_ADMIN_PASSWORD_FILE=/fixture/password
JELLYFIN_BOOTSTRAP_REMOTE_TOOL=/fixture/bootstrap
TAILSCALE_ROUTE_REMOTE_TOOL=/fixture/route
VALIDATION_PROFILE=standard
''' + '\n'.join(functions) + '''
validate_remote_public_app_container_boundary /fixture/release train_bot train_tunnel train_ingress
validate_remote_release_identity /fixture/release train_bot 8080
validate_remote_qbittorrent_workload_health /fixture/release
validate_remote_jellyfin_workload_health /fixture/release
''')
    captured = subprocess.run(['bash', str(driver), str(root), str(native)], capture_output=True)
    assert captured.returncode == 0, captured.stderr
    if capture_only:
        return {path.name:path.read_text() for path in root.iterdir() if path.is_file() and path!=driver}
    sources = {}
    for path in root.iterdir():
        if path.is_file() and path != driver:
            raw = path.read_text()
            for body in re.findall(r"<<'PY'\n(.*?)\nPY", raw, re.S):
                if 'unsafe application state root' in body: command = 'public-state'
                elif 'expected_tunnel_image' in body: command = 'public-container'
                elif 'EXPECTED_RELEASE_SOURCE_COMMIT' in body: command = 'release-identity'
                elif 'housekeeper_host_config' in body: command = 'qbittorrent-inspect'
                elif 'expected_preferences' in body: command = 'qbittorrent-policy'
                elif 'admin password file is empty' in body: command = 'jellyfin-password'
                elif 'unexpected Jellyfin memory limit' in body: command = 'jellyfin-inspect'
                else: continue
                sources[command] = body
            for body in re.findall(r"python3 -c '([^']*)'", raw):
                if '192.0.2.1/28' in body: sources['qbittorrent-network'] = body
                if '192.0.2.1/28' in body: sources['jellyfin-network'] = body
    assert len(sources) == 9, sources.keys()
    result = {}
    for command, body in sources.items():
        path = root / (command + '.py'); path.write_text(body + '\n'); result[command] = path
    return result

def hardened(service, user, pids, tmpfs, memory=None, cpu=None):
    host = {'ReadonlyRootfs': True, 'Privileged': False, 'CapDrop': ['ALL'],
            'SecurityOpt': ['no-new-privileges:true'], 'PidsLimit': pids,
            'LogConfig': {'Type': 'local', 'Config': {'max-file': '3', 'max-size': '10m'}},
            'Tmpfs': tmpfs}
    if memory is not None: host.update(Memory=memory, MemorySwap=memory)
    if cpu is not None: host['NanoCpus'] = cpu
    return {'Config': {'User': user, 'Labels': {'com.docker.compose.service': service},
                       'Image': 'fixture/app:1', 'Env': [], 'Cmd': []},
            'HostConfig': host, 'State': {'OOMKilled': False}, 'Mounts': [],
            'NetworkSettings': {'Networks': {}, 'Ports': {}}}

def mount(destination, source, writable):
    return {'Destination': destination, 'Source': source, 'RW': writable}

def public(service='train_bot', analyzer=False):
    prefix = service.removesuffix('_bot')
    network = 'arbuzas_' + prefix + '_ingress'
    app = hardened(service, '1001:1001', 128,
                   {'/tmp': 'rw,noexec,nosuid,nodev,size=' + ('32m' if prefix == 'train' else '16m'),
                    '/srv/' + prefix + '-bot/run': 'rw,noexec,nosuid,nodev,size=8m'},
                   536870912 if prefix == 'train' else None, 1000000000 if prefix == 'train' else None)
    suffixes = ['state', 'data/schedules', 'data/public-bundles'] if prefix == 'train' else ['state', 'data/catalog/source', 'data/catalog/generated', 'data/public-bundles']
    app['Mounts'] = [mount('/srv/' + prefix + '-bot/' + suffix, '/srv/example.invalid/' + prefix + '-bot/' + suffix, True) for suffix in suffixes]
    app['Mounts'] += [mount('/srv/' + prefix + '-bot/.env', '/etc/example.invalid/env/' + prefix + '-bot.env', False)]
    app['Mounts'] += [mount('/etc/example.invalid/secrets/' + name, '/etc/example.invalid/secrets/' + name, False) for name in
                      [prefix + '-bot-spacetime.key', prefix + '-bot-web-session-secret'] + (['satiksme-telegram-client.secret'] if prefix == 'satiksme' else [])]
    app['NetworkSettings']['Networks'] = {network: {}}
    tunnel = hardened(prefix + '_tunnel', '501:50', 64, {'/tmp': 'rw,noexec,nosuid,nodev,size=8M'})
    tunnel['Config']['Image'] = TUNNEL_IMAGE
    tunnel['Mounts'] = [mount('/etc/cloudflared/config.yml', '/fixture/generated/cloudflared/' + prefix + '-bot.yml', False),
                        mount('/run/example.invalid/cloudflared/credentials.json', '/etc/example.invalid/cloudflared/' + prefix + '-bot.json', False)]
    tunnel['NetworkSettings']['Networks'] = {network: {}}
    if prefix == 'satiksme':
        app['Config']['Env'] = ['OTHER_SETTING=preserve', 'SATIKSME_CHAT_ANALYZER_ENABLED=false']
        app['Config']['Cmd'] = ['Satiksme chat analyzer must stay disabled in the public container\nexport SATIKSME_CHAT_ANALYZER_ENABLED="false"\nunset ' + ' '.join('SATIKSME_CHAT_ANALYZER_' + v for v in UNSET) + '\nmkdir -p /srv/satiksme-bot/run']
    result = [app, tunnel]
    if analyzer:
        extra = hardened('satiksme_analyzer', '0:0', 128, {'/tmp': 'rw,noexec,nosuid,nodev,size=16777216'})
        extra['HostConfig']['CapAdd'] = ['DAC_READ_SEARCH']
        extra['NetworkSettings']['Networks'] = {'arbuzas_satiksme_analyzer_egress': {}}
        extra['Mounts'] = [mount(destination, source, writable) for destination, source, writable in [
            ('/srv/satiksme-chat-analyzer/state', '/srv/example.invalid/satiksme-chat-analyzer/state', True),
            ('/srv/satiksme-bot/data/catalog/generated', '/srv/example.invalid/satiksme-bot/data/catalog/generated', False),
            ('/etc/example.invalid/env/satiksme-chat-analyzer.env', '/etc/example.invalid/env/satiksme-chat-analyzer.env', False),
            ('/etc/example.invalid/secrets/satiksme-chat-analyzer', '/etc/example.invalid/secrets/satiksme-chat-analyzer', False),
            ('/etc/example.invalid/secrets/satiksme-bot-spacetime.key', '/etc/example.invalid/secrets/satiksme-bot-spacetime.key', False)]]
        result.append(extra)
    return result

def preferences():
    return {'async_io_threads':2,'checking_memory_use':8,'connection_speed':10,'disk_io_type':3,'disk_io_read_mode':0,'disk_io_write_mode':0,'disk_queue_size':1048576,'file_pool_size':32,'hashing_threads':1,'max_active_checking_torrents':1,'max_concurrent_http_announces':10,'max_connec':80,'max_connec_per_torrent':20,'max_uploads':12,'max_uploads_per_torrent':4,'queueing_enabled':False,'request_queue_size':50,'save_resume_data_interval':1,'send_buffer_low_watermark':16,'send_buffer_watermark':128,'send_buffer_watermark_factor':25,'socket_receive_buffer_size':65536,'socket_send_buffer_size':65536,'torrent_stop_condition':'MetadataReceived','bypass_local_auth':True,'bypass_auth_subnet_whitelist_enabled':True,'web_ui_reverse_proxy_enabled':True,'web_ui_reverse_proxies_list':'192.0.2.1','web_ui_domain_list':HOST+';localhost;127.0.0.1;qbittorrent','alternative_webui_enabled':True,'alternative_webui_path':'/vuetorrent','web_ui_port':24680,'web_ui_clickjacking_protection_enabled':True,'web_ui_csrf_protection_enabled':True,'web_ui_secure_cookie_enabled':True,'web_ui_host_header_validation_enabled':True,'web_ui_upnp':False,'use_https':False,'listen_port':45123,'temp_path_enabled':True,'max_ratio_enabled':False,'max_ratio_act':0,'max_seeding_time_enabled':False,'max_inactive_seeding_time_enabled':False,
            'save_path':'/downloads/','temp_path':'/downloads/.incomplete///','bypass_auth_subnet_whitelist':'127.0.0.1/32,::1/128,192.0.2.1/28,192.0.2.1/10,2001:db8::1/48','unmanaged':'preserve'}

def ticket_workload_checks(root, native, candidate_deploy, full=True, deadline=False):
    # Fake transports supply response bytes; the actual CLI owns every decision.
    import sys
    fixture=root.resolve()/"ticket fixture's paths";fixture.mkdir()
    commands=fixture/'commands';commands.mkdir()
    release=fixture/'release';app=release/'workloads/ticket-remote/internal/web/static/app.js';app.parent.mkdir(parents=True)
    environment=fixture/'private.env';active=fixture/'active.json';binary=fixture/'running-program';events=fixture/'events.jsonl';state=fixture/'responses.json'
    required=['control_code_request','requestControlCode','--ticket-viewport-height','touch-action: pan-y','VideoDecoder','EncodedVideoChunk','tsf3']
    forbidden=['claim-dialog','confirmClaim','mozBrightness','AmbientLightSensor','screen.brightness','setBrightness','ticket_remote_spacetime_token','ticket_remote_pkce',"send({ type: 'tap', x: options.tap.x","snapTarget: 'control_code_button'","type: 'quick_claim_tap'",'runControlMutation','claimControl()','releaseControl(','revokeControl(','inputQueueLimit = 30','inputDrainDelayMs = 35','generate_control_code','navigator.wakeLock.request','requestFullscreen','toolbarCollapseAnchorPx','gesturechange','dblclick']
    web_forbidden=['RTCPeerConnection','webrtc_ice_config','webrtcVideo','iceTransportPolicy','Savieno WebRTC video','TURN','legacy_frame_in_tsf2_stream',"version: 'legacy'",'configuredFrameEnvelope',"|| 'legacy'"]
    driver='#!'+sys.executable+'\n'+r'''
import json,os,pathlib,sys
root=pathlib.Path(__file__).resolve().parent.parent
state=json.loads((root/'responses.json').read_text());args=sys.argv[1:];name=pathlib.Path(sys.argv[0]).name
with (root/'events.jsonl').open('a') as output: output.write(json.dumps([name,args,os.environ.get('COMPOSE_PROFILES')])+'\n')
services=['ticket_phone_bridge','ticket_remote_spacetime_sidecar','ticket_remote','ticket_remote_tunnel']+(['ticket_hdr_transformer'] if state.get('hdr') else [])
if name=='docker':
    if args[:1]==['compose']:
        assert args[1:7]==['--project-name','example.invalid','--env-file',str(root/'release/release.env'),'-f',str(root/'release/infra/example.invalid/docker/compose.yml')],args
        args=args[7:]
        if args==['config','--services']:
            if state.get('discovery_fail'): print('synthetic-private-never-print');sys.exit(2)
            print('\n'.join(services))
        elif args==['ps','--services','--status','running']:
            if state.get('running_error'): sys.exit(2)
            print('\n'.join(services))
        elif args==['ps'] or args[:2]==['logs','--tail=80']: print('bounded synthetic diagnostic')
        elif args[:4]==['exec','-T','ticket_remote','cat']:
            assert args[4:]==['/usr/local/bin/ticket-remote']
            if state.get('cat_fail'): sys.exit(2)
            sys.stdout.buffer.write((root/'running-program').read_bytes())
        elif args[:2]==['exec','-T'] and args[3:5]==['sh','-lc']:
            script=args[5]
            if state.get('retry_secrets') and '/run/secrets/ticket-remote' in script:
                calls=[json.loads(line) for line in (root/'events.jsonl').read_text().splitlines()]
                if sum('/run/secrets/ticket-remote' in str(row[1]) for row in calls)==1: sys.exit(2)
            if '/api/v1/control-code/' in script:
                route='request' if '/control-code/request' in script else 'close'
                print(state.get('retired_'+route,'410'))
            else: print('synthetic-private-never-print')
        else: raise AssertionError(args)
    elif args[:2]==['ps','-aq']:
        assert args[2:]==['--filter','label=com.docker.compose.project=example.invalid','--filter','label=com.docker.compose.service=ticket_hdr_transformer']
        if state.get('orphan_hdr'): print('old-hdr-container')
    else: raise AssertionError(args)
elif name=='curl':
    url=args[-1]
    if '-fsSI' in args: print('HTTP/2 200\nStrict-Transport-Security: x\nContent-Security-Policy: x\nX-Frame-Options: x\nX-Content-Type-Options: x\n')
    elif url.endswith('/.well-known/openid-configuration'): print('{"issuer":"https://train.fixture.invalid/oidc","jwks_uri":"https://train.fixture.invalid/oidc/jwks.json"}')
    elif url.endswith('/jwks.json'): print('{"keys":[]}')
    elif url=='http://ticket.fixture.invalid/': print(state.get('redirect','308 https://ticket.fixture.invalid/'))
    elif url=='https://ticket.fixture.invalid/': print(state.get('login','302'))
    else: raise AssertionError(args)
else: raise AssertionError(name)
'''
    for name in ['docker','curl']:
        path=commands/name;path.write_text(driver);path.chmod(0o755)
    env=dict(os.environ,PATH=str(commands)+os.pathsep+os.environ['PATH'])
    env.pop('COMPOSE_PROFILES',None)
    count=0
    def run(case, responses=None, program=None, browser=b'current browser\n', accepted=True, preview='0', missing_browser=False, backend='spacetime', mode='spacetime', active_value='{"backendId":"pixel"}'):
        nonlocal count
        state.write_text(json.dumps(responses or {}));events.write_text('')
        binary.write_bytes(b'\x00'.join(p.encode() for p in required) if program is None else program)
        app.unlink(missing_ok=True)
        if not missing_browser: app.write_bytes(browser)
        environment.write_text('TICKET_REMOTE_STATE_BACKEND=wrong\nTICKET_REMOTE_STATE_BACKEND='+backend+'\nTICKET_REMOTE_AUTH_MODE='+mode+'\nTICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID=synthetic\nTICKET_REMOTE_SESSION_SIGNING_KEY=synthetic-private-never-print\nTICKET_REMOTE_SESSION_SIGNING_KEY=\nTICKET_REMOTE_CF_ACCESS_TEAM_DOMAIN=synthetic-private-never-print\nTICKET_REMOTE_CF_ACCESS_AUDIENCE=synthetic\nTICKET_REMOTE_SPACETIME_OIDC_ISSUER=https://train.fixture.invalid/oidc\n')
        active.unlink(missing_ok=True)
        if active_value is not None: active.write_text(active_value)
        argv=[str(native),'ticket-workload',str(release),str(environment),str(active),'19400','ticket.fixture.invalid','train.fixture.invalid',preview]
        tick=time.monotonic()
        result=subprocess.run(argv,capture_output=True,env=env,timeout=110 if mode=='dev' else 15)
        elapsed=time.monotonic()-tick
        rows=[json.loads(line) for line in events.read_text().splitlines()]
        assert (result.returncode==0)==accepted,(case,result.stderr,result.stdout)
        assert b'synthetic-private-never-print' not in result.stdout+result.stderr,(case,'private transport output escaped')
        if (responses or {}).get('discovery_fail'):
            assert len(rows)==3 and rows[0][1][-2:]==['config','--services'] and all(row[1][-1] in ['ps','ticket_remote'] for row in rows[1:]),(case,rows)
        else:
            assert len([row for row in rows if row[1][-4:]==['ps','--services','--status','running']])==(1 if (responses or {}).get('running_error') else 2),(case,'running gate lost final fresh check')
            reads=[row for row in rows if row[1][-2:]==['cat','/usr/local/bin/ticket-remote']]
            assert len(reads)==(0 if missing_browser else 1),(case,reads)
            if preview=='1': assert rows[0][2] is None and all(row[2]=='tuvuma-preview' for row in rows[1:])
            hdr_exec=[row for row in rows if row[0]=='docker' and row[1][7:10]==['exec','-T','ticket_hdr_transformer']]
            hdr_retirement=[row for row in rows if row[0]=='docker' and row[1][:2]==['ps','-aq']]
            assert len(hdr_exec)==int(bool((responses or {}).get('hdr'))) and len(hdr_retirement)==int(not (responses or {}).get('hdr')),(case,'HDR rollback branch missing')
        if (responses or {}).get('orphan_hdr'):
            assert b'Validation failed: retired Ticket HDR transformer is absent' in result.stderr
            assert b'Validate: ticket-remote stale viewer code absent' in result.stdout and any(row[0]=='curl' for row in rows),(case,'ordinary failure stopped later probes')
            assert any(row[1][-3:]==['logs','--tail=80','ticket_remote'] for row in rows),(case,'diagnostics missing')
        if (responses or {}).get('retry_secrets'):
            assert 5<=elapsed<15 and sum('/run/secrets/ticket-remote' in str(row[1]) for row in rows)==2,(case,'healthy-after-retry cadence',elapsed)
        if mode=='dev':
            assert 90<=elapsed<105 and b'Validation failed: ticket-remote auth configured' in result.stderr
            assert b'Validate: ticket-remote stale viewer code absent' in result.stdout,(case,'timeout stopped later probes')
        if backend=='spacetimedb':
            assert not any(row[0]=='curl' and '/oidc/' in row[1][-1] for row in rows),(case,'legacy backend exemption changed')
        count+=1
        return rows,result
    run('healthy')
    run('historical-HDR',{'hdr':True})
    run('preview',preview='1')
    run('discovery-stops',{'discovery_fail':True},accepted=False)
    run('ordinary-failure-continues',{'orphan_hdr':True},accepted=False)
    run('running-read-error-continues',{'running_error':True},accepted=False)
    run('binary-read-error',{'cat_fail':True},accepted=False)
    run('missing-browser',missing_browser=True,accepted=False)
    if full:
        run('healthy-after-retry',{'retry_secrets':True})
        for backend in ['', 'spacetimedb']: run('backend-'+backend,backend=backend)
        for mode in ['', 'spacetimeauth', 'oidc', 'cloudflare', 'cloudflare-access', 'cf-access']: run('auth-'+mode,mode=mode)
        for value in [None,'{}','{"backendId":""}']: run('default-pixel-'+str(value),active_value=value)
        run('public-200-and-301',{'login':'200','redirect':'301 https://ticket.fixture.invalid/path'})
        for index,marker in enumerate(forbidden): run('forbidden-'+str(index),program=b'\x00'.join(p.encode() for p in required)+b'\x00'+marker.encode(),accepted=False)
        for index,marker in enumerate(required): run('missing-required-'+str(index),program=b'\x00'.join(p.encode() for p in required if p!=marker),accepted=False)
        for index,marker in enumerate(web_forbidden): run('web-forbidden-'+str(index),browser=b'current\x00'+marker.encode(),accepted=False)
        run('overlapping-required',program=b'control_code_requestControlCode\x00'+b'\x00'.join(p.encode() for p in required[2:]))
        run('near-forbidden',program=b'\x00'.join(p.encode() for p in required)+b'\x00screenXbrightness')
        run('retired-request-rejected',{'retired_request':'200'},accepted=False)
        run('retired-close-rejected',{'retired_close':'409'},accepted=False)
    if deadline:
        run('auth-deadline-continues',mode='dev',accepted=False)
    if candidate_deploy:
        source=candidate_deploy.read_text()
        functions=[]
        for name in ['shell_quote','validate_remote_ticket_remote_workload_health']:
            found=re.search(r'^'+name+r'\(\) \{\n.*?(?=^[A-Za-z_][A-Za-z0-9_]*\(\) \{|\Z)',source,re.M|re.S)
            assert found,name
            functions.append(found.group())
        capture=fixture/'native-command'
        for failure in ['0','42']:
            driver=fixture/'caller.sh'
            driver.write_text('set -eu\n'+'\n'.join(functions)+'''
REMOTE_VALIDATION_FAILED=0
calls=0
remote_root_shell() { calls=$((calls+1)); printf '%s' "$1" > "$CAPTURE"; return "$FIXTURE_EXIT"; }
mark_remote_validation_failed() { REMOTE_VALIDATION_FAILED=1; }
status=0
validate_remote_ticket_remote_workload_health "$RELEASE" || status=$?
printf '%s %s %s\n' "$status" "$REMOTE_VALIDATION_FAILED" "$calls"
''')
            caller_env=dict(env,DEPLOYMENT_VALIDATE_REMOTE_TOOL=str(native),CAPTURE=str(capture),FIXTURE_EXIT=failure,RELEASE=str(release),ARBUZAS_TICKET_REMOTE_PORT='19400',ARBUZAS_TICKET_REMOTE_HOSTNAME='ticket.fixture.invalid',ARBUZAS_TRAIN_BOT_HOSTNAME='train.fixture.invalid',VALIDATE_TUVUMA='1')
            result=subprocess.run(['bash',str(driver)],capture_output=True,env=caller_env,timeout=5)
            assert result.returncode==0 and result.stdout==(b'0 0 1\n' if failure=='0' else b'1 1 1\n'),result
            parsed=subprocess.run(['bash','-euo','pipefail','-c',"printf '%s\\0' "+capture.read_text().strip()],capture_output=True,env=caller_env,timeout=5)
            assert parsed.returncode==0 and parsed.stdout.split(b'\0')==[value.encode() for value in [str(native),'ticket-workload',str(release),'/etc/example.invalid/env/ticket-remote.env','/srv/example.invalid/ticket-remote/state/active-phone-backend.json','19400','ticket.fixture.invalid','train.fixture.invalid','1','']],parsed
            count+=1
    return count

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--native', type=Path, required=True)
    parser.add_argument('--baseline-file', type=Path)
    parser.add_argument('--state-namespaces', action='store_true', help='Actual root/private-mount filesystem checks on Linux')
    parser.add_argument('--candidate-deploy', type=Path, help='Unapplied real deployment caller for shell-to-native ABI proof')
    args = parser.parse_args()
    source = args.baseline_file.read_text() if args.baseline_file else subprocess.check_output(['git','show',BASELINE+':tools/example.invalid/deploy.sh'],cwd=Path(__file__).resolve().parents[4]).decode()
    with tempfile.TemporaryDirectory(prefix='deployment-validate-') as temporary:
        root = Path(temporary)
        oracle = frozen_oracles(root, source)
        env = dict(os.environ, EXPECTED_RELEASE_ID='fixture-r1', EXPECTED_RELEASE_SOURCE_COMMIT='01234567', EXPECTED_RELEASE_SOURCE_DIRTY='clean', EXPECTED_RELEASE_SOURCE_SHA256='a'*64)
        checks = ticket_workload_checks(root,args.native.resolve(),args.candidate_deploy) if args.candidate_deploy else 0
        def compare(command, values, suffix=(), success=None, current_contract=False):
            nonlocal checks
            paths=[]
            for i,value in enumerate(values):
                path=root/f'input-{i}'
                if isinstance(value, bytes): path.write_bytes(value)
                elif command in ['jellyfin-password'] or command=='qbittorrent-policy' and i==2: path.write_text(value)
                else: path.write_text(json.dumps(value,ensure_ascii=False))
                paths.append(str(path))
            before=[Path(p).read_bytes() for p in paths]
            stdin=None
            if command.endswith('-network'):
                stdin=Path(paths[0]).read_bytes(); old_args=[]
            else: old_args=paths+list(suffix if command=='public-container' else suffix[:1] if command=='jellyfin-inspect' else ())
            old=None if current_contract else subprocess.run(['python3','-B',str(oracle[command]),*old_args],input=stdin,capture_output=True,env=env,timeout=10)
            new=subprocess.run([str(args.native),command,*paths,*suffix],capture_output=True,env=env,timeout=10)
            if old is not None:
                assert (old.returncode==0)==(new.returncode==0), (command,values,suffix,old.stderr,new.stderr)
                assert old.stdout==new.stdout==b'',(command,old.stdout,new.stdout)
            else: assert new.stdout==b'',(command,new.stdout)
            if success is not None: assert (new.returncode==0)==success,(command,new.stderr)
            assert [Path(p).read_bytes() for p in paths]==before,'Read-only validator changed input'
            checks+=1
        for service,analyzer in [('train_bot',False),('satiksme_bot',False),('satiksme_bot',True)]:
            healthy=public(service,analyzer)
            suffix=(service,service.removesuffix('_bot')+'_tunnel','arbuzas_'+service.removesuffix('_bot')+'_ingress')
            compare('public-container',[healthy],suffix,True)
            for index,c in enumerate(healthy):
                for field in ['ReadonlyRootfs','Privileged','CapDrop','SecurityOpt','PidsLimit','LogConfig','Tmpfs']:
                    damaged=copy.deepcopy(healthy);del damaged[index]['HostConfig'][field]
                    compare('public-container',[damaged],suffix,False)
                for key in ['User','Image'] if index else ['User']:
                    damaged=copy.deepcopy(healthy);damaged[index]['Config'][key]='unexpected'
                    compare('public-container',[damaged],suffix,False)
                for field in ['Mounts']:
                    damaged=copy.deepcopy(healthy);damaged[index][field]=[]
                    compare('public-container',[damaged],suffix,False)
                damaged=copy.deepcopy(healthy);damaged[index]['NetworkSettings']['Ports']={'123/tcp':[{'HostIp':'0.0.0.0','HostPort':'123'}]}
                compare('public-container',[damaged],suffix,False)
                damaged=copy.deepcopy(healthy);damaged[index]['NetworkSettings']['Networks']={'wrong':{}}
                compare('public-container',[damaged],suffix,False)
            if service=='satiksme_bot':
                for mutate in ['credential','command','unset','unicode-unset','mark-unset','unicode16-unset','unicode-flag','analyzer-image','analyzer-cap']:
                    damaged=copy.deepcopy(healthy)
                    if mutate=='credential': damaged[0]['Config']['Env'].append('SATIKSME_CHAT_ANALYZER_API_HASH=synthetic-private')
                    elif mutate=='command': damaged[0]['Config']['Cmd']=['exit 0']
                    elif mutate=='unset': damaged[0]['Config']['Cmd'][0]=damaged[0]['Config']['Cmd'][0].replace('SATIKSME_CHAT_ANALYZER_PASSWORD','WRONG')
                    elif mutate in ['unicode-unset','mark-unset','unicode16-unset']:
                        prefix={'unicode-unset':'é','mark-unset':'\u0301','unicode16-unset':'\u1c89'}[mutate]
                        damaged[0]['Config']['Cmd'][0]=damaged[0]['Config']['Cmd'][0].replace('\nunset ', '\n'+prefix+'unset ')
                    elif mutate=='unicode-flag': damaged[0]['Config']['Cmd'][0]=damaged[0]['Config']['Cmd'][0].replace('mkdir -p ', 'mkdir -pé ')
                    elif not analyzer: continue
                    elif mutate=='analyzer-image': damaged[2]['Config']['Image']='wrong'
                    else: damaged[2]['HostConfig']['CapAdd']=[]
                    # Current Rust Unicode16 word boundaries include marks/new letters,
                    # unlike the older frozen Python expression.
                    compare('public-container',[damaged],suffix,False,current_contract=mutate in ['mark-unset','unicode16-unset'])
                if analyzer:
                    damaged=copy.deepcopy(healthy);damaged[2]['NetworkSettings']['Ports']=['malformed']
                    compare('public-container',[damaged],suffix,False)
        qbit=[{'HostConfig':{'Memory':805306368,'MemoryReservation':402653184,'MemorySwap':805306368},'State':{'OOMKilled':False},'NetworkSettings':{'Ports':{'24680/tcp':[{'HostIp':'127.0.0.1','HostPort':'18080'}],'45123/tcp':[{'HostIp':'0.0.0.0','HostPort':'45123'}],'45123/udp':[{'HostIp':'::','HostPort':'45123'}]}}}]
        house=[{'HostConfig':{'Memory':134217728,'MemorySwap':134217728},'State':{'OOMKilled':False}}]
        compare('qbittorrent-inspect',[qbit,house],('24680','18080','45123'),True)
        for field in qbit[0]['HostConfig']:
            damaged=copy.deepcopy(qbit);damaged[0]['HostConfig'][field]=0
            compare('qbittorrent-inspect',[damaged,house],('24680','18080','45123'),False)
        for protocol in ['tcp','udp']:
            damaged=copy.deepcopy(qbit);damaged[0]['NetworkSettings']['Ports']['45123/'+protocol][0]['HostIp']='::1'
            compare('qbittorrent-inspect',[damaged,house],('24680','18080','45123'),False)
        prefs=preferences();status={'healthy':True,'soft_cap_bytes':25769803776};environment='QBITTORRENT_URL=http://qbittorrent:24680\nDOWNLOAD_PATH=/downloads\nSOFT_CAP_BYTES=25769803776\nMIN_COMPLETED_AGE=168h\nMIN_RATIO=1.0\nUNMANAGED=preserve=exact\n';build={'libtorrent':'2.0.11'}
        compare('qbittorrent-policy',[prefs,status,environment,build],(HOST,'24680','45123'),True)
        for key in prefs:
            if key=='unmanaged': continue
            for actual in [None,'wrong']:
                damaged=copy.deepcopy(prefs)
                if actual is None: damaged.pop(key)
                else: damaged[key]=actual
                compare('qbittorrent-policy',[damaged,status,environment,build],(HOST,'24680','45123'),False)
        for key,value in prefs.items():
            if type(value) is bool:
                damaged=copy.deepcopy(prefs);damaged[key]=int(value)
                compare('qbittorrent-policy',[damaged,status,environment,build],(HOST,'24680','45123'),True)
        for value in [environment.replace('\n','\r\n'),environment.replace('\n','\r'),environment+'MIN_RATIO=wrong\n',environment+'QBITTORRENT_USERNAME=synthetic\n']:
            compare('qbittorrent-policy',[prefs,status,value,build],(HOST,'24680','45123'),value.endswith('preserve=exact\r\n') or value.endswith('preserve=exact\r'))
        jelly=[{'HostConfig':{'Memory':536870912,'MemoryReservation':134217728,'MemorySwap':536870912,'NanoCpus':750000000,'PidsLimit':256,'ReadonlyRootfs':True,'Privileged':False,'CapDrop':['ALL'],'SecurityOpt':['no-new-privileges:true'],'Tmpfs':{}},'State':{'OOMKilled':False},'Config':{'User':'1001:1001'},'Mounts':[mount('/'+v,'/srv/example.invalid/jellyfin/'+v,True) for v in ['config','cache','tmp','transcodes']]+[mount('/media','/srv/example.invalid/qbittorrent/storage/payload',False)],'NetworkSettings':{'Networks':{'arbuzas_jellyfin_private':{}},'Ports':{'8096/tcp':[{'HostIp':'127.0.0.1','HostPort':'18096'}],'1900/udp':None}}}]
        compare('jellyfin-inspect',[jelly],('1001:1001','8096','18096'),True)
        for key in jelly[0]['HostConfig']:
            damaged=copy.deepcopy(jelly);del damaged[0]['HostConfig'][key]
            compare('jellyfin-inspect',[damaged],('1001:1001','8096','18096'),key=='Tmpfs')
        damaged=copy.deepcopy(jelly);damaged[0]['Mounts'][-1]['RW']=True
        compare('jellyfin-inspect',[damaged],('1001:1001','8096','18096'),False)
        for jelly_network in [False,True]:
            command='jellyfin-network' if jelly_network else 'qbittorrent-network';subnet='192.0.2.1/28' if jelly_network else '192.0.2.1/28';gateway='192.0.2.1' if jelly_network else '192.0.2.1'
            network=[{'IPAM':{'Config':[{'Subnet':subnet,'Gateway':gateway}]},'Containers':{'one':{'Name':'arbuzas-jellyfin-1','IPv4Address':'192.0.2.1/28'}} if jelly_network else {'one':{'Name':'arbuzas-qbittorrent-1'},'two':{'Name':'arbuzas-qbittorrent_housekeeper-1'}},'Options':{'com.docker.network.bridge.enable_icc':'false'}}]
            compare(command,[network],success=True)
            for key in ['IPAM','Containers','Options'] if jelly_network else ['IPAM','Containers']:
                damaged=copy.deepcopy(network);damaged[0][key]={}
                compare(command,[damaged],success=False)
        version={'version':{'releaseId':'fixture-r1','commit':'01234567','dirty':'clean','sourceSha256':'a'*64,'buildTime':'2026-10-14T03:18:47Z'},'privateFixture':'never printed'}
        compare('release-identity',[version],success=True)
        dirty=copy.deepcopy(version);dirty['version']['dirty']='dirty'
        env['EXPECTED_RELEASE_SOURCE_DIRTY']='dirty'
        compare('release-identity',[dirty],success=True)
        env['EXPECTED_RELEASE_SOURCE_DIRTY']='clean'
        for key in version['version']:
            damaged=copy.deepcopy(version);damaged['version'][key]='wrong'
            compare('release-identity',[damaged],success=False,current_contract=key=='buildTime')
        for key,expected in [('releaseId','EXPECTED_RELEASE_ID'),('commit','EXPECTED_RELEASE_SOURCE_COMMIT'),
                ('dirty','EXPECTED_RELEASE_SOURCE_DIRTY'),('sourceSha256','EXPECTED_RELEASE_SOURCE_SHA256')]:
            damaged=copy.deepcopy(version);damaged['version'][key]='unknown'
            original=env[expected];env[expected]='unknown'
            compare('release-identity',[damaged],success=False,current_contract=True)
            env[expected]=original
        for value in (None,'','unknown','2026-99-99T00:00:00Z'):
            damaged=copy.deepcopy(version);damaged['version']['buildTime']=value
            compare('release-identity',[damaged],success=False,current_contract=True)
        damaged=copy.deepcopy(version);del damaged['version']['buildTime']
        compare('release-identity',[damaged],success=False,current_contract=True)
        for value in [None,[],{}, {'version':None}]: compare('release-identity',[value],success=False)
        for value,accepted in [('x'*32,True),(' \n'+'é'*32+'\r\n',True),('x'*31,False),('x'*32+' y',False),('\u001c'+'z'*32+'\u001f',True),('x'*31+'\u200b',True),('x'*32+'\u0085y',False),('x'*32+'\ufeff',True), (b'\xff',False)]:
            compare('jellyfin-password',[value],success=accepted)
        if args.candidate_deploy:
            capture=root/'candidate-capture';capture.mkdir()
            scripts=frozen_oracles(capture,args.candidate_deploy.read_text(),True,args.native.resolve())
            inputs=root/'caller inputs with spaces';inputs.mkdir()
            for name,value in [('preferences.json',prefs),('housekeeper-status.json',status),('build-info.json',build)]:
                (inputs/name).write_text(json.dumps(value))
            (inputs/'housekeeper.env').write_text(environment)
            password=inputs/'password';password.write_text('synthetic-password-with-at-least-thirty-two-characters')
            shell_env=dict(env,tmpdir=str(inputs),ARBUZAS_JELLYFIN_PUID='1001',ARBUZAS_JELLYFIN_PGID='1001')
            shell_env.update({key.replace('EXPECTED_','ARBUZAS_'):value for key,value in env.items() if key.startswith('EXPECTED_RELEASE_')})
            deliveries=0
            for script in scripts.values():
                for line in script.splitlines():
                    if str(args.native.resolve()) not in line or ' public-state ' in line: continue
                    kind=next(name for name in oracle if ' '+name+' ' in line)
                    path=inputs/'input.json';house_path=inputs/'house.json';house_path.write_text(json.dumps(house))
                    value={'public-container':public(),'release-identity':version,'qbittorrent-inspect':qbit,'jellyfin-inspect':jelly}.get(kind)
                    if value is not None:path.write_text(json.dumps(value))
                    if kind.endswith('-network'):
                        value=[{'IPAM':{'Config':[{'Subnet':'192.0.2.1/28' if kind.startswith('jellyfin') else '192.0.2.1/28','Gateway':'192.0.2.1' if kind.startswith('jellyfin') else '192.0.2.1'}]},'Containers':{'jelly':{'Name':'arbuzas-jellyfin-1','IPv4Address':'192.0.2.1/28'}} if kind.startswith('jellyfin') else {'qbit':{'Name':'arbuzas-qbittorrent-1'},'house':{'Name':'arbuzas-qbittorrent_housekeeper-1'}},'Options':{'com.docker.network.bridge.enable_icc':'false'}}]
                        shell_env['network_json']=json.dumps(value)
                    shell_env.update(tmp=str(path),inspect_json=str(path),housekeeper_inspect_json=str(house_path))
                    line=line.replace('/fixture/password',str(password))
                    run=subprocess.run(['bash','-euo','pipefail','-c','sudo() { [[ "$1" == -n ]]; shift; "$@"; }; '+line],capture_output=True,env=shell_env,timeout=5)
                    assert run.returncode==0 and not run.stdout,(kind,line,run.stderr)
                    deliveries+=1
            assert deliveries==8,deliveries
            checks+=deliveries
        for command,values,suffix in [('public-container',[public()],('train_bot','train_tunnel','arbuzas_train_ingress')),('qbittorrent-inspect',[qbit,house],('24680','18080','45123')),('jellyfin-inspect',[jelly],('1001:1001','8096','18096')),('release-identity',[version],()),('qbittorrent-network',[[]],())]:
            for malformed in [b'{bad',b'\xff',b'null',b'[]']:
                compare(command,[malformed]+values[1:],suffix,False)
        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                bodies = {'/healthy': (200,json.dumps(version).encode()),
                          '/mismatch': (200,b'{"version":{"releaseId":"wrong"}}'),
                          '/denied': (401,json.dumps(version).encode()),
                          '/malformed': (200,b'{bad'), '/partial': (200,b'{"version":')}
                code,body=bodies[self.path]
                self.send_response(code)
                self.send_header('Content-Length',str(len(body)+(100 if self.path=='/partial' else 0)))
                self.end_headers();self.wfile.write(body);self.close_connection=True
            def log_message(self,*args): pass
        server=http.server.HTTPServer(('127.0.0.1',0),Handler)
        thread=threading.Thread(target=server.serve_forever);thread.start()
        try:
            for route in ['/healthy','/mismatch','/denied','/malformed','/partial']:
                results=[]
                for provider,command in enumerate([['python3','-B',str(oracle['release-identity'])],[str(args.native),'release-identity']]):
                    path=root/f'http-{provider}.json'
                    with path.open('wb') as output:
                        response=subprocess.run(['curl','-fsS','--max-time','3',f'http://127.0.0.1:{server.server_port}'+route],stdout=output,stderr=subprocess.PIPE)
                    if route in ['/denied','/partial']:
                        assert response.returncode==(22 if route=='/denied' else 18)
                        results.append((False,False));continue
                    assert response.returncode==0,response.stderr
                    validated=subprocess.run(command+[str(path)],capture_output=True,env=env,timeout=5)
                    assert not validated.stdout
                    results.append((True,validated.returncode==0))
                assert results[0]==results[1]==((False,False) if route in ['/denied','/partial'] else (True,route=='/healthy')),(route,results)
                checks+=1
        finally:
            server.shutdown();thread.join();server.server_close()
        if args.state_namespaces:
            assert os.geteuid()==0 and os.uname().sysname=='Linux'
            namespace='''set -eu
mount --make-rprivate /
mount --bind "$1" "/srv/example.invalid/$2-bot"
shift 2
exec "$@"
'''
            for service in ['train_bot','satiksme_bot']:
                prefix=service.removesuffix('_bot')
                suffixes=['state','data/schedules','data/public-bundles'] if prefix=='train' else ['state','data/catalog/source','data/catalog/generated','data/public-bundles']
                for mode in ['healthy','root-mode','root-link','child-link','child-owner','missing-root','invalid-byte-name']:
                    state=root/f'state-{checks}';state.mkdir()
                    for suffix in suffixes:
                        directory=state/suffix;directory.mkdir(parents=True,exist_ok=True);directory.chmod(0o750)
                        os.chown(directory,1001,1001)
                    child=state/'state/retained';child.write_bytes(b'synthetic private bytes unchanged');os.chown(child,1001,1001)
                    if mode=='root-mode': (state/'state').chmod(0o700)
                    if mode=='root-link':
                        (state/'state').rename(state/'real');(state/'state').symlink_to('real')
                    if mode=='child-link': child.unlink();child.symlink_to('../outside')
                    if mode=='child-owner': os.chown(child,0,0)
                    if mode=='missing-root': child.unlink();(state/'state').rmdir()
                    if mode=='invalid-byte-name':
                        raw=os.fsencode(state/'state')+b'/\xff';descriptor=os.open(raw,os.O_WRONLY|os.O_CREAT,0o600);os.write(descriptor,b'unchanged');os.close(descriptor);os.chown(raw,1001,1001)
                    before={os.fsencode(p.relative_to(state)):(p.lstat().st_mode,p.lstat().st_uid,p.lstat().st_gid,os.readlink(p) if p.is_symlink() else p.read_bytes() if p.is_file() else None) for p in state.rglob('*')}
                    for command in [['python3','-B',str(oracle['public-state']),service],[str(args.native),'public-state',service]]:
                        result=subprocess.run(['unshare','--mount','--propagation','private','bash','-c',namespace,'state-fixture',str(state),prefix]+command,capture_output=True,timeout=10)
                        assert (result.returncode==0)==(mode in ['healthy','invalid-byte-name']),(mode,result.stderr)
                        assert not result.stdout
                        if mode in ['root-mode','root-link']: assert b'unsafe application state root:' in result.stderr,result.stderr
                        if mode in ['child-link','child-owner']: assert b'unsafe application state metadata:' in result.stderr,result.stderr
                    after={os.fsencode(p.relative_to(state)):(p.lstat().st_mode,p.lstat().st_uid,p.lstat().st_gid,os.readlink(p) if p.is_symlink() else p.read_bytes() if p.is_file() else None) for p in state.rglob('*')}
                    assert before==after,'Read-only state check changed owned files'
                    checks+=1
        # Real FIFO interruption, no child transports or file effects.
        fifo=root/'blocked.json';os.mkfifo(fifo)
        for command in [['python3','-B',str(oracle['release-identity']),str(fifo)],[str(args.native),'release-identity',str(fifo)]]:
            process=subprocess.Popen(command,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
            deadline=time.monotonic()+5
            while True:
                try: descriptor=os.open(fifo,os.O_WRONLY|os.O_NONBLOCK);break
                except OSError:
                    assert process.poll() is None and time.monotonic()<deadline
                    time.sleep(.01)
            os.write(descriptor,b'{"version":');assert process.poll() is None
            process.send_signal(signal.SIGTERM);out,err=process.communicate(timeout=5)
            os.close(descriptor)
            assert process.returncode==-signal.SIGTERM and not out
            checks+=1
        print(f'PASS {checks} actual frozen/current CLI populated Docker/API/secret/Unicode/denial/type/malformed/interruption cases; read-only inputs unchanged')

if __name__=='__main__': main()
