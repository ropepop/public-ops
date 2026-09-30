#!/usr/bin/env python3
"""Actual old/extracted MTProto protocol and storage, with all networking denied."""
import io,json,os,select,shutil,signal,socket,subprocess,sys,tarfile,tempfile
from pathlib import Path
from effects_compat import env
ROOT=Path(__file__).resolve().parents[2]
BASELINE='78aaefa5'
PRIVATE=('SYNTHETIC-PRIVATE-CONFIG','SYNTHETIC-PRIVATE-SESSION','999888777')
NATIVE=None

def native(operation,**query):
 NATIVE.stdin.write(json.dumps({'operation':operation,**query})+'\n');NATIVE.stdin.flush()
 return read(NATIVE)

def command(argv,**kw):
 try:return subprocess.run(argv,check=True,capture_output=True,**kw).stdout
 except subprocess.CalledProcessError as error:
  print(error.stderr if isinstance(error.stderr,str) else error.stderr.decode(),file=sys.stderr);raise

def network_deny():
 prefix=['sandbox-exec','-p','(version 1) (allow default) (deny network*)'] if shutil.which('sandbox-exec') else ['unshare','--net','--']
 with socket.socket() as listener:
  listener.bind(('127.0.0.1',0));listener.listen()
  address=listener.getsockname()
  with socket.create_connection(address,timeout=1):pass
  probe=f'import socket\ntry: socket.create_connection({address!r},timeout=1)\nexcept OSError: print("network-blocked")\n'
  result=subprocess.run(prefix+[sys.executable,'-c',probe],text=True,capture_output=True,timeout=3)
  assert result.returncode==0 and result.stdout.strip()=='network-blocked',('network denial unavailable',result.stderr)
 return prefix

def read(child):
 assert select.select([child.stdout],[],[],3)[0],'adapter response exceeded three seconds'
 line=child.stdout.readline();assert line,'adapter exited before its response'
 return json.loads(line)

def send(child,value):
 child.stdin.write(value if isinstance(value,str) else json.dumps(value)+'\n');child.stdin.flush()

