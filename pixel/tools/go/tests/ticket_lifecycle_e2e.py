#!/usr/bin/env python3
"""Current Ticket lifecycle CLI effects and durable state; no phone is contacted."""
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import threading

REPO = Path(__file__).resolve().parents[4]
TOOLS = Path(__file__).resolve().parents[1]
SOURCE = REPO / 'pixel/android/app/src/main/assets/runtime/entrypoints'
NATIVE = Path(os.environ.get('PIXEL_LIFECYCLE_NATIVE', TOOLS / 'bin/pixel-runtime-cleanup'))

def write(file, content, mode=0o644):
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_bytes(content.encode() if isinstance(content, str) else content)
    file.chmod(mode)

def fixture(root, scenario):
    stack = root / 'stack'
    bin_dir = stack / 'bin'
    adapters = root / 'adapters'
    control = root / 'control'
    control.mkdir()
    write(control / 'effects', '')
    write(control / 'ready', '1' if scenario.startswith('healthy') else '0')
    for name in ['start', 'stop', 'health', 'lifecycle-lock']:
        filename = f'pixel-ticket-{name}.sh'
        write(bin_dir / filename, (SOURCE / filename).read_bytes(), 0o755)
    shutil.copy2(NATIVE, bin_dir / 'pixel-runtime-cleanup')
    conf = stack / 'conf/apps/ticket-screen.env'
    runtime = stack / 'apps/ticket-screen/env/ticket-screen.env'
    config = 'TICKET_SCREEN_PORT=9388\nTICKET_SCREEN_START_TIMEOUT_SECONDS=1\nTICKET_SCREEN_STOP_SERVICE_WAIT_ATTEMPTS=2\n'
    write(conf, config)
    write(runtime, config, 0o600)
    write(adapters / 'sleep', '#!/bin/sh\nexit 0\n', 0o755)
    write(adapters / 'chcon', '#!/bin/sh\nexit 0\n', 0o755)
    write(adapters / 'am', '''#!/bin/sh
printf 'am %s\n' "$*" >> "$CONTROL/effects"
case "$*" in *ticket_start_server*) printf 1 > "$CONTROL/ready";; esac
[ "$SCENARIO" != signal ] || { printf ready > "$CONTROL/blocked"; exec /bin/sleep 30; }
''', 0o755)
    for tool in ['ss', 'dumpsys']:
        write(adapters / tool, '#!/bin/sh\nexit 0\n', 0o755)
    write(control / 'health-adapter', '''#!/bin/sh
printf 'health %s\n' "$*" >> "$CONTROL/effects"
[ "$(cat "$CONTROL/ready")" = 1 ]
''', 0o755)
    env = dict(os.environ, PIXEL_STACK_ROOT=str(stack), CONTROL=str(control), SCENARIO=scenario,
               PATH=str(adapters) + ':' + os.environ['PATH'], PIXEL_TICKET_HEALTH_BIN=str(control / 'health-adapter'))
    return stack, control, env

def start_stop(root):
    stack, control, env = fixture(root, 'healthy')
    start = ['sh', str(stack / 'bin/pixel-ticket-start.sh')]
    subprocess.run(start, env=env, check=True, capture_output=True, timeout=10)
    assert 'ticket_start_server' not in (control / 'effects').read_text()
    write(control / 'ready', '0')
    for _ in range(2):
        subprocess.run(start, env=env, check=True, capture_output=True, timeout=10)
    assert (control / 'effects').read_text().count('ticket_start_server') == 1
    subprocess.run(['sh', str(stack / 'bin/pixel-ticket-stop.sh')], env=env, check=True, capture_output=True, timeout=10)
    effects = (control / 'effects').read_text()
    assert 'ticket_stop_server' in effects and 'force-stop' not in effects
    assert not (stack / 'apps/ticket-screen/run/ticket-screen-start-stop.lock').exists()


def timeout_adapter(control):
    adapter = control / 'bounded-owner-read'
    write(adapter, '#!' + sys.executable + '''
import os, signal, subprocess, sys
p = subprocess.Popen(sys.argv[2:], start_new_session=True)
try: sys.exit(p.wait(timeout=float(sys.argv[1])))
except subprocess.TimeoutExpired:
    os.killpg(p.pid, signal.SIGKILL); p.wait(); sys.exit(124)
''', 0o755)
    return adapter

