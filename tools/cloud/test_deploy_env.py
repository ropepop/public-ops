#!/usr/bin/env python3
"""Task credential/configuration lifetime; authentication itself is proved in cloud trials."""
import base64
import fcntl
import hashlib
import io
import tarfile
import json
import os
from pathlib import Path
import pwd
import shutil
import shlex
import signal
import socket
import stat
import subprocess
import tempfile
import time
import sys

ROOT = Path(__file__).resolve().parents[2]
SSH = shutil.which('ssh')
KEYGEN = shutil.which('ssh-keygen')
MKTEMP = shutil.which('mktemp')


with tempfile.TemporaryDirectory(prefix='deploy-env-check-', dir='/tmp') as raw:
    root = Path(raw)
    repo = root / 'repo'
    (repo / 'tools/cloud').mkdir(parents=True)
    for name in ['deploy-env.sh', 'env.sh', 'ticket-browser.py']:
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
if '--version' in sys.argv:
    print('1.102.4'); raise SystemExit(0)
path=next(v.split('=',1)[1] for v in sys.argv if v.startswith('--socket='))
state=next(v.split('=',1)[1] for v in sys.argv if v.startswith('--state='))
pathlib.Path(os.environ['DAEMON_PID_FILE']).write_text(str(os.getpid()))
pathlib.Path(os.environ['DAEMON_STATE_FILE']).write_text(str(state))
sock=socket.socket(socket.AF_UNIX); sock.bind(path); sock.listen()
if os.environ.get('NETWORK_LOG_FILE'):
    print(pathlib.Path(os.environ['NETWORK_LOG_FILE']).read_text(),flush=True)
while True:
    time.sleep(1)
''')
    (bin_dir / 'tailscale').write_text('''#!/usr/bin/env python3
import json,os,pathlib,sys,time
assert not os.environ.get('OPS_TICKET_SESSION_TOKEN'), 'VPN client inherited Ticket browser session'
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'VPN client inherited unknown runtime input'
if '--version' in sys.argv:
    print('1.102.4'); raise SystemExit(0)
if os.environ.get('NETWORK_CALL_REPORT'):
    with pathlib.Path(os.environ['NETWORK_CALL_REPORT']).open('a') as output:
        output.write(json.dumps(sys.argv[1:])+'\\n')
if 'nc' in sys.argv:
    # Native SSH tests count network authentications at this proxy.
    import selectors,socket
    if os.environ.get('PROXY_REPORT'):
        with pathlib.Path(os.environ['PROXY_REPORT']).open('a') as output:
            output.write(json.dumps({'pid':os.getpid()})+'\\n')
    if not os.environ.get('LOOPBACK_SSHD_PORT'):
        print('fixture route unavailable',file=sys.stderr); raise SystemExit(1)
    remote=socket.create_connection(('127.0.0.1',int(os.environ['LOOPBACK_SSHD_PORT'])))
    selector=selectors.DefaultSelector()
    selector.register(0,selectors.EVENT_READ); selector.register(remote,selectors.EVENT_READ)
    uploaded=0
    while True:
        for item,_ in selector.select():
            if item.fileobj==0:
                data=os.read(0,65536)
                if not data:
                    selector.unregister(0); remote.shutdown(socket.SHUT_WR)
                else:
                    remote.sendall(data)
                    uploaded+=len(data)
                    if os.environ.get('PROXY_UPLOAD_REPORT'):
                        pathlib.Path(os.environ['PROXY_UPLOAD_REPORT']).write_text(str(uploaded))
            else:
                data=remote.recv(65536)
                if not data: raise SystemExit(0)
                os.write(1,data)
