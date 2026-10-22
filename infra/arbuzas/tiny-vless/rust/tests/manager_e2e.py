#!/usr/bin/env python3
"""Actual old/native manager CLIs in a disposable Linux root and network only.

The platform command executables model Docker/systemd receipts. SQLite, backups,
files, modes, locks, curl and HTTP are real. Run only in the marked disposable
container; never add root-path overrides to the production manager for tests.
"""
import base64
import ctypes
import fcntl
import hashlib
import http.server
import json
import os
from pathlib import Path
import shutil
import signal
import sqlite3
import struct
import subprocess
import sys
import threading
import time

STATE = Path('/fixture-state.json')
EVENTS = Path('/fixture-events.jsonl')
OLD_IMAGE = 'ghcr.io/mhsanaei/3x-ui@sha256:e0f90c10902e0e74f947d5a9efe017b273804477430233bbfc4918542ffe366c'
IMAGE = 'example.invalid/tiny-vless-3.8.5-go1.27.3-xray26.10.21:${ARBUZAS_RELEASE_ID}'
DB = Path('/opt/tiny-vless/db/x-ui.db')
PENDING = Path('/srv/example.invalid/tiny-vless/pending-rollback.json')
POLICY = Path('/usr/local/libexec/tiny-vless-host-policy')
ENV = Path('/etc/example.invalid/env/tiny-vless.env')
SECRET = Path('/etc/example.invalid/secrets/tiny-vless')
CAP = 'a' * 64
IDENTITY = 'fixture012345678'
UNIT_NAMES = ('tiny-vless-abuse-blocks.service', 'tiny-vless-rate-limit.service', 'tiny-vless-rate-limit.timer')
FILES = (
 ('docker-compose.yml', '/opt/tiny-vless/docker-compose.yml', 0o644),
 ('clearnet-sub/nginx.conf.template', '/opt/tiny-vless/clearnet-sub/nginx.conf.template', 0o644),
 ('clearnet-sub/nginx.service-limits.conf', '/etc/systemd/system/nginx.service.d/tiny-vless-clearnet-sub-limits.conf', 0o644),
 ('host/tiny-vless-abuse-blocks', '/usr/local/sbin/tiny-vless-abuse-blocks', 0o755),
 ('host/tiny-vless-rate-limit', '/usr/local/sbin/tiny-vless-rate-limit', 0o755),
 ('host/tiny-vless-abuse-blocks.service', '/etc/systemd/system/tiny-vless-abuse-blocks.service', 0o644),
 ('host/tiny-vless-rate-limit.service', '/etc/systemd/system/tiny-vless-rate-limit.service', 0o644),
 ('host/tiny-vless-rate-limit.timer', '/etc/systemd/system/tiny-vless-rate-limit.timer', 0o644),
)
ENV_VALUES = {name: 'fixture-private-' + name.lower() for name in ('XUI_INIT_WEB_BASE_PATH','XUI_WEB_BASE_PATH','XUI_USERNAME','XUI_PASSWORD','XUI_API_TOKEN')}
ENV_VALUES.update(LOCAL_PANEL_PORT='12053', PUBLIC_VLESS_PORT='8443', PUBLIC_VLESS_ADDRESS='127.0.0.1')


def load():
    return json.loads(STATE.read_text())


def save(state):
    temporary = STATE.with_suffix('.tmp')
    temporary.write_text(json.dumps(state))
    temporary.replace(STATE)


def event(args):
    with EVENTS.open('a') as handle:
        handle.write(json.dumps({'argv': args, 'database': hashlib.sha256(DB.read_bytes()).hexdigest() if DB.exists() else None}) + '\n')


def inspect(state):
    bindings = {key: [{'HostIp': address, 'HostPort': port}] for key, address, port in (
        ('2053/tcp','127.0.0.1','12053'),('2096/tcp','127.0.0.1','12096'),('8443/tcp','0.0.0.0','8443'),
        ('8446/tcp','0.0.0.0','8446'),('18448/tcp','127.0.0.1','18448'),('8447/udp','0.0.0.0','8447'),('51820/udp','0.0.0.0','51820'))}
    result = {'State': {'Running': state['running'], 'Pid': 1}, 'Image': state['image_id'],
        'Config': {'Image': state['image_reference'], 'Labels': {'com.docker.compose.project':'tiny-vless','com.docker.compose.service':'3xui'}, 'Env':[f'{k}={v}' for k,v in ENV_VALUES.items()]},
        'HostConfig': {'NanoCpus':1500000000,'Memory':1073741824,'MemorySwap':1073741824,'PidsLimit':256,'CpusetCpus':'0-1','CapAdd':['NET_ADMIN','NET_RAW'],'SecurityOpt':['no-new-privileges:true'],'PortBindings':bindings},
        'NetworkSettings': {'Networks': {'fixture': {'IPAddress':'192.0.2.1'}}},
        'Mounts': [{'Destination':'/etc/x-ui','Source':'/opt/tiny-vless/db','RW':True},{'Destination':'/root/cert','Source':str(SECRET / 'cert'),'RW':True}]}
    if state.get('container_bad_cpu'): result['HostConfig']['NanoCpus'] = 2000000000
    if state.get('container_bad_binding'): result['HostConfig']['PortBindings']['8443/tcp'][0]['HostIp'] = '127.0.0.1'
    return result


