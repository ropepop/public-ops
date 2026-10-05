#!/usr/bin/env python3
"""Task credential/configuration lifetime; authentication itself is proved in cloud trials."""
import base64
import fcntl
import json
import os
from pathlib import Path
import shutil
import shlex
import signal
import socket
import stat
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
SSH = shutil.which('ssh')
KEYGEN = shutil.which('ssh-keygen')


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
assert not os.environ.get('OPS_TICKET_SESSION_TOKEN'), 'VPN daemon inherited Ticket browser session'
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'VPN daemon inherited unknown runtime input'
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
    time.sleep(1)
''')
    (bin_dir / 'tailscale').write_text('''#!/usr/bin/env python3
import json,os,pathlib,select,sys,time
assert not os.environ.get('OPS_TICKET_SESSION_TOKEN'), 'VPN client inherited Ticket browser session'
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'VPN client inherited unknown runtime input'
if os.environ.get('NETWORK_CALL_REPORT'):
    with pathlib.Path(os.environ['NETWORK_CALL_REPORT']).open('a') as output:
        output.write(json.dumps(sys.argv[1:])+'\\n')
if 'status' in sys.argv:
    count=pathlib.Path(os.environ['NETWORK_STATUS_COUNT'])
    number=int(count.read_text())+1 if count.exists() else 1
    count.write_text(str(number))
    if os.environ.get('NETWORK_STATUS_WAIT'):
        pathlib.Path(os.environ['NETWORK_STATUS_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
        time.sleep(120)
    if os.environ.get('NETWORK_SNAPSHOT_DIRECTORY'):
        path=next(value.split('=',1)[1] for value in sys.argv if value.startswith('--socket='))
        pathlib.Path(path).with_name('pre-ssh-status.json').mkdir()
    source=os.environ.get('NETWORK_PRE_STATUS_FILE') if number==1 else None
    if not source and not pathlib.Path(os.environ['NETWORK_SSH_STARTED_FILE']).exists():
        source=os.environ.get('NETWORK_READY_STATUS_FILE')
    source=source or os.environ.get('NETWORK_STATUS_FILE')
    print(pathlib.Path(source).read_text() if source else '{"BackendState":"Running","Peer":{}}')
    raise SystemExit(int(os.environ.get('NETWORK_STATUS_EXIT','0')))
if 'nc' in sys.argv:
    pathlib.Path(os.environ['BANNER_PID_FILE']).write_text(str(os.getpid()))
    if select.select([sys.stdin],[],[],0)[0] and not os.read(0,1):
        raise SystemExit(0)
    if os.environ.get('NETWORK_BANNER_WAIT'):
        pathlib.Path(os.environ['NETWORK_BANNER_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
        time.sleep(120)
    mode=os.environ['NETWORK_BANNER_MODE']
    if mode=='banner':
        print('SSH-2.0-'+os.environ['AUTH_DEBUG_SECRET'],flush=True)
    elif mode=='non_ssh':
        print(os.environ['AUTH_DEBUG_SECRET'],flush=True)
    elif mode=='limit':
        print(os.environ['AUTH_DEBUG_SECRET']*1024,end='',flush=True)
    elif mode=='partial':
        print('SSH-2.0-'+os.environ['AUTH_DEBUG_SECRET'],end='',flush=True)
    elif mode=='eof':
        raise SystemExit(0)
    else:
        raise SystemExit(2)
    sys.stdin.read()
    raise SystemExit(0)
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
    if os.environ.get('TAILSCALE_UP_DELAY'):
        time.sleep(float(os.environ['TAILSCALE_UP_DELAY']))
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
    # Native OpenSSH parses the generated config. The auth double protects the
    # independent lifecycle contract without contacting production.
    (bin_dir / 'ssh').write_text('''#!/usr/bin/env python3
import json,os,pathlib,stat,subprocess,sys,time
assert not os.environ.get('OPS_TICKET_SESSION_TOKEN'), 'SSH inherited Ticket browser session'
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'SSH inherited unknown runtime input'
if os.environ.get('CHECK_ONLY'):
    assert not any(os.environ.get(name) for name in ['OPS_ANDROID_KEYSTORE_B64','OPS_ANDROID_KEYSTORE_FILE','OPS_ANDROID_KEYSTORE_PASSWORD','OPS_ANDROID_KEY_ALIAS','OPS_ANDROID_KEY_PASSWORD']), 'Connection check inherited signing inputs'
    assert not any(path.read_bytes()==b'disposable-keystore-marker' for path in pathlib.Path(os.environ['TMPDIR']).rglob('*') if path.is_file()), 'Connection check materialized signing identity'
if '-G' in sys.argv:
    raise SystemExit(subprocess.run([os.environ['REAL_SSH'],'-F',os.environ['HOME']+'/.ssh/config',*sys.argv[1:]]).returncode)
pathlib.Path(os.environ['NETWORK_SSH_STARTED_FILE']).touch()
if os.environ.get('NETWORK_CALL_REPORT'):
    with pathlib.Path(os.environ['NETWORK_CALL_REPORT']).open('a') as output:
        output.write(json.dumps(['ssh',*sys.argv[1:]])+'\\n')
if os.environ.get('AUTH_WAIT'):
    pathlib.Path(os.environ['AUTH_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
    time.sleep(120)
if os.environ.get('AUTH_STDERR'):
    print(os.environ['AUTH_STDERR'],file=sys.stderr)
debug = os.environ.get('AUTH_DEBUG', '')
if debug and '-v' in sys.argv:
    included = pathlib.Path(os.environ['HOME']+'/.ssh/config').read_text().splitlines()[0].split('"')[1]
    config = pathlib.Path(included)
    leak = os.environ['AUTH_DEBUG_SECRET']
    if debug == 'unrelated':
        config = config.with_name('unrelated-config')
    print('debug1: '+str(config)+' line 1: Applying options for '+leak,file=sys.stderr)
    if debug in {'proxy', 'local', 'banner', 'exit'}:
        print('debug1: Executing proxy command: exec tailscale --socket='+str(config.parent/'tailscale.sock')+' nc '+leak+' 2222',file=sys.stderr)
    if debug in {'local', 'banner', 'exit'}:
        print('debug1: Local version string SSH-2.0-'+leak,file=sys.stderr)
    if debug in {'banner', 'exit'}:
        print('debug1: Remote protocol version 2.0, remote software version '+leak,file=sys.stderr)
    if debug == 'exit':
        print('debug1: Exit status 1',file=sys.stderr,end='\\r\\n')
if os.environ.get('SSH_STDERR_REPORT'):
    meta=os.fstat(2)
    pathlib.Path(os.environ['SSH_STDERR_REPORT']).write_text(json.dumps({'regular':stat.S_ISREG(meta.st_mode),'mode':meta.st_mode & 0o777}))
for setting, name in [('SSH_LOG_KIND','ssh-check.log'),('DAEMON_LOG_KIND','tailscale.log')]:
    if os.environ.get(setting):
        included = pathlib.Path(os.environ['HOME']+'/.ssh/config').read_text().splitlines()[0].split('"')[1]
        path = pathlib.Path(included).with_name(name)
        path.unlink()
        if os.environ[setting] == 'directory':
            path.mkdir()
raise SystemExit(int(os.environ.get('AUTH_EXIT','0')))
''')
    for p in bin_dir.iterdir():
        p.chmod(0o755)
    # Observe the real Python entry before Cursor lock acquisition/re-exec and
    # run the native interpreter afterward; later children also use this path.
    python_entry = bin_dir / 'python3'
    python_entry.write_text('''#!/bin/bash
[[ -z "${OPS_FUTURE_RUNTIME_SECRET+x}" ]] || { echo 'Python inherited unknown runtime input' >&2; exit 1; }
[[ "$HTTP_PROXY" == http://fixture.invalid:8123 && "$SSH_AUTH_SOCK" == "$FIXTURE_AGENT" && "$GIT_CONFIG_COUNT" == 0 ]] || { echo 'Ordinary proxy/authentication inputs changed' >&2; exit 1; }
exec ''' + shlex.quote(shutil.which('python3')) + ''' "$@"
''')
    python_entry.chmod(0o755)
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
    banner_pid_file = root / 'banner.pid'
    status_count = root / 'status-count'
    ssh_started = root / 'ssh-started'
    ready_status = root / 'ready-status.json'
    ready = {'BackendState': 'Running', 'Self': {'TailscaleIPs': ['192.0.2.1']},
             'Peer': {target: {'TailscaleIPs': [address], 'InNetworkMap': True,
                               'InEngine': False, 'Active': False, 'Online': False}
                      for target, address in [('server', '192.0.2.1'), ('pixel', '192.0.2.1')]}}
    ready_status.write_text(json.dumps(ready))
    env = dict(os.environ, HOME=str(home), TMPDIR=str(temp), PATH=str(bin_dir) + ':' + os.environ['PATH'], REAL_SSH=SSH,
               BANNER_PID_FILE=str(banner_pid_file), NETWORK_STATUS_COUNT=str(status_count),
               NETWORK_SSH_STARTED_FILE=str(ssh_started), NETWORK_READY_STATUS_FILE=str(ready_status),
               DAEMON_PID_FILE=str(daemon_pid_file), DAEMON_STATE_FILE=str(daemon_state_file), LOGOUT_REPORT=str(logout_report))
    env.update(OPS_DEPLOY_SSH_KEY_B64=base64.b64encode(key.read_bytes()).decode(),
               OPS_DEPLOY_KNOWN_HOSTS_B64=base64.b64encode(('192.0.2.1 ' + key.with_suffix('.pub').read_text()).encode()).decode(),
               OPS_TAILSCALE_OAUTH_SECRET='tskey-client-disposable-fixture-oauth-marker',
               OPS_ANDROID_KEYSTORE_B64=base64.b64encode(b'disposable-keystore-marker').decode(),
               OPS_ANDROID_KEYSTORE_FILE='disposable-signing-path-marker',
               OPS_ANDROID_KEYSTORE_PASSWORD='disposable-password-marker',
               OPS_ANDROID_KEY_ALIAS='fixture-alias', OPS_ANDROID_KEY_PASSWORD='disposable-key-password-marker',
               OPS_TICKET_SESSION_TOKEN='disposable-ticket-session-marker',
               OPS_FUTURE_RUNTIME_SECRET='disposable-future-runtime-marker',
               HTTP_PROXY='http://fixture.invalid:8123', SSH_AUTH_SOCK=str(root / 'fixture-agent'),
               FIXTURE_AGENT=str(root / 'fixture-agent'), GIT_CONFIG_COUNT='0',
               PIXEL_DEVICE_SSH_PASSWORD='disposable-bootstrap-password-marker')
    adapter = repo / 'tools/cloud/deploy-env.sh'
    report = root / 'report.json'
    inspect = '''import json,os,pathlib,stat,subprocess,sys
assert not os.environ.get('OPS_TICKET_SESSION_TOKEN'), 'Deployment inherited Ticket browser session'
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'Deployment inherited unknown runtime input'
assert os.environ['HTTP_PROXY']=='http://fixture.invalid:8123' and os.environ['SSH_AUTH_SOCK']==os.environ['FIXTURE_AGENT'] and os.environ['GIT_CONFIG_COUNT']=='0', 'Ordinary proxy/authentication inputs changed'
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
assert settings['loglevel']=='INFO', 'Preflight verbosity changed delegated SSH configuration'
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

    def invoke(target='server', extra=None, command=None, background=False, provider='cursor', operation='--'):
        current = env | (extra or {})
        args = ['bash', str(adapter), provider, target, operation]
        if operation == '--': args += command or [
            'python3', '-c', inspect,
            'example.invalid' if target == 'server' else '192.0.2.1',
            'nc 192.0.2.1 22' if target == 'server' else 'nc 192.0.2.1 2222',
            '192.0.2.1' if target == 'server' else '192.0.2.1', str(report), '0', str(repo / 'pixel/tools/transport.sh')]
        kwargs = dict(env=current, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        if background:
            return subprocess.Popen(args, start_new_session=True, **kwargs)
        result = subprocess.run(args, timeout=60, **kwargs)
        assert env['OPS_FUTURE_RUNTIME_SECRET']=='disposable-future-runtime-marker', 'Caller runtime input changed'
        for marker in ['tskey-client-disposable-fixture-oauth-marker', 'disposable-password-marker', 'disposable-key-password-marker', 'disposable-ticket-session-marker', 'disposable-future-runtime-marker', 'disposable-bootstrap-password-marker', env['OPS_DEPLOY_SSH_KEY_B64']]:
            assert marker not in result.stdout + result.stderr, 'A runtime value was printed'
        return result

    def restored(config_present=True):
        status_count.unlink(missing_ok=True)
        ssh_started.unlink(missing_ok=True)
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
        if banner_pid_file.exists():
            state = subprocess.run(['ps', '-p', banner_pid_file.read_text(), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'Diagnostic left the native stream client alive'
            banner_pid_file.unlink()

    # Native up can finish before control delivers the selected peer. Only the
    # final verified snapshot may precede the one SSH attempt; inactive peers
    # remain eligible and unrelated destinations cannot satisfy this boundary.
    readiness_calls = root / 'readiness-calls.jsonl'
    delayed_status = root / 'delayed-status.json'
    for peers in [{'other': ready['Peer']['server']}, None]:
        delayed_status.write_text(json.dumps(ready | {'Peer': peers}))
        readiness_calls.unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        result = invoke('pixel', extra={'NETWORK_PRE_STATUS_FILE': str(delayed_status),
                                        'NETWORK_CALL_REPORT': str(readiness_calls)})
        assert result.returncode == 0, 'Native empty/unrelated peer map did not wait for delivery: ' + result.stderr
        calls = [json.loads(line) for line in readiness_calls.read_text().splitlines()]
        positions = [index for index, call in enumerate(calls) if 'status' in call]
        ssh_positions = [index for index, call in enumerate(calls) if call[0] == 'ssh']
        assert len(positions) == 2 and len(ssh_positions) == 1 and positions[-1] < ssh_positions[0], 'SSH started before the exact target peer was delivered'
        assert report.exists(), 'Ready inactive peer did not admit the intended command'
        report.unlink()
        restored()
    # Invalid or unreadable native status must not reach SSH or deployment.
    for value, status_exit, snapshot_directory in [('PRIVATE-LEAK-MARKER', '0', ''), ('[]', '0', ''),
                               (json.dumps({key: value for key, value in ready.items() if key != 'Peer'}), '0', ''),
                               (json.dumps(ready | {'Peer': []}), '0', ''),
                               (json.dumps(ready | {'Peer': {'bad': {'TailscaleIPs': 'PRIVATE-LEAK-MARKER'}}}), '0', ''),
                               (None, '0', ''), (json.dumps(ready), '1', ''), (json.dumps(ready), '0', '1')]:
        readiness_calls.unlink()
        invalid_status = root / 'invalid-ready-status'
        invalid_status.unlink(missing_ok=True)
        if value is not None: invalid_status.write_text(value)
        result = invoke(extra={'NETWORK_READY_STATUS_FILE': str(invalid_status),
                               'NETWORK_STATUS_EXIT': status_exit, 'NETWORK_SNAPSHOT_DIRECTORY': snapshot_directory,
                               'NETWORK_CALL_REPORT': str(readiness_calls)})
        assert result.returncode != 0 and not report.exists(), 'Invalid peer map admitted deployment'
        assert 'peer-map prerequisite failed' in result.stderr and 'PRIVATE-LEAK-MARKER' not in result.stdout + result.stderr
        calls = [json.loads(line) for line in readiness_calls.read_text().splitlines()]
        assert not any(call[0] == 'ssh' or 'ping' in call or 'nc' in call for call in calls), 'Invalid peer map reached an external connection'
        restored()
    # Spend part of the existing native-up budget, then keep only an unrelated
    # peer. A fresh 30-second budget after up would make this take 50 seconds.
    readiness_calls.unlink()
    delayed_status.write_text(json.dumps(ready | {'Peer': {'other': ready['Peer']['server']}}))
    started = time.monotonic()
    result = invoke('pixel', extra={'NETWORK_READY_STATUS_FILE': str(delayed_status),
                                    'NETWORK_CALL_REPORT': str(readiness_calls), 'TAILSCALE_UP_DELAY': '20'})
    elapsed = time.monotonic() - started
    assert result.returncode != 0 and not report.exists(), 'Absent exact peer admitted deployment'
    assert 30 <= elapsed < 45, ('Peer readiness did not share the native-up deadline', elapsed)
    assert 'peer-map prerequisite failed: startup deadline expired' in result.stderr
    calls = [json.loads(line) for line in readiness_calls.read_text().splitlines()]
    assert sum('up' in call for call in calls) == 1 and sum('status' in call for call in calls) > 1
    assert not any(call[0] == 'ssh' or 'ping' in call or 'nc' in call for call in calls)
    print('Peer readiness shared startup budget: %.2fs with 20s spent in native up; no SSH or deployment.' % elapsed)
    restored()
    signing_names = ['OPS_ANDROID_KEYSTORE_B64', 'OPS_ANDROID_KEYSTORE_FILE', 'OPS_ANDROID_KEYSTORE_PASSWORD',
                     'OPS_ANDROID_KEY_ALIAS', 'OPS_ANDROID_KEY_PASSWORD']
    for provider in ['mac', 'cursor']:
        for signing in [{name: '' for name in signing_names}, {}]:
            result = invoke('pixel', provider=provider, operation='check', extra=signing | {'CHECK_ONLY': '1'})
            assert result.returncode == 0, 'Connection-only Pixel check failed: ' + result.stderr
            assert 'Authenticated pixel deployment access is ready.' in result.stdout
            assert not report.exists(), 'Connection check ran the deployment child'
            restored()
    for name in signing_names:
        if name == 'OPS_ANDROID_KEYSTORE_FILE': continue # The runner supplies this internal temporary path.
        result = invoke('pixel', extra={name: ''})
        assert result.returncode != 0 and not report.exists(), 'Pixel deployment accepted missing signer input'
        assert 'Missing runtime binding: ' + name in result.stderr
        restored()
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
    pre_status = root / 'pre-status.json'
    leak = 'PRIVATE-LEAK-MARKER'
    network_log.write_text('derphttp: derp-9 TLS handshake timeout '+leak+'\nproxyconnect tcp: connection refused '+leak+'\n')
    cases = [
        ('server', {'BackendState': 'Running', 'Self': {'ID': 'n12345678901CNTRL', 'PrivateKey': leak,
                                                     'TailscaleIPs': ['192.0.2.1']},
                    'Peer': {'selected': {'TailscaleIPs': ['192.0.2.1'], 'Online': True, 'Active': False,
                                         'InNetworkMap': True, 'InMagicSock': True, 'InEngine': False,
                                         'RxBytes': 0, 'TxBytes': 10, 'HostName': leak},
                             'other': {'TailscaleIPs': ['192.0.2.1'], 'Online': False, 'AuthURL': leak}},
                    'AuthURL': leak},
         'pong from '+leak+' (192.0.2.1) via DERP(waw) in 12ms\n', 0),
        ('pixel', {'BackendState': leak, 'Self': {'ID': 'n'+leak+'\nCNTRL', 'TailscaleIPs': None},
                   'Peer': {'other': {'TailscaleIPs': ['192.0.2.1'], 'Online': True, 'PrivateKey': leak}},
                   'User': {'Secret': leak}},
         'no response from '+leak+'; timed out\n', 1),
    ]
    diagnostic_fields = {'backend_state', 'self_id', 'self_ip_present', 'peer_present', 'peer_online', 'peer_active',
                         'peer_in_network_map', 'peer_in_magic_sock', 'peer_in_engine',
                         'peer_rx_zero', 'peer_tx_zero', 'status_error', 'ping_responded',
                         'ping_route', 'ping_error', 'derp_regions', 'log_categories', 'ssh_exit', 'ssh_error',
                         'peer_sample_phase', 'tsmp_attempted', 'tsmp_responded', 'tsmp_error',
                         'native_banner_attempted', 'native_banner_phase', 'native_banner_received',
                         'native_banner_client_exit', 'native_banner_error', 'native_banner_elapsed_ms',
                         'ssh_config_applied', 'ssh_proxy_attempted', 'ssh_local_identification_written',
                         'ssh_remote_banner_received', 'ssh_native_nc_dial_error', 'ssh_proxy_error_detected',
                         'daemon_log_available', 'pre_ssh_status_error', 'pre_ssh_backend_state',
                         'pre_ssh_self_ip_present', 'pre_ssh_peer_present', 'pre_ssh_peer_online', 'pre_ssh_peer_in_network_map',
                         'pre_ssh_peer_in_engine', 'tailscale_up_elapsed_ms', 'ssh_preflight_elapsed_ms'}
    tsmp_cases = {
        'banner_timeout': ('pong from '+leak+' (192.0.2.1, 12345) via TSMP in 12ms\n', 0, True, 'none'),
        'connect_timeout': ('ping '+leak+' timed out\nno reply\n', 1, False, 'timeout'),
        'preflight_timeout': ('pong from '+leak+' (192.0.2.1) via DERP(waw) in 12ms\n', 0, False, 'command_failed'),
    }
    ssh_cases = [
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'banner'),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection timed out', 'connect_timeout'),
        (255, 'Host key verification failed. '+leak, 'host_key_verification'),
        (255, 'root@'+leak+': Permission denied (publickey).', 'permission_denied'),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection refused', 'refused'),
        (255, 'ssh: connect to host '+leak+' port 2222: Network is unreachable', 'unreachable'),
        (255, 'tailscale nc: failed to dial '+leak, 'proxy_error'),
        (1, '', 'remote_identity_check'),
        (124, '', 'preflight_timeout'),
        (255, leak, 'unknown'),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'eof'),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'non_ssh'),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'limit'),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', None),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'partial'),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection timed out', 'connect_timeout', 'banner'),
        (255, 'Connection refused '+leak, 'refused', None, {'AUTH_DEBUG': 'config'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'banner', {'AUTH_DEBUG': 'proxy'}),
        (255, 'Permission denied (publickey). '+leak, 'permission_denied', None, {'AUTH_DEBUG': 'banner'}),
        (1, '', 'remote_identity_check', None, {'AUTH_DEBUG': 'exit'}),
        (255, leak, 'unknown', None, {'AUTH_DEBUG': 'unrelated'}),
        (255, leak, 'unknown', None, {'AUTH_DEBUG': 'banner', 'SSH_LOG_KIND': 'missing', 'DAEMON_LOG_KIND': 'missing'}),
        (255, leak, 'unknown', None, {'AUTH_DEBUG': 'banner', 'SSH_LOG_KIND': 'directory', 'DAEMON_LOG_KIND': 'directory'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'banner', {'PRE_STATUS_KIND': 'starting'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'banner',
         {'AUTH_DEBUG': 'local', 'PRE_STATUS_KIND': 'self_only', 'DIAL_ERROR_TARGET': 'selected'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'banner',
         {'AUTH_DEBUG': 'local', 'PRE_STATUS_KIND': 'self_absent', 'DIAL_ERROR_TARGET': 'wrong_ip'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', 'banner',
         {'AUTH_DEBUG': 'local', 'PRE_STATUS_KIND': 'self_malformed', 'DIAL_ERROR_TARGET': 'wrong_port'}),
    ]
    for index, case in enumerate(ssh_cases):
        ssh_exit, ssh_stderr, ssh_error = case[:3]
        banner_mode = case[3] if len(case) >= 4 else None
        debug_fields = case[4] if len(case) > 4 else {}
        target, status, ping, ping_exit = cases[index % len(cases)]
        if debug_fields.get('DIAL_ERROR_TARGET'):
            address, port = ('192.0.2.1', '22') if target == 'server' else ('192.0.2.1', '2222')
            if debug_fields['DIAL_ERROR_TARGET'] == 'wrong_ip': address = '192.0.2.1'
            if debug_fields['DIAL_ERROR_TARGET'] == 'wrong_port': port = '12345'
            ssh_stderr += '\nDial("'+address+'", '+port+'): '+leak
        network_status.write_text(json.dumps(status))
        network_ping.write_text(ping)
        tsmp, tsmp_exit, tsmp_responded, tsmp_error = tsmp_cases.get(ssh_error, (leak, 1, None, 'not_run'))
        if ssh_error == 'banner_timeout' and banner_mode is None:
            tsmp, tsmp_exit, tsmp_responded, tsmp_error = leak, 1, False, 'command_failed'
        if ssh_error == 'connect_timeout' and banner_mode == 'banner':
            tsmp, tsmp_exit, tsmp_responded, tsmp_error = tsmp_cases['banner_timeout']
        network_tsmp.write_text(tsmp)
        before = {'BackendState': 'Starting', 'Peer': {}} if debug_fields.get('PRE_STATUS_KIND') == 'starting' else status
        if debug_fields.get('PRE_STATUS_KIND') in {'self_only', 'self_absent', 'self_malformed'}:
            before = {'BackendState': 'Running', 'Self': {}, 'Peer': {}}
            if debug_fields['PRE_STATUS_KIND'] == 'self_only': before['Self']['TailscaleIPs'] = ['2001:db8::1']
            if debug_fields['PRE_STATUS_KIND'] == 'self_malformed': before['Self']['TailscaleIPs'] = leak
        pre_status.write_text(json.dumps(before))
        network_calls.unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        result = invoke(target, extra={'AUTH_EXIT': str(ssh_exit), 'AUTH_STDERR': ssh_stderr,
                                      'AUTH_DEBUG_SECRET': leak,
                                      'SSH_STDERR_REPORT': str(ssh_capture),
                                      'NETWORK_STATUS_FILE': str(network_status),
                                      'NETWORK_PRE_STATUS_FILE': str(pre_status),
                                      'NETWORK_PING_FILE': str(network_ping), 'NETWORK_LOG_FILE': str(network_log),
                                      'NETWORK_PING_EXIT': str(ping_exit), 'NETWORK_CALL_REPORT': str(network_calls),
                                      'NETWORK_TSMP_FILE': str(network_tsmp), 'NETWORK_TSMP_EXIT': str(tsmp_exit),
                                      'NETWORK_BANNER_MODE': banner_mode or ''} | debug_fields)
        output = result.stdout + result.stderr
        assert result.returncode != 0 and not report.exists(), 'Failed authentication ran the deployment child'
        diagnostics = [line.removeprefix('Cursor network diagnostic: ') for line in output.splitlines()
                       if line.startswith('Cursor network diagnostic: ')]
        assert len(diagnostics) == 1, 'Failed SSH lost its safe network diagnosis before cleanup'
        diagnostic = json.loads(diagnostics[0])
        failures = []
        if any(value in output for value in [leak, '192.0.2.1', '2001:db8::1']):
            failures.append('Private SSH/native-tool error text was printed')
        if not {'ssh_exit', 'ssh_error'} <= diagnostic.keys():
            failures.append('Safe SSH exit/error diagnosis was missing')
        if not {'ssh_config_applied', 'ssh_proxy_attempted', 'ssh_local_identification_written', 'ssh_remote_banner_received'} <= diagnostic.keys():
            failures.append('Native SSH preflight stage diagnostics were missing')
        if not {'pre_ssh_self_ip_present', 'self_ip_present', 'ssh_native_nc_dial_error', 'ssh_proxy_error_detected'} <= diagnostic.keys():
            failures.append('Independent local-IP and proxy-error facts were missing')
        if not {'peer_sample_phase', 'tsmp_attempted', 'tsmp_responded', 'tsmp_error'} <= diagnostic.keys():
            failures.append('Timeout-only encrypted-tunnel diagnosis was missing')
        if not {'native_banner_attempted', 'native_banner_phase', 'native_banner_received', 'native_banner_client_exit',
                'native_banner_error', 'native_banner_elapsed_ms'} <= diagnostic.keys():
            failures.append('Post-TSMP native stream receipt was missing')
        assert not failures, '; '.join(failures)
        assert set(diagnostic) == diagnostic_fields
        assert diagnostic['ssh_exit'] == ssh_exit and diagnostic['ssh_error'] == ssh_error, (
            index, diagnostic['ssh_exit'], diagnostic['ssh_error'], ssh_exit, ssh_error)
        debug = debug_fields.get('AUTH_DEBUG')
        stages = (None, None, None, None) if debug_fields.get('SSH_LOG_KIND') else (
            debug in {'config', 'proxy', 'local', 'banner', 'exit'},
            debug in {'proxy', 'local', 'banner', 'exit'},
            debug in {'local', 'banner', 'exit'},
            debug in {'banner', 'exit'},
        )
        assert tuple(diagnostic[name] for name in ['ssh_config_applied', 'ssh_proxy_attempted',
                                                 'ssh_local_identification_written',
                                                 'ssh_remote_banner_received']) == stages, 'Private SSH stage evidence was missing, misattributed or collapsed to false'
        native_dial_error = debug_fields.get('DIAL_ERROR_TARGET') == 'selected'
        assert diagnostic['ssh_native_nc_dial_error'] is (None if debug_fields.get('SSH_LOG_KIND') else native_dial_error)
        assert diagnostic['ssh_proxy_error_detected'] is (None if debug_fields.get('SSH_LOG_KIND') else native_dial_error or ssh_error == 'proxy_error')
        assert diagnostic['daemon_log_available'] is (not bool(debug_fields.get('DAEMON_LOG_KIND')))
        assert diagnostic['peer_sample_phase'] == 'before_probes'
        assert diagnostic['tsmp_attempted'] is (ssh_error in tsmp_cases)
        assert diagnostic['tsmp_responded'] is tsmp_responded and diagnostic['tsmp_error'] == tsmp_error
        banner_attempted = ssh_error == 'banner_timeout' and tsmp_responded is True
        assert diagnostic['native_banner_attempted'] is banner_attempted
        assert diagnostic['native_banner_phase'] == ('warm_after_tsmp' if banner_attempted else 'not_run')
        if banner_attempted:
            assert diagnostic['native_banner_received'] is (banner_mode == 'banner')
            assert diagnostic['native_banner_error'] == {'banner': 'none', 'eof': 'eof', 'non_ssh': 'non_ssh_response',
                                                        'limit': 'non_ssh_response', 'partial': 'timeout'}[banner_mode]
            assert 0 <= diagnostic['native_banner_elapsed_ms'] < 6500
        else:
            assert diagnostic['native_banner_received'] is None and diagnostic['native_banner_client_exit'] is None
            assert diagnostic['native_banner_elapsed_ms'] is None and diagnostic['native_banner_error'] == 'not_run'
        assert json.loads(ssh_capture.read_text()) == {'regular': True, 'mode': 0o600}
        assert diagnostic['derp_regions'] == ([] if debug_fields.get('DAEMON_LOG_KIND') else [9])
        assert set(diagnostic['log_categories']) == (set() if debug_fields.get('DAEMON_LOG_KIND') else {'tls', 'derp', 'proxy', 'connectivity'})
        calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
        status_positions = [index for index, call in enumerate(calls) if 'status' in call]
        auth_position = next(index for index, call in enumerate(calls) if call[0] == 'ssh')
        initial_ready = target == 'server' and not debug_fields.get('PRE_STATUS_KIND')
        assert len(status_positions) == (2 if initial_ready else 3)
        assert all(position < auth_position for position in status_positions[:-1]) and auth_position < status_positions[-1]
        # Before-SSH evidence is now the final verified target snapshot, rather
        # than the possibly incomplete first control-map delivery.
        assert diagnostic['pre_ssh_status_error'] == 'none'
        assert diagnostic['pre_ssh_backend_state'] == 'Running' and diagnostic['pre_ssh_peer_present']
        assert diagnostic['pre_ssh_peer_in_engine'] is False and diagnostic['pre_ssh_self_ip_present']
        assert diagnostic['self_ip_present'] is (target == 'server')
        assert 0 <= diagnostic['tailscale_up_elapsed_ms'] < 4000 and 0 <= diagnostic['ssh_preflight_elapsed_ms'] < 4000
        streams = [call for call in calls if 'nc' in call]
        assert len(streams) == int(banner_attempted), 'Native stream ran outside the timeout diagnosis gate'
        if streams:
            assert streams[0][-2:] == ['192.0.2.1' if target == 'server' else '192.0.2.1', '22' if target == 'server' else '2222']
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
    # A wedged native diagnostic must still finish and remove its process.
    network_status.write_text(leak)
    network_wait = root / 'network-ping.pid'
    report.unlink(missing_ok=True)
    network_ping.write_text('pong from '+leak+' (192.0.2.1) via DERP(waw) in 12ms\n')
    network_tsmp.write_text('pong from '+leak+' (192.0.2.1, 12345) via TSMP in 12ms\n')
    for protocol, fields in [('ping', {'NETWORK_PING_WAIT': str(network_wait)}),
                             ('tsmp', {'NETWORK_TSMP_WAIT': str(network_wait), 'AUTH_STDERR': 'Connection timed out during banner exchange'}),
                             ('native_banner', {'NETWORK_BANNER_WAIT': str(network_wait),
                                           'NETWORK_TSMP_FILE': str(network_tsmp), 'AUTH_STDERR': 'Connection timed out during banner exchange'})]:
        network_calls.unlink(missing_ok=True)
        started = time.monotonic()
        result = invoke(extra={'AUTH_EXIT': '255', 'NETWORK_STATUS_FILE': str(network_status),
                               'NETWORK_PING_FILE': str(network_ping)} | fields)
        assert time.monotonic() - started < 12, 'Failure diagnostics blocked cleanup'
        output = result.stdout + result.stderr
        assert result.returncode != 0 and not report.exists() and leak not in output
        diagnostic = json.loads(next(line.removeprefix('Cursor network diagnostic: ') for line in output.splitlines()
                                     if line.startswith('Cursor network diagnostic: ')))
        assert diagnostic['status_error'] == 'invalid' and diagnostic[protocol+'_error'] == 'timeout'
        if protocol == 'native_banner':
            assert diagnostic['native_banner_received'] is False and diagnostic['native_banner_elapsed_ms'] < 6500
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
                              ({'NETWORK_STATUS_WAIT': str(report)}, ['true']),
                              ({'AUTH_EXIT': '255', 'AUTH_STDERR': 'Connection timed out during banner exchange',
                                'NETWORK_STATUS_FILE': str(network_status), 'NETWORK_PING_FILE': str(network_ping),
                                'NETWORK_TSMP_WAIT': str(report)}, ['true']),
                              ({'AUTH_EXIT': '255', 'AUTH_STDERR': 'Connection timed out during banner exchange',
                                'NETWORK_STATUS_FILE': str(network_status), 'NETWORK_PING_FILE': str(network_ping),
                                'NETWORK_TSMP_FILE': str(network_tsmp), 'NETWORK_BANNER_WAIT': str(report)}, ['true'])]:
        report.unlink(missing_ok=True)
        network_calls.unlink(missing_ok=True)
        process = invoke(extra=fields | {'NETWORK_CALL_REPORT': str(network_calls)}, command=delegated, background=True)
        deadline = time.monotonic() + 10
        while not report.exists():
            assert process.poll() is None and time.monotonic() < deadline, 'Owned command did not start'
            time.sleep(0.05)
        proof = json.loads(report.read_text())
        os.kill(process.pid, signal.SIGTERM)
        stdout, stderr = process.communicate(timeout=10)
        assert process.returncode != 0
        if 'NETWORK_STATUS_WAIT' in fields:
            calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
            assert not any(call[0] == 'ssh' for call in calls), 'Cancelled readiness started SSH'
        for pid in [proof['pid']] + ([proof['worker']] if 'worker' in proof else []):
            state = subprocess.run(['ps', '-p', str(pid), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'A cancelled deployment process is still running'
        restored()
    # The Mac route reuses its own access without rewriting the user's config.
    mac_signer = root / 'mac-signing.keystore'
    mac_signer.write_bytes(b'disposable-mac-signing-marker')
    mac_signer.chmod(0o600)
    command = ['python3', '-c', '''import os,pathlib,sys
assert not os.environ.get('OPS_TICKET_SESSION_TOKEN'), 'Mac deployment inherited Ticket browser session'
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'Mac deployment inherited unknown runtime input'
assert pathlib.Path(os.environ['HOME']+'/.ssh/config').read_text()=='Host unrelated\\n  HostName example.invalid\\n'
assert not any(os.environ.get(k) for k in ['OPS_DEPLOY_SSH_KEY_B64','OPS_DEPLOY_KNOWN_HOSTS_B64','OPS_TAILSCALE_OAUTH_SECRET','OPS_ANDROID_KEYSTORE_B64'])
if sys.argv[1]=='pixel':
    assert os.environ['OPS_ANDROID_KEYSTORE_FILE']==sys.argv[2], 'Mac signing override changed'
    assert pathlib.Path(sys.argv[2]).read_bytes()==b'disposable-mac-signing-marker'
    assert os.environ['OPS_ANDROID_KEYSTORE_PASSWORD']=='disposable-password-marker'
    assert os.environ['OPS_ANDROID_KEY_ALIAS']=='fixture-alias' and os.environ['OPS_ANDROID_KEY_PASSWORD']=='disposable-key-password-marker'
    assert pathlib.Path(os.environ['PIXEL_SSH_IDENTITY_FILE']).name=='pixel_ssh'
    assert pathlib.Path(os.environ['PIXEL_SSH_KNOWN_HOSTS_FILE']).name=='known_hosts'
else:
    assert not any(os.environ.get(k) for k in ['OPS_ANDROID_KEYSTORE_FILE','OPS_ANDROID_KEYSTORE_PASSWORD','OPS_ANDROID_KEY_ALIAS','OPS_ANDROID_KEY_PASSWORD'])
''']
    for target in ['server', 'pixel']:
        result = invoke(target, command=command + [target, str(mac_signer)], provider='mac',
                        extra={'AUTH_DEBUG': 'banner', 'AUTH_DEBUG_SECRET': leak, 'OPS_ANDROID_KEYSTORE_FILE': str(mac_signer)})
        assert result.returncode == 0, result.stderr
        assert mac_signer.read_bytes()==b'disposable-mac-signing-marker' and stat.S_IMODE(mac_signer.stat().st_mode)==0o600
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