def lock_case(root, case):
    stack, control, env = fixture(root, 'healthy')
    env.update(TICKET_SCREEN_START_LOCK_WAIT_SECONDS='1', TICKET_LOCK_PROC_ROOT=str(control / 'proc'),
               TICKET_LOCK_TIMEOUT_BIN=str(timeout_adapter(control)))
    lock = stack / 'apps/ticket-screen/run/ticket-screen-start-stop.lock'
    lock.mkdir(parents=True)
    pid = 99999999 if case == 'dead' else os.getpid()
    write(lock / 'owner.pid', str(pid) + '\n')
    cmdline = control / f'proc/{pid}/cmdline'
    if case == 'blocked':
        cmdline.parent.mkdir(parents=True)
        os.mkfifo(cmdline)
    elif case != 'missing':
        command = b'/data/local/pixel-stack/bin/pixel-runtime-cleanup\0pixel-ticket-start.sh\0'
        write(cmdline, command if case == 'live' else b'unrelated\0')
    if case == 'contested':
        write(lock / 'unrelated', 'must preserve')
    result = subprocess.run(['sh', str(stack / 'bin/pixel-ticket-start.sh'), '--force'],
                            env=env, capture_output=True, timeout=9)
    rejected = case in {'live', 'missing', 'blocked', 'contested'}
    assert result.returncode == int(rejected), (case, result)
    if rejected:
        if case == 'contested':
            assert not (lock / 'owner.pid').exists() and (lock / 'unrelated').read_text() == 'must preserve'
        else:
            assert (lock / 'owner.pid').read_text() == str(pid) + '\n'
        assert 'am ' not in (control / 'effects').read_text()
    else:
        assert not lock.exists()


def signal_case(root, sig):
    stack, control, env = fixture(root, 'signal')
    command = ['sh', str(stack / 'bin/pixel-ticket-start.sh'), '--force']
    proc = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    try:
        deadline = time.monotonic() + 5
        while not (control / 'blocked').exists():
            assert proc.poll() is None and time.monotonic() < deadline
            time.sleep(0.01)
        lock = stack / 'apps/ticket-screen/run/ticket-screen-start-stop.lock'
        assert (lock / 'owner.pid').read_text().strip() == str(proc.pid)
        os.killpg(proc.pid, sig)
        proc.communicate(timeout=5)
        if sig != signal.SIGKILL:
            assert proc.returncode == 143, (sig, proc.returncode)
            assert not lock.exists(), (sig, lock)
        else:
            assert lock.exists()
            env['SCENARIO'] = 'healthy'
            result = subprocess.run(command, env=env, capture_output=True, timeout=5)
            assert result.returncode == 0 and not lock.exists(), result
    finally:
        if proc.poll() is None: os.killpg(proc.pid, signal.SIGKILL); proc.wait()

def wire_case(root, status, transport):
    stack, control, env = fixture(root, 'health')
    listener = socket.socket()
    listener.bind(('127.0.0.1', 0)); listener.listen()
    listener.settimeout(5)
    port = listener.getsockname()[1]
    write(stack / 'conf/apps/ticket-screen.env', f'TICKET_SCREEN_PORT={port}\n')
    write(stack / 'apps/ticket-screen/env/ticket-screen.env', '')
    isolated = root / 'wire-bin'; isolated.mkdir()
    for tool in ['sh', 'env', 'sed', 'tr', transport]:
        found = shutil.which(tool)
        assert found, f'actual {transport} adapter unavailable'
        (isolated / tool).symlink_to(found)
    env['PATH'] = str(isolated)
    request = []
    def serve():
        client, _ = listener.accept()
        with client:
            request.append(client.recv(4096))
            client.sendall(f'HTTP/1.1 {status} fixture\r\nContent-Length: 0\r\nConnection: close\r\n\r\n'.encode())
    worker = threading.Thread(target=serve)
    worker.start()
    try:
        result = subprocess.run(['sh', str(stack / 'bin/pixel-ticket-health.sh')], env=env, capture_output=True, timeout=5)
        worker.join(6)
        assert not worker.is_alive() and result.returncode == int(status != 200), (transport, status, result)
        assert request and request[0].startswith(b'GET /api/v1/health HTTP/1.1\r\n')
    finally: listener.close(); worker.join(6)

def main():
    args = set(sys.argv[1:])
    with tempfile.TemporaryDirectory(prefix='pixel-lifecycle-proof-') as temporary:
        root = Path(temporary)
        def scenario(name):
            directory = root / name
            directory.mkdir()
            return directory
        if '--locks-only' not in args:
            start_stop(scenario('policy'))
            for transport in ['curl', 'nc']:
                for status in [200, 503]:
                    wire_case(scenario(f'{transport}-{status}'), status, transport)
        if '--policy-only' not in args:
            for case in ['dead', 'live', 'missing', 'blocked', 'unrelated', 'contested']:
                lock_case(scenario(case), case)
            for sig in [signal.SIGHUP, signal.SIGINT, signal.SIGTERM, signal.SIGKILL]:
                signal_case(scenario(str(sig)), sig)
    print('PASS Ticket lifecycle admission, locks, signal recovery and loopback HTTP')

if __name__ == '__main__': main()