def platform(program, args):
    state = load()
    event([program, *args])
    if state.get('fail_command') == [program, *args]: return 1
    if program == 'docker':
        if args[0] == 'inspect': print(json.dumps([inspect(state)])); return 0
        if args[:2] == ['image', 'inspect']: return 0
        if args[0] == 'exec':
            if args[-1] == 'version': print('Xray 26.7.11 fixture'); return 0
            print('42'); return 0
        if args[0] == 'stop': state['running'] = False; save(state); return 0
        if args[0] == 'compose':
            overrides = [args[i+1] for i, v in enumerate(args) if v == '-f']
            if 'config' in args:
                return 1 if state.get('compose_failure') and overrides[0] == '/opt/tiny-vless/docker-compose.yml' else 0
            assert 'up' in args
            state['running'] = True
            if len(overrides) > 1:
                state['image_id'] = 'sha256:' + '1' * 64
                # The exact prior reference is carried by the actual rollback file.
                state['image_reference'] = json.loads(Path(overrides[-1]).read_text().split('image: ', 1)[1].strip())
            else:
                state['image_id'] = 'sha256:' + '2' * 64
                state['image_reference'] = Path(overrides[0]).read_text().split('image: ', 1)[1].splitlines()[0].strip()
                with sqlite3.connect(DB) as connection:
                    if state.get('profile_change'): connection.execute("UPDATE clients SET identity='changed-private-identity' WHERE id=1")
                    if state.get('counter_change'): connection.execute('UPDATE clients SET up=up+50')
                    if state.get('schema_growth'): connection.execute('ALTER TABLE clients ADD COLUMN limit_hwid INTEGER DEFAULT 0')
            save(state); return 0
    if program == 'systemctl':
        if args[0] in ('is-enabled', 'is-active'):
            if args[-1] == 'nginx.service': return 0
            return 0 if state['units'].get(args[-1], {}).get('enabled' if args[0]=='is-enabled' else 'active', False) else 1
        if args[0] in ('enable','disable','restart','stop'):
            unit = state['units'].setdefault(args[-1], {'enabled':False, 'active':False})
            unit['enabled' if args[0] in ('enable','disable') else 'active'] = args[0] in ('enable','restart')
            save(state); return 0
        if args[0] == 'show': print('CPUQuotaPerSecUSec=100ms\nMemoryHigh=33554432\nMemoryMax=67108864\nTasksMax=32'); return 0
        if args[0] == 'list-timers': print('- - fixture' if state.get('timer_unscheduled') else 'Wed 2026-09-30 06:00:00 UTC 1min ago fixture tiny-vless-rate-limit.timer'); return 0
        return 0
    if program == 'nginx': return 0
    if program == 'ss':
        if '-lnt' in args: print('\n'.join('LISTEN 0 32 ' + p + ' *:*' for p in ('127.0.0.1:12053','127.0.0.1:12096','0.0.0.0:8443','0.0.0.0:8446','127.0.0.1:18448','127.0.0.1:18081')))
        else: print('UNCONN 0 0 0.0.0.0:8447 0.0.0.0:*\nUNCONN 0 0 0.0.0.0:51820 0.0.0.0:*' + ('\nUNCONN 0 0 0.0.0.0:8444 0.0.0.0:*' if state.get('retired_udp') else ''))
        return 0
    if program == 'iptables':
        if '-C' in args: return 1 if state.get('firewall_missing') else 0
        print('-A DOCKER-USER -j TINYVLESS-FILTER' if args[-1]=='DOCKER-USER' else '-A TINYVLESS-FILTER -j RETURN'); return 0
    if program == 'tc':
        if '-j' in args:
            value = [{'protocol':'all','pref':1,'kind':'matchall','chain':0},{'protocol':'all','pref':1,'kind':'matchall','chain':0,'options':{'actions':[{'order':1,'kind':'mirred','mirred_action':'redirect','direction':'egress','to_dev':'ifb-tinyvless','control_action':{'type':'stolen'}}]}}]
            if state.get('rate_redirect_bad'): value[1]['options']['actions'][0]['to_dev'] = 'other'
            print(json.dumps(value))
        else: print('qdisc tbf 8001: root refcnt 2 rate 100Mbit burst 2Mb lat 50ms\nqdisc ingress ffff: parent ffff:fff1')
        return 0
    if program == 'ip': return 0
    if program == 'tailscale':
        print(json.dumps({'Web':{'fixture:10000':{'Proxy':'http://127.0.0.1:12053'},'fixture:443':{'Proxy':'http://127.0.0.1:12096'}},'AllowFunnel':{'fixture:443':True},'Other':[':19999',':24680',':29096']})); return 0
    raise AssertionError('unhandled platform command')


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *_): pass
    def do_GET(self): self.respond()
    def do_POST(self): self.respond()
    def respond(self):
        state = load()
        time.sleep(state.get('http_delay', 0))
        upstream = self.server.server_port == 12096
        if upstream:
            state['subscription_requests'] = state.get('subscription_requests',0)+1
            unavailable = state.get('subscription_start_failures',0)
            if unavailable: state['subscription_start_failures'] = unavailable-1
            save(state)
            if unavailable or state.get('subscription_unavailable'):
                self.close_connection = True
                return
        canonical = f'/{CAP}/raw/{IDENTITY}'
        allowed = self.command == 'GET' and self.path in ('/sub/'+IDENTITY, '/'+CAP+'.dat', canonical)
        if state.get('query_allowed') and '?' in self.path: allowed = True
        status = state.get('subscription_status',200) if upstream and allowed else 200 if allowed else 404
        body = b'fixture-subscription\x00binary\xff' if allowed else b''
        if state.get('public_body_changed') and not upstream and allowed: body += b'changed'
        self.send_response(status)
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Referrer-Policy', 'no-referrer')
        self.send_header('X-Robots-Tag', 'noindex')
        if state.get('cookie_header'): self.send_header('Set-Cookie', 'fixture=1')
        if state.get('latin1_header'): self.send_header('X-Fixture-Latin-1', 'caf\u00e9')
        self.end_headers()
        try: self.wfile.write(body)
        except (BrokenPipeError,ConnectionResetError): pass


def write(path, content, mode=0o600):
    path = Path(path); path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(content if isinstance(content, bytes) else content.encode())
    path.chmod(mode)


