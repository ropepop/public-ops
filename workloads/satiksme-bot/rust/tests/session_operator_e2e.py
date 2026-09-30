#!/usr/bin/env python3
"""Frozen CLI/SDK failures plus explicitly separate local pipe/promotion controls.

No Telegram account, production files or remote provider are used. The owned Go
overlay changes only SDK dialing to a closed loopback port and its time budget.
Positive pipe controls establish local policy, never real account enrollment.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import socket
import subprocess
import sys
import tempfile
import time

from legacy_source import materialize_legacy

ROOT = Path(__file__).resolve().parents[2]
BASELINE = "be01e299bf068e5805064776d05c5a6d93c10269"
NATIVE = Path(sys.argv[1]).resolve()
OUTPUT = ROOT / "rust/target/session-operator-proof"
OUTPUT.mkdir(parents=True, exist_ok=True)
os.chmod(OUTPUT, 0o700)
COUNT = 0
RESERVED = socket.socket()
RESERVED.bind(('127.0.0.1', 0))


def check(condition, name):
    global COUNT
    assert condition, name
    COUNT += 1


def command(args, **kwargs):
    return subprocess.run(args, capture_output=True, timeout=30, **kwargs)


def write(path, data, mode=0o600):
    path.write_bytes(data if isinstance(data, bytes) else data.encode())
    path.chmod(mode)


def build_sdk_failure(source, relative, binary, old):
    path = source / relative
    body = path.read_text()
    body = body.replace('"context"', '"context"\n"net"\n"github.com/gotd/td/telegram/dcs"')
    if not old:body=body.replace('"context"','"context"\n"os"')
    marker = OUTPUT/('old-sdk-dial' if old else 'native-sdk-dial')
    body, count = re.subn(r'NoUpdates:\s+true,?', 'NoUpdates: true, Resolver: dcs.Plain(dcs.PlainOptions{Dial: func(ctx context.Context, _, _ string) (net.Conn, error) { os.WriteFile('+json.dumps(str(marker))+',[]byte("ready"),0600); return (&net.Dialer{}).DialContext(ctx, "tcp", "127.0.0.1:'+str(RESERVED.getsockname()[1])+'") }}),', body)
    assert count == (2 if old else 1), 'SDK construction changed; refuse any unbounded provider dialing'
    assert body.count('5*time.Minute') == 1, 'SDK budget changed; review the owned overlay'
    body = body.replace('5*time.Minute', '300*time.Millisecond')
    replacement = OUTPUT / ('old-overlay.go' if old else 'native-overlay.go')
    write(replacement, body)
    overlay = OUTPUT / ('old-overlay.json' if old else 'native-overlay.json')
    write(overlay, json.dumps({'Replace': {str(path): str(replacement)}}))
    target = './cmd/chat-analyzer-session' if old else './cmd/mtproto-adapter'
    result = command(['go', 'build', '-overlay', str(overlay), '-o', str(binary), target], cwd=source)
    assert result.returncode == 0, result.stderr.decode()


PIPE = r'''#!/usr/bin/env python3
import json,os,sys,time
from pathlib import Path
p=Path(__file__).resolve().parent
c=json.loads((p/'case.json').read_text())
(p/'pid').write_text(str(os.getpid()))
r=json.loads(sys.stdin.readline())
(p/'request.json').write_text(json.dumps(r));(p/'request.json').chmod(0o600)
def send(value):print(json.dumps(value),flush=True)
if c.get('hold'):
 send({'prompt':'code'})
 sys.stdin.readline()
 time.sleep(60)
if r['operation']=='session-status' and c.get('statusError'):
 send({'error':'bounded','code':'processing_failed'});sys.exit(0)
if r['operation']=='session-auth':
 path=Path(r['sessionFile'])
 (p/'initial.json').write_text(json.dumps({'exists':path.exists(),'data':path.read_text() if path.exists() else None}))
 for prompt in c.get('prompts',[]):
  send({'prompt':prompt});answer=json.loads(sys.stdin.readline())
  with (p/'answers.jsonl').open('a') as f:f.write(json.dumps(answer)+'\n')
  (p/'answers.jsonl').chmod(0o600)
  if answer.get('inputError'):send({'error':'bounded','code':'processing_failed'});sys.exit(0)
 if 'data' in c:path.write_text(c['data']);path.chmod(0o644)
 if c.get('drop'):sys.exit(0)
 if c.get('error'):send({'error':'bounded','code':'processing_failed'});sys.exit(0)
send({'authorized':True,'dialogs':c.get('dialogs',[])})
sys.stdin.read()
'''

OLD_TYPED = r'''package main
import("bufio";"context";"os";"strings";"testing";"github.com/gotd/td/bin";"github.com/gotd/td/tg")
type dialogFixture struct{limit int}
func(f *dialogFixture)Invoke(_ context.Context,in bin.Encoder,out bin.Decoder)error{
 f.limit=in.(*tg.MessagesGetDialogsRequest).Limit
 out.(*tg.MessagesDialogsBox).Dialogs=&tg.MessagesDialogs{Chats:[]tg.ChatClass{
 &tg.Chat{ID:3,Title:"Rīga"},&tg.Chat{ID:4,Title:"skip",Deactivated:true},
 &tg.Channel{ID:5,Title:"Ziņas",AccessHash:-6,Username:"news"},
 &tg.Channel{ID:6,Title:"Name",Username:"name"},&tg.Channel{ID:7,Title:"hidden"},&tg.Channel{ID:8,Title:"left",Left:true}}};return nil
}
func TestFrozenDialogFormatting(t *testing.T){
 for _,limit:=range []int{-1,0,1,100}{
 f:=&dialogFixture{};previous:=os.Stdout;file,e:=os.CreateTemp(t.TempDir(),"output");if e!=nil{t.Fatal(e)};os.Stdout=file
 e=printDialogs(context.Background(),tg.NewClient(f),limit);os.Stdout=previous;file.Close();body,readErr:=os.ReadFile(file.Name())
 if e!=nil||readErr!=nil{t.Fatal(e,readErr)}
 expected:="Use one of these descriptors as SATIKSME_CHAT_ANALYZER_CHAT_ID:\nchat:3\tRīga\nchannel:5:-6\tZiņas @news\n@name\tName\n"
 if string(body)!=expected{t.Fatalf("format=%q",body)};want:=limit;if want<=0{want=100};if f.limit!=want{t.Fatal(f.limit,want)}
 }
}
func TestFrozenInteractiveInputs(t *testing.T){
 a:=&interactiveAuth{scanner:bufio.NewScanner(strings.NewReader(" +123 \n 456 \n secret \n"))}
 phone,e:=a.Phone(context.Background());if e!=nil||phone!="+123"{t.Fatal(phone,e)}
 code,e:=a.Code(context.Background(),nil);if e!=nil||code!="456"{t.Fatal(code,e)}
 password,e:=a.Password(context.Background());if e!=nil||password!="secret"{t.Fatal(password,e)}
 if _,e=a.Code(context.Background(),nil);e==nil{t.Fatal("expected EOF rejection")}
 for _,length:=range []int{65534,65535,65536}{
  a=&interactiveAuth{scanner:bufio.NewScanner(strings.NewReader(strings.Repeat("x",length)+"\n"))}
  value,e:=a.Code(context.Background(),nil)
  if length<65536&&(e!=nil||len(value)!=length){t.Fatal(length,len(value),e)}
  if length>=65536&&e==nil{t.Fatal("oversized input admitted")}
 }
}
'''


def main():
    old_source = materialize_legacy(OUTPUT / 'legacy', BASELINE)
    old = OUTPUT / 'original-session'
    sdk = OUTPUT / 'sdk-adapter'
    build_sdk_failure(old_source, 'cmd/chat-analyzer-session/main.go', old, True)
    build_sdk_failure(ROOT, 'internal/mtproto/session_operator.go', sdk, False)
    write(old_source/'cmd/chat-analyzer-session/session_policy_fixture_test.go', OLD_TYPED)
    # Preserve the original filesystem and memory-storage tests as independent
    # controls; these tests do not contact Telegram.
    original_tests = command(['go', 'test', '-count=1', './cmd/chat-analyzer-session', './internal/mtproto'], cwd=old_source)
    check(original_tests.returncode == 0, original_tests.stderr.decode())
    write(OUTPUT / 'frozen-go-tests.log', original_tests.stdout + original_tests.stderr)
    env = {k: v for k, v in os.environ.items() if not k.startswith('SATIKSME_')}
    env['SATIKSME_MTPROTO_EXECUTABLE'] = str(sdk)
    with tempfile.TemporaryDirectory(prefix='sat-session-') as directory:
        p = Path(directory)
        session = p / 'selected.session'
        common = ['-api-id', '123', '-api-hash', 'synthetic-fixture', '-session-file', str(session)]

        def pair(extra, expected, settings=None, common_flags=True):
            settings = env | (settings or {})
            for exe, prefix in [(old, []), (NATIVE, ['session'])]:
                result = command([str(exe), *prefix, *(common if common_flags else []), *extra], env=settings, cwd=p, input=b'')
                check(result.returncode == expected, (extra, exe.name, result.returncode, result.stderr))
                check(not list(p.rglob('.chat-analyzer-session-*')), 'scratch removed')

        for args, status in [(['-h'], 0), (['--help'], 0), (['-unknown'], 2), (['-api-id'], 2), (['-api-id=08'], 2), (['-api-id=0x'], 2), (['-api-id=1__2'], 2), (['-api-id=9223372036854775808'], 2), (['-validate-only=maybe'], 2), (['-api-id=0'], 2), (['-api-hash= '], 2), (['-session-file= '], 2)]:
            pair(args, status)
        for value in ['0x7b', '0X_7b', '0o173', '0b1111011', '0173', '+1_23']:
            pair(['-api-id', value, '-validate-only'], 1)
        pair(['-validate-only', '--', '-unknown'], 1)
        pair(['-validate-only', 'positional', '-unknown'], 1)
        for key in ['SATIKSME_CHAT_ANALYZER_API_ID_FILE', 'SATIKSME_CHAT_ANALYZER_API_HASH_FILE']:
            secret = p / 'secret'
            base_env = {'SATIKSME_CHAT_ANALYZER_API_ID': '123', 'SATIKSME_CHAT_ANALYZER_API_HASH': 'synthetic-fixture', 'SATIKSME_CHAT_ANALYZER_SESSION_FILE': str(session)}
            base_env['SATIKSME_CHAT_ANALYZER_API_ID' if key.endswith('ID_FILE') else 'SATIKSME_CHAT_ANALYZER_API_HASH'] = ''
            for body, mode, expected in [('123\n', 0o644, 2), ('', 0o600, 2), ('123\n', 0o600, 1)]:
                write(secret, body, mode)
                pair(['-validate-only'], expected, base_env | {key: ' ' + str(secret) + ' '}, False)
            alias = p / 'alias'
            alias.symlink_to(secret)
            pair(['-validate-only'], 2, base_env | {key: str(alias)}, False)
            alias.unlink()
            pair(['-validate-only'], 1, base_env | {key: str(p / 'missing'), 'SATIKSME_CHAT_ANALYZER_API_ID': '123', 'SATIKSME_CHAT_ANALYZER_API_HASH': 'override'}, False)
        for body in [None, b'', b'not-json', b'{}', b'{"version":999}']:
            for validate in [False, True]:
                if session.exists():session.unlink()
                if body is not None:write(session, body)
                before = session.stat() if session.exists() else None
                pair(['-validate-only'] if validate else [], 1)
                check((session.read_bytes() if session.exists() else None) == body, 'SDK failure preserves selected bytes')
                if before:check(session.stat().st_mtime_ns == before.st_mtime_ns, 'SDK failure preserves mtime')
        session.unlink()
        session.mkdir()
        pair(['-validate-only'], 1)
        pair([], 1)
        session.rmdir()
        blocked = p/'not-directory'
        write(blocked,'ordinary')
        pair(['-session-file',str(blocked/'session')],1)
        write(session,'unreadable',0o200)
        pair(['-validate-only'],1)
        pair([],1)
        session.chmod(0o600)
        # Actual SDK cancellation, using only a missing disposable session and
        # refused loopback dialing. Neither executable contacts Telegram.
        for exe,prefix,marker,status in [(old,[],OUTPUT/'old-sdk-dial',-signal.SIGTERM),(NATIVE,['session'],OUTPUT/'native-sdk-dial',143)]:
            session.unlink(missing_ok=True)
            marker.unlink(missing_ok=True)
            process = subprocess.Popen([str(exe),*prefix,*common],env=env,cwd=p,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
            try:
                until=time.monotonic()+2
                while not marker.exists() and process.poll() is None and time.monotonic()<until:time.sleep(.005)
                check(marker.exists() and process.poll() is None,'actual SDK dialing reached before cancellation')
                process.send_signal(signal.SIGTERM)
                process.communicate(timeout=8)
                check(process.returncode == status and not session.exists(),'SDK cancellation keeps selected session absent')
                check(not list(p.rglob('.chat-analyzer-session-*')),'SDK cancellation leaves no placeholder')
            finally:
                if process.poll() is None:process.kill();process.wait()

        # Typed local adapter controls verify native policy without claiming
        # enrollment. Frozen Go's independent tests above cover old promotion.
        dialogs = [{'kind':'chat','id':3,'title':'Rīga'}, {'kind':'chat','id':4,'title':'skip','deactivated':True}, {'kind':'channel','id':5,'accessHash':-6,'title':'Ziņas','username':'news'}, {'kind':'channel','id':6,'title':'Name','username':'name'}, {'kind':'channel','id':7,'title':'hidden'}, {'kind':'channel','id':8,'title':'left','left':True}]
        expected_dialogs = 'Use one of these descriptors as SATIKSME_CHAT_ANALYZER_CHAT_ID:\nchat:3\tRīga\nchannel:5:-6\tZiņas @news\n@name\tName\n'

        def native_case(case, args=None, stdin=b''):
            child = p / 'pipe'
            child.mkdir(exist_ok=True)
            for file in child.iterdir():file.unlink()
            write(child / 'adapter', PIPE, 0o700)
            write(child / 'case.json', json.dumps(case))
            result = command([str(NATIVE), 'session', *common, *(args or [])], env=env | {'SATIKSME_MTPROTO_EXECUTABLE':str(child / 'adapter')}, cwd=p, input=stdin)
            check(not list(p.rglob('.chat-analyzer-session-*')), 'native scratch removed')
            if (child / 'pid').exists():
                try:os.kill(int((child / 'pid').read_text()), 0)
                except ProcessLookupError:pass
                else:raise AssertionError('unreaped adapter')
            return result, child

        for case in [{'data':'partial','error':True}, {'data':'partial','drop':True}, {'data':''}]:
            write(session, 'original')
            result, child = native_case(case)
            check(result.returncode == 1 and session.read_text() == 'original', ('failed promotion preserves original',case,result.returncode,result.stderr))
        session.unlink()
        result, child = native_case({})
        check(result.returncode == 1 and not session.exists(), 'unpersisted new session cannot be promoted')
        result, child = native_case({'data':'authorized-local'})
        check(result.returncode == 0 and result.stdout == b'Authorized Telegram session\n', 'native promotion output')
        check(session.read_text() == 'authorized-local' and session.stat().st_mode & 0o777 == 0o600, 'private promoted file')
        check(json.loads((child / 'initial.json').read_text())['exists'] is False, 'missing placeholder remains missing')
        result, child = native_case({'data':'authorized-local','statusError':True},['-list-dialogs'])
        check(result.returncode == 1 and result.stdout == b'Authorized Telegram session\n' and result.stderr.startswith(b'authorized session saved, but dialog listing failed:'), 'listing failure has separate saved-session outcome')
        check(session.read_text() == 'authorized-local', 'listing failure retains promoted session')
        before = session.stat().st_mtime_ns
        for limit in ['-1', '0', '1', '0x64']:
            result, child = native_case({'dialogs':dialogs}, ['-validate-only', '-list-dialogs', '-dialogs-limit', limit])
            check(result.returncode == 0 and result.stdout.decode() == expected_dialogs + 'Telegram session is authorized\n', 'dialog filtering and display')
            request = json.loads((child / 'request.json').read_text())
            check(request['limit'] == (1 if limit == '1' else 100) and 'sessionFile' not in request, 'memory validation limit and ownership')
            check(session.stat().st_mtime_ns == before and session.read_text() == 'authorized-local', 'validate only never rewrites disk')
        result, child = native_case({'data':'authorized-local','prompts':['phone','code','password']}, stdin=b' +123 \n 456 \n secret \n')
        check(result.returncode == 0 and result.stdout == b'Telegram phone: Telegram code: Telegram 2FA password: Authorized Telegram session\n', 'interactive prompt flow')
        answers = [json.loads(line)['value'] for line in (child / 'answers.jsonl').read_text().splitlines()]
        check(answers == ['+123','456','secret'], 'trimmed private prompt values')
        for stdin in [b'',b'x'*65536+b'\n']:
            write(session,'original')
            result, child = native_case({'prompts':['code'],'data':'partial'}, stdin=stdin)
            check(result.returncode == 1 and session.read_text() == 'original', 'EOF or oversized input preserves selected file')
        result, child = native_case({'prompts':['code'],'data':'authorized-local'},stdin=b'x'*65535+b'\n')
        check(result.returncode == 0 and len(json.loads((child/'answers.jsonl').read_text())['value']) == 65535, 'maximum admitted scanner token')
        result, child = native_case({'data':'authorized-local','prompts':['phone','password']}, ['-phone= +123 ', '-password= secret '])
        check(result.returncode == 0 and result.stdout == b'Authorized Telegram session\n', 'preset skips prompts')
        child = p / 'pipe'
        write(child / 'case.json', json.dumps({'hold':True}))
        process = subprocess.Popen([str(NATIVE),'session',*common],env=env | {'SATIKSME_MTPROTO_EXECUTABLE':str(child/'adapter')},cwd=p,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        try:
            check(process.stdout.read(len(b'Telegram code: ')) == b'Telegram code: ', 'blocked prompt reached')
            process.send_signal(signal.SIGTERM)
            process.wait(timeout=8)
            stdout, stderr = process.communicate(timeout=8)
            check(process.returncode == 143, 'canceled prompt exits conventionally')
            check(not list(p.rglob('.chat-analyzer-session-*')), 'canceled prompt removes staging')
            try:os.kill(int((child/'pid').read_text()),0)
            except ProcessLookupError:pass
            else:raise AssertionError('canceled adapter remains')
        finally:
            if process.poll() is None:process.kill();process.wait()

    receipt = {'baseline':BASELINE,'checks':COUNT,'nativeSha256':hashlib.sha256(NATIVE.read_bytes()).hexdigest(),'layers':{'frozenCliSdkFailure':'pass','originalFilesystemTests':'pass','nativePipeFilesystemPolicy':'pass','realTelegramEnrollment':'pending authorized separate account and OTP','liveSessionValidation':'not attempted'},'productionEffects':False}
    write(OUTPUT/'proof.json',json.dumps(receipt,indent=2)+'\n')
    print(f'PASS {COUNT} session operator checks; fresh Telegram enrollment remains unverified')


if __name__ == '__main__':main()
