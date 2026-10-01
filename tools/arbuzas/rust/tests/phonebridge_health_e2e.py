#!/usr/bin/env python3
"""Frozen/native public health CLI proof using real child adapter executables."""
import json,os,pathlib,subprocess,sys,tempfile
REPO=pathlib.Path(__file__).resolve().parents[4]
NATIVE=pathlib.Path(os.environ.get('PHONE_NATIVE',REPO/'tools/example.invalid/rust/target/release/arbuzas-ticket-phone-bridge'))
CASES=[]
with tempfile.TemporaryDirectory(prefix='phone-health-cli-') as temporary:
    base=pathlib.Path(temporary);bin=base/'bin';bin.mkdir()
    native_health=base/'ticket-phone-bridge-health';native_health.symlink_to(NATIVE.resolve())
    frozen=base/'health.sh'
    supplied=os.environ.get('PHONE_OLD_HEALTH')
    frozen.write_bytes(pathlib.Path(supplied).read_bytes() if supplied else subprocess.check_output(['git','-C',str(REPO),'show','af78e96f:infra/example.invalid/docker/images/ticket-phone-bridge-health.sh']))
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
    sys.stdout.buffer.write(bytes.fromhex(os.environ['F_FORWARD_BYTES']) if 'F_FORWARD_BYTES' in os.environ else (os.environ.get('F_FORWARD','127.0.0.1:55555 tcp:19389 tcp:9388')+'\\n').encode())
''',
    }.items():
        p=bin/adapter;p.write_text('#!'+sys.executable+'\n'+code);p.chmod(0o755)
    def case(name,settings=None,args=(),expected=0,adb=None):
        results=[]
        for i,command in enumerate([['/bin/sh',str(frozen)],[str(native_health)]]):
            log=base/f'curl-{i}';alog=base/f'adb-{i}';log.unlink(missing_ok=True);alog.unlink(missing_ok=True)
            environment={k:v for k,v in os.environ.items() if not k.startswith(('TICKET_PHONE_','F_'))}
            environment.update({'PATH':str(bin)+os.pathsep+environment['PATH'],'LC_ALL':'C','F_LOG':str(log),'F_ADB':str(alog),'TICKET_PHONE_ADB_TARGET':'127.0.0.1:55555'})
            environment.update(settings or {})
            r=subprocess.run([*command,*args],env=environment,capture_output=True,timeout=10)
            calls=alog.read_text().splitlines() if alog.exists() else []
            assert r.returncode==expected,(name,i,r.returncode,r.stderr)
            if adb is not None:assert len(calls)==adb,(name,i,calls)
            results.append((r.returncode,r.stdout,r.stderr,calls,log.exists()))
        assert results[0]==results[1],(name,results)
        CASES.append(name)
    case('fast healthy does not touch ADB',adb=0)
    case('strict checks state and exact forward',args=('--strict',),adb=2)
    case('fast CLI overrides strict env',{'TICKET_PHONE_HEALTH_MODE':'strict'},('--fast',),adb=0)
    case('strict CLI overrides invalid env',{'TICKET_PHONE_HEALTH_MODE':'invalid'},('--strict',),adb=2)
    case('extra legacy health arguments ignored',args=('--fast','ignored'),adb=0)
    case('empty mode/default health uses fast',{'TICKET_PHONE_HEALTH_MODE':''},adb=0)
    case('invalid mode rejects before adapters',{'TICKET_PHONE_HEALTH_MODE':'invalid'},expected=2,adb=0)
    case('unicode malformed mode rejects before adapters',{'TICKET_PHONE_HEALTH_MODE':'fast💥'},expected=2,adb=0)
    case('raw newline malformed mode rejects before adapters',{'TICKET_PHONE_HEALTH_MODE':'fast\nstrict'},expected=2,adb=0)
    case('invalid first argument',args=('--invalid',),expected=2,adb=0)
    for body,label in [('{}','missing ok'),('{"ok":false}','false ok'),('{"x":0,"ok":true}','ok must be first'),('{"ok":"true"}','string not boolean'),('{"ok":true,broken','retained opaque health suffix')]:
        good=label=='retained opaque health suffix'
        case(label,{'F_BODY':body,'TICKET_PHONE_HEALTH_DIAGNOSTICS':'0'},expected=0 if good else 1,adb=0)
    for space in ['\t','\n','\r','\v','\f',' ','\u00a0','\u2003']:
        case(f'body whitespace {ord(space):x}',{'F_BODY':'{'+space+'"ok"'+space+':'+space+'true'+space+'}','TICKET_PHONE_HEALTH_DIAGNOSTICS':'0'},expected=0 if ord(space)<128 else 1,adb=0)
    case('curl transport failure without diagnostics',{'F_CURL_FAIL':'1','TICKET_PHONE_HEALTH_DIAGNOSTICS':'0'},expected=1,adb=0)
    case('failed endpoint diagnostics sees disconnected ADB',{'F_STATUS':'503','F_STATE_FAIL':'1'},expected=1,adb=1)
    case('strict prioritizes disconnected ADB',{'F_STATE_FAIL':'1'},args=('--strict',),expected=1,adb=1)
    case('strict prioritizes missing exact forward',{'F_FORWARD':'other tcp:19389 tcp:9388'},args=('--strict',),expected=1,adb=2)
    case('strict rejects CRLF forward line',{'F_FORWARD':'127.0.0.1:55555 tcp:19389 tcp:9388\r\n'},args=('--strict',),expected=1,adb=2)
    case('strict rejects trailing bare CR',{'F_FORWARD':'127.0.0.1:55555 tcp:19389 tcp:9388\r'},args=('--strict',),expected=1,adb=2)
    case('forward output allows an exact line among peers',{'F_FORWARD':'peer tcp:1 tcp:2\n127.0.0.1:55555 tcp:19389 tcp:9388'},args=('--strict',),adb=2)
    case('opaque malformed peer does not hide exact valid line',{'F_FORWARD_BYTES':(b'bad\xffpeer\n127.0.0.1:55555 tcp:19389 tcp:9388\n').hex()},args=('--strict',),adb=2)
    case('opaque malformed suffix cannot match expected forward',{'F_FORWARD_BYTES':(b'127.0.0.1:55555 tcp:19389 tcp:9388\xff\n').hex()},args=('--strict',),expected=1,adb=2)
    case('endpoint error after successful diagnostics',{'F_STATUS':'404'},expected=1,adb=2)
    case('non-one diagnostics value skips ADB',{'F_STATUS':'404','TICKET_PHONE_HEALTH_DIAGNOSTICS':'2'},expected=1,adb=0)
    case('command substitution trailing newlines',{'F_STATUS':'200\n\n'},adb=0)
print(json.dumps({'healthCliCases':len(CASES),'passed':CASES},indent=2))