def database():
    DB.parent.mkdir(parents=True, exist_ok=True)
    with sqlite3.connect(DB) as c:
        c.executescript('''CREATE TABLE inbounds(id INTEGER PRIMARY KEY, protocol TEXT, port INTEGER, remark TEXT, enable INTEGER, stream_settings TEXT);
        CREATE TABLE clients(id INTEGER PRIMARY KEY, enable INTEGER, sub_id TEXT, identity TEXT, up INTEGER, down INTEGER, last_online INTEGER);
        CREATE TABLE client_inbounds(client_id INTEGER, inbound_id INTEGER);
        CREATE TABLE settings(key TEXT, value TEXT);''')
        for i, (protocol, port) in enumerate((('hysteria',8447),('vless',8443),('vless',8446),('vless',18448),('wireguard',51820)), 1):
            stream = {'realitySettings': {'privateKey':'fixture-private-key','minClientVer': '' if i==2 else '1.8.1'}} if protocol=='vless' else {}
            c.execute('INSERT INTO inbounds VALUES(?,?,?,?,?,?)', (i,protocol,port,f'profile-{i}',1,json.dumps(stream)))
            c.execute('INSERT INTO clients VALUES(?,?,?,?,?,?,?)', (i,1,IDENTITY,'fixture-identity-'+str(i),0,0,0))
            c.execute('INSERT INTO client_inbounds VALUES(?,?)', (i,i))
        c.execute('INSERT INTO settings VALUES(?,?)', ('subPath','sub'))
    DB.chmod(0o600)


def rendered(source, raw):
    return raw.replace(IMAGE.encode(), IMAGE.replace('${ARBUZAS_RELEASE_ID}', source.parents[2].name).encode())


def reset(source, canonical=True):
    for path in ('/opt/tiny-vless','/srv/example.invalid/tiny-vless','/etc/example.invalid','/etc/tiny-vless-clearnet-sub','/etc/nginx','/etc/systemd/system','/usr/local/libexec'):
        shutil.rmtree(path, ignore_errors=True)
    for _, destination, _ in FILES:
        Path(destination).unlink(missing_ok=True)
    EVENTS.write_text('')
    save({'running':True, 'image_id':'sha256:'+'1'*64,'image_reference':rendered(source,(source/'docker-compose.yml').read_bytes()).decode().split('image: ', 1)[1].splitlines()[0].strip(),'units':{u:{'enabled':False,'active':False} for u in UNIT_NAMES}})
    database()
    environment = ''.join(f'{k}={v}\n' for k,v in ENV_VALUES.items())
    if canonical:
        write(ENV, environment)
        write(SECRET/'capability.secret', CAP+'\n')
        write(SECRET/'legacy-subscription-id.secret', IDENTITY+'\n')
        write(SECRET/'cert/fixture.pem', 'fixture-certificate')
        for legacy,target in (('/opt/tiny-vless/.env',ENV),('/opt/tiny-vless/cert',SECRET/'cert'),('/etc/tiny-vless-clearnet-sub/capability.secret',SECRET/'capability.secret'),('/etc/tiny-vless-clearnet-sub/legacy-subscription-id.secret',SECRET/'legacy-subscription-id.secret')):
            p=Path(legacy);p.parent.mkdir(parents=True,exist_ok=True);p.symlink_to(target)
    else:
        write('/opt/tiny-vless/.env',environment)
        write('/opt/tiny-vless/cert/fixture.pem','fixture-certificate')
        write('/etc/tiny-vless-clearnet-sub/capability.secret',CAP+'\n')
        write('/etc/tiny-vless-clearnet-sub/legacy-subscription-id.secret',IDENTITY+'\n')
    for origin,destination,mode in FILES: write(destination,rendered(source,(source/origin).read_bytes()) if origin == 'docker-compose.yml' else (source/origin).read_bytes(),mode)
    write('/etc/nginx/sites-available/tiny-vless-clearnet-sub.conf',f'listen 127.0.0.1:18081 default_server;\n# {CAP} {IDENTITY}\n')
    p=Path('/etc/nginx/sites-enabled/tiny-vless-clearnet-sub.conf');p.parent.mkdir(parents=True);p.symlink_to('/etc/nginx/sites-available/tiny-vless-clearnet-sub.conf')
    SECRET.chmod(0o700) if SECRET.exists() else None
    (SECRET/'cert').chmod(0o700) if (SECRET/'cert').exists() else None


def invoke(command,source,action='validate',*args):
    result=subprocess.run([*command,action,'--source-dir',str(source),*args],capture_output=True,timeout=30,text=True)
    combined=result.stdout+result.stderr
    for secret in (CAP,IDENTITY,'fixture-private-key', *ENV_VALUES.values()):
        if secret not in ('12053','8443','127.0.0.1'): assert secret not in combined, 'private value in output'
    assert not list(Path('/tmp').glob('tiny-vless-command-*'))
    assert not list(Path('/tmp').glob('tiny-vless-body-*'))
    assert not list(Path('/tmp').glob('tiny-vless-headers-*'))
    return result.returncode,result.stdout,result.stderr


def rows():
    with sqlite3.connect(DB) as c:
        return {table:c.execute(f'SELECT * FROM {table} ORDER BY 1').fetchall() for table in ('inbounds','clients','client_inbounds')}


def check_case(name,command,source,mutate=None,action='validate',arguments=('--level','fast'),error=None,verify=None,canonical=True):
    reset(source,canonical)
    if mutate: mutate()
    result=invoke(command,source,action,*arguments)
    assert result[0]==(1 if error else 0), (name,result)
    if error: assert result[2]==f'tiny_vless_{action}=false error={error}\n', (name,result)
    if verify: verify(result)
    return result


def comparable(result, source):
    if result[0] != 0:
        return result
    expected = hashlib.sha256(rendered(source, (source/'docker-compose.yml').read_bytes())).hexdigest()
    line = 'managed_1_sha256=' + expected
    assert line in result[1].splitlines(), ('managed Compose image differs from its release', result)
    return result[0], result[1].replace(line, 'managed_1_sha256=verified-release-compose'), result[2]


def set_state(**changes):
    value=load();value.update(changes);save(value)


def ready_state(**changes):
    changes.setdefault('units',{u:{'enabled':True,'active':True} for u in UNIT_NAMES})
    set_state(**changes)