if 'status' in sys.argv:
    count=pathlib.Path(os.environ['NETWORK_STATUS_COUNT'])
    number=int(count.read_text())+1 if count.exists() else 1
    count.write_text(str(number))
    if os.environ.get('NETWORK_STATUS_WAIT') and (not os.environ.get('NETWORK_STATUS_WAIT_AFTER_SSH') or pathlib.Path(os.environ['NETWORK_SSH_STARTED_FILE']).exists()):
        pathlib.Path(os.environ['NETWORK_STATUS_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
        time.sleep(120)
    if os.environ.get('NETWORK_SNAPSHOT_DIRECTORY'):
        path=next(value.split('=',1)[1] for value in sys.argv if value.startswith('--socket='))
        pathlib.Path(path).with_name('pre-ssh-status.json').mkdir()
    source=os.environ.get('NETWORK_PRE_STATUS_FILE') if number==1 else None
    if not source and not pathlib.Path(os.environ['NETWORK_SSH_STARTED_FILE']).exists():
        source=os.environ.get('NETWORK_READY_STATUS_FILE')
    source=source or os.environ.get('NETWORK_STATUS_FILE') or os.environ.get('NETWORK_READY_STATUS_FILE')
    print(pathlib.Path(source).read_text() if source else '{"BackendState":"Running","Peer":{}}')
    raise SystemExit(int(os.environ.get('NETWORK_STATUS_EXIT','0')))
if 'up' in sys.argv:
    if os.environ.get('TAILSCALE_UP_DELAY'):
        time.sleep(float(os.environ['TAILSCALE_UP_DELAY']))
    auth=next(v.split('=',1)[1] for v in sys.argv if v.startswith('--auth-key='))
    assert auth.startswith('file:')
    path=pathlib.Path(auth[5:])
    assert path.read_text()=='tskey-client-disposable-fixture-oauth-marker?ephemeral=true&preauthorized=true'
    assert path.stat().st_mode & 0o777 == 0o600
    assert '--advertise-tags=tag:ops-cursor' in sys.argv
if 'up' in sys.argv and os.environ.get('TAILSCALE_WAIT'):
    pathlib.Path(os.environ['TAILSCALE_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
    time.sleep(120)
''')
    # Ordinary native children record lock descriptors and bindings they inherited.
    fd_probe = root / 'fd-probe'
    fd_probe.write_text('#!' + sys.executable + '''
import fcntl,json,os,pathlib,sys
lock=pathlib.Path(os.environ['HOME'])/'.local/state/ops-cloud/tailscale/runner.lock'
found=[]
if lock.exists():
    ident=(lock.stat().st_dev,lock.stat().st_ino)
    for entry in pathlib.Path('/proc/self/fd').iterdir():
        try:
            st=os.stat(entry); flags=fcntl.fcntl(int(entry.name),fcntl.F_GETFD)
        except OSError:
            continue
        if (st.st_dev,st.st_ino)==ident: found.append([entry.name,flags])
held=None
if lock.exists():
    probe=os.open(lock,os.O_RDONLY)
    try:
        fcntl.flock(probe,fcntl.LOCK_EX|fcntl.LOCK_NB); held=False
    except BlockingIOError:
        held=True
    finally:
        os.close(probe)
with open(os.environ['FD_REPORT'],'a') as out:
    out.write(json.dumps({'argv':sys.argv[1:],'fds':found,'held':held,'binding':bool({'OPS_CLOUD_CURSOR_LOCK_FD','ops_cursor_lock_fd'} & set(os.environ))})+'\\n')
''')
    fd_probe.chmod(0o755)
    probe_line = '[ -z "$FD_REPORT" ] || ' + shlex.quote(str(fd_probe)) + ' "${0##*/}" "$@" || exit 1\n'
    (bin_dir / 'uname').write_text('#!/bin/sh\n' + probe_line + 'case "$1" in -s) echo Linux ;; -m) echo x86_64 ;; *) exit 1 ;; esac\n')
    (bin_dir / 'sleep').write_text('#!/bin/sh\n' + probe_line + 'exec ' + shlex.quote(shutil.which('sleep')) + ' "$@"\n')
    (bin_dir / 'socat').write_text('#!/bin/sh\nexit 0\n')
    (bin_dir / 'mktemp').write_text('''#!/bin/bash
''' + probe_line + '''if [[ "${ERROR_LOG_ALLOCATION_FAIL:-}" == 1 && "${1:-}" == *ops-ssh-error.* ]]; then exit 1; fi
if [[ "${1:-}" == -d && "${2:-}" == */ops-deploy.* && -n "${RUNTIME_REPORT:-}" ]]; then
  created="$(''' + shlex.quote(MKTEMP) + ''' "$@")" || exit
  printf '%s\\n' "$created" >> "$RUNTIME_REPORT"
  printf '%s\\n' "$created"
  exit
fi
exec ''' + shlex.quote(MKTEMP) + ''' "$@"
''')
    # Native OpenSSH parses the generated config. The auth double protects the
    # independent lifecycle contract without contacting production: a master or
    # unmultiplexed session is the one network authentication ('ssh' call);
    # -O and sessions through a live control socket stay local. NATIVE_SSH runs
    # the real client with the task config, which it otherwise reads from the passwd home.
    (bin_dir / 'ssh').write_text('''#!/usr/bin/env python3
import json,os,pathlib,signal,socket,stat,subprocess,sys,time
assert not os.environ.get('OPS_TICKET_SESSION_TOKEN'), 'SSH inherited Ticket browser session'
assert 'OPS_FUTURE_RUNTIME_SECRET' not in os.environ, 'SSH inherited unknown runtime input'
if os.environ.get('CHECK_ONLY'):
    assert not any(os.environ.get(name) for name in ['OPS_ANDROID_KEYSTORE_B64','OPS_ANDROID_KEYSTORE_FILE','OPS_ANDROID_KEYSTORE_PASSWORD','OPS_ANDROID_KEY_ALIAS','OPS_ANDROID_KEY_PASSWORD']), 'Connection check inherited signing inputs'
    assert not any(path.read_bytes()==b'disposable-keystore-marker' for path in pathlib.Path(os.environ['TMPDIR']).rglob('*') if path.is_file()), 'Connection check materialized signing identity'
native=[os.environ['REAL_SSH'],'-F',os.environ['HOME']+'/.ssh/config']
if '-G' in sys.argv:
    raise SystemExit(subprocess.run([*native,*sys.argv[1:]]).returncode)
settings=dict(line.split(' ',1) for line in subprocess.run([*native,'-G',*sys.argv[1:]],capture_output=True,text=True).stdout.splitlines() if ' ' in line)
control=settings.get('controlpath')
def live(path):
    try:
        with socket.socket(socket.AF_UNIX) as client:
            client.connect(path)
        return True
    except (OSError, TypeError):
        return False
kind='master' if '-M' in sys.argv else 'control' if '-O' in sys.argv else 'session' if live(control) else 'auth'
if os.environ.get('FD_REPORT'):
    subprocess.run([''' + repr(str(fd_probe)) + ''','ssh-'+kind],close_fds=False,check=True)
pathlib.Path(os.environ['NETWORK_SSH_STARTED_FILE']).touch()
if kind=='master' and os.environ.get('MASTER_PID_FILE'):
    pathlib.Path(os.environ['MASTER_PID_FILE']).write_text(str(os.getpid()))
orphan=pathlib.Path(os.environ.get('MASTER_ORPHAN') or os.devnull)
if kind=='master' and os.environ.get('MASTER_ORPHAN') and os.fork():
    while not orphan.with_name(orphan.name+'.pid').exists():
        time.sleep(0.01)
elif kind=='master' and os.environ.get('MASTER_ORPHAN'):
    import fcntl
    def stopped(*_):
        probe=os.open(pathlib.Path(os.environ['HOME'])/'.local/state/ops-cloud/tailscale/runner.lock',os.O_RDONLY)
        try:
            fcntl.flock(probe,fcntl.LOCK_EX|fcntl.LOCK_NB); held=False
        except BlockingIOError:
            held=True
        orphan.write_text(json.dumps({'held':held,'runtime':os.path.isdir(os.path.dirname(control))})); os._exit(0)
    signal.signal(signal.SIGTERM,stopped)
    orphan.with_name(orphan.name+'.pid').write_text(str(os.getpid()))
    while True:
        time.sleep(1)
if os.environ.get('NATIVE_SSH'):
    if kind=='master' and os.environ.get('NATIVE_OCCUPY_CONTROL'):
        pathlib.Path(control).write_text('not-a-socket')
    if kind=='master' and os.environ.get('NATIVE_MASTER_DIE') and os.fork()==0:
        master=os.getppid()
        while not (os.path.exists(control) and stat.S_ISSOCK(os.stat(control).st_mode)):
            time.sleep(0.005)
        os.kill(master,signal.SIGKILL); os._exit(0)
    os.execv(native[0],[*native,*sys.argv[1:]])
if os.environ.get('NETWORK_CALL_REPORT'):
    with pathlib.Path(os.environ['NETWORK_CALL_REPORT']).open('a') as output:
        output.write(json.dumps(['ssh' if kind in {'master','auth'} else 'ssh-'+kind,*sys.argv[1:]])+'\\n')
if kind=='control':
    raise SystemExit(0 if live(control) else 255)
if kind=='session' and os.environ.get('SESSION_LINGER') and os.fork()==0:
    signal.signal(signal.SIGTERM,signal.SIG_IGN); os.close(1); os.close(2); time.sleep(60); os._exit(0)
if kind=='session':
    raise SystemExit(int(os.environ.get('SESSION_EXIT','0')))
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
    if debug in {'proxy', 'local', 'banner', 'kex', 'authenticated', 'exit'}:
        print('debug1: Executing proxy command: exec tailscale --socket='+str(config.parent/'tailscale.sock')+' nc '+leak+' 2222',file=sys.stderr)
    if debug in {'local', 'banner', 'kex', 'authenticated', 'exit'}:
        print('debug1: Local version string SSH-2.0-'+leak,file=sys.stderr)
    if debug in {'banner', 'kex', 'authenticated', 'exit'}:
        print('debug1: Remote protocol version 2.0, remote software version '+leak,file=sys.stderr)
    if debug in {'kex', 'authenticated', 'exit'}:
        print('debug1: SSH2_MSG_NEWKEYS received',file=sys.stderr,end='\\r\\n' if debug=='exit' else '\\n')
    if debug in {'authenticated', 'exit'}:
        print('Authenticated to '+leak+' (via proxy) using "publickey".',file=sys.stderr,end='\\r\\n' if debug=='exit' else '\\n')
    if debug == 'exit':
        print('debug1: Exit status 1',file=sys.stderr,end='\\r\\n')
if os.environ.get('SSH_STDERR_REPORT'):
    sys.stderr.flush()
    meta=os.fstat(2)
    included = pathlib.Path(os.environ['HOME']+'/.ssh/config').read_text().splitlines()[0].split('"')[1]
    original = pathlib.Path(included).with_name('ssh-check.log')
    pathlib.Path(os.environ['SSH_STDERR_REPORT']).write_text(json.dumps({'regular':stat.S_ISREG(meta.st_mode),'mode':meta.st_mode & 0o777,'original_stderr':original.read_bytes().hex()}))
for setting, name in [('SSH_LOG_KIND','ssh-check.log'),('DAEMON_LOG_KIND','tailscale.log')]:
    if os.environ.get(setting):
        included = pathlib.Path(os.environ['HOME']+'/.ssh/config').read_text().splitlines()[0].split('"')[1]
        path = pathlib.Path(included).with_name(name)
        path.unlink()
        if os.environ[setting] == 'directory':
            path.mkdir()
if kind=='master' and os.environ.get('AUTH_EXIT','0')=='0':
    time.sleep(float(os.environ.get('MASTER_DELAY','0')))
    listener=socket.socket(socket.AF_UNIX)
    if os.environ.get('MASTER_TEMP_SOCKET'):
        # Like OpenSSH, listen on <ControlPath>.<16 chars> before taking the final name.
        listener.bind(control+'.0123456789abcdef'); listener.listen(); time.sleep(1)
        os.rename(control+'.0123456789abcdef',control)
    else:
        listener.bind(control); listener.listen()
    while True:
        listener.accept()[0].close()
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
    saved.chmod(0o400)
    temp = root / 'runtime'
    temp.mkdir()
    unrelated = temp / 'unrelated.txt'
    unrelated.write_bytes(b'unrelated-private-file')
    unrelated.chmod(0o640)
    daemon_pid_file = root / 'daemon.pid'
    master_pid_file = root / 'master.pid'
    daemon_state_file = root / 'daemon-state'
    status_count = root / 'status-count'
    ssh_started = root / 'ssh-started'
    ready_status = root / 'ready-status.json'
    runtime_report = root / 'runtimes'
    ready = {'BackendState': 'Running', 'Self': {'TailscaleIPs': ['192.0.2.1']},
             'Peer': {target: {'TailscaleIPs': [address], 'InNetworkMap': True,
                               'InEngine': False, 'Active': False, 'Online': False}
                      for target, address in [('server', '192.0.2.1'), ('pixel', '192.0.2.1')]}}
    ready_status.write_text(json.dumps(ready))
    env = dict(os.environ, HOME=str(home), TMPDIR=str(temp), PATH=str(bin_dir) + ':' + os.environ['PATH'], REAL_SSH=SSH,
               NETWORK_STATUS_COUNT=str(status_count),
               NETWORK_SSH_STARTED_FILE=str(ssh_started), NETWORK_READY_STATUS_FILE=str(ready_status),
               DAEMON_PID_FILE=str(daemon_pid_file), DAEMON_STATE_FILE=str(daemon_state_file),
               MASTER_PID_FILE=str(master_pid_file), RUNTIME_REPORT=str(runtime_report))
    env.update(OPS_DEPLOY_SSH_KEY_B64=base64.b64encode(key.read_bytes()).decode(),
               OPS_DEPLOY_KNOWN_HOSTS_B64=base64.b64encode(('192.0.2.1 ' + key.with_suffix('.pub').read_text()).encode()).decode(),
               OPS_TAILSCALE_OAUTH_SECRET='tskey-client-disposable-fixture-oauth-marker',
               OPS_ANDROID_KEYSTORE_B64=base64.b64encode(b'disposable-keystore-marker').decode(),
               OPS_ANDROID_KEYSTORE_PASSWORD='disposable-password-marker',
               OPS_ANDROID_KEY_ALIAS='fixture-alias', OPS_ANDROID_KEY_PASSWORD='disposable-key-password-marker',
               OPS_TICKET_SESSION_TOKEN='disposable-ticket-session-marker',
               OPS_FUTURE_RUNTIME_SECRET='disposable-future-runtime-marker',
               HTTP_PROXY='http://fixture.invalid:8123', SSH_AUTH_SOCK=str(root / 'fixture-agent'),
               FIXTURE_AGENT=str(root / 'fixture-agent'), GIT_CONFIG_COUNT='0',
               # Cloud selection reads Bash OSTYPE, which keeps an inherited value; descriptor checks still need Linux.
               OSTYPE='linux-gnu',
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
if sys.argv[1]=='example.invalid':
    control=pathlib.Path(settings['controlpath'])
    assert control.parent==key.parent and control.name.startswith('master-') and stat.S_ISSOCK(control.stat().st_mode), 'Server command did not receive the live private master socket'
else:
    control=pathlib.Path(settings['controlpath'])
    assert control.parent==key.parent/'control' and stat.S_ISSOCK(control.stat().st_mode), 'Pixel command did not receive its live private master socket'
    assert stat.S_IMODE(control.parent.stat().st_mode)==0o700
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
    assert effective['controlpath']==settings['controlpath']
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

    def restored(config_present=True, failed_ssh=False):
        status_count.unlink(missing_ok=True)
        ssh_started.unlink(missing_ok=True)
        if config_present:
            assert config.read_text() == original and stat.S_IMODE(config.stat().st_mode) == 0o644
        else:
            assert not config.exists()
        runtimes = runtime_report.read_text().splitlines() if runtime_report.exists() else []
        assert not [runtime for runtime in runtimes if os.path.lexists(runtime)], 'Task credentials or sockets remained'
        runtime_report.unlink(missing_ok=True)
        errors = list(temp.glob('ops-ssh-error.*'))
        assert len(errors) == (1 if failed_ssh else 0), 'Successful/cancelled task retained errors or failed task lost its original error'
        for error in errors:
            assert error.is_file() and not error.is_symlink() and stat.S_IMODE(error.stat().st_mode) == 0o600
            assert error.stat().st_uid == os.getuid()
            assert error.parent == temp
            error.unlink()
        assert unrelated.read_bytes() == b'unrelated-private-file' and stat.S_IMODE(unrelated.stat().st_mode) == 0o640
        if daemon_state_file.exists():
            assert daemon_state_file.read_text() == 'mem:', 'Cloud node identity was persisted to disk'
            daemon_state_file.unlink()
        assert saved.read_bytes() == b'disposable-persistent-state-marker'
        assert stat.S_IMODE(saved.stat().st_mode) == 0o400, 'Legacy node state permissions changed'
        assert stat.S_IMODE(persistent.stat().st_mode) == 0o700
        assert {path.name for path in persistent.iterdir()} <= {'tailscaled.state', 'runner.lock'}, 'Cloud node state remained after shutdown'
        if (persistent / 'runner.lock').exists():
            assert stat.S_IMODE((persistent / 'runner.lock').stat().st_mode) == 0o600
            with (persistent / 'runner.lock').open() as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for pid_file, name in [(daemon_pid_file, 'VPN'), (master_pid_file, 'SSH master')]:
            if pid_file.exists():
                state = subprocess.run(['ps', '-p', pid_file.read_text(), '-o', 'stat='], capture_output=True, text=True)
                assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'Task ' + name + ' process remained'
                pid_file.unlink()

    signing_names = ['OPS_ANDROID_KEYSTORE_B64', 'OPS_ANDROID_KEYSTORE_FILE', 'OPS_ANDROID_KEYSTORE_PASSWORD',
                     'OPS_ANDROID_KEY_ALIAS', 'OPS_ANDROID_KEY_PASSWORD']
    def connection_only(provider):
        for signing in [{name: '' for name in signing_names}, {}]:
            result = invoke('pixel', provider=provider, operation='check', extra=signing | {'CHECK_ONLY': '1'})
            assert result.returncode == 0, 'Connection-only Pixel check failed: ' + result.stderr
            assert 'Authenticated pixel deployment access is ready.' in result.stdout
            assert not report.exists(), 'Connection check ran the deployment child'
            restored()

    def mac_route():
        leak = 'PRIVATE-LEAK-MARKER'
        # Non-Cursor routes ignore ambient lock bindings and never close stdio.
        result = invoke(provider='mac', extra={'OPS_CLOUD_CURSOR_LOCK_FD': '2', 'ops_cursor_lock_fd': '2'}, command=['python3', '-c',
                        'import os, sys; os.fstat(2); assert not {"OPS_CLOUD_CURSOR_LOCK_FD", "ops_cursor_lock_fd"} & set(os.environ); print("stderr-open", file=sys.stderr)'])
        assert result.returncode == 0 and 'stderr-open' in result.stderr, result.stderr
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
    assert os.environ['PIXEL_SSH_USER']=='fixture-caller-user', 'Mac transport user override changed'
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
                            extra={'AUTH_DEBUG': 'banner', 'AUTH_DEBUG_SECRET': leak, 'OPS_ANDROID_KEYSTORE_FILE': str(mac_signer),
                                   'PIXEL_SSH_USER': 'fixture-caller-user'})
            assert result.returncode == 0, result.stderr
            assert mac_signer.read_bytes()==b'disposable-mac-signing-marker' and stat.S_IMODE(mac_signer.stat().st_mode)==0o600
            restored()
        report.unlink(missing_ok=True)
        result = invoke(extra={'AUTH_EXIT': '255', 'AUTH_STDERR': leak}, command=command, provider='mac')
        assert result.returncode != 0 and leak in result.stderr and not report.exists()
        assert 'Cursor network diagnostic: ' not in result.stdout + result.stderr
        restored()

    # Codex prepares its forwarding tool only after admission, without exposing
    # credentials to an installer or touching an existing maintained executable.
    policy = root / 'socat-network-policy.json'
    original_sources = {path: path.read_text() for path in [adapter, repo / 'tools/cloud/env.sh']}
    for path, text in original_sources.items():
        path.write_text(text.replace('/etc/codex/network-policy.json', str(policy)))
    skill = root / 'runtime-skill/scripts'; skill.mkdir(parents=True)
    install_report = root / 'socat-installs'
    installer = skill / 'ensure-socat.sh'
    installer.write_text('''#!/usr/bin/env bash
set -euo pipefail
[[ -z "${!OPS_@}${ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN+x}" ]] || { echo 'Installer inherited credentials' >&2; exit 1; }
printf 'install\\n' >> "$SOCAT_INSTALL_REPORT"
printf '%s\\n' "$SOCAT_EXECUTABLE"
''')
    fallback = repo / 'tools/cloud/ensure-socat.sh'
    fallback.write_text('#!/bin/sh\nexit 81\n')
    # Omit only Socat from this disposable PATH; system installations cannot
    # accidentally satisfy the cold-path proof on another developer machine.
    codex_bin = root / 'codex-bin'; codex_bin.mkdir()
    for name in ['bash', 'python3', 'ssh', 'uname', 'mkdir', 'rm', 'chmod', 'mktemp', 'cp', 'cat', 'sleep', 'ssh-keygen']:
        executable = bin_dir / name
        (codex_bin / name).symlink_to(executable if executable.exists() else shutil.which(name))
    tool = bin_dir / 'socat'
    tool_before = (tool.read_bytes(), tool.stat().st_mode, tool.stat().st_mtime_ns)
    installed = home / '.local/bin/socat'
    prerequisite_env = {'RUNTIME_SKILL_DIR': str(skill.parent), 'CODEX_HOME': str(root / 'empty-codex'),
                        'SOCAT_INSTALL_REPORT': str(install_report), 'SOCAT_EXECUTABLE': str(tool),
                        'ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN': 'disposable-service-event-marker', 'CHECK_ONLY': '1'}
    try:
        policy.write_text(json.dumps({'vpn_configured': True, 'tcp_network_access': {'ip_ranges': ['192.0.2.1/32']}}))
        result = invoke('pixel', provider='codex', operation='check', extra=prerequisite_env)
        assert result.returncode == 0 and not install_report.exists(), 'Existing Socat unexpectedly ran an installer: ' + result.stderr
        assert master_pid_file.exists(), 'Cloud Pixel admission did not own a foreground SSH master'
        restored()
        cold_env = prerequisite_env | {'PATH': str(codex_bin)}
        result = invoke('pixel', provider='codex', operation='check', extra=cold_env)
        assert result.returncode == 0, 'Cold Codex deployment did not prepare maintained Socat: ' + result.stderr
        assert install_report.read_text().splitlines() == ['install'], 'Maintained installer did not own cold preparation'
        assert installed.is_file() and not installed.is_symlink() and stat.S_IMODE(installed.stat().st_mode) == 0o755 and installed.stat().st_uid == os.getuid()
        assert subprocess.run([str(installed)], env=env, capture_output=True).returncode == 0, 'Installed Socat wrapper cannot execute its maintained runtime'
        restored()
        result = invoke('pixel', provider='codex', operation='check', extra=cold_env)
        assert result.returncode == 0 and install_report.read_text().splitlines() == ['install'], 'Warm Codex deployment repeated installation'
        restored()
        installed.unlink()
        policy.write_text(json.dumps({'vpn_configured': True, 'tcp_network_access': {'ip_ranges': []}}))
        result = invoke('pixel', provider='codex', operation='check', extra=cold_env)
        assert result.returncode != 0 and 'Codex VPN/TCP grants are unavailable' in result.stderr
        assert install_report.read_text().splitlines() == ['install'] and not ssh_started.exists() and not installed.exists(), 'Unadmitted deployment ran installation or SSH'
        restored()
        assert (tool.read_bytes(), tool.stat().st_mode, tool.stat().st_mtime_ns) == tool_before, 'Existing Socat was modified'
    finally:
        installed.unlink(missing_ok=True)
        policy.unlink(missing_ok=True)
        for path, text in original_sources.items(): path.write_text(text)
    print('Codex prerequisite: cold/warm maintained tool, clean installer environment and admission before installation passed.')

    # Run the real cleanup on owned Unix sockets even where cloud admission is
    # Linux-only. The master reports graceful exit or the retained signal fallback.
    owner = adapter.read_text()
    cleanup_owner = ''
    for name in ['bounded', 'stop_command', 'cleanup']:
        start = owner.index(name + '() {')
        cleanup_owner += owner[start:owner.index('\n}\n', start) + 3] + '\n'
    cleanup_bin = root / 'cleanup-bin'; cleanup_bin.mkdir()
    (cleanup_bin / 'ssh').write_text('''#!/usr/bin/env python3
import os, socket, sys, time
mode = os.environ['CLOSE_MODE']
if mode == 'failed': raise SystemExit(255)
if mode == 'stalled': time.sleep(30)
with socket.socket(socket.AF_UNIX) as client:
    client.connect(sys.argv[sys.argv.index('-S') + 1])
    client.sendall(b'exit'); client.recv(1)
''')
    (cleanup_bin / 'ssh').chmod(0o755)
    worker = '''import json, pathlib, signal, socket, sys, time
role, raw, mode, target = sys.argv[1:]; root = pathlib.Path(raw)
def record(reason):
    (root / (role + '-stopped')).write_text(json.dumps({'reason': reason, 'config': (root / 'home/.ssh/config').read_text(), 'runtime': (root / 'runtime').is_dir()}))
def stopped(*_):
    record('TERM')
    if role == 'master' and mode == 'failed': return
    raise SystemExit(0)
signal.signal(signal.SIGTERM, stopped)
if role == 'master':
    listener = socket.socket(socket.AF_UNIX)
    listener.bind(str(root / 'runtime' / ('master-' + 'a' * 40) if target == 'server' else root / 'runtime/control' / ('a' * 40)))
    listener.listen(); (root / 'master-ready').touch()
    while True:
        client, _ = listener.accept()
        if client.recv(4) == b'exit':
            record('exit'); client.sendall(b'1'); raise SystemExit(0)
else:
    (root / 'daemon-ready').touch()
    while True: time.sleep(1)
'''
    for target, mode in [(target, mode) for target in ['server', 'pixel'] for mode in ['graceful', 'failed', 'stalled']]:
        case = root / (target + '-' + mode)
        (case / 'home/.ssh').mkdir(parents=True)
        (case / 'home/.ssh/config').write_text('temporary')
        (case / 'runtime/control').mkdir(parents=True)
        (case / 'runtime/original-config').write_text('original')
        script = '''set -euo pipefail
ops_native() { "$@"; }
HOME="$1/home" runtime="$1/runtime" target="$2" port=22 user=fixture host=fixture
config_changed=1 had_config=1 command_pid='' master_pid='' daemon_pid='' ops_cursor_lock_fd=''
''' + cleanup_owner + '''
set -m
python3 -c "$3" master "$1" "$CLOSE_MODE" "$target" &
master_pid=$!
python3 -c "$3" daemon "$1" "$CLOSE_MODE" "$target" &
daemon_pid=$!
set +m
trap cleanup EXIT
for attempt in {1..100}; do
  [[ ! -f "$1/master-ready" || ! -f "$1/daemon-ready" ]] || break
  sleep 0.01
done
[[ -f "$1/master-ready" && -f "$1/daemon-ready" ]]
exit 17
'''
        result = subprocess.run(['bash', '-c', script, 'cleanup', str(case), target, worker],
                                env=os.environ | {'CLOSE_MODE': mode, 'PATH': str(cleanup_bin) + ':' + os.environ['PATH']},
                                capture_output=True, text=True, timeout=12)
        assert result.returncode == 17, (mode, result.stderr)
        master = json.loads((case / 'master-stopped').read_text())
        daemon = json.loads((case / 'daemon-stopped').read_text())
        assert master == {'reason': 'exit' if mode == 'graceful' else 'TERM', 'config': 'temporary', 'runtime': True}, (target, mode, master)
        assert daemon == {'reason': 'TERM', 'config': 'original', 'runtime': True}, (mode, daemon)
        assert not (case / 'runtime').exists() and (case / 'home/.ssh/config').read_text() == 'original'
    print('Owned SSH cleanup: graceful server/Pixel close, failed/stalled close fallback, restoration order and nonzero status passed.')

    # Cursor, its installer and the lock descriptor checks need native Linux /proc;
    # other hosts still prove the Mac route before stopping.
    if sys.platform != 'linux':
        connection_only('mac')
        mac_route()
        print('Deployment runtime: Mac route preservation passed; Linux-only Cursor checks run on Linux.')
        raise SystemExit(0)

    # Exercise the shared installer at its public boundary with a disposable
    # upstream archive; checksum verification remains the real system tool.
    archive = root / 'tailscale.tgz'
    with tarfile.open(archive, 'w:gz') as output:
        for name in ['tailscale', 'tailscaled']:
            data = (bin_dir / name).read_bytes()
            member = tarfile.TarInfo('tailscale_1.102.4_amd64/' + name)
            member.mode = 0o755
            member.size = len(data)
            output.addfile(member, io.BytesIO(data))
    env_source = repo / 'tools/cloud/env.sh'
    env_source.write_text(env_source.read_text().replace(
        '50748df1045e60b5b695f19f4c56b0da36c019948b440fb456b6584a50f0d8b9',
        hashlib.sha256(archive.read_bytes()).hexdigest()).replace(
        '9dd1e6a592a014bbaea0103167ffe299adeda4ba14e078ce9c2895364f6c4c3f',
        hashlib.sha256(archive.read_bytes()).hexdigest()))
    download_calls = root / 'download-calls'
    (bin_dir / 'curl').write_text('#!' + sys.executable + '''
import json,os,pathlib,shutil,sys,time
assert not any(name.startswith('OPS_') for name in os.environ), 'Installer inherited deployment secrets'
with pathlib.Path(os.environ['DOWNLOAD_CALLS']).open('a') as report:
    report.write('download\\n')
assert any('https://pkgs.tailscale.com/stable/tailscale_1.102.4_'+arch+'.tgz' in sys.argv for arch in ['amd64','arm64'])
path=pathlib.Path(sys.argv[sys.argv.index('-o')+1])
if os.environ.get('DOWNLOAD_WAIT_REPORT'):
    pathlib.Path(os.environ['DOWNLOAD_WAIT_REPORT']).write_text(json.dumps({'pid':os.getpid(),'ppid':os.getppid(),'pgid':os.getpgrp(),'stage':str(path.parent)}))
if os.environ.get('DOWNLOAD_TERM_DELAY'):
    import signal
    signal.signal(signal.SIGTERM, lambda *_: (time.sleep(float(os.environ['DOWNLOAD_TERM_DELAY'])), os._exit(143)))
if os.environ.get('DOWNLOAD_DELAY'): time.sleep(float(os.environ['DOWNLOAD_DELAY']))
if os.environ.get('DOWNLOAD_FAIL'):
    path.write_bytes(b'incomplete-download'); raise SystemExit(22)
if os.environ.get('DOWNLOAD_CORRUPT'):
    path.write_bytes(b'corrupt-download')
else:
    shutil.copyfile(os.environ['DOWNLOAD_ARCHIVE'],path)
''')
    (bin_dir / 'curl').chmod(0o755)
    for name in ['tailscale', 'tailscaled']:
        (bin_dir / name).rename(root / name)
        # A host installation must not turn the cold bootstrap into a warm one.
        (bin_dir / name).write_text('#!/bin/sh\nexit 1\n')
        (bin_dir / name).chmod(0o755)
    install_env = {'DOWNLOAD_CALLS': str(download_calls), 'DOWNLOAD_ARCHIVE': str(archive)}
    installed = home / '.local/share/ops-cloud/tailscale'
    for count, failure in enumerate(['DOWNLOAD_FAIL', 'DOWNLOAD_CORRUPT'], start=1):
        result = invoke(provider='cloud', extra=install_env | {failure: '1'}, command=['true'])
        assert result.returncode != 0 and not ssh_started.exists() and not daemon_pid_file.exists(), 'Unverified download reached authentication'
        assert download_calls.read_text().splitlines() == ['download'] * count, 'Cold bootstrap reused host binaries'
        assert not installed.exists() or not list(installed.iterdir()), 'Unverified download published executable files'
        restored()
    # Cancelling a fresh bootstrap must stop download children and remove its
    # staging directory before another invocation can acquire the same lock.
    download_wait = root / 'download-wait.json'
    cancel_report = root / 'cancel-fd-report'
    process = invoke(provider='cloud', extra=install_env | {'DOWNLOAD_DELAY': '120', 'DOWNLOAD_TERM_DELAY': '0.3',
                     'DOWNLOAD_WAIT_REPORT': str(download_wait), 'FD_REPORT': str(cancel_report)}, command=['true'], background=True)
    proof = None
    try:
        deadline = time.monotonic() + 10
        while not download_wait.exists():
            assert process.poll() is None and time.monotonic() < deadline, 'Cold installer did not start'
            time.sleep(0.05)
        proof = json.loads(download_wait.read_text())
        lock_path = persistent / 'runner.lock'
        identity = lock_path.stat()
        held = False
        with lock_path.open() as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                held = True
        assert held, 'Cold installer did not hold the native lock'
        def lock_flags(pid):
            found = []
            for entry in (Path('/proc') / str(pid) / 'fd').iterdir():
                try:
                    st = os.stat(entry)
                    flags = int((Path('/proc') / str(pid) / 'fdinfo' / entry.name).read_text().split('flags:', 1)[1].split()[0], 8)
                except (OSError, IndexError, ValueError):
                    continue
                if (st.st_dev, st.st_ino) == (identity.st_dev, identity.st_ino):
                    found.append(flags)
            return found
        assert lock_flags(proof['pid']) == [], 'Installer descendant kept the lock descriptor'
        installer = lock_flags(proof['ppid'])
        assert len(installer) == 1 and installer[0] & os.O_CLOEXEC, 'Installer did not replace its alias with one close-on-exec copy'
        shell = int((Path('/proc') / str(proof['ppid']) / 'stat').read_text().rsplit(')', 1)[1].split()[1])
        assert len(lock_flags(shell)) == 1, 'Installer shell kept the original lock descriptor beside its alias'
        process.terminate()
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            state = subprocess.run(['ps', '-p', str(proof['pid']), '-o', 'stat='], capture_output=True, text=True)
            if not state.stdout.strip() or state.stdout.strip().startswith('Z'):
                break
            time.sleep(0.05)
        else:
            raise AssertionError('Cancelled bootstrap left its download process alive')
        stdout, stderr = process.communicate(timeout=5)
        assert process.returncode != 0 and not ssh_started.exists() and not daemon_pid_file.exists()
        assert not Path(proof['stage']).exists(), 'Cancelled bootstrap retained download staging'
        assert not installed.exists() or not list(installed.iterdir()), 'Cancelled bootstrap published binaries'
        # Cleanup children run while the parent still owns the lock and inherit no copy of it.
        records = [json.loads(line) for line in cancel_report.read_text().splitlines()]
        cleanup = [record for record in records if record['argv'][0] == 'sleep']
        assert cleanup, 'Cancellation cleanup did not wait for the installer group'
        assert all(record['held'] for record in cleanup), 'Lock was released before cancellation cleanup finished'
        assert all(record['fds'] == [] and not record['binding'] for record in records), records
    finally:
        if proof:
            try:
                os.killpg(proof['pgid'], signal.SIGTERM)
            except ProcessLookupError:
                pass
        if process.poll() is None:
            process.kill()
        process.communicate(timeout=5)
    restored()
    # An overlapping installer shares the task lock: exactly one verified
    # download is published, then both connection lifetimes remain serialized.
    download_calls.unlink()
    first = invoke(provider='cloud', extra=install_env | {'DOWNLOAD_DELAY': '0.4'}, command=['true'], background=True)
    second = invoke(provider='cloud', extra=install_env, command=['true'], background=True)
    try:
        for process in [first, second]:
            stdout, stderr = process.communicate(timeout=20)
            assert process.returncode == 0, stderr
    finally:
        for process in [first, second]:
            if process.poll() is None:
                process.terminate()
                process.communicate(timeout=10)
    assert download_calls.read_text().splitlines() == ['download'], 'Concurrent installation downloaded or published twice'
    assert all((installed / name).is_file() and os.access(installed / name, os.X_OK)
               for name in ['tailscale', 'tailscaled'])
    restored()
    result = invoke(provider='cloud', extra=install_env | {'DOWNLOAD_FAIL': '1'}, command=['true'])
    assert result.returncode == 0 and download_calls.read_text().splitlines() == ['download'], 'Verified cache required another download'
    restored()
    # On a cold install, a caller descriptor of a deleted file occupies the first
    # alias candidate and must reach the delegated command unchanged.
    shutil.rmtree(installed)
    download_calls.unlink()
    occupied = root / 'occupied'
    occupied.write_text('caller-owned-descriptor')
    result = subprocess.run(['bash', '-c', 'exec 3<"$1"; rm -- "$1"; shift; exec "$@"', 'occupied', str(occupied),
                             'bash', str(adapter), 'cursor', 'server', '--', 'python3', '-c',
                             'import os; assert os.readlink("/proc/self/fd/3").endswith("(deleted)"); assert os.read(3, 64) == b"caller-owned-descriptor"'],
                            env=env | install_env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=60)
    assert result.returncode == 0, 'Caller descriptor was replaced: ' + result.stderr
    assert download_calls.read_text().splitlines() == ['download'], 'Deleted-descriptor control did not take the cold installer route'
    restored()
    print('Cloud bootstrap: failed downloads and checksums block authentication; concurrent installation and warm cache preserve secret isolation.')
    if '--install-only' in sys.argv:
        raise SystemExit(0)

    # File-first credentials must work without cloud vault/base64 inputs,
    # preserve original files, and retain the old runtime binding route.
    if '--credentials-only' in sys.argv:
        for target in ['server', 'pixel']:
            result = invoke(target)
            assert result.returncode == 0, result.stderr
            report.unlink()
            restored()
        private = home / '.config/ops'
        private.mkdir(parents=True)
        (home / '.android').mkdir()
        files = {
            home / '.ssh/id_ed25519': key.read_bytes(),
            home / '.ssh/known_hosts': base64.b64decode(env['OPS_DEPLOY_KNOWN_HOSTS_B64']),
            home / '.android/debug.keystore': b'disposable-keystore-marker',
            **{private / name: (env[name] + '\n').encode() for name in [
                'OPS_TAILSCALE_OAUTH_SECRET', 'OPS_ANDROID_KEYSTORE_PASSWORD',
                'OPS_ANDROID_KEY_ALIAS', 'OPS_ANDROID_KEY_PASSWORD']},
        }
        for path, value in files.items():
            path.write_bytes(value)
            path.chmod(0o400)
        # A provider-created default debug signer must not displace the working
        # runtime signer while migrating. Only an explicit file can override it.
        default_signer = home / '.android/debug.keystore'
        default_signer.chmod(0o600)
        default_signer.write_bytes(b'disposable-unrelated-signer')
        result = invoke('pixel')
        assert result.returncode == 0, result.stderr
        report.unlink()
        restored()
        default_signer.write_bytes(files[default_signer])
        default_signer.chmod(0o400)
        empty_bindings = {name: '' for name in env if name.startswith('OPS_')}
        for target in ['server', 'pixel']:
            result = invoke(target, extra=empty_bindings)
            assert result.returncode == 0, result.stderr
            report.unlink()
            restored()
            assert all(path.read_bytes() == value and stat.S_IMODE(path.stat().st_mode) == 0o400
                       for path, value in files.items()), 'Original credential changed'
        # The shared checkout must work on a fresh runtime with no home files
        # or provider bindings. Original files still belong to the user.
        shared = repo / 'tools/cloud/credentials'
        shared.mkdir()
        native_names = {'id_ed25519': 'OPS_DEPLOY_SSH_KEY', 'known_hosts': 'OPS_DEPLOY_KNOWN_HOSTS',
                        'debug.keystore': 'OPS_ANDROID_KEYSTORE'}
        for path in files:
            path.rename(shared / native_names.get(path.name, path.name))
        for target in ['server', 'pixel']:
            result = invoke(target, provider='cloud', extra=empty_bindings)
            assert result.returncode == 0, result.stderr
            report.unlink()
            restored()
        assert all((shared / native_names.get(path.name, path.name)).read_bytes() == value
                   and stat.S_IMODE((shared / native_names.get(path.name, path.name)).stat().st_mode) == 0o600
                   for path, value in files.items()), 'Shared credential changed or remained unprotected'
        result = invoke('pixel', provider='mac', extra=empty_bindings, command=['python3', '-c', '''import os,pathlib,sys
assert os.environ['OPS_ANDROID_KEYSTORE_FILE']==sys.argv[1]
assert os.environ['OPS_ANDROID_KEY_ALIAS']=='fixture-alias'
assert pathlib.Path(sys.argv[1]).read_bytes()==b'disposable-keystore-marker'
''', str(shared / 'OPS_ANDROID_KEYSTORE')])
        assert result.returncode == 0, result.stderr
        restored()
        shared_signer = shared / 'OPS_ANDROID_KEYSTORE'
        shared_signer.rename(root / 'saved-signer')
        shared_signer.symlink_to(root / 'saved-signer')
        result = invoke('pixel', provider='mac', extra=empty_bindings, command=['true'])
        assert result.returncode != 0 and not ssh_started.exists(), 'Linked shared signer reached SSH'
        restored()
        shared_signer.unlink()
        (root / 'saved-signer').rename(shared_signer)
        # Existing but invalid selected files must not silently use other keys.
        result = invoke(extra={'OPS_DEPLOY_SSH_KEY_FILE': str(root / 'missing')})
        assert result.returncode != 0 and not ssh_started.exists()
        restored()
        blank = root / 'blank'
        blank.touch()
        result = invoke(extra={'OPS_TAILSCALE_OAUTH_SECRET_FILE': str(blank)})
        assert result.returncode != 0 and not ssh_started.exists()
        restored()
        # Explicit missing files fail rather than using a different identity;
        # selected raw files load without exporting unrelated credentials.
        scalar_env = {k: v for k, v in os.environ.items() if not k.startswith('OPS_')}
        scalar_env.update(HOME=str(home), OPS_SPACETIME_PUBLISH_TOKEN='fixture-old-publisher',
                          OPS_SPACETIME_PUBLISH_TOKEN_FILE=str(root / 'publisher'))
        scalar_command = ['bash', '-e', '-c', '''source "$1"
ops_load_credential OPS_SPACETIME_PUBLISH_TOKEN
[[ "$OPS_SPACETIME_PUBLISH_TOKEN" == fixture-publisher && -z "${OPS_TICKET_SESSION_TOKEN+x}" ]]
''', 'fixture', str(repo / 'tools/cloud/env.sh')]
        result = subprocess.run(scalar_command, env=scalar_env, text=True, capture_output=True)
        assert result.returncode != 0 and 'Unreadable credential file' in result.stderr
        (root / 'publisher').write_text('fixture-publisher\n')
        result = subprocess.run(scalar_command, env=scalar_env, text=True, capture_output=True)
        assert result.returncode == 0 and 'fixture-publisher' not in result.stdout + result.stderr
        (root / 'publisher').rename(shared / 'OPS_SPACETIME_PUBLISH_TOKEN')
        scalar_env.pop('OPS_SPACETIME_PUBLISH_TOKEN_FILE')
        scalar_command[3] = scalar_command[3].replace('ops_load_credential', 'cd /\nops_load_credential')
        result = subprocess.run(scalar_command, env=scalar_env, text=True, capture_output=True)
        assert result.returncode == 0, result.stderr
        import importlib.util
        spec = importlib.util.spec_from_file_location('ticket_browser', repo / 'tools/cloud/ticket-browser.py')
        browser = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(browser)
        from unittest.mock import patch
        token_file = root / 'ticket-token'
        token_file.write_text('fixture-file-token\n')
        with patch.dict(os.environ, {'HOME': str(home), 'OPS_TICKET_SESSION_TOKEN': 'fixture-env-token'}, clear=True):
            assert browser.session_token() == 'fixture-env-token'
            (shared / 'OPS_TICKET_SESSION_TOKEN').write_text('fixture-shared-token\n')
            assert browser.session_token() == 'fixture-shared-token'
            os.environ['OPS_TICKET_SESSION_TOKEN_FILE'] = str(token_file)
            assert browser.session_token() == 'fixture-file-token'
            token_file.unlink()
            assert browser.session_token() == '', 'Missing explicit file silently used another identity'
        print('File credentials, binding fallback, source preservation, selective loading and fail-closed paths passed.')
        raise SystemExit(0)

    # Exercise the copied owner against disposable policy, never the host's
    # managed policy. Literal-IP CONNECT needs a matching CIDR before any SSH.
    policy = root / 'network-policy.json'
    for source in [adapter, repo / 'tools/cloud/env.sh']:
        source.write_text(source.read_text().replace('/etc/codex/network-policy.json', str(policy)))
    for target, address in [('server', '192.0.2.1'), ('pixel', '192.0.2.1')]:
        for vpn, grants in [(True, None), (True, {}), (True, {'domains': [], 'ip_ranges': []}),
                            (True, {'domains': ['example.invalid'], 'ip_ranges': []}),
                            (True, {'domains': [], 'ip_ranges': ['192.0.2.1/8']}),
                            (False, {'ip_ranges': [address + '/32']})]:
            policy.write_text(json.dumps({'vpn_configured': vpn, 'tcp_network_access': grants}))
            result = invoke(target, provider='cloud', operation='check')
            assert result.returncode != 0 and 'Codex VPN/TCP grants are unavailable' in result.stderr, ('Codex accepted a policy without a target CIDR', target, grants, result.returncode, ssh_started.exists())
            assert not ssh_started.exists() and not report.exists(), 'Ungranted Codex target reached SSH or deployment'
            restored()
        for cidr in [address + '/32', '192.0.2.1/10']:
            policy.write_text(json.dumps({'vpn_configured': True, 'tcp_network_access': {'domains': [], 'ip_ranges': [cidr]}}))
            result = invoke(target, provider='codex' if cidr.endswith('/32') else 'cloud', operation='check')
            assert result.returncode == 0 and ssh_started.exists(), 'Granted Codex target did not reach its SSH preflight: ' + result.stderr
            restored()

    policy.unlink()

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
        assert not any(call[0].startswith('ssh') or 'ping' in call or 'nc' in call for call in calls), 'Invalid peer map reached an external connection'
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
    assert not any(call[0].startswith('ssh') or 'ping' in call or 'nc' in call for call in calls)
    print('Peer readiness shared startup budget: %.2fs with 20s spent in native up; no SSH or deployment.' % elapsed)
    restored()
    for provider in ['mac', 'cursor', 'cloud']:
        connection_only(provider)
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
        assert Path(proof['runtime']).parent == Path('/tmp'), proof['runtime']
        restored()
    for fields in [{'OPS_DEPLOY_SSH_KEY_B64': ''}, {'OPS_TAILSCALE_OAUTH_SECRET': ''},
                   {'OPS_TAILSCALE_OAUTH_SECRET': 'invalid oauth marker'},
                   {'OPS_DEPLOY_SSH_KEY_B64': 'invalid base64'}]:
        report.unlink(missing_ok=True)
        result = invoke(extra=fields)
        assert result.returncode != 0 and not report.exists()
        restored()
    # Preserve the first failed SSH receipt, without another target connection.
    # Hostile native text stays private; stage facts never turn failure into deploy.
    network_status = root / 'network-status.json'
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
                    'AuthURL': leak}),
        ('pixel', {'BackendState': leak, 'Self': {'ID': 'n'+leak+'\nCNTRL', 'TailscaleIPs': None},
                   'Peer': {'other': {'TailscaleIPs': ['192.0.2.1'], 'Online': True, 'PrivateKey': leak}},
                   'User': {'Secret': leak}}),
    ]
    diagnostic_fields = {'backend_state', 'self_id', 'self_ip_present', 'peer_present', 'peer_online', 'peer_active',
                         'peer_in_network_map', 'peer_in_magic_sock', 'peer_in_engine',
                         'peer_rx_zero', 'peer_tx_zero', 'status_error', 'derp_regions', 'log_categories', 'ssh_exit', 'ssh_error',
                         'ssh_error_file', 'ssh_config_applied', 'ssh_proxy_attempted', 'ssh_local_identification_written',
                         'ssh_remote_banner_received', 'ssh_key_exchange_completed', 'ssh_authenticated',
                         'ssh_native_nc_dial_error', 'ssh_proxy_error_detected', 'daemon_log_available',
                         'pre_ssh_status_error', 'pre_ssh_backend_state', 'pre_ssh_self_ip_present',
                         'pre_ssh_peer_present', 'pre_ssh_peer_online', 'pre_ssh_peer_in_network_map',
                         'pre_ssh_peer_in_engine', 'tailscale_up_elapsed_ms', 'ssh_preflight_elapsed_ms'}
    ssh_cases = [
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout',
         {'AUTH_DEBUG': 'local', 'ERROR_LOG_ALLOCATION_FAIL': '1'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', {'AUTH_DEBUG': 'local'}),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection timed out', 'connect_timeout'),
        (255, 'Host key verification failed. '+leak, 'host_key_verification'),
        (255, 'root@'+leak+': Permission denied (publickey).', 'permission_denied', {'AUTH_DEBUG': 'kex'}),
        (255, 'ssh: connect to host '+leak+' port 2222: Connection refused', 'refused'),
        (255, 'ssh: connect to host '+leak+' port 2222: Network is unreachable', 'unreachable'),
        (255, 'tailscale nc: failed to dial '+leak, 'proxy_error'),
        (1, '', 'remote_identity_check', {'AUTH_DEBUG': 'exit'}),
        (124, '', 'preflight_timeout'),
        (255, leak, 'unknown', {'AUTH_DEBUG': 'authenticated'}),
        (255, 'Connection refused '+leak, 'refused', {'AUTH_DEBUG': 'config'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', {'AUTH_DEBUG': 'proxy'}),
        (255, 'Permission denied (publickey). '+leak, 'permission_denied', {'AUTH_DEBUG': 'banner'}),
        (255, leak, 'unknown', {'AUTH_DEBUG': 'unrelated'}),
        (255, leak, 'unknown', {'AUTH_DEBUG': 'banner', 'SSH_LOG_KIND': 'missing', 'DAEMON_LOG_KIND': 'missing'}),
        (255, leak, 'unknown', {'AUTH_DEBUG': 'banner', 'SSH_LOG_KIND': 'directory', 'DAEMON_LOG_KIND': 'directory'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout', {'PRE_STATUS_KIND': 'starting'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout',
         {'AUTH_DEBUG': 'local', 'PRE_STATUS_KIND': 'self_only', 'DIAL_ERROR_TARGET': 'selected'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout',
         {'AUTH_DEBUG': 'local', 'PRE_STATUS_KIND': 'self_absent', 'DIAL_ERROR_TARGET': 'wrong_ip'}),
        (255, 'Connection timed out during banner exchange '+leak, 'banner_timeout',
         {'AUTH_DEBUG': 'local', 'PRE_STATUS_KIND': 'self_malformed', 'DIAL_ERROR_TARGET': 'wrong_port'}),
    ]
    for index, case in enumerate(ssh_cases):
        ssh_exit, ssh_stderr, ssh_error = case[:3]
        debug_fields = case[3] if len(case) > 3 else {}
        target, status = cases[index % len(cases)]
        if debug_fields.get('DIAL_ERROR_TARGET'):
            address, port = ('192.0.2.1', '22') if target == 'server' else ('192.0.2.1', '2222')
            if debug_fields['DIAL_ERROR_TARGET'] == 'wrong_ip': address = '192.0.2.1'
            if debug_fields['DIAL_ERROR_TARGET'] == 'wrong_port': port = '12345'
            ssh_stderr += '\nDial("'+address+'", '+port+'): '+leak
        network_status.write_text(json.dumps(status))
        before = {'BackendState': 'Starting', 'Peer': {}} if debug_fields.get('PRE_STATUS_KIND') == 'starting' else status
        if debug_fields.get('PRE_STATUS_KIND') in {'self_only', 'self_absent', 'self_malformed'}:
            before = {'BackendState': 'Running', 'Self': {}, 'Peer': {}}
            if debug_fields['PRE_STATUS_KIND'] == 'self_only': before['Self']['TailscaleIPs'] = ['2001:db8::1']
            if debug_fields['PRE_STATUS_KIND'] == 'self_malformed': before['Self']['TailscaleIPs'] = leak
        pre_status.write_text(json.dumps(before))
        network_calls.unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        started = time.monotonic()
        result = invoke(target, extra={'AUTH_EXIT': str(ssh_exit), 'AUTH_STDERR': ssh_stderr,
                                      'AUTH_DEBUG_SECRET': leak, 'SSH_STDERR_REPORT': str(ssh_capture),
                                      'NETWORK_STATUS_FILE': str(network_status), 'NETWORK_PRE_STATUS_FILE': str(pre_status),
                                      'NETWORK_LOG_FILE': str(network_log), 'NETWORK_CALL_REPORT': str(network_calls)} | debug_fields)
        assert time.monotonic() - started < 6, 'Original failure diagnostics added a connection budget'
        output = result.stdout + result.stderr
        assert result.returncode != 0 and not report.exists(), 'Failed authentication ran the deployment child'
        diagnostics = [line.removeprefix('Cursor network diagnostic: ') for line in output.splitlines()
                       if line.startswith('Cursor network diagnostic: ')]
        assert len(diagnostics) == 1, 'Original SSH exit/stage facts were lost when private receipt allocation failed'
        diagnostic = json.loads(diagnostics[0])
        calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
        failures = []
        if sum(call[0] == 'ssh' for call in calls) != 1 or any('ping' in call or 'nc' in call for call in calls):
            failures.append('Failed original SSH opened another target connection')
        assert diagnostic['ssh_exit'] == ssh_exit and diagnostic['ssh_error'] == ssh_error, 'Original SSH exit/classification was lost'
        retained = diagnostic.get('ssh_error_file')
        captured = json.loads(ssh_capture.read_text())
        assert captured['regular'] and captured['mode'] == 0o600
        if debug_fields.get('SSH_LOG_KIND') or debug_fields.get('ERROR_LOG_ALLOCATION_FAIL'):
            assert retained is None, 'Unavailable original error output fabricated a receipt'
        else:
            receipt = Path(retained) if isinstance(retained, str) else None
            if receipt is None or not receipt.is_file() or receipt.is_symlink():
                failures.append('Original failed SSH error output was not retained')
            assert not failures, '; '.join(failures)
            assert receipt.parent == temp and receipt.name.startswith('ops-ssh-error.'), 'Receipt retained the whole credential runtime or escaped task temporary ownership'
            assert receipt.read_bytes().hex() == captured['original_stderr'], 'Retained output differs from the original attempt'
            assert stat.S_IMODE(receipt.stat().st_mode) == 0o600 and receipt.stat().st_uid == os.getuid(), 'Original error receipt is not private and task owned'
        assert not failures, '; '.join(failures)
        assert not any(value in output for value in [leak, '192.0.2.1', '2001:db8::1']), 'Private native error text was printed'
        assert set(diagnostic) == diagnostic_fields
        debug = debug_fields.get('AUTH_DEBUG')
        stages = (None,) * 6 if debug_fields.get('SSH_LOG_KIND') else (
            debug in {'config', 'proxy', 'local', 'banner', 'kex', 'authenticated', 'exit'},
            debug in {'proxy', 'local', 'banner', 'kex', 'authenticated', 'exit'},
            debug in {'local', 'banner', 'kex', 'authenticated', 'exit'},
            debug in {'banner', 'kex', 'authenticated', 'exit'},
            debug in {'kex', 'authenticated', 'exit'}, debug in {'authenticated', 'exit'},
        )
        assert tuple(diagnostic[name] for name in ['ssh_config_applied', 'ssh_proxy_attempted',
                                                 'ssh_local_identification_written', 'ssh_remote_banner_received',
                                                 'ssh_key_exchange_completed', 'ssh_authenticated']) == stages, 'Original SSH stages were misattributed or collapsed to false'
        native_dial_error = debug_fields.get('DIAL_ERROR_TARGET') == 'selected'
        assert diagnostic['ssh_native_nc_dial_error'] is (None if debug_fields.get('SSH_LOG_KIND') else native_dial_error)
        assert diagnostic['ssh_proxy_error_detected'] is (None if debug_fields.get('SSH_LOG_KIND') else native_dial_error or ssh_error == 'proxy_error')
        assert diagnostic['daemon_log_available'] is (not bool(debug_fields.get('DAEMON_LOG_KIND')))
        assert diagnostic['derp_regions'] == ([] if debug_fields.get('DAEMON_LOG_KIND') else [9])
        assert set(diagnostic['log_categories']) == (set() if debug_fields.get('DAEMON_LOG_KIND') else {'tls', 'derp', 'proxy', 'connectivity'})
        status_positions = [index for index, call in enumerate(calls) if 'status' in call]
        auth_position = next(index for index, call in enumerate(calls) if call[0] == 'ssh')
        initial_ready = target == 'server' and not debug_fields.get('PRE_STATUS_KIND')
        assert len(status_positions) == (2 if initial_ready else 3)
        assert all(position < auth_position for position in status_positions[:-1]) and auth_position < status_positions[-1]
        assert diagnostic['pre_ssh_status_error'] == 'none'
        assert diagnostic['pre_ssh_backend_state'] == 'Running' and diagnostic['pre_ssh_peer_present']
        assert diagnostic['pre_ssh_peer_in_engine'] is False and diagnostic['pre_ssh_self_ip_present']
        assert diagnostic['self_ip_present'] is (target == 'server')
        assert 0 <= diagnostic['tailscale_up_elapsed_ms'] < 4000 and 0 <= diagnostic['ssh_preflight_elapsed_ms'] < 4000
        if target == 'server':
            assert diagnostic['backend_state'] == 'Running' and diagnostic['self_id'] == 'n12345678901CNTRL'
            assert diagnostic['peer_present'] and diagnostic['peer_online'] and not diagnostic['peer_active']
            assert diagnostic['peer_in_network_map'] and diagnostic['peer_in_magic_sock'] and not diagnostic['peer_in_engine']
            assert diagnostic['peer_rx_zero'] and diagnostic['peer_tx_zero'] is False
        else:
            assert diagnostic['backend_state'] == 'unknown' and diagnostic['self_id'] is None
            assert not diagnostic['peer_present'] and diagnostic['peer_online'] is None
        restored(failed_ssh=not (debug_fields.get('SSH_LOG_KIND') or debug_fields.get('ERROR_LOG_ALLOCATION_FAIL')))
    # The remaining diagnostic reads only the local daemon. A stalled read
    # must preserve the original failure, stop at its budget and clean up.
    network_wait = root / 'network-status.pid'
    network_calls.unlink()
    started = time.monotonic()
    result = invoke(extra={'AUTH_EXIT': '255', 'AUTH_STDERR': leak,
                           'NETWORK_STATUS_WAIT': str(network_wait), 'NETWORK_STATUS_WAIT_AFTER_SSH': '1',
                           'NETWORK_CALL_REPORT': str(network_calls)})
    elapsed = time.monotonic() - started
    assert 5 <= elapsed < 8, 'Local diagnostics did not retain their bounded read budget'
    diagnostic = json.loads(next(line.removeprefix('Cursor network diagnostic: ') for line in result.stderr.splitlines()
                                 if line.startswith('Cursor network diagnostic: ')))
    assert result.returncode != 0 and not report.exists() and diagnostic['status_error'] == 'timeout'
    assert diagnostic['ssh_exit'] == 255 and Path(diagnostic['ssh_error_file']).read_bytes() == (leak+'\n').encode()
    calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
    assert sum(call[0] == 'ssh' for call in calls) == 1 and not any('ping' in call or 'nc' in call for call in calls)
    state = subprocess.run(['ps', '-p', str(json.loads(network_wait.read_text())['pid']), '-o', 'stat='], capture_output=True, text=True)
    assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'Local diagnostics left a process alive'
    print('Local failure diagnosis: %.2fs; original exit/error retained and no second target connection.' % elapsed)
    restored(failed_ssh=True)
    # Server admission authenticates once in the master; its local check and the
    # identity test reuse it. A failing identity test is not a master failure.
    for session_exit in ['0', '1']:
        network_calls.unlink(missing_ok=True)
        report.unlink(missing_ok=True)
        result = invoke(extra={'NETWORK_CALL_REPORT': str(network_calls), 'SESSION_EXIT': session_exit,
                               'AUTH_DEBUG': 'authenticated', 'AUTH_DEBUG_SECRET': leak})
        calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
        calls = [call[0] for call in calls if call[0].startswith('ssh')
                 and not any(left == '-O' and right == 'exit' for left, right in zip(call, call[1:]))]
        assert calls == ['ssh', 'ssh-control', 'ssh-session'], calls
        if session_exit == '0':
            assert result.returncode == 0 and report.exists(), result.stderr
        else:
            diagnostic = json.loads(next(line.removeprefix('Cursor network diagnostic: ') for line in result.stderr.splitlines()
                                         if line.startswith('Cursor network diagnostic: ')))
            assert result.returncode != 0 and not report.exists(), 'Failed identity test ran the deployment child'
            # The identity test appends to the master's private log rather than replacing it.
            assert diagnostic['ssh_exit'] == 1 and diagnostic['ssh_authenticated'] is True, diagnostic
            assert leak not in result.stdout + result.stderr
        restored(failed_ssh=session_exit == '1')
    # Readiness waits for the final socket name, not OpenSSH's temporary one.
    report.unlink(missing_ok=True)
    result = invoke(extra={'MASTER_TEMP_SOCKET': '1'})
    assert result.returncode == 0 and report.exists(), 'Admission used the temporary master socket: ' + result.stderr
    restored()
    # A process from the master's group that outlives a dead master is still
    # stopped by cleanup, while the runtime exists and the lock is held.
    orphan = root / 'master-orphan.json'
    result = invoke(extra={'AUTH_EXIT': '255', 'MASTER_ORPHAN': str(orphan)}, command=['true'])
    assert result.returncode != 0 and 'Authenticated server preflight failed' in result.stderr, result.stderr
    orphan_pid = Path(str(orphan) + '.pid').read_text()
    try:
        assert orphan.exists(), 'Cleanup did not stop the surviving master child'
        assert json.loads(orphan.read_text()) == {'held': True, 'runtime': True}, 'Master child outlived runtime cleanup or unlock'
    finally:
        try:
            os.kill(int(orphan_pid), signal.SIGKILL)
        except ProcessLookupError:
            pass
    restored(failed_ssh=True)
    # A passing identity test whose group cleanup ends after the admission
    # deadline does not admit, although the master is still live.
    network_calls.unlink(missing_ok=True)
    report.unlink(missing_ok=True)
    started = time.monotonic()
    result = invoke(extra={'NETWORK_CALL_REPORT': str(network_calls), 'MASTER_DELAY': '16', 'SESSION_LINGER': '1'})
    elapsed = time.monotonic() - started
    assert result.returncode != 0 and not report.exists(), 'Late admission ran the deployment child'
    diagnostic = json.loads(next(line.removeprefix('Cursor network diagnostic: ') for line in result.stderr.splitlines()
                                 if line.startswith('Cursor network diagnostic: ')))
    calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
    calls = [call[0] for call in calls if call[0].startswith('ssh')
             and not any(left == '-O' and right == 'exit' for left, right in zip(call, call[1:]))]
    assert calls == ['ssh', 'ssh-control', 'ssh-session'] and diagnostic['ssh_exit'] == 124, (calls, diagnostic)
    assert 20 <= elapsed < 26, elapsed
    print('Late admission: %.2fs; identity cleanup past the deadline did not delegate.' % elapsed)
    restored(failed_ssh=True)
    # The native kernel lock holds the entire shared connection/config lifetime.
    # A cancelled waiter must leave the active daemon and deployment untouched.
    command = ['python3', '-c', inspect, 'example.invalid', 'nc 192.0.2.1 22', '192.0.2.1', str(report), 'wait']
    report.unlink(missing_ok=True)
    first = invoke(command=command, background=True, provider='cloud')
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
                raise AssertionError('An active task did not hold the native connection lock')
        active_config = config.read_bytes()
        active_daemon = daemon_pid_file.read_text()
        active_master = master_pid_file.read_text()
        def active_untouched():
            alive = subprocess.run(['ps', '-p', active_master, '-o', 'stat='], capture_output=True, text=True).stdout.strip()
            return (config.read_bytes() == active_config and daemon_pid_file.read_text() == active_daemon
                    and master_pid_file.read_text() == active_master and alive and not alive.startswith('Z'))
        second = invoke(command=['python3', '-c', 'import pathlib,sys; pathlib.Path(sys.argv[1]).touch()', str(waiting_report)], background=True, provider='cloud')
        time.sleep(0.4)
        assert second.poll() is None and not waiting_report.exists()
        assert active_untouched(), 'A waiting task changed the active connection'
        os.kill(second.pid, signal.SIGTERM)
        second.communicate(timeout=5)
        assert second.returncode != 0 and first.poll() is None
        assert active_untouched(), 'A cancelled waiter changed the active connection'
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
    result = invoke(extra={'OPS_CLOUD_CURSOR_LOCK_FD': '2'}, command=['true'])
    assert result.returncode != 0 and 'unavailable' in result.stderr, result.stderr
    restored()
    lock_path = persistent / 'runner.lock'
    def supplied(path, hold, rival=False, provider='cursor', extra=None):
        fd = os.open(path, os.O_RDWR)
        other = os.open(lock_path, os.O_RDWR) if rival else None
        try:
            if hold:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            if rival:
                fcntl.flock(other, fcntl.LOCK_EX | fcntl.LOCK_NB)
            result = subprocess.run(['bash', str(adapter), provider, 'server', '--', 'true'],
                                    env=env | (extra or {}) | {'OPS_CLOUD_CURSOR_LOCK_FD': str(fd)}, pass_fds=(fd,),
                                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=60)
            if hold and result.returncode == 0:
                with lock_path.open() as probe:
                    try:
                        fcntl.flock(probe, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    except BlockingIOError:
                        pass
                    else:
                        raise AssertionError('Deployment released the caller-held lock description')
            return result
        finally:
            os.close(fd)
            if other is not None:
                os.close(other)
    # A private wrong inode reaches identity rejection even while the canonical lock is contended.
    alien = root / 'alien-lock'
    alien.write_bytes(b'not-the-lock')
    alien.chmod(0o600)
    for path, hold, rival in [(lock_path, False, False), (alien, True, True)]:
        result = supplied(path, hold, rival)
        assert result.returncode != 0 and 'unavailable' in result.stderr, result.stderr
        restored()
    real_lock = persistent / 'runner.real'
    lock_path.rename(real_lock)
    lock_path.symlink_to(real_lock.name)
    try:
        result = supplied(real_lock, True)
    finally:
        lock_path.unlink()
        real_lock.rename(lock_path)
    assert result.returncode != 0 and 'unavailable' in result.stderr, 'Linked lock path was accepted'
    restored()
    # Pre-held supplied locks work through both names; cloud selection spawns nothing before validation.
    supplied_report = root / 'supplied-fd-report'
    for provider in ['cursor', 'cloud']:
        supplied_report.unlink(missing_ok=True)
        result = supplied(lock_path, True, provider=provider, extra={'FD_REPORT': str(supplied_report)})
        assert result.returncode == 0, result.stderr
        records = [json.loads(line) for line in supplied_report.read_text().splitlines()]
        assert records and all(record['fds'] == [] and not record['binding'] for record in records), records
        restored()
    # Early environment/installer tools, the command, and a detached descendant
    # that outlives the task inherit neither the lock nor its binding.
    fd_report = root / 'fd-report'
    detached_pid = root / 'detached.pid'
    result = invoke(extra={'FD_REPORT': str(fd_report)}, command=['python3', '-c', '''import subprocess, sys
subprocess.run([sys.argv[1], "command"], close_fds=False, check=True)
child = subprocess.Popen(["sh", "-c", '"$0" detached && exec sleep 30', sys.argv[1]], close_fds=False, start_new_session=True,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
open(sys.argv[2], "w").write(str(child.pid))
''', str(fd_probe), str(detached_pid)])
    assert result.returncode == 0, result.stderr
    try:
        deadline = time.monotonic() + 10
        while '"detached"' not in (fd_report.read_text() if fd_report.exists() else ''):
            assert time.monotonic() < deadline, 'Detached descendant did not report'
            time.sleep(0.05)
        records = [json.loads(line) for line in fd_report.read_text().splitlines()]
        assert [record['argv'] for record in records if record['argv'][0] == 'uname'][-2:] == [['uname', '-s'], ['uname', '-m']], records
        assert {'mktemp', 'command', 'detached', 'ssh-master', 'ssh-control', 'ssh-session'} <= {record['argv'][0] for record in records}, records
        assert all(record['fds'] == [] and not record['binding'] for record in records), records
        restored()
    finally:
        try:
            os.killpg(int(detached_pid.read_text()), signal.SIGTERM)
        except (OSError, ValueError):
            pass
    # Exit and cancellation unlock only after runtime files, config and daemon are gone.
    observer_code = '''import fcntl, json, os, pathlib, subprocess, sys
lock, runtimes, config, original, daemon_pid, master_pid, out = sys.argv[1:]
pathlib.Path(out + '.waiting').touch()
def state(path):
    pid = pathlib.Path(path).read_text() if pathlib.Path(path).exists() else ''
    return subprocess.run(['ps', '-p', pid, '-o', 'stat='], capture_output=True, text=True).stdout.strip() if pid else 'absent'
with open(lock) as handle:
    fcntl.flock(handle, fcntl.LOCK_EX)
    runtime = [path for path in pathlib.Path(runtimes).read_text().splitlines() if os.path.lexists(path)]
    restored = pathlib.Path(config).read_text() == original
    pathlib.Path(out).write_text(json.dumps({'runtime': runtime, 'config': restored, 'daemon': state(daemon_pid), 'master': state(master_pid)}))
'''
    owned_ready, owned_go, observed = root / 'owned-ready', root / 'owned-go', root / 'observed.json'
    for finish in ['exit', 'cancel']:
        for path in [owned_ready, owned_go, observed, Path(str(observed) + '.waiting')]:
            path.unlink(missing_ok=True)
        process = invoke(command=['python3', '-c', 'import pathlib, sys, time\npathlib.Path(sys.argv[1]).touch()\n'
                                  'while not pathlib.Path(sys.argv[2]).exists(): time.sleep(0.05)\nraise SystemExit(17)',
                                  str(owned_ready), str(owned_go)], background=True)
        observer = None
        try:
            deadline = time.monotonic() + 10
            while not owned_ready.exists():
                assert process.poll() is None and time.monotonic() < deadline, 'Owned command did not start'
                time.sleep(0.05)
            observer = subprocess.Popen([sys.executable, '-c', observer_code, str(lock_path), str(runtime_report), str(config),
                                         original, str(daemon_pid_file), str(master_pid_file), str(observed)])
            while not Path(str(observed) + '.waiting').exists():
                assert observer.poll() is None and time.monotonic() < deadline, 'Lock observer did not start'
                time.sleep(0.05)
            time.sleep(0.3)
            assert observer.poll() is None, 'Lock observer acquired the lock during the task'
            if finish == 'exit':
                owned_go.touch()
            else:
                os.kill(process.pid, signal.SIGTERM)
            process.communicate(timeout=10)
            observer.wait(timeout=10)
        finally:
            for child in [process, observer]:
                if child is not None and child.poll() is None:
                    child.kill()
                    child.communicate(timeout=5)
        assert process.returncode == 17 if finish == 'exit' else process.returncode != 0
        state = json.loads(observed.read_text())
        assert state['runtime'] == [] and state['config'], 'Lock was released before runtime/config cleanup: ' + finish
        for name in ['daemon', 'master']:
            assert state[name] != 'absent', 'Observer could not attribute the ' + name
            assert not state[name] or state[name].startswith('Z'), 'Lock was released before the ' + name + ' stopped: ' + finish
        Path(str(observed) + '.waiting').unlink()
        restored()
    # The invoking Bash may read BASH_ENV once, as an identical plain Bash does;
    # the Bash Python launcher, owned re-exec and delegated children must not.
    counter = root / 'bash-env-count'
    starter = root / 'bash-env-start.sh'
    starter.write_text('printf x >> "$COUNT"\n')
    control = root / 'bash-env-control.sh'
    control.write_text('exit 0\n')
    startup = {'BASH_ENV': str(starter), 'COUNT': str(counter)}
    subprocess.run(['bash', str(control)], env=env | startup, check=True, timeout=10)
    assert counter.read_text() == 'x', counter.read_text()
    counter.unlink()
    result = invoke(extra=startup, command=['python3', '-c', 'import os, sys; sys.exit("BASH_ENV" in os.environ)'])
    assert result.returncode == 0, 'Delegated child inherited BASH_ENV: ' + result.stderr
    assert counter.read_text() == 'x', 'BASH_ENV startup count differs from plain Bash: ' + counter.read_text()
    counter.unlink()
    restored()
    for fields, delegated in [({}, command), ({'AUTH_WAIT': str(report)}, ['true']), ({'TAILSCALE_WAIT': str(report)}, ['true']),
                              ({'NETWORK_STATUS_WAIT': str(report)}, ['true']),
                              ({'AUTH_EXIT': '255', 'NETWORK_STATUS_WAIT': str(report), 'NETWORK_STATUS_WAIT_AFTER_SSH': '1'}, ['true'])]:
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
        if 'NETWORK_STATUS_WAIT' in fields and not fields.get('NETWORK_STATUS_WAIT_AFTER_SSH'):
            calls = [json.loads(line) for line in network_calls.read_text().splitlines()]
            assert not any(call[0].startswith('ssh') for call in calls), 'Cancelled readiness started SSH'
        for pid in [proof['pid']] + ([proof['worker']] if 'worker' in proof else []):
            state = subprocess.run(['ps', '-p', str(pid), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'A cancelled deployment process is still running'
        restored(failed_ssh=bool(fields.get('NETWORK_STATUS_WAIT_AFTER_SSH')))
    # A native up that never returns is stopped by its whole-command bound.
    original_adapter = adapter.read_bytes()
    up_wait, up_calls, delegated_marker = root / 'up-wait.json', root / 'up-calls.jsonl', root / 'up-delegated'
    prefix = b'run_owned bounded 30 tailscale --socket='
    process = None
    try:
        assert original_adapter.count(prefix) == 1, 'The native up launch is not bounded'
        adapter.write_bytes(original_adapter.replace(prefix, b'run_owned bounded 1 tailscale --socket='))
        process = invoke(extra={'TAILSCALE_WAIT': str(up_wait), 'NETWORK_CALL_REPORT': str(up_calls)}, background=True,
                         command=['python3', '-c', 'import pathlib, sys; pathlib.Path(sys.argv[1]).touch()', str(delegated_marker)])
        try:
            stdout, stderr = process.communicate(timeout=10)
        except subprocess.TimeoutExpired:
            raise AssertionError('Native up outlived its whole-command bound (up started: %s)' % up_wait.exists())
        assert process.returncode == 1 and 'Cursor Tailscale authentication failed.' in stderr, stderr
        calls = [json.loads(line) for line in up_calls.read_text().splitlines()]
        assert sum('up' in call for call in calls) == 1 and not any('status' in call or 'nc' in call for call in calls), calls
        assert not ssh_started.exists() and not delegated_marker.exists(), 'A bounded up failure reached SSH or the payload'
        state = subprocess.run(['ps', '-p', str(json.loads(up_wait.read_text())['pid']), '-o', 'stat='], capture_output=True, text=True)
        assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'The bounded native up is still running'
    finally:
        if process is not None and process.poll() is None:
            os.killpg(process.pid, signal.SIGTERM)
            process.communicate(timeout=10)
        adapter.write_bytes(original_adapter)
        restored()
    # Native OpenSSH multiplexing against a loopback sshd this fixture owns:
    # synthetic host/client keys, a private 0700 directory below the passwd home
    # (StrictModes walks the real parents), and the current account in place of
    # the production user. The double proves the configured user elsewhere.
    found = shutil.which('sshd')
    assert found, 'Native multiplexing proof requires sshd on PATH; run tools/cloud/setup.sh infra.'
    # sshd re-executes itself by argv0, so it must run by an absolute path.
    sshd = Path(found).absolute()
    account = pwd.getpwuid(os.getuid())
    native = Path(tempfile.mkdtemp(prefix='.ops-deploy-sshd.', dir=account.pw_dir))
    native_adapter = repo / 'tools/cloud/deploy-env-native.sh'
    sshd_process = None
    try:
        for name in ['host', 'other-host', 'client', 'other-client']:
            subprocess.run([KEYGEN, '-q', '-t', 'ed25519', '-N', '', '-f', str(native / name)], check=True)
        (native / 'authorized_keys').write_bytes((native / 'client.pub').read_bytes())
        (native / 'authorized_keys').chmod(0o600)
        with socket.socket() as probe:
            probe.bind(('127.0.0.1', 0))
            sshd_port = probe.getsockname()[1]
        (native / 'sshd_config').write_text(f'''ListenAddress 127.0.0.1
Port {sshd_port}
HostKey {native / 'host'}
AuthorizedKeysFile {native / 'authorized_keys'}
AllowUsers {account.pw_name}
UsePAM no
PasswordAuthentication no
KbdInteractiveAuthentication no
StrictModes yes
PidFile none
LogLevel VERBOSE
''')
        sshd_log = native / 'sshd.log'
        with sshd_log.open('wb') as output:
            sshd_process = subprocess.Popen([str(sshd), '-D', '-e', '-f', str(native / 'sshd_config')], stdin=subprocess.DEVNULL,
                                            stdout=output, stderr=output, start_new_session=True)
        deadline = time.monotonic() + 10
        while True:
            assert sshd_process.poll() is None and time.monotonic() < deadline, 'Loopback sshd did not start: ' + sshd_log.read_text()
            try:
                socket.create_connection(('127.0.0.1', sshd_port), timeout=1).close()
                break
            except OSError:
                time.sleep(0.05)
        source = adapter.read_text()
        assert source.count('user=ropepop') == 1
        native_adapter.write_text(source.replace('user=ropepop', 'user=' + account.pw_name).replace('user=root', 'user=' + account.pw_name))
        counter, proxies = native / 'executions', root / 'native-proxies.jsonl'
        native_result, native_ready = root / 'native-result.json', root / 'native-ready.json'
        native_code = '''import hashlib,json,os,pathlib,re,shlex,signal,subprocess,sys,time
mode,counter,proxies,lock,result,ready,probe,target,transport=sys.argv[1:]
host='example.invalid' if target=='server' else '192.0.2.1'
transport_args=[]
if target=='pixel':
    script='source "$1"; pixel_transport_build_ssh_args args; python3 -c "import json,sys; print(json.dumps(sys.argv[1:]))" "${args[@]}"'
    transport_args=json.loads(subprocess.check_output(['bash','-c',script,'transport',transport],text=True))
    transport_args+=['-p',os.environ['PIXEL_SSH_PORT']]
ident=(os.stat(lock).st_dev,os.stat(lock).st_ino)
def clean(pid):
    base='/proc/%d/'%pid
    for name in os.listdir(base+'fd'):
        try:
            meta=os.stat(base+'fd/'+name)
        except OSError:
            continue
        if (meta.st_dev,meta.st_ino)==ident: return False
    names={item.split(b'=',1)[0] for item in open(base+'environ','rb').read().split(b'\\0')}
    return not names & {b'OPS_CLOUD_CURSOR_LOCK_FD',b'ops_cursor_lock_fd'}
def ssh(*args):
    return subprocess.run(['ssh',*transport_args,*args],capture_output=True,text=True,timeout=20,close_fds=False,stdin=subprocess.DEVNULL)
def proxy_pids():
    return [json.loads(line)['pid'] for line in pathlib.Path(proxies).read_text().splitlines()]
master=int(re.search(r'pid=([0-9]+)',ssh('-O','check',host).stderr).group(1))
run='echo run >> '+shlex.quote(counter)
out={}
if mode=='healthy':
    path=pathlib.Path(dict(line.split(' ',1) for line in ssh('-G',host).stdout.splitlines())['controlpath'])
    out['socket']=path.is_socket() and re.fullmatch(('master-' if target=='server' else '')+r'[0-9a-f]{40}',path.name) and oct(path.parent.stat().st_mode & 0o777)
    out['socket_bytes']=len(os.fsencode(path))
    out['user']=ssh(host,'id -un').stdout.strip()
    out['exits']=[ssh(host,run).returncode,ssh(host,'true').returncode]
    out['status']=ssh(host,'exit 3').returncode
    out['uploads']=[]
    wire=pathlib.Path(os.environ['PROXY_UPLOAD_REPORT'])
    receive='python3 -c '+shlex.quote('import hashlib,sys; print(hashlib.sha256(sys.stdin.buffer.read()).hexdigest())')
    for payload in (bytes(range(256))*4096, b'configuration archive raw transport receipt'*32768):
        before=int(wire.read_text())
        received=subprocess.run(['ssh',*transport_args,host,receive],input=payload,capture_output=True,timeout=20,close_fds=False)
        out['uploads'].append({'bytes':len(payload),'wire':int(wire.read_text())-before,
                               'exact':received.stdout.strip().decode()==hashlib.sha256(payload).hexdigest(),'exit':received.returncode})
    subprocess.run([probe,'grandchild'],close_fds=False,check=True)
    out['clean']=[clean(os.getpid()),clean(master)]+[clean(pid) for pid in proxy_pids()]
elif mode=='die-before':
    os.kill(master,signal.SIGKILL)
    while os.path.exists('/proc/%d'%master) and not open('/proc/%d/stat'%master).read().rsplit(')',1)[1].split()[0]=='Z':
        time.sleep(0.01)
    out['exits']=[ssh(host,run).returncode]
elif mode=='die-during':
    # Record the loopback server's sleep before the counter so cleanup can stop exactly it.
    remote='echo $$ > '+shlex.quote(counter+'.sleep-pid')+'; '+run+'; exec sleep 30'
    client=subprocess.Popen(['ssh',*transport_args,host,remote],close_fds=False,stdin=subprocess.DEVNULL)
    deadline=time.monotonic()+10
    while not pathlib.Path(counter).read_text():
        assert time.monotonic()<deadline; time.sleep(0.01)
    os.kill(master,signal.SIGKILL)
    out['exits']=[client.wait(timeout=20)]
else:
    pathlib.Path(ready).write_text(json.dumps([os.getpid(),master]+proxy_pids()))
    time.sleep(120)
pathlib.Path(result).write_text(json.dumps(out))
raise SystemExit(out['exits'][-1])
'''
        native_env = {'NATIVE_SSH': '1', 'LOOPBACK_SSHD_PORT': str(sshd_port), 'PROXY_REPORT': str(proxies),
                      'OPS_DEPLOY_SSH_KEY_B64': base64.b64encode((native / 'client').read_bytes()).decode(),
                      'OPS_DEPLOY_KNOWN_HOSTS_B64': base64.b64encode(b'192.0.2.1 ' + (native / 'host.pub').read_bytes()).decode(),
                      'PROXY_UPLOAD_REPORT': str(native / 'upload-wire-bytes')}
        def native_run(mode, extra=None, background=False):
            for path in [proxies, native_result, native_ready]:
                path.unlink(missing_ok=True)
            counter.write_text('')
            native_run.accepted = sshd_log.read_text().count('Accepted publickey')
            current = env | native_env | (extra or {})
            if native_target == 'pixel':
                (access / 'pixel_ssh').write_bytes(base64.b64decode(current['OPS_DEPLOY_SSH_KEY_B64']))
                (access / 'known_hosts').write_bytes(base64.b64decode(current['OPS_DEPLOY_KNOWN_HOSTS_B64']).replace(b'192.0.2.1 ', b'[192.0.2.1]:2222 '))
            args = ['bash', str(native_adapter), 'cursor', native_target, '--', 'python3', '-c', native_code, mode, str(counter),
                    str(proxies), str(persistent / 'runner.lock'), str(native_result), str(native_ready), str(fd_probe),
                    native_target, str(repo / 'pixel/tools/transport.sh')]
            kwargs = dict(env=current, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            if background:
                return subprocess.Popen(args, start_new_session=True, **kwargs)
            result = subprocess.run(args, timeout=60, **kwargs)
            assert native_env['OPS_DEPLOY_SSH_KEY_B64'] not in result.stdout + result.stderr, 'A runtime value was printed'
            return result
        def authentications():
            # Server-side receipt; the proxy report independently counts network connections.
            deadline = time.monotonic() + 2
            while True:
                count = sshd_log.read_text().count('Accepted publickey') - native_run.accepted
                connections = len(proxies.read_text().splitlines()) if proxies.exists() else 0
                if count == connections or time.monotonic() > deadline:
                    return count, connections
                time.sleep(0.05)
        long_tmp = root / ('long-' + 'x' * 110)
        long_tmp.mkdir()
        for native_target in ['server', 'pixel']:
            native_fd = root / 'native-fd-report'
            # Cloud defaults override a caller's inherited forking.
            inherited = (original + 'Host ' + ('example.invalid' if native_target == 'server' else '192.0.2.1') + '\n  ForkAfterAuthentication yes\n').encode()
            config.write_bytes(inherited)
            try:
                result = native_run('healthy', {'FD_REPORT': str(native_fd), 'TMPDIR': str(long_tmp)})
                assert config.read_bytes() == inherited, 'The adapter did not restore the inherited caller configuration'
            finally:
                config.write_text(original)
            assert result.returncode == 0, result.stderr + ''.join(path.read_text() for path in temp.glob('ops-ssh-error.*'))
            out = json.loads(native_result.read_text())
            assert out['socket_bytes'] + 17 <= 107, out
            assert out['socket'] == '0o700' and out['user'] == account.pw_name and out['exits'] == [0, 0] and out['status'] == 3, out
            assert all(out['clean']) and len(out['clean']) == 3, 'Master, proxy or delegated command kept the lock or binding'
            assert authentications() == (1, 1), 'Native commands did not reuse the one network authentication'
            assert all(upload['exit']==0 and upload['exact'] and 0 < upload['wire'] < upload['bytes']//4 for upload in out['uploads']), out['uploads']
            assert counter.read_text() == 'run\n'
            records = [json.loads(line) for line in native_fd.read_text().splitlines()]
            assert {'ssh-master', 'ssh-control', 'ssh-session', 'grandchild'} <= {record['argv'][0] for record in records}, records
            assert all(record['fds'] == [] and not record['binding'] for record in records), records
            restored()
            print(f'Native SSH {native_target} reuse: one authenticated master served admission and several delegated commands.')
            print(f'Native SSH {native_target} raw upload compression: '+json.dumps(out['uploads'],sort_keys=True))
            # Credential, pin, route and master failures stop before the delegated command, without replay.
            for name, extra, category in [
                ('wrong key', {'OPS_DEPLOY_SSH_KEY_B64': base64.b64encode((native / 'other-client').read_bytes()).decode()}, 'permission_denied'),
                ('wrong pin', {'OPS_DEPLOY_KNOWN_HOSTS_B64': base64.b64encode(b'192.0.2.1 ' + (native / 'other-host.pub').read_bytes()).decode()}, 'host_key_verification'),
                ('route', {'LOOPBACK_SSHD_PORT': ''}, None),
                ('known-dead master', {'NATIVE_MASTER_DIE': '1'}, None),
                ('occupied control path', {'NATIVE_OCCUPY_CONTROL': '1'}, 'preflight_timeout'),
            ]:
                started = time.monotonic()
                result = native_run('healthy', extra)
                elapsed = time.monotonic() - started
                assert result.returncode != 0 and not native_result.exists() and counter.read_text() == '', name
                assert f'Authenticated {native_target} preflight failed; the deployment command was not run.' in result.stderr, name + ': ' + result.stderr
                diagnostic = json.loads(next(line.removeprefix('Cursor network diagnostic: ') for line in result.stderr.splitlines()
                                             if line.startswith('Cursor network diagnostic: ')))
                assert category is None or diagnostic['ssh_error'] == category, (name, diagnostic['ssh_error'])
                assert authentications()[1] == 1, name + ' opened another network connection'
                assert (20 <= elapsed < 26) if category == 'preflight_timeout' else elapsed < 10, (name, elapsed)
                restored(failed_ssh=True)
            print(f'Native SSH {native_target} admission failures: key, pin, route, known-dead master and occupied socket stopped before delegation.')
            # Without a live master, OpenSSH connects again through the same pins and proxy.
            result = native_run('die-before')
            assert result.returncode == 0 and json.loads(native_result.read_text())['exits'] == [0], result.stderr
            assert authentications() == (2, 2) and counter.read_text() == 'run\n'
            restored()
            # A command whose master dies mid-session fails with its own exit and is not replayed.
            result = native_run('die-during')
            assert result.returncode == 255 and json.loads(native_result.read_text())['exits'] == [255], result.stderr
            time.sleep(0.5)
            assert authentications() == (1, 1) and counter.read_text() == 'run\n', 'Interrupted command was replayed'
            restored()
            print(f'Native SSH {native_target} fallback: dead socket reconnects; master death during a command fails once without replay.')
            native_observer = '''import fcntl, json, os, pathlib, subprocess, sys
lock, runtimes, config, original, pids, out = sys.argv[1:]
pathlib.Path(out + '.waiting').touch()
with open(lock) as handle:
    fcntl.flock(handle, fcntl.LOCK_EX)
    states = [subprocess.run(['ps', '-p', str(pid), '-o', 'stat='], capture_output=True, text=True).stdout.strip() for pid in json.loads(pids)]
    pathlib.Path(out).write_text(json.dumps({'runtime': [path for path in pathlib.Path(runtimes).read_text().splitlines() if os.path.lexists(path)],
                                             'config': pathlib.Path(config).read_text() == original, 'states': states}))
'''
            observed = root / 'native-observed.json'
            for signum, code in [(signal.SIGINT, 130), (signal.SIGTERM, 143), (signal.SIGHUP, 143)]:
                Path(str(observed) + '.waiting').unlink(missing_ok=True)
                observed.unlink(missing_ok=True)
                process = native_run('wait', background=True)
                observer = None
                try:
                    deadline = time.monotonic() + 15
                    while not native_ready.exists():
                        assert process.poll() is None and time.monotonic() < deadline, 'Native task did not start'
                        time.sleep(0.05)
                    pids = native_ready.read_text()
                    assert len(json.loads(pids)) == 3, pids
                    observer = subprocess.Popen([sys.executable, '-c', native_observer, str(persistent / 'runner.lock'), str(runtime_report),
                                                 str(config), original, pids, str(observed)])
                    while not Path(str(observed) + '.waiting').exists():
                        assert observer.poll() is None and time.monotonic() < deadline, 'Lock observer did not start'
                        time.sleep(0.05)
                    time.sleep(0.3)
                    assert observer.poll() is None, 'Lock observer acquired the lock during the task'
                    os.kill(process.pid, signum)
                    process.communicate(timeout=15)
                    observer.wait(timeout=10)
                finally:
                    for child in [process, observer]:
                        if child is not None and child.poll() is None:
                            child.kill()
                            child.communicate(timeout=5)
                assert process.returncode == code, (signum, process.returncode)
                state = json.loads(observed.read_text())
                assert state['runtime'] == [] and state['config'], 'Lock was released before runtime/config cleanup'
                assert all(not item or item.startswith('Z') for item in state['states']), ('Command, master or proxy outlived the lock', signum, state)
                restored()
            print(f'Native SSH {native_target} cancellation: INT/TERM/HUP stopped command, master and proxy before config, runtime and unlock.')
    finally:
        remote_sleep = native / 'executions.sleep-pid'
        if remote_sleep.exists():
            pid = int(remote_sleep.read_text())
            try:
                if Path('/proc/%d/cmdline' % pid).read_bytes().split(b'\0')[:2] == [b'sleep', b'30']:
                    os.kill(pid, signal.SIGKILL)
            except (FileNotFoundError, ProcessLookupError):
                pass
            def reaped():
                try:
                    return (Path('/proc/%d/stat' % pid).read_text().rsplit(')', 1)[1].split()[0] == 'Z'
                            or Path('/proc/%d/cmdline' % pid).read_bytes().split(b'\0')[:2] != [b'sleep', b'30'])
                except FileNotFoundError:
                    return True
            deadline = time.monotonic() + 5
            while not reaped():
                assert time.monotonic() < deadline, 'Loopback server sleep outlived the native fixture'
                time.sleep(0.05)
        if sshd_process is not None:
            try:
                os.killpg(sshd_process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            sshd_process.wait(timeout=10)
        native_adapter.unlink(missing_ok=True)
        shutil.rmtree(native)
    mac_route()
    # Cloud homes without an SSH config retain that state after the task.
    config.unlink()
    result = invoke(command=['true'])
    assert result.returncode == 0, result.stderr
    restored(config_present=False)
print('Deployment runtime: ephemeral memory-only nodes, legacy state preservation, native serialization, credential gates, SSH pins, signer lifetime, Mac preservation and cancellation passed.')
