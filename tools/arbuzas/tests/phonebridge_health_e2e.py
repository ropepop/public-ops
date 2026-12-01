#!/usr/bin/env python3
"""Current public health CLI proof using real child adapter executables."""
import json,os,pathlib,subprocess,sys,tempfile
REPO=pathlib.Path(__file__).resolve().parents[3]
NATIVE=pathlib.Path(os.environ.get('PHONE_NATIVE',REPO/'tools/example.invalid/go/bin/arbuzas-ticket-phone-bridge-native'))
CASES=[]
with tempfile.TemporaryDirectory(prefix='phone-health-cli-') as temporary:
    base=pathlib.Path(temporary);bin=base/'bin';bin.mkdir()
    native_health=base/'ticket-phone-bridge-health';native_health.symlink_to(NATIVE.resolve())
    for adapter,code in {
        'curl':'''import os,sys,time
with open(os.environ['F_LOG'],'a') as f:f.write('curl\\n')
if os.environ.get('F_CURL_FAIL')=='1':sys.exit(7)
sys.stdout.write(os.environ.get('F_BODY','{"ok":true}')+'\\n__TICKET_HTTP_STATUS__:'+os.environ.get('F_STATUS','200')+'\\n')
''',
        'adb':'''import json,os,sys
with open(os.environ['F_ADB'],'a') as f:f.write(json.dumps(sys.argv[1:])+'\\n')
if sys.argv[-1]=='get-state':sys.exit(int(os.environ.get('F_STATE_FAIL','0')))
if sys.argv[-2:]==['forward','--list']:
    print(os.environ.get('F_FORWARD','127.0.0.1:55555 tcp:19389 tcp:9388'))
''',
    }.items():
        p=bin/adapter;p.write_text('#!'+sys.executable+'\n'+code);p.chmod(0o755)
    def case(name,settings=None,args=(),expected=0,adb=None):
        log=base/'curl';alog=base/'adb';log.unlink(missing_ok=True);alog.unlink(missing_ok=True)
        environment={k:v for k,v in os.environ.items() if not k.startswith(('TICKET_PHONE_','F_'))}
        environment.update({'PATH':str(bin)+os.pathsep+environment['PATH'],'LC_ALL':'C','F_LOG':str(log),'F_ADB':str(alog),'TICKET_PHONE_ADB_TARGET':'127.0.0.1:55555'})
        environment.update(settings or {})
        r=subprocess.run([str(native_health),*args],env=environment,capture_output=True,timeout=10)
        calls=[json.loads(line) for line in alog.read_text().splitlines()] if alog.exists() else []
        assert r.returncode==expected and not r.stdout,(name,r.returncode,r.stdout,r.stderr)
        expected_calls=[['-s','127.0.0.1:55555','get-state'],['-s','127.0.0.1:55555','forward','--list']]
        if adb is not None:assert calls==expected_calls[:adb],(name,calls)
        assert log.exists()==(expected!=2),(name,'curl admission',log.exists())
        CASES.append(name)
    case('fast healthy does not touch ADB',adb=0)
    case('strict checks state and exact forward',args=('--strict',),adb=2)
    case('fast CLI overrides strict env',{'TICKET_PHONE_HEALTH_MODE':'strict'},('--fast',),adb=0)
    case('HTTP success with unhealthy body', {'F_BODY':'{"ok":false}', 'TICKET_PHONE_HEALTH_DIAGNOSTICS':'0'}, expected=1, adb=0)
    case('unicode malformed mode rejects before adapters',{'TICKET_PHONE_HEALTH_MODE':'fast💥'},expected=2,adb=0)
    case('curl transport failure without diagnostics',{'F_CURL_FAIL':'1','TICKET_PHONE_HEALTH_DIAGNOSTICS':'0'},expected=1,adb=0)
    case('failed endpoint diagnostics sees disconnected ADB',{'F_STATUS':'503','F_STATE_FAIL':'1'},expected=1,adb=1)
    case('strict prioritizes disconnected ADB',{'F_STATE_FAIL':'1'},args=('--strict',),expected=1,adb=1)
    case('strict prioritizes missing exact forward',{'F_FORWARD':'other tcp:19389 tcp:9388'},args=('--strict',),expected=1,adb=2)
    case('endpoint error after successful diagnostics',{'F_STATUS':'404'},expected=1,adb=2)
print(json.dumps({'healthCliCases':len(CASES),'passed':CASES},indent=2))