def sql_change(statement):
    with sqlite3.connect(DB) as c: c.execute(statement)


def pending_encoding_case(command,source):
    check_case('pending producer',command,source,lambda:set_state(compose_failure=True),action='deploy',arguments=('--defer-rollback',),error='command_failed')
    payload=json.loads(PENDING.read_text())
    value=payload['files']['/opt/tiny-vless/docker-compose.yml']
    value.update(kind='symlink',payload='/fixture-safe-target',mode=None)
    value.pop('payload_encoding')
    write(PENDING,json.dumps(payload))
    before=DB.read_bytes();EVENTS.write_text('')
    result=invoke(command,source,'rollback')
    assert result==(1,'','tiny_vless_rollback=false error=pending_rollback_invalid\n'),result
    assert EVENTS.read_text()=='' and DB.read_bytes()==before and PENDING.is_file()


def traced_stage(command, source, tick):
    """Pause every thread of the owned process at actual publication syscalls."""
    libc=ctypes.CDLL(None,use_errno=True)
    libc.ptrace.restype=ctypes.c_long
    libc.ptrace.argtypes=[ctypes.c_uint,ctypes.c_int,ctypes.c_void_p,ctypes.c_void_p]
    def trace(request,pid,address=0,data=0):
        ctypes.set_errno(0)
        value=libc.ptrace(request,pid,ctypes.c_void_p(address),ctypes.c_void_p(data))
        # Exit-group can remove another stopped thread before its resume.
        if value==-1 and request==24 and ctypes.get_errno()==3:return value
        assert value!=-1 or ctypes.get_errno()==0,('ptrace',request,ctypes.get_errno())
        return value
    def path_at(pid,address):
        result=b''
        while len(result)<4096:
            word=trace(2,pid,address+len(result)).to_bytes(8,'little',signed=True)
            result+=word
            if b'\0' in word:return Path(os.fsdecode(result.split(b'\0')[0]))
        raise AssertionError('fixture path too long')
    out_read,out_write=os.pipe();err_read,err_write=os.pipe()
    pid=os.fork()
    if pid==0:
        os.close(out_read);os.close(err_read)
        os.dup2(out_write,1);os.dup2(err_write,2)
        os.close(out_write);os.close(err_write)
        trace(0,0);os.kill(os.getpid(),signal.SIGSTOP)
        os.execvp(command[0],[*command,'deploy','--source-dir',str(source),'--defer-rollback'])
    os.close(out_write);os.close(err_write)
    _,status=os.waitpid(pid,0);assert os.WIFSTOPPED(status)
    trace(0x4200,pid,0,1|8)  # syscall-stop flag and only this process's cloned threads
    threads={pid};unassociated=set();entered={};final_status=None;pending=None;count=0;writable_publications=0
    trace(24,pid)
    try:
        while threads:
            tid,status=os.waitpid(-1,0x40000000)
            if tid not in threads:
                # A cloned thread's initial stop can precede its parent's event.
                assert status==(signal.SIGSTOP<<8)|0x7f,('unexpected trace child',tid,status)
                identity=Path(f'/proc/{tid}/status').read_text()
                assert f'Tgid:\t{pid}\n' in identity and f'TracerPid:\t{os.getpid()}\n' in identity,('unexpected trace child',tid)
                threads.add(tid);unassociated.add(tid)
                continue
            assert tid in threads,('unexpected trace child',tid)
            if os.WIFEXITED(status) or os.WIFSIGNALED(status):
                threads.remove(tid);entered.pop(tid,None)
                if tid==pid:final_status=status
                continue
            event=status>>16
            if event==3:
                child=ctypes.c_ulonglong();trace(0x4201,tid,0,ctypes.addressof(child))
                assert f'Tgid:\t{pid}\n' in Path(f'/proc/{child.value}/status').read_text()
                assert child.value not in threads or child.value in unassociated,('duplicate trace child',child.value)
                threads.add(child.value)
                if child.value in unassociated:
                    unassociated.remove(child.value);trace(24,child.value)
            elif os.WSTOPSIG(status)==signal.SIGTRAP|0x80:
                information=ctypes.create_string_buffer(88)
                trace(0x420e,tid,ctypes.sizeof(information),ctypes.addressof(information))
                raw=information.raw;operation=raw[0];arch=struct.unpack_from('=I',raw,4)[0]
                assert arch in (0xc000003e,0xc00000b7),('unsupported syscall architecture',arch)
                arm=arch==0xc00000b7
                if operation==1:
                    number=struct.unpack_from('=Q',raw,24)[0];arguments=struct.unpack_from('=6Q',raw,32)
                    closing=number==(57 if arm else 3) and pending is not None and arguments[0]==pending[1]
                    addresses={38:arguments[3],276:arguments[3],35:arguments[1]} if arm else {82:arguments[1],264:arguments[3],316:arguments[3],87:arguments[0],263:arguments[1]}
                    address=addresses.get(number);published=path_at(tid,address) if address else None
                    if published not in {Path(dest) for _,dest,_ in FILES}|{POLICY}:published=None
                    if number in ((35,) if arm else (87,263)) and published!=POLICY:published=None
                    entered[tid]=(published,closing)
                elif operation==2:
                    published,closing=entered.pop(tid,(None,False));result=struct.unpack_from('=q',raw,24)[0]
                    if published is not None and result==0:
                        writer=None
                        for descriptor in Path(f'/proc/{pid}/fd').iterdir():
                            try:
                                target=Path(os.readlink(descriptor))
                                flags=next(line for line in Path(f'/proc/{pid}/fdinfo/{descriptor.name}').read_text().splitlines() if line.startswith('flags:'))
                            except (OSError,StopIteration):continue
                            if target==published and int(flags.split()[1],8)&3:writer=int(descriptor.name);break
                        if writer is None:tick(published);count+=1
                        else:pending=(published,writer);writable_publications+=1
                    elif closing and result==0:tick(pending[0]);count+=1;pending=None
                else:raise AssertionError(('unexpected syscall stop',operation))
            trace(24,tid)
    finally:
        if final_status is None:
            os.kill(pid,signal.SIGKILL)
            while threads:
                tid,status=os.waitpid(-1,0x40000000)
                if os.WIFEXITED(status) or os.WIFSIGNALED(status):threads.discard(tid)
    assert not unassociated,('unassociated trace children',sorted(unassociated))
    assert final_status is not None
    with os.fdopen(out_read,'rb') as out,os.fdopen(err_read,'rb') as err:
        return os.waitstatus_to_exitcode(final_status),out.read(),err.read(),count,writable_publications


