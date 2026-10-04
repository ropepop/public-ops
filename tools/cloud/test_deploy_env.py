#!/usr/bin/env python3
"""Task credential/configuration lifetime; authentication itself is proved in cloud trials."""
import base64
from datetime import datetime
import fcntl
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import stat
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
SSH = shutil.which('ssh')
KEYGEN = shutil.which('ssh-keygen')
CURL = shutil.which('curl')


with tempfile.TemporaryDirectory(prefix='deploy-env-check-', dir='/tmp') as raw:
    root = Path(raw)
    repo = root / 'repo'
    (repo / 'tools/cloud').mkdir(parents=True)
    for name in ['deploy-env.sh', 'env.sh']:
        shutil.copyfile(ROOT / 'tools/cloud' / name, repo / 'tools/cloud' / name)
    access = repo / 'pixel/access'
    access.mkdir(parents=True)
    (repo / 'pixel/tools').mkdir()
    shutil.copyfile(ROOT / 'pixel/tools/transport.sh', repo / 'pixel/tools/transport.sh')
    subprocess.run([KEYGEN, '-q', '-t', 'ed25519', '-N', '', '-f', str(access / 'pixel_ssh')], check=True)
    (access / 'known_hosts').write_text('[192.0.2.1]:2222 ' + (access / 'pixel_ssh.pub').read_text())
    key = root / 'server-key'
    subprocess.run([KEYGEN, '-q', '-t', 'ed25519', '-N', '', '-f', str(key)], check=True)
    bin_dir = root / 'bin'
    bin_dir.mkdir()
    daemon = bin_dir / 'tailscaled'
    daemon.write_text('''#!/usr/bin/env python3
import json,os,pathlib,socket,sys,time
path=next(v.split('=',1)[1] for v in sys.argv if v.startswith('--socket='))
state=pathlib.Path(next(v.split('=',1)[1] for v in sys.argv if v.startswith('--state=')))
assert state.read_bytes()==b'disposable-persistent-state-marker'
assert state.stat().st_mode & 0o777 == 0o600
pathlib.Path(os.environ['DAEMON_PID_FILE']).write_text(str(os.getpid()))
pathlib.Path(os.environ['DAEMON_STATE_FILE']).write_text(str(state))
sock=socket.socket(socket.AF_UNIX); sock.bind(path); sock.listen()
if os.environ.get('NETWORK_LOG_FILE'):
    print(pathlib.Path(os.environ['NETWORK_LOG_FILE']).read_text(),flush=True)
while True:
    with sock.accept()[0] as connection:
        connection.settimeout(6)
        request=b''
        while b'\\r\\n\\r\\n' not in request and len(request)<16384:
            part=connection.recv(1024)
            if not part: break
            request+=part
        lines=request.decode('ascii').split('\\r\\n')
        proof={'request_line':lines[0], 'headers':dict(line.split(': ',1) for line in lines[1:] if ': ' in line)}
        pathlib.Path(os.environ['LOCALAPI_REQUEST_REPORT']).write_text(json.dumps(proof))
        if os.environ.get('LOCALAPI_WAIT'):
            pathlib.Path(os.environ['LOCALAPI_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
            time.sleep(120)
        response=pathlib.Path(os.environ['LOCALAPI_RESPONSE_FILE']).read_bytes()
        connection.sendall(response)
        try: connection.recv(1)
        except OSError: pass
''')
    (bin_dir / 'tailscale').write_text('''#!/usr/bin/env python3
import json,os,pathlib,sys,time
if os.environ.get('NETWORK_CALL_REPORT'):
    with pathlib.Path(os.environ['NETWORK_CALL_REPORT']).open('a') as output:
        output.write(json.dumps(sys.argv[1:])+'\\n')
if 'status' in sys.argv:
    if os.environ.get('NETWORK_STATUS_WAIT'):
        pathlib.Path(os.environ['NETWORK_STATUS_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
        time.sleep(120)
    if os.environ.get('NETWORK_STATUS_SEQUENCE'):
        counter=pathlib.Path(os.environ['NETWORK_STATUS_COUNTER'])
        index=int(counter.read_text()) if counter.exists() else 0
        snapshots=json.loads(pathlib.Path(os.environ['NETWORK_STATUS_SEQUENCE']).read_text())
        counter.write_text(str(index+1))
        print(snapshots[min(index,len(snapshots)-1)])
    else:
        print(pathlib.Path(os.environ['NETWORK_STATUS_FILE']).read_text())
    raise SystemExit(int(os.environ.get('NETWORK_STATUS_EXIT','0')))
if 'ping' in sys.argv:
    tsmp='--tsmp' in sys.argv
    prefix='NETWORK_TSMP_' if tsmp else 'NETWORK_PING_'
    if os.environ.get(prefix+'WAIT'):
        pathlib.Path(os.environ[prefix+'WAIT']).write_text(json.dumps({'pid':os.getpid()}))
        time.sleep(120)
    print(pathlib.Path(os.environ[prefix+'FILE']).read_text())
    raise SystemExit(int(os.environ.get(prefix+'EXIT','0')))
if 'logout' in sys.argv:
    pathlib.Path(os.environ['LOGOUT_REPORT']).write_text('unexpected logout')
    raise SystemExit(1)
if 'up' in sys.argv:
    auth=next(v.split('=',1)[1] for v in sys.argv if v.startswith('--auth-key='))
    assert auth.startswith('file:')
    path=pathlib.Path(auth[5:])
    assert path.read_text()=='tskey-client-disposable-fixture-oauth-marker?ephemeral=false&preauthorized=true'
    assert path.stat().st_mode & 0o777 == 0o600
    assert '--advertise-tags=tag:ops-cursor' in sys.argv
if 'up' in sys.argv and os.environ.get('TAILSCALE_WAIT'):
    pathlib.Path(os.environ['TAILSCALE_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
    time.sleep(120)
''')
    (bin_dir / 'socat').write_text('#!/bin/sh\nexit 0\n')
    # Keep the installed HTTP client, recording its PID to verify cancellation.
    (bin_dir / 'curl').write_text('''#!/usr/bin/env python3
import os,pathlib
pathlib.Path(os.environ['CURL_PID_FILE']).write_text(str(os.getpid()))
os.execv(os.environ['REAL_CURL'],[os.environ['REAL_CURL'],*__import__('sys').argv[1:]])
''')
    # Native OpenSSH parses the generated config. The auth double protects the
    # independent lifecycle contract without contacting production.
    (bin_dir / 'ssh').write_text('''#!/usr/bin/env python3
import json,os,pathlib,stat,subprocess,sys,time
if '-G' in sys.argv:
    raise SystemExit(subprocess.run([os.environ['REAL_SSH'],'-F',os.environ['HOME']+'/.ssh/config',*sys.argv[1:]]).returncode)
if os.environ.get('NETWORK_CALL_REPORT'):
    with pathlib.Path(os.environ['NETWORK_CALL_REPORT']).open('a') as output:
        output.write(json.dumps(['ssh',*sys.argv[1:]])+'\\n')
if os.environ.get('AUTH_WAIT'):
    pathlib.Path(os.environ['AUTH_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
    time.sleep(120)
if os.environ.get('AUTH_STDERR'):
    print(os.environ['AUTH_STDERR'],file=sys.stderr)
if os.environ.get('SSH_STDERR_REPORT'):
    meta=os.fstat(2)
    pathlib.Path(os.environ['SSH_STDERR_REPORT']).write_text(json.dumps({'regular':stat.S_ISREG(meta.st_mode),'mode':meta.st_mode & 0o777}))
raise SystemExit(int(os.environ.get('AUTH_EXIT','0')))
''')
    for p in bin_dir.iterdir():
        p.chmod(0o755)
    home = root / 'home'
    (home / '.ssh').mkdir(parents=True)
    original = 'Host unrelated\n  HostName example.invalid\n'
    config = home / '.ssh/config'
    config.write_text(original)
    config.chmod(0o644)
    persistent = home / '.local/state/ops-cloud/tailscale'
    persistent.mkdir(parents=True, mode=0o700)
    saved = persistent / 'tailscaled.state'
    saved.write_bytes(b'disposable-persistent-state-marker')
    saved.chmod(0o600)
    temp = root / 'runtime'
    temp.mkdir()
    daemon_pid_file = root / 'daemon.pid'
    daemon_state_file = root / 'daemon-state'
    logout_report = root / 'logout-report'
    curl_pid_file = root / 'curl.pid'
    env = dict(os.environ, HOME=str(home), TMPDIR=str(temp), PATH=str(bin_dir) + ':' + os.environ['PATH'], REAL_SSH=SSH,
               REAL_CURL=CURL, CURL_PID_FILE=str(curl_pid_file),
               DAEMON_PID_FILE=str(daemon_pid_file), DAEMON_STATE_FILE=str(daemon_state_file), LOGOUT_REPORT=str(logout_report))
    env.pop('OPS_CLOUD_PRE_SSH_TSMP', None)
    env.update(OPS_DEPLOY_SSH_KEY_B64=base64.b64encode(key.read_bytes()).decode(),
               OPS_DEPLOY_KNOWN_HOSTS_B64=base64.b64encode(('192.0.2.1 ' + key.with_suffix('.pub').read_text()).encode()).decode(),
               OPS_TAILSCALE_OAUTH_SECRET='tskey-client-disposable-fixture-oauth-marker',
               OPS_ANDROID_KEYSTORE_B64=base64.b64encode(b'disposable-keystore-marker').decode(),
               OPS_ANDROID_KEYSTORE_FILE='disposable-signing-path-marker',
               OPS_ANDROID_KEYSTORE_PASSWORD='disposable-password-marker',
               OPS_ANDROID_KEY_ALIAS='fixture-alias', OPS_ANDROID_KEY_PASSWORD='disposable-key-password-marker',
               PIXEL_DEVICE_SSH_PASSWORD='disposable-bootstrap-password-marker')
    adapter = repo / 'tools/cloud/deploy-env.sh'
    report = root / 'report.json'
    inspect = '''import json,os,pathlib,stat,subprocess,sys
home=pathlib.Path(os.environ['HOME']); config=home/'.ssh/config'
state=subprocess.check_output(['ssh','-G',sys.argv[1]],stderr=subprocess.DEVNULL,text=True)
settings=dict(line.split(' ',1) for line in state.splitlines())
key=pathlib.Path(settings['identityfile'])
known=pathlib.Path(settings['userknownhostsfile'])
assert stat.S_IMODE(key.stat().st_mode)==0o600
assert stat.S_IMODE(known.stat().st_mode)==0o600
assert stat.S_IMODE(key.parent.stat().st_mode)==0o700
assert settings['stricthostkeychecking']=='true'
assert settings['controlmaster']=='false' and settings['controlpersist']=='no'
assert 'controlpath' not in settings
assert settings['proxycommand'].endswith(sys.argv[2])
assert '--socket='+str(key.parent/'tailscale.sock') in settings['proxycommand']
assert settings['hostname']==sys.argv[3]
assert settings['hostkeyalias']==('192.0.2.1' if sys.argv[1]=='example.invalid' else '[192.0.2.1]:2222')
subprocess.run(['ssh-keygen','-F',settings['hostkeyalias'],'-f',str(known)],check=True,stdout=subprocess.DEVNULL)
assert 'Host unrelated' in config.read_text()
assert not any(os.environ.get(k) for k in ['OPS_DEPLOY_SSH_KEY_B64','OPS_DEPLOY_KNOWN_HOSTS_B64','OPS_TAILSCALE_OAUTH_SECRET','OPS_ANDROID_KEYSTORE_B64'])
signing=os.environ.get('OPS_ANDROID_KEYSTORE_FILE')
if sys.argv[1]=='example.invalid':
    assert not any(os.environ.get(k) for k in ['OPS_ANDROID_KEYSTORE_FILE','OPS_ANDROID_KEYSTORE_PASSWORD','OPS_ANDROID_KEY_ALIAS','OPS_ANDROID_KEY_PASSWORD']), 'Server task inherited Android signing inputs'
if sys.argv[1]=='192.0.2.1':
    assert pathlib.Path(signing).read_bytes()==b'disposable-keystore-marker'
    assert stat.S_IMODE(pathlib.Path(signing).stat().st_mode)==0o600
    assert not os.environ.get('PIXEL_DEVICE_SSH_PASSWORD')
    assert os.environ['PIXEL_TRANSPORT_FORWARD_DIR']==str(key.parent/'forward')
    parsed=subprocess.check_output(['bash','-c','source "$1"; pixel_transport_build_ssh_args args; ssh -G "${args[@]}" -p "$PIXEL_SSH_PORT" "$PIXEL_SSH_USER@$PIXEL_SSH_HOST"','transport',sys.argv[6]],stderr=subprocess.DEVNULL,text=True)
    effective=dict(line.split(' ',1) for line in parsed.splitlines())
    assert effective['stricthostkeychecking']=='true'
    assert effective['controlpersist']=='no'
    assert effective['controlpath'].startswith(str(key.parent/'control')+'/')
proof={'runtime':str(key.parent),'signing':signing,'pid':os.getpid()}
if sys.argv[5]=='wait':
    import time
    worker=subprocess.Popen([sys.executable,'-c','import time; time.sleep(120)'])
    proof['worker']=worker.pid
    pathlib.Path(sys.argv[4]).write_text(json.dumps(proof))
    time.sleep(120)
else:
    pathlib.Path(sys.argv[4]).write_text(json.dumps(proof))
    raise SystemExit(int(sys.argv[5]))
'''

    def invoke(target='server', extra=None, command=None, background=False, provider='cursor'):
        current = env | (extra or {})
        args = ['bash', str(adapter), provider, target, '--'] + (command or [
            'python3', '-c', inspect,
            'example.invalid' if target == 'server' else '192.0.2.1',
            'nc 192.0.2.1 22' if target == 'server' else 'nc 192.0.2.1 2222',
            '192.0.2.1' if target == 'server' else '192.0.2.1', str(report), '0', str(repo / 'pixel/tools/transport.sh')])
        kwargs = dict(env=current, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        if background:
            return subprocess.Popen(args, start_new_session=True, **kwargs)
        result = subprocess.run(args, timeout=20, **kwargs)
        for marker in ['tskey-client-disposable-fixture-oauth-marker', 'disposable-password-marker', 'disposable-key-password-marker', 'disposable-bootstrap-password-marker', env['OPS_DEPLOY_SSH_KEY_B64']]:
            assert marker not in result.stdout + result.stderr, 'A runtime value was printed'
        return result

    def restored(config_present=True):
        if config_present:
            assert config.read_text() == original and stat.S_IMODE(config.stat().st_mode) == 0o644
        else:
            assert not config.exists()
        assert not list(temp.glob('ops-deploy.*')), 'Task credentials or sockets remained'
        assert saved.read_bytes() == b'disposable-persistent-state-marker'
        assert stat.S_IMODE(saved.stat().st_mode) == 0o600
        assert stat.S_IMODE(persistent.stat().st_mode) == 0o700
        assert not logout_report.exists(), 'A persistent node was logged out'
        if daemon_state_file.exists():
            assert Path(daemon_state_file.read_text()) == saved
            daemon_state_file.unlink()
        if (persistent / 'runner.lock').exists():
            assert stat.S_IMODE((persistent / 'runner.lock').stat().st_mode) == 0o600
            with (persistent / 'runner.lock').open() as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if daemon_pid_file.exists():
            state = subprocess.run(['ps', '-p', daemon_pid_file.read_text(), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'Task VPN process remained'
            daemon_pid_file.unlink()
        if curl_pid_file.exists():
            state = subprocess.run(['ps', '-p', curl_pid_file.read_text(), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'Diagnostic left the native HTTP client alive'
            curl_pid_file.unlink()

    for target in ['server', 'pixel']:
        result = invoke(target)
        assert result.returncode == 0, result.stderr
        proof = json.loads(report.read_text())
        assert not Path(proof['runtime']).exists()
        restored()
    for fields in [{'OPS_DEPLOY_SSH_KEY_B64': ''}, {'OPS_TAILSCALE_OAUTH_SECRET': ''},
                   {'OPS_TAILSCALE_OAUTH_SECRET': 'invalid oauth marker'},
                   {'OPS_DEPLOY_SSH_KEY_B64': 'invalid base64'}, {'AUTH_EXIT': '255'}]:
        report.unlink(missing_ok=True)
        result = invoke(extra=fields)
        assert result.returncode != 0 and not report.exists()
        restored()
    # Exercise the failure boundary with hostile native-tool data. Diagnostics
    # must select this destination only and never turn failed auth into a deploy.
    network_status = root / 'network-status.json'
    network_ping = root / 'network-ping.txt'
    network_tsmp = root / 'network-tsmp.txt'
    network_log = root / 'network-log.txt'
    network_calls = root / 'network-calls.jsonl'
    ssh_capture = root / 'ssh-capture.json'
    localapi_response = root / 'localapi-response'
    localapi_request = root / 'localapi-request.json'
    fallback = socket.socket()
    fallback.bind(('127.0.0.1', 0))
    fallback.listen()
    fallback.setblocking(False)
    fallback_address = '127.0.0.1:' + str(fallback.getsockname()[1])
    leak = 'PRIVATE-LEAK-MARKER'
    (home / '.curlrc').write_text('header = "X-Private-Curlrc: '+leak+'"\nverbose\n')
    network_log.write_text('derphttp: derp-9 TLS handshake timeout '+leak+'\nproxyconnect tcp: connection refused '+leak+'\n')
    cases = [
        ('server', {'BackendState': 'Running', 'Self': {'ID': 'n12345678901CNTRL', 'PrivateKey': leak},
                    'Peer': {'selected': {'TailscaleIPs': ['192.0.2.1'], 'Online': True, 'Active': False,
                                         'InNetworkMap': True, 'InMagicSock': True, 'InEngine': False,
                                         'RxBytes': 0, 'TxBytes': 10, 'HostName': leak},
                             'other': {'TailscaleIPs': ['192.0.2.1'], 'Online': False, 'AuthURL': leak}},
                    'AuthURL': leak},
         'pong from '+leak+' (192.0.2.1) via DERP(waw) in 12ms\n', 0),
        ('pixel', {'BackendState': leak, 'Self': {'ID': 'n'+leak+'\nCNTRL'},
                   'Peer': {'other': {'TailscaleIPs': ['192.0.2.1'], 'Online': True, 'PrivateKey': leak}},
                   'User': {'Secret': leak}},
         'no response from '+leak+'; timed out\n', 1),
    ]
    diagnostic_fields = {'backend_state', 'self_id', 'peer_present', 'peer_online', 'peer_active',
                         'peer_in_network_map', 'peer_in_magic_sock', 'peer_in_engine',
                         'peer_rx_zero', 'peer_tx_zero', 'status_error', 'ping_responded',
                         'ping_route', 'ping_error', 'derp_regions', 'log_categories', 'ssh_exit', 'ssh_error',
                         'peer_sample_phase', 'tsmp_attempted', 'tsmp_responded', 'tsmp_error',
                         'tcp_dial_attempted', 'tcp_dial_phase', 'tcp_dial_http_status',
                         'tcp_dial_client_exit', 'tcp_dial_error', 'tcp_dial_elapsed_ms'}
    tsmp_cases = {
        'banner_timeout': ('pong from '+leak+' (192.0.2.1, 12345) via TSMP in 12ms\n', 0, True, 'none'),
        'connect_timeout': ('ping '+leak+' timed out\nno reply\n', 1, False, 'timeout'),
        'preflight_timeout': ('pong from '+leak+' (192.0.2.1) via DERP(waw) in 12ms\n', 0, False, 'command_failed'),
    }
    ssh_cases = [
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 101),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection timed out', 'connect_timeout'),
        (255, 'Host key verification failed. '+leak, 'host_key_verification'),
        (255, 'root@'+leak+': Permission denied (publickey).', 'permission_denied'),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection refused', 'refused'),
        (255, 'ssh: connect to host '+leak+' port 2222: Network is unreachable', 'unreachable'),
        (255, 'tailscale nc: failed to dial '+leak, 'proxy_error'),
        (1, '', 'remote_identity_check'),
        (124, '', 'preflight_timeout'),
        (255, leak, 'unknown'),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 502),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 200),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 302),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', None),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'malformed'),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection timed out', 'connect_timeout', 101),
    ]
    for index, case in enumerate(ssh_cases):
        ssh_exit, ssh_stderr, ssh_error = case[:3]
        dial_status = case[3] if len(case) == 4 else None
        target, status, ping, ping_exit = cases[index % len(cases)]
        network_status.write_text(json.dumps(status))
        network_ping.write_text(ping)
        tsmp, tsmp_exit, tsmp_responded, tsmp_error = tsmp_cases.get(ssh_error, (leak, 1, None, 'not_run'))
        if ssh_error == 'banner_timeout' and dial_status is None:
            tsmp, tsmp_exit, tsmp_responded, tsmp_error = leak, 1, False, 'command_failed'
        if ssh_error == 'connect_timeout' and dial_status == 101:
            tsmp, tsmp_exit, tsmp_responded, tsmp_error = tsmp_cases['banner_timeout']
        network_tsmp.write_text(tsmp)
        headers = ('Upgrade: ts-dial\r\nConnection: upgrade\r\n' if dial_status == 101 else
                   'Dial-Self: true\r\nDial-Addr: '+fallback_address+'\r\n' if dial_status == 200 else
                   'Location: http://'+fallback_address+'/'+leak+'\r\n' if dial_status == 302 else '')
        localapi_response.write_bytes(('HTTP/1.1 '+str(dial_status or 500)+' fixture\r\n'+headers+
                                      'X-Private-Fixture: '+leak+'\r\nContent-Length: '+str(len(leak))+
                                      '\r\n\r\n'+leak).encode())
        if dial_status == 'malformed':
            localapi_response.write_bytes(('HTTP/1.1 '+leak+'\r\n\r\n'+leak).encode())
        localapi_request.unlink(missing_ok=True)
        network_calls.unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        result = invoke(target, extra={'AUTH_EXIT': str(ssh_exit), 'AUTH_STDERR': ssh_stderr,
                                      'SSH_STDERR_REPORT': str(ssh_capture),
                                      'NETWORK_STATUS_FILE': str(network_status),
                                      'NETWORK_PING_FILE': str(network_ping), 'NETWORK_LOG_FILE': str(network_log),
                                      'NETWORK_PING_EXIT': str(ping_exit), 'NETWORK_CALL_REPORT': str(network_calls),
                                      'NETWORK_TSMP_FILE': str(network_tsmp), 'NETWORK_TSMP_EXIT': str(tsmp_exit),
                                      'LOCALAPI_RESPONSE_FILE': str(localapi_response), 'LOCALAPI_REQUEST_REPORT': str(localapi_request)})
        output = result.stdout + result.stderr
        assert result.returncode != 0 and not report.exists(), 'Failed authentication ran the deployment child'
        diagnostics = [line.removeprefix('Cursor network diagnostic: ') for line in output.splitlines()
                       if line.startswith('Cursor network diagnostic: ')]
        assert len(diagnostics) == 1, 'Failed SSH lost its safe network diagnosis before cleanup'
        diagnostic = json.loads(diagnostics[0])
        failures = []
        if leak in output:
            failures.append('Private SSH/native-tool error text was printed')
        if not {'ssh_exit', 'ssh_error'} <= diagnostic.keys():
            failures.append('Safe SSH exit/error diagnosis was missing')
        if not {'peer_sample_phase', 'tsmp_attempted', 'tsmp_responded', 'tsmp_error'} <= diagnostic.keys():
            failures.append('Timeout-only encrypted-tunnel diagnosis was missing')
        if not {'tcp_dial_attempted', 'tcp_dial_phase', 'tcp_dial_http_status', 'tcp_dial_client_exit',
                'tcp_dial_error', 'tcp_dial_elapsed_ms'} <= diagnostic.keys():
            failures.append('Post-TSMP native TCP dial receipt was missing')
        assert not failures, '; '.join(failures)
        assert set(diagnostic) == diagnostic_fields
        assert diagnostic['ssh_exit'] == ssh_exit and diagnostic['ssh_error'] == ssh_error
        assert diagnostic['peer_sample_phase'] == 'before_probes'
        assert diagnostic['tsmp_attempted'] is (ssh_error in tsmp_cases)
        assert diagnostic['tsmp_responded'] is tsmp_responded and diagnostic['tsmp_error'] == tsmp_error
        dial_attempted = ssh_error == 'banner_timeout' and tsmp_responded is True
        assert diagnostic['tcp_dial_attempted'] is dial_attempted
        assert diagnostic['tcp_dial_phase'] == ('warm_after_tsmp' if dial_attempted else 'not_run')
        if dial_attempted:
            assert diagnostic['tcp_dial_http_status'] == (None if dial_status == 'malformed' else dial_status)
            if dial_status == 101:
                assert diagnostic['tcp_dial_client_exit'] in {0, 52}
                assert diagnostic['tcp_dial_error'] == ('none' if diagnostic['tcp_dial_client_exit'] == 0 else 'empty_reply')
            else:
                assert diagnostic['tcp_dial_error'] == {502: 'native_dial_failed', 200: 'direct_route_rejected',
                                                        302: 'unexpected_http_status', 'malformed': 'command_failed'}[dial_status]
                assert (diagnostic['tcp_dial_client_exit'] > 0) == (dial_status == 'malformed')
            assert 0 <= diagnostic['tcp_dial_elapsed_ms'] < 4000, 'Receipt waited for an upgraded body'
            request = json.loads(localapi_request.read_text())
            assert request['request_line'] == 'POST /localapi/v0/dial HTTP/1.1'
            assert request['headers']['Host'] == 'local-tailscaled.sock' and 'X-Private-Curlrc' not in request['headers']
            for name, value in {'Upgrade': 'ts-dial', 'Connection': 'upgrade', 'Dial-Network': 'tcp',
                                'Dial-Host': '192.0.2.1' if target == 'server' else '192.0.2.1',
                                'Dial-Port': '22' if target == 'server' else '2222'}.items():
                assert request['headers'][name] == value, 'Native dial request targeted another transport'
            try:
                connection, _ = fallback.accept()
            except BlockingIOError:
                pass
            else:
                connection.close()
                raise AssertionError('Receipt followed a forbidden direct route or redirect')
        else:
            assert diagnostic['tcp_dial_http_status'] is None and diagnostic['tcp_dial_client_exit'] is None
            assert diagnostic['tcp_dial_elapsed_ms'] is None and diagnostic['tcp_dial_error'] == 'not_run'
            assert not localapi_request.exists(), 'TCP dial ran without banner failure and TSMP receipt'
        assert json.loads(ssh_capture.read_text()) == {'regular': True, 'mode': 0o600}
        assert diagnostic['derp_regions'] == [9]
        assert set(diagnostic['log_categories']) == {'tls', 'derp', 'proxy', 'connectivity'}
        calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
        pings = [call for call in calls if 'ping' in call]
        tsmp_calls = [call for call in pings if '--tsmp' in call]
        assert len(pings) == 1 + (ssh_error in tsmp_cases)
        assert len(tsmp_calls) == (ssh_error in tsmp_cases), 'TSMP ran outside the confirmed timeout gate'
        assert calls.index(next(call for call in calls if 'status' in call)) < calls.index(pings[0])
        for call in pings:
            assert '--c=1' in call and '--timeout=5s' in call
            assert call[-1] == ('192.0.2.1' if target == 'server' else '192.0.2.1')
        if target == 'server':
            assert diagnostic['backend_state'] == 'Running' and diagnostic['self_id'] == 'n12345678901CNTRL'
            assert diagnostic['peer_present'] and diagnostic['peer_online'] and not diagnostic['peer_active']
            assert diagnostic['peer_in_network_map'] and diagnostic['peer_in_magic_sock'] and not diagnostic['peer_in_engine']
            assert diagnostic['peer_rx_zero'] and diagnostic['peer_tx_zero'] is False
            assert diagnostic['ping_responded'] and diagnostic['ping_route'] == 'derp' and diagnostic['ping_error'] == 'none'
        else:
            assert diagnostic['backend_state'] == 'unknown' and diagnostic['self_id'] is None
            assert not diagnostic['peer_present'] and diagnostic['peer_online'] is None
            assert not diagnostic['ping_responded'] and diagnostic['ping_error'] == 'timeout'
        restored()
    # The opt-in prerequisite admits the unchanged SSH check, never deployment
    # directly. Its receipt must remain private and must not be probed twice.
    status_sequence = root / 'status-sequence.json'
    status_counter = root / 'status-counter'
    for index, (target, tsmp, tsmp_exit, ssh_exit, ssh_stderr, responded, error) in enumerate([
        ('server', tsmp_cases['banner_timeout'][0], 0, 0, '', True, 'none'),
        ('pixel', tsmp_cases['banner_timeout'][0], 0, 255, 'Permission denied '+leak, True, 'none'),
        ('server', tsmp_cases['banner_timeout'][0], 0, 255, 'Connection timed out during banner exchange '+leak, True, 'none'),
        ('pixel', 'no reply; timed out '+leak, 1, 0, '', False, 'timeout'),
        ('server', 'pong from '+leak+' via DERP(waw) in 12ms', 0, 0, '', False, 'command_failed'),
        ('pixel', tsmp_cases['banner_timeout'][0], 1, 0, '', False, 'command_failed'),
    ]):
        address = '192.0.2.1' if target == 'server' else '192.0.2.1'
        mapped = {'Peer': {'selected': {'TailscaleIPs': [address], 'InNetworkMap': True, 'Online': False, 'PrivateKey': leak}}}
        network_status.write_text(json.dumps(mapped))
        status_counter.unlink(missing_ok=True)
        arriving = {}
        if index == 0:
            status_sequence.write_text(json.dumps([
                json.dumps({'Peer': {'other': {'TailscaleIPs': ['192.0.2.1'], 'InNetworkMap': True, 'Secret': leak}}}),
                json.dumps({'Peer': {'selected': {'TailscaleIPs': [address], 'InNetworkMap': 'true', 'Secret': leak}}}),
                json.dumps(mapped),
            ]))
            arriving = {'NETWORK_STATUS_SEQUENCE': str(status_sequence), 'NETWORK_STATUS_COUNTER': str(status_counter)}
        network_tsmp.write_text(tsmp)
        network_calls.unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        result = invoke(target, extra={'OPS_CLOUD_PRE_SSH_TSMP': '1', 'AUTH_EXIT': str(ssh_exit), 'AUTH_STDERR': ssh_stderr,
                                      'NETWORK_STATUS_FILE': str(network_status), 'NETWORK_PING_FILE': str(network_ping),
                                      'NETWORK_TSMP_FILE': str(network_tsmp), 'NETWORK_TSMP_EXIT': str(tsmp_exit),
                                      'NETWORK_CALL_REPORT': str(network_calls), 'LOCALAPI_RESPONSE_FILE': str(localapi_response),
                                      'LOCALAPI_REQUEST_REPORT': str(localapi_request)} | arriving)
        output = result.stdout + result.stderr
        phases = [json.loads(line.removeprefix('Cursor readiness experiment: ')) for line in output.splitlines()
                  if line.startswith('Cursor readiness experiment: ')]
        assert phases, 'Opt-in prerequisite and measurable ordering were missing'
        ready = phases[0]
        assert {'peer_map_ready', 'peer_map_wait_ms', 'peer_map_error', 'tsmp_started_at'} <= ready.keys(), 'Selected peer-map readiness was missing'
        assert set(ready) == {'enabled', 'phase', 'tsmp_attempted', 'tsmp_responded', 'tsmp_error', 'started_at', 'finished_at',
                              'peer_map_ready', 'peer_map_wait_ms', 'peer_map_error', 'tsmp_started_at'}
        assert ready['peer_map_ready'] is True and ready['peer_map_error'] == 'none'
        assert type(ready['peer_map_wait_ms']) is int and 0 <= ready['peer_map_wait_ms'] < 5000
        assert ready['enabled'] is True and ready['phase'] == 'before_ssh' and ready['tsmp_attempted'] is True
        assert ready['tsmp_responded'] is responded and ready['tsmp_error'] == error and leak not in output
        started, finished = [datetime.fromisoformat(ready[name].replace('Z', '+00:00')) for name in ['started_at', 'finished_at']]
        assert started <= finished
        tsmp_started = datetime.fromisoformat(ready['tsmp_started_at'].replace('Z', '+00:00'))
        assert started <= tsmp_started <= finished
        calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
        encrypted = [call for call in calls if '--tsmp' in call]
        auth = [call for call in calls if call[0] == 'ssh']
        snapshots = [call for call in calls if 'status' in call]
        assert snapshots and calls.index(snapshots[0]) < calls.index(encrypted[0])
        if index == 0:
            assert int(status_counter.read_text()) >= 3, 'Another peer or an untyped map flag admitted the connection'
        assert len(encrypted) == 1 and len(auth) == int(responded), 'Prerequisite bypassed SSH or repeated an encrypted probe'
        assert encrypted[0][-1] == ('192.0.2.1' if target == 'server' else '192.0.2.1')
        if responded:
            assert calls.index(encrypted[0]) < calls.index(auth[0])
            assert [phase['phase'] for phase in phases] == ['before_ssh', 'ssh_started', 'ssh_finished']
            for phase in phases[1:]:
                assert set(phase) == {'enabled', 'phase', 'at'} and phase['enabled'] is True
            ssh_started, ssh_finished = [datetime.fromisoformat(phase['at'].replace('Z', '+00:00')) for phase in phases[1:]]
            assert finished <= ssh_started <= ssh_finished
            assert 'ConnectTimeout=10' in auth[0] and 'ConnectionAttempts=1' in auth[0]
            assert 'StrictHostKeyChecking=yes' in auth[0] and 'BatchMode=yes' in auth[0]
            assert (result.returncode == 0) is (ssh_exit == 0)
            assert report.exists() is (ssh_exit == 0), 'Failed experimental SSH ran the deployment child'
            if ssh_exit:
                diagnosis = json.loads(next(line.removeprefix('Cursor network diagnostic: ') for line in output.splitlines()
                                           if line.startswith('Cursor network diagnostic: ')))
                assert diagnosis['tsmp_sample_phase'] == 'before_ssh'
                assert diagnosis['peer_sample_phase'] == 'after_ssh_before_diagnostic_probes'
                assert diagnosis['tsmp_started_at'] == ready['tsmp_started_at'] and diagnosis['tsmp_finished_at'] == ready['finished_at']
                assert diagnosis['tsmp_responded'] is True and diagnosis['tsmp_error'] == 'none'
        else:
            assert len(phases) == 1 and result.returncode != 0 and not report.exists()
            assert not any('nc' in call for call in calls), 'Failed readiness launched a fallback'
        restored()
    # Unknown/invalid map state cannot become a connection attempt. Native
    # status failures and absent peers remain distinct, bounded outcomes.
    for target, snapshot, status_exit, error in [
        ('server', json.dumps({'Peer': {'other': {'TailscaleIPs': ['192.0.2.1'], 'InNetworkMap': True, 'Secret': leak}}}), 0, 'not_ready'),
        ('pixel', leak, 0, 'invalid'),
        ('pixel', json.dumps(mapped), 1, 'command_failed'),
    ]:
        network_status.write_text(snapshot)
        network_calls.unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        result = invoke(target, extra={'OPS_CLOUD_PRE_SSH_TSMP': '1', 'NETWORK_STATUS_FILE': str(network_status),
                                      'NETWORK_STATUS_EXIT': str(status_exit), 'NETWORK_CALL_REPORT': str(network_calls)})
        output = result.stdout + result.stderr
        readiness = json.loads(next(line.removeprefix('Cursor readiness experiment: ') for line in output.splitlines()
                                    if line.startswith('Cursor readiness experiment: ')))
        assert result.returncode != 0 and not report.exists() and leak not in output
        assert readiness['peer_map_ready'] is False and readiness['peer_map_error'] == error
        assert readiness['tsmp_attempted'] is False and readiness['tsmp_responded'] is None
        assert readiness['tsmp_error'] == 'not_run' and readiness['tsmp_started_at'] is None
        assert 0 <= readiness['peer_map_wait_ms'] < 6500
        if error == 'not_ready':
            assert readiness['peer_map_wait_ms'] >= 4500, 'Absent peer was not given the bounded map wait'
        calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
        assert not any('ping' in call or call[0] == 'ssh' for call in calls), 'Unknown map state launched a connection'
        restored()
    fallback.close()
    # A wedged native diagnostic must still finish and remove its process.
    network_status.write_text(leak)
    network_wait = root / 'network-ping.pid'
    report.unlink(missing_ok=True)
    network_ping.write_text('pong from '+leak+' (192.0.2.1) via DERP(waw) in 12ms\n')
    network_tsmp.write_text('pong from '+leak+' (192.0.2.1, 12345) via TSMP in 12ms\n')
    mapped_status = root / 'mapped-status.json'
    mapped_status.write_text(json.dumps({'Peer': {'selected': {'TailscaleIPs': ['192.0.2.1'], 'InNetworkMap': True, 'Online': False}}}))
    for protocol, fields in [('ping', {'NETWORK_PING_WAIT': str(network_wait)}),
                             ('tsmp', {'NETWORK_TSMP_WAIT': str(network_wait), 'AUTH_STDERR': 'Connection timed out during banner exchange'}),
                             ('tcp_dial', {'LOCALAPI_WAIT': str(network_wait), 'LOCALAPI_REQUEST_REPORT': str(localapi_request),
                                           'NETWORK_TSMP_FILE': str(network_tsmp), 'AUTH_STDERR': 'Connection timed out during banner exchange'}),
                             ('pre_ssh_tsmp', {'OPS_CLOUD_PRE_SSH_TSMP': '1', 'NETWORK_TSMP_WAIT': str(network_wait),
                                               'NETWORK_STATUS_FILE': str(mapped_status), 'NETWORK_CALL_REPORT': str(network_calls)}),
                             ('peer_map', {'OPS_CLOUD_PRE_SSH_TSMP': '1', 'NETWORK_STATUS_WAIT': str(network_wait),
                                          'NETWORK_CALL_REPORT': str(network_calls)})]:
        network_calls.unlink(missing_ok=True)
        started = time.monotonic()
        result = invoke(extra={'AUTH_EXIT': '255', 'NETWORK_STATUS_FILE': str(network_status),
                               'NETWORK_PING_FILE': str(network_ping)} | fields)
        assert time.monotonic() - started < 12, 'Failure diagnostics blocked cleanup'
        output = result.stdout + result.stderr
        assert result.returncode != 0 and not report.exists() and leak not in output
        if protocol in {'pre_ssh_tsmp', 'peer_map'}:
            readiness = json.loads(next(line.removeprefix('Cursor readiness experiment: ') for line in output.splitlines()
                                        if line.startswith('Cursor readiness experiment: ')))
            if protocol == 'peer_map':
                assert readiness['peer_map_error'] == 'timeout' and readiness['peer_map_ready'] is False
                assert readiness['peer_map_wait_ms'] < 6500 and readiness['tsmp_attempted'] is False
            else:
                assert readiness['tsmp_error'] == 'timeout' and readiness['tsmp_responded'] is False
            calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
            assert not any(call[0] == 'ssh' for call in calls), 'Hung prerequisite reached SSH'
            assert time.monotonic() - started < 8, 'Prerequisite exceeded its five-second deadline plus cleanup'
        else:
            diagnostic = json.loads(next(line.removeprefix('Cursor network diagnostic: ') for line in output.splitlines()
                                         if line.startswith('Cursor network diagnostic: ')))
            assert diagnostic['status_error'] == 'invalid' and diagnostic[protocol+'_error'] == 'timeout'
        if protocol == 'tcp_dial':
            assert diagnostic['tcp_dial_http_status'] is None and diagnostic['tcp_dial_elapsed_ms'] < 6500
        state = subprocess.run(['ps', '-p', str(json.loads(network_wait.read_text())['pid']), '-o', 'stat='], capture_output=True, text=True)
        assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'Diagnostic left a native process alive'
        restored()
    # The native kernel lock holds the entire shared state/config lifetime.
    # A cancelled waiter must leave the active daemon and deployment untouched.
    command = ['python3', '-c', inspect, 'example.invalid', 'nc 192.0.2.1 22', '192.0.2.1', str(report), 'wait']
    report.unlink(missing_ok=True)
    first = invoke(command=command, background=True)
    second = None
    waiting_report = root / 'waiter-ran'
    try:
        deadline = time.monotonic() + 10
        while not report.exists():
            assert first.poll() is None and time.monotonic() < deadline
            time.sleep(0.05)
        with (persistent / 'runner.lock').open() as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                pass
            else:
                raise AssertionError('An active task did not hold the native state lock')
        active_config = config.read_bytes()
        active_daemon = daemon_pid_file.read_text()
        second = invoke(command=['python3', '-c', 'import pathlib,sys; pathlib.Path(sys.argv[1]).touch()', str(waiting_report)], background=True)
        time.sleep(0.4)
        assert second.poll() is None and not waiting_report.exists()
        assert config.read_bytes() == active_config and daemon_pid_file.read_text() == active_daemon
        os.kill(second.pid, signal.SIGTERM)
        second.communicate(timeout=5)
        assert second.returncode != 0 and first.poll() is None
        assert config.read_bytes() == active_config and daemon_pid_file.read_text() == active_daemon
    finally:
        for process in [second, first]:
            if process is not None and process.poll() is None:
                os.kill(process.pid, signal.SIGTERM)
                process.communicate(timeout=10)
    restored()
    result = invoke(command=['true'])
    assert result.returncode == 0, result.stderr
    restored()
    result = invoke(command=['bash', '-c', 'exit 17'])
    assert result.returncode == 17
    restored()
    for fields, delegated in [({}, command), ({'AUTH_WAIT': str(report)}, ['true']), ({'TAILSCALE_WAIT': str(report)}, ['true']),
                              ({'AUTH_EXIT': '255', 'AUTH_STDERR': 'Connection timed out during banner exchange',
                                'NETWORK_STATUS_FILE': str(network_status), 'NETWORK_PING_FILE': str(network_ping),
                                'NETWORK_TSMP_WAIT': str(report)}, ['true']),
                              ({'AUTH_EXIT': '255', 'AUTH_STDERR': 'Connection timed out during banner exchange',
                                'NETWORK_STATUS_FILE': str(network_status), 'NETWORK_PING_FILE': str(network_ping),
                                'NETWORK_TSMP_FILE': str(network_tsmp), 'LOCALAPI_REQUEST_REPORT': str(localapi_request),
                                'LOCALAPI_WAIT': str(report)}, ['true']),
                              ({'OPS_CLOUD_PRE_SSH_TSMP': '1', 'NETWORK_TSMP_WAIT': str(report),
                                'NETWORK_STATUS_FILE': str(mapped_status), 'NETWORK_CALL_REPORT': str(network_calls)}, ['true']),
                              ({'OPS_CLOUD_PRE_SSH_TSMP': '1', 'NETWORK_STATUS_WAIT': str(report),
                                'NETWORK_CALL_REPORT': str(network_calls)}, ['true'])]:
        report.unlink(missing_ok=True)
        network_calls.unlink(missing_ok=True)
        process = invoke(extra=fields, command=delegated, background=True)
        deadline = time.monotonic() + 10
        while not report.exists():
            assert process.poll() is None and time.monotonic() < deadline, 'Owned command did not start'
            time.sleep(0.05)
        proof = json.loads(report.read_text())
        os.kill(process.pid, signal.SIGTERM)
        stdout, stderr = process.communicate(timeout=10)
        assert process.returncode != 0
        if fields.get('OPS_CLOUD_PRE_SSH_TSMP') == '1':
            calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
            assert len([call for call in calls if '--tsmp' in call]) == int('NETWORK_TSMP_WAIT' in fields)
            assert not any(call[0] == 'ssh' for call in calls)
            assert leak not in stdout + stderr
        for pid in [proof['pid']] + ([proof['worker']] if 'worker' in proof else []):
            state = subprocess.run(['ps', '-p', str(pid), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'A cancelled deployment process is still running'
        restored()
    # The Mac route reuses its own access without rewriting the user's config.
    command = ['python3', '-c', '''import os,pathlib
assert pathlib.Path(os.environ['HOME']+'/.ssh/config').read_text()=='Host unrelated\\n  HostName example.invalid\\n'
assert not any(os.environ.get(k) for k in ['OPS_DEPLOY_SSH_KEY_B64','OPS_DEPLOY_KNOWN_HOSTS_B64','OPS_TAILSCALE_OAUTH_SECRET','OPS_ANDROID_KEYSTORE_B64'])
''']
    result = invoke(command=command, provider='mac')
    assert result.returncode == 0, result.stderr
    restored()
    report.unlink(missing_ok=True)
    result = invoke(extra={'AUTH_EXIT': '255', 'AUTH_STDERR': leak}, command=command, provider='mac')
    assert result.returncode != 0 and leak in result.stderr and not report.exists()
    assert 'Cursor network diagnostic: ' not in result.stdout + result.stderr
    restored()
    # Cloud homes without an SSH config retain that state after the task.
    config.unlink()
    result = invoke(command=['true'])
    assert result.returncode == 0, result.stderr
    restored(config_present=False)
print('Deployment runtime: private persistent state, native serialization, credential gates, SSH pins, signer lifetime, Mac preservation and cancellation passed.')