def protocol(executable,prefix,directory,case,override=None):
 invalid=case.startswith('invalid-');case=case.removeprefix('invalid-')
 path=directory/'session'
 saved=case in ('saved-eof','corrupt-session')
 if saved:path.write_text(PRIVATE[1]);path.chmod(0o644)
 query={'operation':'configure','apiId':123456,'apiHash':PRIVATE[0],'sessionFile':str(path),'chatId':'channel:55:'+PRIVATE[2]}
 if invalid:query['chatId']='channel:bad:0'
 prepared=native('peer',descriptor=query['chatId']);query['peer']=prepared if 'error' not in prepared else {'kind':'invalid'}
 query['inputError']=prepared.get('error','')
 child=subprocess.Popen(prefix+[str(executable)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 rows=[]
 try:
  if case=='rejected':
   send(child,query|override);rows.append(read(child));expected=[{'code':'collector_unconfigured','error':'telegram chat collector is not configured'}];status=0
  elif case=='malformed':
   send(child,override);expected=[];status=0
  else:
   send(child,query);rows.append(read(child));expected=[{'configured':True}];status=0
   if case=='shutdown':send(child,{'operation':'shutdown'})
   elif case=='unexpected':send(child,{'operation':'history'});status=1
   elif case=='bad-json':send(child,'{"operation":PRIVATE\n')
   elif case=='oversized':send(child,'x'*(1<<20)+'\n')
   elif case=='corrupt-session':
    send(child,{'operation':'start'});rows.append(read(child));expected.append({'code':'processing_failed','error':'telegram collection failed'});send(child,{'operation':'shutdown'})
   elif case.startswith('blocked-'):
    send(child,{'operation':'start'})
    assert not select.select([child.stdout],[],[],.1)[0],'missing session unexpectedly completed before cancellation'
    assert child.poll() is None,'adapter exited while its request was blocked'
   if case.endswith('sigterm'):child.send_signal(signal.SIGTERM)
   elif case.endswith('sigint'):child.send_signal(signal.SIGINT)
  child.stdin.close();child.stdin=None
  stdout,stderr=child.communicate(timeout=3)
  assert not stdout and not stderr,(case,stdout,stderr)
  assert rows==expected and child.returncode==status,(case,rows,child.returncode)
  assert not any(secret in json.dumps(rows)+stdout+stderr for secret in PRIVATE),'private configuration escaped the pipe'
  state=(path.read_text(),path.stat().st_mode&0o777) if path.exists() else None
  assert state==((PRIVATE[1],0o600 if case=='corrupt-session' else 0o644) if saved else None),(case,state)
  return rows,child.returncode,state
 finally:
  if child.poll() is None:child.kill();child.wait()

# Only disposable package-local probes can reach private old functions. The
# comparison executes their real code; no production export or injection exists.
PROBE=r'''package PACKAGE
import("context";"encoding/json";"errors";"fmt";"os";"path/filepath";"testing";"time";"github.com/gotd/td/session";"github.com/gotd/td/tg";"github.com/gotd/td/bin")
type probeInvoker func(bin.Encoder)(bin.Encoder,error)
func(f probeInvoker)Invoke(_ context.Context,input bin.Encoder,output bin.Decoder)error{response,err:=f(input);if err!=nil{return err};buffer:=&bin.Buffer{};if err=response.Encode(buffer);err!=nil{return err};return output.Decode(buffer)}
func TestTransportProbe(t *testing.T){
 out:=map[string]any{};requests:=[]any{};peer:=&tg.InputPeerChannel{ChannelID:55,AccessHash:999}
 for _,min:=range []int{-1,0,1,9000}{for _,limit:=range []int{-2,0,1,25,100,150}{q:=HISTORY(peer,min,limit);requests=append(requests,[]int{min,limit,q.OffsetID,q.MinID,q.Limit,q.AddOffset});if q.Peer!=peer{t.Fatal("history changed the peer")}}};out["requests"]=requests
 var queries []struct{Raw string;Kind string;ID int64;AccessHash int64;Username string;SDK string};if err:=json.NewDecoder(os.Stdin).Decode(&queries);err!=nil{t.Fatal(err)}
 peers:=[]any{};for _,q:=range queries{descriptor:=q.Raw;username:="";calls:=0
 api:=tg.NewClient(probeInvoker(func(input bin.Encoder)(bin.Encoder,error){request,ok:=input.(*tg.ContactsResolveUsernameRequest);if !ok{t.Fatal("unexpected SDK request")};username=request.Username;calls++
 switch q.SDK{case "error":return nil,fmt.Errorf("synthetic SDK failure");case "user":return &tg.ContactsResolvedPeer{Peer:&tg.PeerUser{UserID:77}},nil;case "missing":return &tg.ContactsResolvedPeer{Peer:&tg.PeerChannel{ChannelID:55}},nil;case "channel":return &tg.ContactsResolvedPeer{Peer:&tg.PeerChannel{ChannelID:55},Chats:[]tg.ChatClass{&tg.Channel{ID:54,AccessHash:1},&tg.Channel{ID:55,AccessHash:999}}},nil;default:return &tg.ContactsResolvedPeer{Peer:&tg.PeerChat{ChatID:42}},nil}}))
 PEER_CALL
 row:=map[string]any{"key":key,"failed":err!=nil,"username":username,"calls":calls};if err!=nil{row["error"]=err.Error()};switch v:=p.(type){case *tg.InputPeerChat:row["chat"]=v.ChatID;case *tg.InputPeerChannel:row["channel"]=v.ChannelID;row["hash"]=v.AccessHash};peers=append(peers,row)};out["peers"]=peers
 raw:=[]tg.MessageClass{&tg.MessageService{ID:106},&tg.MessageEmpty{ID:107},&tg.Message{ID:108,Date:123,Message:"synthetic text",FromID:&tg.PeerUser{UserID:42},ReplyTo:&tg.MessageReplyHeader{ReplyToMsgID:7}}};history:=[]any{}
 for _,constructor:=range []tg.MessagesMessagesClass{&tg.MessagesMessages{Messages:raw},&tg.MessagesMessagesSlice{Messages:raw},&tg.MessagesChannelMessages{Messages:raw},&tg.MessagesMessagesNotModified{}}{rows:=[]any{};for _,msg:=range MESSAGES(constructor){rows=append(rows,WIRE)};history=append(history,rows)};out["history"]=history
 users:=[]int64{};for _,p:=range []tg.PeerClass{nil,&tg.PeerUser{UserID:42},&tg.PeerChat{ChatID:42},&tg.PeerChannel{ChannelID:42}}{users=append(users,USER(p))};out["users"]=users
 codes:=[]string{};for _,err:=range []error{nil,fmt.Errorf("wrapped: %w",UNAUTHORIZED),fmt.Errorf("wrapped: %w",context.DeadlineExceeded),fmt.Errorf("wrapped: %w",context.Canceled),errors.New("PRIVATE timeout"),errors.New("PRIVATE not authorized"),errors.New("PRIVATE 429"),errors.New("PRIVATE unknown")}{codes=append(codes,ERRORCODE(err))};out["codes"]=codes
 path:=filepath.Join(t.TempDir(),"nested","session");storage:=NewAtomicSessionStorage(path);_,err:=storage.LoadSession(context.Background());state:=map[string]any{"missing":errors.Is(err,session.ErrNotFound)}
 if err=storage.StoreSession(context.Background(),[]byte("first"));err!=nil{t.Fatal(err)};first,_:=os.Stat(path);err=storage.StoreSession(context.Background(),nil);body,_:=os.ReadFile(path);state["emptyRejected"]=err!=nil;state["afterEmpty"]=string(body)
 if err=storage.StoreSession(context.Background(),[]byte("second"));err!=nil{t.Fatal(err)};second,_:=os.Stat(path);state["atomicReplacement"]=!os.SameFile(first,second);state["mode"]=int(second.Mode().Perm());body,err=storage.LoadSession(context.Background());if err!=nil{t.Fatal(err)};state["loaded"]=string(body)
 if err=os.Chmod(path,0644);err!=nil{t.Fatal(err)};if _,err=storage.LoadSession(context.Background());err!=nil{t.Fatal(err)};second,_=os.Stat(path);state["securedRead"]=int(second.Mode().Perm())
 target:=filepath.Join(filepath.Dir(path),"directory");if err=os.Mkdir(target,0700);err!=nil{t.Fatal(err)};state["failedCommit"]=NewAtomicSessionStorage(target).StoreSession(context.Background(),[]byte("third"))!=nil;staged,_:=filepath.Glob(filepath.Join(filepath.Dir(path),".telegram-session-*"));state["stagedRemaining"]=len(staged);out["storage"]=state
 _=time.Time{};if err=json.NewEncoder(os.Stdout).Encode(out);err!=nil{t.Fatal(err)}
}
'''

# The disposable copy replaces only the SDK client constructor. Real gotd
# Auth.Status still decodes a typed SDK response, while the actual adapter owns
# configure/start/error/shutdown and authentication-before-policy ordering.
CONFIGURED_PROBE=r'''package PACKAGE
import("context";"encoding/json";"fmt";"io";"os";"path/filepath";"testing";"github.com/gotd/td/telegram";"github.com/gotd/td/telegram/auth";"github.com/gotd/td/tg";"github.com/gotd/td/tgerr";"github.com/gotd/td/bin")
var configuredAuth string
var configuredCallback string
var configuredCalls int
type configuredClient struct{api *tg.Client}
func probeNewClient(_ int,_ string,_ telegram.Options)*configuredClient{return &configuredClient{tg.NewClient(probeInvoker(func(input bin.Encoder)(bin.Encoder,error){
 if _,ok:=input.(*tg.UsersGetUsersRequest);!ok{return nil,fmt.Errorf("unexpected SDK request %T",input)};configuredCalls++
 switch configuredAuth{case "unauthorized":return nil,tgerr.New(401,"AUTH_KEY_UNREGISTERED");case "failure":return nil,fmt.Errorf("synthetic auth status failure")}
 return &tg.UserClassVector{Elems:[]tg.UserClass{&tg.User{ID:77}}},nil
}))}}
func(c *configuredClient)API()*tg.Client{return c.api}
func(c *configuredClient)Auth()*auth.Client{return auth.NewClient(c.api,nil,123456,"synthetic")}
func(c *configuredClient)Run(ctx context.Context,callback func(context.Context)error)error{err:=callback(ctx);if err!=nil{configuredCallback=err.Error()};return err}
func configuredWorkerAdapter(t *testing.T,state string){
 configuredAuth=state;configuredCallback="";configuredCalls=0
 if err:=RunMTProtoAdapter(context.Background(),os.Stdin,os.Stdout);err!=nil{t.Fatal(err)}
 receipt,err:=json.Marshal(map[string]any{"callback":configuredCallback,"calls":configuredCalls});if err!=nil{t.Fatal(err)}
 if err=os.WriteFile(filepath.Join(os.Getenv("HOME"),"callback.json"),receipt,0600);err!=nil{t.Fatal(err)}
}
func TestAuthorizedWorkerAdapter(t *testing.T){configuredWorkerAdapter(t,"authorized")}
func TestUnauthorizedWorkerAdapter(t *testing.T){configuredWorkerAdapter(t,"unauthorized")}
func TestFailureWorkerAdapter(t *testing.T){configuredWorkerAdapter(t,"failure")}
func TestConfiguredPeerProbe(t *testing.T){
 var queries []map[string]any;if err:=json.NewDecoder(os.Stdin).Decode(&queries);err!=nil{t.Fatal(err)};rows:=[]any{}
 for _,q:=range queries{configuredAuth=q["auth"].(string);configuredCallback="";configuredCalls=0
  input,send:=io.Pipe();receive,output:=io.Pipe();done:=make(chan error,1)
  go func(){done<-RunMTProtoAdapter(context.Background(),input,output);input.Close();output.Close()}()
  encoder,decoder:=json.NewEncoder(send),json.NewDecoder(receive);var configured,response map[string]any
  query:=map[string]any{"operation":"configure","apiId":123456,"apiHash":"synthetic","sessionFile":"owned-unused-session","chatId":q["raw"],"peer":q["peer"],"inputError":q["inputError"]}
  if err:=encoder.Encode(query);err!=nil{t.Fatal(err)};if err:=decoder.Decode(&configured);err!=nil{t.Fatal(err)}
  if configured["configured"]!=true{t.Fatal(configured)}
  if err:=encoder.Encode(map[string]string{"operation":"start"});err!=nil{t.Fatal(err)};if err:=decoder.Decode(&response);err!=nil{t.Fatal(err)}
  if err:=encoder.Encode(map[string]string{"operation":"shutdown"});err!=nil{t.Fatal(err)};send.Close();if err:=<-done;err!=nil{t.Fatal(err)};receive.Close()
  rows=append(rows,map[string]any{"callback":configuredCallback,"calls":configuredCalls,"response":response})
 };if err:=json.NewEncoder(os.Stdout).Encode(rows);err!=nil{t.Fatal(err)}
}
'''

def transport_probe(source,old,executable,queries):
 package='chatanalyzer' if old else 'mtproto'
 replacements={'PACKAGE':package,'HISTORY':'telegramHistoryRequest' if old else 'HistoryRequest','MESSAGES':'messagesFromHistory' if old else 'MessagesFromHistory','USER':'peerTelegramUserID' if old else 'UserID','WIRE':'(func() adapterMessage {item:=telegramMessageToAnalyzerMessage("",msg,time.Time{});return adapterMessage{ID:msg.ID,Date:msg.Date,SenderID:item.SenderID,ReplyToMessageID:item.ReplyToMessageID,Text:msg.Message}})()' if old else 'rawMessage(msg)','PEER_CALL':'p,key,err:=NewMTProtoCollector(MTProtoCollectorConfig{ChatID:descriptor}).resolvePeer(context.Background(),api)' if old else 'p,err:=ResolvePeer(context.Background(),api,adapterPeer{Kind:q.Kind,ID:q.ID,AccessHash:q.AccessHash,Username:q.Username});key:="";_=descriptor','UNAUTHORIZED':'ErrMTProtoSessionUnauthorized' if old else 'ErrSessionUnauthorized','ERRORCODE':'analyzerErrorCode' if old else 'ErrorCode'}
 text=PROBE
 for key,value in replacements.items():text=text.replace(key,value)
 probe=source/'internal'/package/'transport_parity_probe_test.go';probe.write_text(text)
 configured=source/'internal'/package/'configured_peer_probe_test.go';configured.write_text(CONFIGURED_PROBE.replace('PACKAGE',package))
 adapter=source/'internal'/package/('mtproto_adapter.go' if old else 'adapter.go');body=adapter.read_text()
 assert body.count('telegram.NewClient(')==1,'review changed SDK constructor boundary'
 adapter.write_text(body.replace('telegram.NewClient(','probeNewClient('))
 command(['go','test','-c','-vet=off','-o',str(executable),'./internal/'+package],cwd=source)
 result=command([str(executable),'-test.run=^TestTransportProbe$'],input=json.dumps(queries),text=True,timeout=10)
 return json.loads(result.splitlines()[0])

def main():
 global NATIVE
 prefix=network_deny();checks=0
 probe=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else ROOT/'rust/target/debug/examples/worker_probe'
 NATIVE=subprocess.Popen(prefix+[str(probe)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 with tempfile.TemporaryDirectory(prefix='satiksme-adapter-') as temporary:
  directory=Path(temporary);sources=[];executables=[]
  archive=command(['git','archive',BASELINE,'workloads/satiksme-bot','workloads/shared-go'],cwd=ROOT.parents[1])
  with tarfile.open(fileobj=io.BytesIO(archive)) as tar:tar.extractall(directory/'old',filter='data')
  sources.append(directory/'old/workloads/satiksme-bot')
  current=directory/'new/workloads/satiksme-bot';shutil.copytree(ROOT/'internal/mtproto',current/'internal/mtproto');shutil.copytree(ROOT/'cmd/mtproto-adapter',current/'cmd/mtproto-adapter')
  for name in ('go.mod','go.sum'):shutil.copy2(ROOT/name,current/name)
  sources.append(current)
  for i,source in enumerate(sources):
   executable=directory/('old-adapter' if i==0 else 'new-adapter');command(['go','build','-o',str(executable),'./cmd/mtproto-adapter'],cwd=source);executables.append(executable)
  cases=[(case,None) for case in ('eof','saved-eof','shutdown','sigterm','sigint','unexpected','bad-json','oversized','corrupt-session','blocked-eof','blocked-sigterm','blocked-sigint')]
  cases += [(case,None) for case in ('invalid-blocked-eof','invalid-blocked-sigterm','invalid-blocked-sigint','invalid-corrupt-session')]
  cases += [('rejected',change) for change in ({'operation':'start'},{'apiId':0},{'apiId':-1},{'apiHash':''},{'sessionFile':''},{'chatId':''})]
  cases += [('malformed',raw) for raw in ('PRIVATE invalid JSON\n','[]\n','"PRIVATE"\n','{"operation":3}\n','x'*(1<<20)+'\n')]
  for case,override in cases:
   results=[]
   for i,executable in enumerate(executables):
    fixture=directory/f'case-{checks}-{i}';fixture.mkdir();results.append(protocol(executable,prefix,fixture,case,override))
   assert results[0]==results[1],(case,results);checks+=1
  descriptors=["42"," -42 ","chat:-42","CHAT: 42","channel:-55:999","CHANNEL:55:-999","chat:0","chat:bad","channel:1:0","channel:1","channel:bad:2","-1000000000042","bad","@","https://t.me/","+42","00042","-1000000000000","-1000000000001","9223372036854775807","9223372036854775808","chat:-9223372036854775808","channel:-9223372036854775808:-9223372036854775808","channel:+55:+999","channel:55:999:1","chat:1_000","chat:0x20","chat:1e0","chat:١","\u0085CHAT:\u00a0-42\u3000","\ufeffchat:42","chat:42\x00",""," ","@group","@/group/","https://t.me/group/","http://t.me/@group/","t.me//group//","HTTPS://T.ME/group/","prefixT.Me/group/","https://t.me/http://t.me/t.me/@group/","https://t.me/ @group /","@雪","t.me////"]
  queries=[];parsed=[]
  for raw in descriptors:
   value=native('peer',descriptor=raw);parsed.append(value)
   for sdk in ('chat','channel','missing','user','error') if value.get('kind')=='username' else ('chat',):
    queries.append({'Raw':raw,'Kind':value.get('kind','invalid'),'ID':value.get('id',0),'AccessHash':value.get('accessHash',0),'Username':value.get('username',''),'SDK':sdk})
  old,new=[transport_probe(source,i==0,directory/f'probe-{i}',queries) for i,source in enumerate(sources)]
  for q,a,b in zip(queries,old['peers'],new['peers'],strict=True):
   value=native('peer',descriptor=q['Raw'])
   if 'error' in value:
    assert a.get('error')==value['error'] and b.get('error')=='invalid prepared Telegram peer' and b['calls']==0,(q,a,b,value)
    b['error']=value['error']
   elif not b['failed']:
    kind='chat' if 'chat' in b else 'channel';identifier=b[kind]
    b['key']=native('peer-key',response={'peer':{'kind':kind,'id':identifier}})
   assert a==b,(q,a,b)
  assert old==new,(old,new)
  configured_queries=[]
  for raw,value in zip(descriptors,parsed,strict=True):
   if raw and 'error' in value:
    for auth in ('authorized','unauthorized','failure'):
     configured_queries.append({'raw':raw,'peer':{'kind':'invalid'},'inputError':value['error'],'auth':auth})
  configured_results=[json.loads(command(prefix+[str(directory/f'probe-{i}'),'-test.run=^TestConfiguredPeerProbe$','-test.timeout=10s'],input=json.dumps(configured_queries),text=True,timeout=12).splitlines()[0]) for i in range(2)]
  assert configured_results[0]==configured_results[1],('configured policy error/authentication priority changed',configured_queries,configured_results)
  for query,row in zip(configured_queries,configured_results[1],strict=True):
   expected=query['inputError'] if query['auth']=='authorized' else 'synthetic auth status failure' if query['auth']=='failure' else 'Telegram account session is not authorized'
   assert row['callback']==expected and row['calls']==1,(query,row)
   assert row['response']=={'error':'telegram collection failed','code':'session_unauthorized' if query['auth']=='unauthorized' else 'processing_failed'},(query,row)
  malformed=[{'raw':'chat:42','peer':{'kind':'invalid'},'inputError':'','auth':'authorized'}]
  malformed_result=json.loads(command(prefix+[str(directory/'probe-1'),'-test.run=^TestConfiguredPeerProbe$','-test.timeout=10s'],input=json.dumps(malformed),text=True,timeout=12).splitlines()[0])
  assert malformed_result==[{'callback':'invalid prepared Telegram peer','calls':1,'response':{'error':'telegram collection failed','code':'processing_failed'}}],malformed_result
  # Exercise the actual Collector configure payload as well as the Go owner.
  # Failure occurs before any database/model request; all networking is denied.
  key=directory/'key.pem';command(['openssl','genrsa','-out',str(key),'2048']);key.chmod(0o600)
  for auth,expected in (('Authorized','invalid Telegram channel id'),('Unauthorized','Telegram account session is not authorized'),('Failure','synthetic auth status failure')):
   home=directory/('worker-'+auth);home.mkdir(mode=0o700)
   adapter=home/'adapter';adapter.write_text(f'#!/bin/sh\nexec "{directory / "probe-1"}" -test.run=^Test{auth}WorkerAdapter$ -test.timeout=5s\n');adapter.chmod(0o755)
   environment=env('http://127.0.0.1:1','owned-unused-database',key)|{'HOME':str(home),'SATIKSME_CHAT_ANALYZER_CHAT_ID':'channel:bad:0','SATIKSME_CHAT_ANALYZER_SESSION_FILE':str(home/'session'),'SATIKSME_MTPROTO_EXECUTABLE':str(adapter)}
   result=json.loads(command(prefix+[str(probe)],input=json.dumps({'operation':'collect','now':'2026-09-30T00:00:00Z'})+'\n',text=True,env=environment,timeout=8))
   assert result=={'error':'Telegram account session is not authorized' if auth=='Unauthorized' else 'Telegram collection failed'},(auth,result)
   assert json.loads((home/'callback.json').read_text())=={'callback':expected,'calls':1},auth
   assert not (home/'session').exists() and (home/'callback.json').stat().st_mode&0o777==0o600
  for response in ({},{'peer':{}},{'peer':{'kind':'user','id':42}},{'peer':{'kind':'chat','id':'42'}},{'peer':{'kind':'chat','id':9223372036854775808}}):
   assert native('peer-key',response=response)=={'error':'Telegram adapter did not resolve checkpoint identity'},response
  for kind in ('chat','channel'):
   for identifier in (0,-9223372036854775808,9223372036854775807):
    assert native('peer-key',response={'peer':{'kind':kind,'id':identifier}})==f'{kind}:{identifier}'
  assert new['users']==[0,42,0,0]
  assert new['codes']==['','session_unauthorized','timeout','canceled','timeout','session_unauthorized','model_rate_limited','processing_failed']
  assert new['storage']=={'missing':True,'emptyRejected':True,'afterEmpty':'first','atomicReplacement':True,'mode':0o600,'loaded':'second','securedRead':0o600,'failedCommit':True,'stagedRemaining':0}
  for min_id,limit,offset,minimum,bounded,add in new['requests']:
   wanted=25 if limit<=0 else min(limit,100)
   assert (offset,minimum,bounded,add)==((min_id,min_id,wanted,-wanted) if min_id>0 else (0,0,wanted,0))
  expected=[{'id':106,'date':0,'senderId':0,'replyToMessageId':0,'text':''},{'id':107,'date':0,'senderId':0,'replyToMessageId':0,'text':''},{'id':108,'date':123,'senderId':42,'replyToMessageId':7,'text':'synthetic text'}]
  assert new['history']==[expected,expected,expected,[]]
  print(json.dumps({'passedProtocolCases':checks,'baseline':BASELINE,'transportFixtures':'peer/history/identity/error/atomic session','network':'verified operating-system denial','liveTelegramRequests':0,'nativeDescriptorSDKComparisons':len(queries),'nativeCheckpointControls':11,'authBeforeInvalidDescriptor':True,'configuredPolicyAuthControls':len(configured_queries),'malformedPreparedPeerControls':1,'actualCollectorPolicyControls':3}))
 NATIVE.stdin.close();NATIVE.stdin=None;stdout,stderr=NATIVE.communicate(timeout=3);assert not stdout and not stderr and NATIVE.returncode==0
if __name__=='__main__':
 try:main()
 finally:
  if NATIVE is not None and NATIVE.poll() is None:
   NATIVE.kill();NATIVE.wait()