def stage_timer_case(command,source,old_source,policy,failure=False):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    import test_rate_limit as limiter
    reset(old_source);ready_state()
    observed=[];removed=False
    future=source/'host/tiny-vless-abuse-blocks.service';saved=future.read_bytes()
    def tick(destination):
        nonlocal removed
        assert load()['units']['tiny-vless-rate-limit.timer']['active']
        code,mutations=limiter.run_case(limiter.base_state(),argv=['/usr/local/sbin/tiny-vless-rate-limit'])
        observed.append((destination.name,code,mutations))
        if failure and destination==Path('/usr/local/sbin/tiny-vless-rate-limit') and not removed:
            future.unlink();removed=True
    try:
        result=traced_stage(command,source,tick)
    finally:write(future,saved,0o644)
    assert observed and all(code==0 and not mutations for _,code,mutations in observed),observed
    assert result[4]==0,('executable_published_with_open_writer',result[4])
    if failure:
        assert removed and result[0]==1 and not POLICY.exists() and not PENDING.exists(),result
        for origin,destination,_ in FILES:
            assert Path(destination).read_bytes()==(old_source/origin).read_bytes()
        assert observed[-1][0]==POLICY.name
    else:
        assert result[0]==0 and POLICY.read_bytes()==policy.read_bytes(),result
        assert observed[0][0]==POLICY.name
        assert invoke(command,source,'commit')[0]==0 and not PENDING.exists()
    return len(observed)


def adoption_boundary_case(command, source, old_source, policy):
    for action in ('rate-limit','abuse-blocks'):
        write(source/'host'/('tiny-vless-'+action),f'#!/bin/sh\nexec /usr/local/libexec/tiny-vless-host-policy {action} "$@"\n',0o755)
    write(source.parents[2]/'generated/native/tiny-vless-host-policy',policy.read_bytes(),0o755)
    reset(old_source)
    state=load();state['units']['nginx.service']={'enabled':True,'active':True};save(state)
    write(POLICY,policy.read_bytes()+b'previous-policy',0o755)
    paths=[Path(dest) for _,dest,_ in FILES]+[POLICY]
    def snapshot():
        return {str(path):(path.read_bytes(),path.stat().st_mode,path.stat().st_uid,path.stat().st_gid) if path.exists() else None for path in paths}
    previous=snapshot(); previous_rows=rows(); previous_state=load()
    adoption_identity={str(p):(p.stat().st_ino,p.stat().st_mtime_ns) for p in paths}
    backups_before=list(Path('/srv/example.invalid/tiny-vless').rglob('*'))
    result=invoke(command,source,'adopt')
    assert result[0]==0 and snapshot()==previous and EVENTS.read_text()=='' and load()==previous_state, ('canonical adoption changed prior configuration',result)
    assert adoption_identity=={str(p):(p.stat().st_ino,p.stat().st_mtime_ns) for p in paths} and backups_before==list(Path('/srv/example.invalid/tiny-vless').rglob('*'))
    set_state(compose_failure=True)
    result=invoke(command,source,'deploy','--defer-rollback')
    assert result==(1,'','tiny_vless_deploy=false error=command_failed\n'),result
    assert len(json.loads(PENDING.read_text())['files'])==9
    assert invoke(command,source,'abort')[0]==0
    assert snapshot()==previous and rows()==previous_rows and load()['image_reference']==previous_state['image_reference'] and load()['units']==previous_state['units']
    def private_snapshot():
        root=Path('/etc/example.invalid')
        return {str(p):(p.lstat().st_mode,p.lstat().st_uid,p.lstat().st_gid,p.read_bytes() if p.is_file() else None)
            for p in [root,*root.rglob('*')] if p.exists()}
    for partial in (False,True):
        reset(source,canonical=False)
        if partial:
            write(ENV,''.join(f'{k}={v}\n' for k,v in ENV_VALUES.items()),0o600)
        previous=snapshot(); previous_rows=rows(); state=load(); private_before=private_snapshot()
        result=invoke(command,source,'adopt')
        assert result==(1,'','tiny_vless_adopt=false error=canonical_migration_required_use_retained_release_adopt\n'),result
        assert snapshot()==previous and rows()==previous_rows and load()==state and EVENTS.read_text()=='' and private_snapshot()==private_before
    for change in [lambda:os.chown(ENV,1001,0),lambda:os.chown(ENV,0,1001),
            lambda:os.chown(SECRET/'cert/fixture.pem',1001,0),lambda:SECRET.chmod(0o750)]:
        reset(source);change();private_before=private_snapshot();state=load()
        result=invoke(command,source,'adopt')
        assert result==(1,'','tiny_vless_adopt=false error=canonical_migration_required_use_retained_release_adopt\n'),result
        assert private_snapshot()==private_before and load()==state and EVENTS.read_text()==''
    return 7


def readiness_case(command, source):
    check_case('delayed subscription start',command,source,lambda:set_state(subscription_start_failures=2),action='deploy',arguments=())
    assert load()['subscription_requests']>=4
    assert invoke(command,source,'commit')[0]==0
    for changes,error,requests in [
        ({'subscription_unavailable':True},'subscription_http_unavailable',None),
        ({'subscription_status':503},'subscription_upstream_invalid',1),
        ({'cookie_header':True},'subscription_headers_invalid',None),
    ]:
        check_case('subscription readiness denial',command,source,lambda:set_state(**changes),action='deploy',arguments=('--defer-rollback',),error=error)
        assert PENDING.is_file()
        if requests is not None: assert load()['subscription_requests']==requests
        assert invoke(command,source,'abort')[0]==0 and not PENDING.exists() and load()['image_id']=='sha256:'+'1'*64
    return 4


