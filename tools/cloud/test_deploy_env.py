#!/usr/bin/env python3
"""Task credential/configuration lifetime; authentication itself is proved in cloud trials."""
import base64
import json
import os
from pathlib import Path
import shutil
import signal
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
import os,pathlib,socket,sys,time
path=next(v.split('=',1)[1] for v in sys.argv if v.startswith('--socket='))
pathlib.Path(os.environ['DAEMON_PID_FILE']).write_text(str(os.getpid()))
sock=socket.socket(socket.AF_UNIX); sock.bind(path)
while True: time.sleep(1)
''')
    (bin_dir / 'tailscale').write_text('''#!/usr/bin/env python3
import json,os,pathlib,sys,time
if 'up' in sys.argv and os.environ.get('TAILSCALE_WAIT'):
    pathlib.Path(os.environ['TAILSCALE_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
    time.sleep(120)
''')
    (bin_dir / 'socat').write_text('#!/bin/sh\nexit 0\n')
    # Native OpenSSH parses the generated config. The auth double protects the
    # independent lifecycle contract without contacting production.
    (bin_dir / 'ssh').write_text('''#!/usr/bin/env python3
import json,os,pathlib,subprocess,sys,time
if '-G' in sys.argv:
    raise SystemExit(subprocess.run([os.environ['REAL_SSH'],'-F',os.environ['HOME']+'/.ssh/config',*sys.argv[1:]]).returncode)
if os.environ.get('AUTH_WAIT'):
    pathlib.Path(os.environ['AUTH_WAIT']).write_text(json.dumps({'pid':os.getpid()}))
    time.sleep(120)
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
    temp = root / 'runtime'
    temp.mkdir()
    daemon_pid_file = root / 'daemon.pid'
    env = dict(os.environ, HOME=str(home), TMPDIR=str(temp), PATH=str(bin_dir) + ':' + os.environ['PATH'], REAL_SSH=SSH, DAEMON_PID_FILE=str(daemon_pid_file))
    env.update(OPS_DEPLOY_SSH_KEY_B64=base64.b64encode(key.read_bytes()).decode(),
               OPS_DEPLOY_KNOWN_HOSTS_B64=base64.b64encode(('192.0.2.1 ' + key.with_suffix('.pub').read_text()).encode()).decode(),
               OPS_TAILSCALE_AUTH_KEY='disposable-fixture-auth-marker',
               OPS_ANDROID_KEYSTORE_B64=base64.b64encode(b'disposable-keystore-marker').decode(),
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
assert not any(os.environ.get(k) for k in ['OPS_DEPLOY_SSH_KEY_B64','OPS_DEPLOY_KNOWN_HOSTS_B64','OPS_TAILSCALE_AUTH_KEY','OPS_ANDROID_KEYSTORE_B64'])
signing=os.environ.get('OPS_ANDROID_KEYSTORE_FILE')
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
        for marker in ['disposable-fixture-auth-marker', 'disposable-password-marker', 'disposable-key-password-marker', 'disposable-bootstrap-password-marker', env['OPS_DEPLOY_SSH_KEY_B64']]:
            assert marker not in result.stdout + result.stderr, 'A runtime value was printed'
        return result

    def restored():
        assert config.read_text() == original and stat.S_IMODE(config.stat().st_mode) == 0o644
        assert not list(temp.glob('ops-deploy.*')), 'Task credentials or daemon state remained'
        if daemon_pid_file.exists():
            state = subprocess.run(['ps', '-p', daemon_pid_file.read_text(), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'Task VPN process remained'
            daemon_pid_file.unlink()

    for target in ['server', 'pixel']:
        result = invoke(target)
        assert result.returncode == 0, result.stderr
        proof = json.loads(report.read_text())
        assert not Path(proof['runtime']).exists()
        restored()
    for fields in [{'OPS_DEPLOY_SSH_KEY_B64': ''}, {'OPS_DEPLOY_SSH_KEY_B64': 'invalid base64'}, {'AUTH_EXIT': '255'}]:
        report.unlink(missing_ok=True)
        result = invoke(extra=fields)
        assert result.returncode != 0 and not report.exists()
        restored()
    result = invoke(command=['bash', '-c', 'exit 17'])
    assert result.returncode == 17
    restored()
    command = ['python3', '-c', inspect, 'example.invalid', 'nc 192.0.2.1 22', '192.0.2.1', str(report), 'wait']
    for fields, delegated in [({}, command), ({'AUTH_WAIT': str(report)}, ['true']), ({'TAILSCALE_WAIT': str(report)}, ['true'])]:
        report.unlink(missing_ok=True)
        process = invoke(extra=fields, command=delegated, background=True)
        deadline = time.monotonic() + 10
        while not report.exists():
            assert process.poll() is None and time.monotonic() < deadline, 'Owned command did not start'
            time.sleep(0.05)
        proof = json.loads(report.read_text())
        os.kill(process.pid, signal.SIGTERM)
        stdout, stderr = process.communicate(timeout=10)
        assert process.returncode != 0
        for pid in [proof['pid']] + ([proof['worker']] if 'worker' in proof else []):
            state = subprocess.run(['ps', '-p', str(pid), '-o', 'stat='], capture_output=True, text=True)
            assert not state.stdout.strip() or state.stdout.strip().startswith('Z'), 'A cancelled deployment process is still running'
        restored()
    # The Mac route reuses its own access without rewriting the user's config.
    command = ['python3', '-c', '''import os,pathlib
assert pathlib.Path(os.environ['HOME']+'/.ssh/config').read_text()=='Host unrelated\\n  HostName example.invalid\\n'
assert not any(os.environ.get(k) for k in ['OPS_DEPLOY_SSH_KEY_B64','OPS_DEPLOY_KNOWN_HOSTS_B64','OPS_TAILSCALE_AUTH_KEY','OPS_ANDROID_KEYSTORE_B64'])
''']
    result = invoke(command=command, provider='mac')
    assert result.returncode == 0, result.stderr
    restored()
    # Cloud homes without an SSH config retain that state after the task.
    config.unlink()
    result = invoke(command=['true'])
    assert result.returncode == 0, result.stderr
    assert not config.exists() and not list(temp.glob('ops-deploy.*'))
print('Deployment runtime: credential gates, native SSH pins, signer lifetime, Mac preservation, child failure and TERM cleanup passed.')
