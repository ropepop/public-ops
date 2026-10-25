#!/usr/bin/env python3
"""Candidate at both public command paths in the actual upstream bridge image.

This owns one disposable container and loopback HTTP service; ADB is replaced
with an executable adapter, so it cannot connect to a phone or touch its keys.
"""
import http.server,json,os,pathlib,socket,subprocess,tempfile,threading,time,urllib.request,uuid

NATIVE=pathlib.Path(os.environ['PHONE_NATIVE']).resolve()
IMAGE=os.environ.get('PHONE_IMAGE','example.invalid/ticket-phone-bridge:rust-ticket-runtime-20260929-r2')
PROOF=[]

def run(*args,**kwargs):
    return subprocess.run(args,check=True,capture_output=True,text=True,**kwargs).stdout

def wait_for(test,timeout=8):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        value=test()
        if value:return value
        time.sleep(.025)
    raise AssertionError('owned container journey did not reach expected state')

with tempfile.TemporaryDirectory(prefix='phonebridge-container-') as temporary:
    base=pathlib.Path(temporary);data=base/'data';data.mkdir()
    data.chmod(0o2770);run('sudo','-n','chown','1002:'+str(os.getgid()),str(data))
    adb=base/'adb'
    adb.write_text('''#!/bin/sh
printf '%s %s\\n' "$(id -u):$(id -g)" "$*" >> /fixture/adb.log
case "$*" in
  *'forward --list') printf '%s tcp:%s tcp:%s\\n' "$TICKET_PHONE_ADB_TARGET" "$TICKET_PHONE_ADB_FORWARD_PORT" "$TICKET_PHONE_DEVICE_PORT";;
esac
exit 0
''');adb.chmod(0o755)
    class Backend(http.server.BaseHTTPRequestHandler):
        protocol_version='HTTP/1.1'
        def log_message(self,*_):pass
        def handle(self):
            try:super().handle()
            except (BrokenPipeError,ConnectionResetError):pass
        def do_GET(self):
            body=b'{"ok":true}' if self.path=='/api/v1/health' else b'UID1002-native-proxy-proof\x00\xff'
            self.send_response(200);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Backend);server.daemon_threads=True
    threading.Thread(target=server.serve_forever,daemon=True).start()
    with socket.socket() as owned:
        owned.bind(('127.0.0.1',0));port=owned.getsockname()[1]
    name='phonebridge-native-fixture-'+uuid.uuid4().hex[:12]
    def fetch():
        try:
            with urllib.request.urlopen(f'http://127.0.0.1:{port}/proof',timeout=.2) as response:
                assert response.status==200 and response.read()==b'UID1002-native-proxy-proof\x00\xff'
                return True
        except OSError:return False
    def closed():
        try:
            with socket.create_connection(('127.0.0.1',port),.1):return False
        except OSError:return True
    try:
        image_id=run('docker','image','inspect','--format','{{.Id}}',IMAGE).strip()
        first_start=time.monotonic()
        run('docker','run','-d','--name',name,'--network','host','--user','1002:1002','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--pids-limit','128','--cpus','1','--memory','64m','--memory-swap','64m',
            '--tmpfs','/tmp:rw,noexec,nosuid,nodev,size=16m,mode=1777',
            '-v',str(NATIVE)+':/usr/local/bin/ticket-phone-bridge-loop:ro',
            '-v',str(NATIVE)+':/usr/local/bin/ticket-phone-bridge-health:ro',
            '-v',str(adb)+':/usr/local/bin/adb:ro','-v',str(data)+':/fixture:rw',
            '-e','TICKET_PHONE_ADB_TARGET=127.0.0.1:55555','-e',f'TICKET_PHONE_ADB_FORWARD_PORT={server.server_port}',
            '-e',f'TICKET_PHONE_BRIDGE_PORT={port}','-e','TICKET_PHONE_DEVICE_PORT=9388',
            '-e','TICKET_PHONE_HEALTH_INTERVAL=0.1','-e','TICKET_PHONE_HEALTH_STABLE_INTERVAL=0.2',
            '-e','TICKET_PHONE_HEALTH_TIMEOUT=1',image_id)
        wait_for(fetch)
        first_ready=time.monotonic()-first_start
        uid=run('docker','exec',name,'id','-u').strip();assert uid=='1002'
        run('docker','exec',name,'/usr/local/bin/ticket-phone-bridge-health','--fast')
        run('docker','exec',name,'/usr/local/bin/ticket-phone-bridge-health','--strict')
        assert all(row.startswith('1002:1002 ') for row in (data/'adb.log').read_text().splitlines())
        boundary=json.loads(run('docker','inspect',name))[0]
        assert boundary['Config']['User']=='1002:1002' and boundary['HostConfig']['ReadonlyRootfs']
        assert boundary['HostConfig']['CapDrop']==['ALL'] and boundary['HostConfig']['PidsLimit']==128
        assert 'no-new-privileges:true' in boundary['HostConfig']['SecurityOpt']
        start=time.monotonic();run('docker','stop','-t','3',name);wait_for(closed)
        state=json.loads(run('docker','inspect',name))[0]['State'];assert not state['Running'] and state['ExitCode']==0,state
        PROOF.append({'journey':'UID1002 public health commands + real proxy + SIGTERM','exit':0,'firstReadySeconds':first_ready,'stopSeconds':time.monotonic()-start})
        start=time.monotonic();run('docker','start',name);wait_for(fetch)
        PROOF.append({'journey':'same owned container reconnects after restart','readySeconds':time.monotonic()-start})
        run('docker','kill','--signal','KILL',name);wait_for(closed)
        state=json.loads(run('docker','inspect',name))[0]['State'];assert not state['Running'] and state['ExitCode']==137,state
        PROOF.append({'journey':'SIGKILL container boundary closes transport','exit':137})
    finally:
        subprocess.run(['docker','rm','-f',name],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        server.shutdown();server.server_close()
        run('sudo','-n','chown','-R',str(os.getuid())+':'+str(os.getgid()),str(data))
    assert not run('docker','ps','-a','--filter','name='+name,'--format','{{.ID}}').strip()
print(json.dumps({'imageId':image_id,'containerJourneys':PROOF,'ownedContainerRemoved':True},indent=2))