def main():
    assert Path('/tiny-vless-manager-fixture-only').is_file(), 'requires disposable fixture marker'
    native, policy, baseline, original = map(Path,sys.argv[1:5])
    only_pending=sys.argv[5:]==['--case','pending-encoding']
    only_stage=sys.argv[5:]==['--case','stage-timer']
    only_adoption=sys.argv[5:]==['--case','adoption-boundary']
    only_readiness=sys.argv[5:]==['--case','readiness']
    assert not sys.argv[5:] or only_pending or only_stage or only_adoption or only_readiness, 'unknown fixture selection'
    bin_dir=Path('/fixture-bin');bin_dir.mkdir(exist_ok=True)
    for program in ('docker','systemctl','ss','nginx','iptables','tc','ip','tailscale'):
        p=bin_dir/program;p.unlink(missing_ok=True);p.symlink_to(Path(__file__).resolve())
    os.environ['PATH']=str(bin_dir)+':'+os.environ['PATH']
    sources=[]
    for name in ('old','native'):
        source=Path('/releases')/name/'infra/example.invalid/tiny-vless'
        source.mkdir(parents=True,exist_ok=True)
        for origin,_,_ in FILES: write(source/origin,(original/origin).read_bytes(),0o755 if origin.startswith('host/tiny-vless-') and not origin.endswith(('.service','.timer')) else 0o644)
        write(source/'env.example',(original/'env.example').read_bytes(),0o644)
        compose = source/'docker-compose.yml'
        compose.write_text(compose.read_text().replace(IMAGE, OLD_IMAGE) if name == 'old' else compose.read_text().replace(OLD_IMAGE, IMAGE))
        sources.append(source)
    old_compose = (sources[0]/'docker-compose.yml').read_bytes()
    new_compose = rendered(sources[1], (sources[1]/'docker-compose.yml').read_bytes())
    old_line = ('image: ' + OLD_IMAGE).encode()
    new_line = b'image: example.invalid/tiny-vless-3.8.5-go1.27.3-xray26.10.21:native'
    assert old_compose.count(old_line) == 1 and new_compose == old_compose.replace(old_line, new_line), 'security image changed unrelated Compose bytes'
    servers=[]
    for port in (12096,18081):
        server=http.server.ThreadingHTTPServer(('127.0.0.1',port),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();servers.append(server)
    old=['python3',str(baseline)]; new=[str(native)]
    comparisons=0
    if only_readiness:
        count=readiness_case(new,sources[1])
        print(f'readiness_journeys={count} all_passed=true transient_get_retried=true permanent_invalid_responses_denied=true')
        return
    if only_adoption:
        count=adoption_boundary_case(new,sources[1],sources[0],policy)
        print(f'adoption_boundary_journeys={count} all_passed=true complete_prior_configuration_restored=true partial_migration_zero_effects=true')
        return
    if only_stage:
        source=sources[1]
        for action in ('rate-limit','abuse-blocks'):write(source/'host'/('tiny-vless-'+action),f'#!/bin/sh\nexec /usr/local/libexec/tiny-vless-host-policy {action} "$@"\n',0o755)
        artifact=source.parents[2]/'generated/native/tiny-vless-host-policy';write(artifact,policy.read_bytes(),0o755)
        counts=[stage_timer_case(new,source,sources[0],policy,failure=fail) for fail in (False,True)]
        print(f'stage_timer_journeys=2 all_passed=true actual_publication_timer_ticks={sum(counts)} reverse_restore_safe=true live_vpn_mutated=false')
        return
    if only_pending:
        for command,source in ((old,sources[0]),(new,sources[1])):pending_encoding_case(command,source)
        print('pending_encoding_guard_passed=true old_native_actual_cli=true zero_effects=true')
        return
    for arguments,code in ((('--help',),0),(('--level','unknown'),2),(('--source-dir','--help'),2),(('--clearnet-port','-1'),1),(('--clearnet-port','65536'),1),(('--defer-rollback',),2)):
        reset(sources[0])
        for command,source in ((old,sources[0]),(new,sources[1])):
            assert invoke(command,source,'validate',*arguments)[0]==code
        assert EVENTS.read_text()==''
        comparisons+=1
    cases=[
        ('fast positive',None,None),
        ('environment mode',lambda:ENV.chmod(0o644),'canonical_environment_mode_invalid'),
        ('environment missing value',lambda:write(ENV,'LOCAL_PANEL_PORT=12053\n'),'canonical_environment_incomplete'),
        ('environment invalid syntax',lambda:write(ENV,'invalid-line\n'),'canonical_environment_invalid'),
        ('secret mode',lambda:(SECRET/'capability.secret').chmod(0o644),'canonical_secret_mode_invalid'),
        ('certificate symlink',lambda:(SECRET/'cert/link').symlink_to('/tmp'),'certificate_tree_contains_symlink'),
        ('certificate empty',lambda:write(SECRET/'cert/fixture.pem',''),'certificate_tree_empty'),
        ('managed drift',lambda:write('/usr/local/sbin/tiny-vless-abuse-blocks','changed',0o755),'managed_file_drift'),
        ('managed mode',lambda:Path('/usr/local/sbin/tiny-vless-abuse-blocks').chmod(0o644),'managed_file_mode_mismatch'),
        ('container cpu',lambda:set_state(container_bad_cpu=True),'container_cpu_limit_mismatch'),
        ('container binding',lambda:set_state(container_bad_binding=True),'container_port_binding_mismatch'),
        ('inbound missing',lambda:sql_change('DELETE FROM inbounds WHERE id=1'),'enabled_inbound_count_mismatch'),
        ('inbound name',lambda:sql_change("UPDATE inbounds SET remark='same'"),'inbound_names_not_unique'),
        ('inbound protocol',lambda:sql_change("UPDATE inbounds SET protocol='vmess' WHERE id=2"),'protocol_class_count_mismatch'),
        ('inbound port',lambda:sql_change('UPDATE inbounds SET port=8444 WHERE id=2'),'profile_endpoint_mismatch'),
        ('client disabled',lambda:sql_change('UPDATE clients SET enable=0 WHERE id=1'),'enabled_client_count_mismatch'),
        ('client identity',lambda:sql_change("UPDATE clients SET sub_id='other' WHERE id=1"),'subscription_identity_count_mismatch'),
        ('client attachment',lambda:sql_change('DELETE FROM client_inbounds WHERE client_id=1'),'enabled_client_attachment_mismatch'),
    ]
    for name,mutate,error in cases:
        a=check_case(name,old,sources[0],mutate,error=error)
        b=check_case(name,new,sources[1],mutate,error=error)
        assert comparable(a,sources[0])==comparable(b,sources[1]),(name,a,b);comparisons+=1
    for name,changes,error in [('standard positive',{},None),('full positive',{},None),('http latin1',{'latin1_header':True},None),('http body',{'public_body_changed':True},'subscription_public_body_mismatch'),('http concealment',{'query_allowed':True},'subscription_concealment_invalid'),('http headers',{'cookie_header':True},'subscription_headers_invalid'),('retired udp',{'retired_udp':True},'retired_vpn_listener_present'),('firewall',{'firewall_missing':True},'firewall_jump_missing'),('rate redirect',{'rate_redirect_bad':True},'rate_limit_redirect_missing'),('timer',{'timer_unscheduled':True},'rate_limit_timer_unscheduled')]:
        level='full' if name=='full positive' else 'standard'
        a=check_case(name,old,sources[0],lambda:ready_state(**changes),arguments=('--level',level),error=error)
        b=check_case(name,new,sources[1],lambda:ready_state(**changes),arguments=('--level',level),error=error)
        assert comparable(a,sources[0])==comparable(b,sources[1]),(name,a,b);comparisons+=1
    for command,source in ((old,sources[0]),(new,sources[1])):
        for extra in ({},{'counter_change':True},{'schema_growth':True}):
            check_case('deploy',command,source,lambda:set_state(**extra),action='deploy',arguments=())
            assert PENDING.is_file() and PENDING.stat().st_mode&0o777==0o600
            with sqlite3.connect(DB) as c:
                streams=[json.loads(r[0]) for r in c.execute("SELECT stream_settings FROM inbounds WHERE protocol='vless' ORDER BY id")]
                assert streams[0]['realitySettings']['minClientVer']=='26.3.27'
                assert streams[1]['realitySettings']['minClientVer']=='1.8.1'
                assert all(v['realitySettings']['privateKey']=='fixture-private-key' for v in streams)
            events=[json.loads(l)['argv'] for l in EVENTS.read_text().splitlines()]
            replacement=next(i for i,e in enumerate(events) if e[:2]==['docker','compose'] and 'up' in e)
            reapplied=next(i for i,e in enumerate(events) if e==['systemctl','restart','tiny-vless-rate-limit.service'])
            assert replacement<reapplied
            assert invoke(command,source,'commit')[0]==0 and not PENDING.exists()
            comparisons+=1
        if command == new:
            previous = IMAGE.replace('${ARBUZAS_RELEASE_ID}', 'previous-release')
            check_case('unique release rollback',command,source,lambda:set_state(image_reference=previous),action='deploy',arguments=())
            pending = json.loads(PENDING.read_text())
            assert pending['previous_image_reference'] == previous, pending.keys()
            assert load()['image_reference'] != previous
            assert invoke(command,source,'rollback')[0] == 0 and load()['image_reference'] == previous
            comparisons += 1
        check_case('profile rollback',command,source,lambda:set_state(profile_change=True),action='deploy',arguments=(),error='profile_state_changed')
        assert not PENDING.exists() and load()['image_id']=='sha256:'+'1'*64
        assert rows()['clients'][0][2]==IDENTITY and rows()['clients'][0][3]=='fixture-identity-1'
        comparisons+=1
        check_case('deferred compose failure',command,source,lambda:set_state(compose_failure=True),action='deploy',arguments=('--defer-rollback',),error='command_failed')
        assert PENDING.is_file()
        write(str(DB)+'-wal','fixture-old-wal');write(str(DB)+'-shm','fixture-old-shm')
        assert invoke(command,source,'rollback')[0]==0
        assert not Path(str(DB)+'-wal').exists() and not Path(str(DB)+'-shm').exists()
        assert not PENDING.exists() and load()['running']
        comparisons+=1
        if command==old:
            check_case('retained migration',command,source,action='adopt',arguments=(),canonical=False)
            first=rows()
            assert invoke(command,source,'adopt')[0]==0 and rows()==first
            assert ENV.is_file() and ENV.stat().st_mode&0o777==0o600
            assert Path('/opt/tiny-vless/cert').is_symlink()
            comparisons+=1
        # Deferred rollback record is compatible with the other manager.
        check_case('cross manager deferred',command,source,lambda:set_state(compose_failure=True),action='deploy',arguments=('--defer-rollback',),error='command_failed')
        other=new if command==old else old
        assert invoke(other,source,'rollback')[0]==0 and not PENDING.exists()
        comparisons+=1
    for command,source in ((old,sources[0]),(new,sources[1])):
        pending_encoding_case(command,source);comparisons+=1
    # The retained migration owner restores original files, links and secrets.
    for command, source in ((old,sources[0]),):
        reset(source,canonical=False)
        previous=b'previous-compose-not-recreated\n'
        write('/opt/tiny-vless/docker-compose.yml',previous,0o644)
        set_state(fail_command=['systemctl','restart','tiny-vless-rate-limit.service'])
        result=invoke(command,source,'adopt')
        assert result[2]=='tiny_vless_adopt=false error=command_failed\n'
        assert Path('/opt/tiny-vless/docker-compose.yml').read_bytes()==previous
        assert not Path('/opt/tiny-vless/.env').is_symlink()
        assert not ENV.exists() and not (SECRET/'cert').exists()
        assert load()['running'] and not PENDING.exists()
        comparisons+=1
    # Protected HTTP URLs remain absent from argv and stop with their owner.
    reset(sources[1]);ready_state(http_delay=.15)
    child=subprocess.Popen([*new,'validate','--source-dir',str(sources[1]),'--level','standard'],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    observed=set()
    while child.poll() is None:
        for process in Path('/proc').iterdir():
            if not process.name.isdigit(): continue
            try: argv=(process/'cmdline').read_bytes()
            except OSError: continue
            if argv.startswith(b'curl\x00'):
                assert CAP.encode() not in argv and IDENTITY.encode() not in argv
                assert b'--disable\x00' in argv and b'--config\x00-\x00' in argv
                observed.add(int(process.name))
        time.sleep(.005)
    out,err=child.communicate();assert child.returncode==0 and observed
    assert not any(Path(f'/proc/{pid}').exists() for pid in observed)
    comparisons+=1
    reset(sources[1]);ready_state(http_delay=20)
    child=subprocess.Popen([*new,'validate','--source-dir',str(sources[1]),'--level','standard'],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    curl_pid=None;deadline=time.monotonic()+5
    while time.monotonic()<deadline and curl_pid is None:
        for process in Path('/proc').iterdir():
            if not process.name.isdigit():continue
            try: argv=(process/'cmdline').read_bytes();status=(process/'status').read_text()
            except OSError:continue
            if argv.startswith(b'curl\x00') and f'PPid:\t{child.pid}\n' in status:curl_pid=int(process.name);break
        time.sleep(.005)
    assert curl_pid is not None
    child.kill();child.communicate(timeout=5)
    deadline=time.monotonic()+5
    while Path(f'/proc/{curl_pid}/cmdline').exists() and Path(f'/proc/{curl_pid}/cmdline').read_bytes() and time.monotonic()<deadline:time.sleep(.01)
    assert not Path(f'/proc/{curl_pid}/cmdline').exists() or not Path(f'/proc/{curl_pid}/cmdline').read_bytes()
    try: os.waitpid(curl_pid,0)
    except ChildProcessError: pass
    assert not list(Path('/tmp').glob('tiny-vless-body-*')) and not list(Path('/tmp').glob('tiny-vless-headers-*'))
    comparisons+=1
    # The new nine-file policy transaction owns the binary with its launchers.
    source=sources[1]
    for action in ('rate-limit','abuse-blocks'): write(source/'host'/('tiny-vless-'+action),f'#!/bin/sh\nexec /usr/local/libexec/tiny-vless-host-policy {action} "$@"\n',0o755)
    artifact=source.parents[2]/'generated/native/tiny-vless-host-policy';write(artifact,policy.read_bytes(),0o755)
    def prior_shell():
        for origin,destination,mode in FILES:
            if origin in ('host/tiny-vless-rate-limit','host/tiny-vless-abuse-blocks'):write(destination,(original/origin).read_bytes(),mode)
        set_state(compose_failure=True)
    check_case('native policy transaction',new,source,prior_shell,action='deploy',arguments=('--defer-rollback',),error='command_failed')
    pending=json.loads(PENDING.read_text());assert len(pending['files'])==9 and str(POLICY) in pending['files']
    assert POLICY.read_bytes()==policy.read_bytes()
    assert invoke(new,source,'rollback')[0]==0 and not POLICY.exists()
    assert Path('/usr/local/sbin/tiny-vless-rate-limit').read_bytes()==(original/'host/tiny-vless-rate-limit').read_bytes()
    assert Path('/usr/local/sbin/tiny-vless-abuse-blocks').read_bytes()==(original/'host/tiny-vless-abuse-blocks').read_bytes()
    comparisons+=1
    check_case('native policy full deployment',new,source,action='deploy',arguments=())
    assert POLICY.read_bytes()==policy.read_bytes() and POLICY.stat().st_mode&0o777==0o755
    assert invoke(new,source,'validate','--level','full')[0]==0
    assert invoke(new,source,'commit')[0]==0
    comparisons+=1
    comparisons+=adoption_boundary_case(new,source,sources[0],policy)
    comparisons+=readiness_case(new,source)
    for failure in (False,True):
        stage_timer_case(new,source,sources[0],policy,failure=failure);comparisons+=1
    # Real flock prevents a second process from touching the platform boundary.
    reset(source)
    lock=Path('/run/lock/arbuzas-tiny-vless.lock').open('a+b');fcntl.flock(lock,fcntl.LOCK_EX)
    child=subprocess.Popen([*new,'abort','--source-dir',str(source)],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    time.sleep(.15);assert child.poll() is None and EVENTS.read_text()==''
    fcntl.flock(lock,fcntl.LOCK_UN);out,err=child.communicate(timeout=5);assert child.returncode==0 and b'rollback_applied=false' in out
    lock.close();comparisons+=1
    # Invalid pending records are rejected before any Docker/filesystem effect.
    for content,error,permissions in [(b'not json','pending_rollback_invalid',0o600),(b'{}','pending_rollback_invalid',0o600),(b'{}','pending_rollback_mode_invalid',0o644)]:
        reset(source);write(PENDING,content,permissions)
        assert invoke(new,source,'rollback')[2]==f'tiny_vless_rollback=false error={error}\n'
        assert EVENTS.read_text()=='';comparisons+=1
    print(f'manager_process_journeys={comparisons} all_passed=true real_sqlite_files_locks_http=true live_vpn_mutated=false')
    for server in servers: server.shutdown();server.server_close()


if __name__=='__main__':
    program=Path(sys.argv[0]).name
    if program in ('docker','systemctl','ss','nginx','iptables','tc','ip','tailscale'): sys.exit(platform(program,sys.argv[1:]))
    main()
