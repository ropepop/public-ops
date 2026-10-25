#!/usr/bin/env python3
"""Current MTProto protocol and storage, with all networking denied."""
import json,os,select,shutil,signal,socket,subprocess,sys,tempfile
from pathlib import Path
from effects_compat import env
ROOT=Path(__file__).resolve().parents[1]
PRIVATE=('SYNTHETIC-PRIVATE-CONFIG','SYNTHETIC-PRIVATE-SESSION','999888777')
def owner(probe, prefix, query, environment=None):
 return json.loads(command(prefix+[str(probe),'-test.run=^TestCollectorProbe$'],input=json.dumps(query)+'\n',text=True,env=environment,timeout=8))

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
 query['peer']={'kind':'invalid'} if invalid else {'kind':'channel','id':55,'accessHash':999888777}
 query['inputError']='invalid Telegram channel id' if invalid else ''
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

# Disposable package-local probes call current private owners without adding
# a production export or injection boundary.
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
 switch q.SDK{case "error":return nil,fmt.Errorf("synthetic SDK failure");case "user":return &tg.ContactsResolvedPeer{Peer:&tg.PeerUser{UserID:77}},nil;case "missing":return &tg.ContactsResolvedPeer{Peer:&tg.PeerChannel{ChannelID:55}},nil;case "channel":return &tg.ContactsResolvedPeer{Peer:&tg.PeerChannel{ChannelID:55},Chats:[]tg.ChatClass{&tg.Channel{ID:54,AccessHash:1,Photo:&tg.ChatPhotoEmpty{}},&tg.Channel{ID:55,AccessHash:999,Photo:&tg.ChatPhotoEmpty{}}}},nil;default:return &tg.ContactsResolvedPeer{Peer:&tg.PeerChat{ChatID:42}},nil}}))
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

def transport_probe(source,executable,queries,prefix):
 package='mtproto'
 replacements={'PACKAGE':package,'HISTORY':'HistoryRequest','MESSAGES':'MessagesFromHistory','USER':'UserID','WIRE':'rawMessage(msg)','PEER_CALL':'p,err:=ResolvePeer(context.Background(),api,adapterPeer{Kind:q.Kind,ID:q.ID,AccessHash:q.AccessHash,Username:q.Username});key:="";_=descriptor','UNAUTHORIZED':'ErrSessionUnauthorized','ERRORCODE':'ErrorCode'}
 text=PROBE
 for key,value in replacements.items():text=text.replace(key,value)
 probe=source/'internal'/package/'transport_parity_probe_test.go';probe.write_text(text)
 configured=source/'internal'/package/'configured_peer_probe_test.go';configured.write_text(CONFIGURED_PROBE.replace('PACKAGE',package))
 adapter=source/'internal'/package/'adapter.go';body=adapter.read_text()
 assert body.count('telegram.NewClient(')==1,'review changed SDK constructor boundary'
 adapter.write_text(body.replace('telegram.NewClient(','probeNewClient('))
 command(['go','test','-c','-vet=off','-o',str(executable),'./internal/'+package],cwd=source)
 result=command(prefix+[str(executable),'-test.run=^TestTransportProbe$'],input=json.dumps(queries),text=True,timeout=10)
 return json.loads(result.splitlines()[0])

def main():
 from build_probes import build
 probe=build('collector');prefix=network_deny();checks=0
 with tempfile.TemporaryDirectory(prefix='satiksme-adapter-') as temporary:
  directory=Path(temporary).resolve()
  source=directory/'source';shutil.copytree(ROOT/'internal/mtproto',source/'internal/mtproto');shutil.copytree(ROOT/'cmd/mtproto-adapter',source/'cmd/mtproto-adapter')
  for name in ('go.mod','go.sum'):shutil.copy2(ROOT/name,source/name)
  executable=directory/'adapter';command(['go','build','-mod=readonly','-o',str(executable),'./cmd/mtproto-adapter'],cwd=source)
  cases=[(case,None) for case in ('eof','saved-eof','shutdown','sigterm','sigint','unexpected','bad-json','oversized','corrupt-session','blocked-eof','blocked-sigterm','blocked-sigint')]
  cases += [(case,None) for case in ('invalid-blocked-eof','invalid-blocked-sigterm','invalid-blocked-sigint','invalid-corrupt-session')]
  cases += [('rejected',change) for change in ({'operation':'start'},{'apiId':0},{'apiId':-1},{'apiHash':''},{'sessionFile':''},{'chatId':''})]
  cases += [('malformed',raw) for raw in ('PRIVATE invalid JSON\n','[]\n','"PRIVATE"\n','{"operation":3}\n','x'*(1<<20)+'\n')]
  for case,override in cases:
   fixture=directory/f'case-{checks}';fixture.mkdir();protocol(executable,prefix,fixture,case,override);checks+=1
  descriptors=[
   ('42',{'kind':'chat','id':42}),(' -42 ',{'kind':'chat','id':42}),('chat:-42',{'kind':'chat','id':42}),('CHAT: 42',{'kind':'chat','id':42}),
   ('channel:-55:999',{'kind':'channel','id':55,'accessHash':999}),('CHANNEL:55:-999',{'kind':'channel','id':55,'accessHash':-999}),
   ('+42',{'kind':'chat','id':42}),('00042',{'kind':'chat','id':42}),('-1000000000000',{'kind':'chat','id':1000000000000}),
   ('channel:+55:+999',{'kind':'channel','id':55,'accessHash':999}),('\u0085CHAT:\u00a0-42\u3000',{'kind':'chat','id':42}),
   ('chat:0',{'error':'invalid Telegram chat descriptor'}),('chat:bad',{'error':'invalid Telegram chat descriptor'}),
   ('channel:1:0',{'error':'invalid Telegram channel access hash'}),('channel:1',{'error':'channel descriptor must be channel:<id>:<accessHash>'}),
   ('channel:55:999:1',{'error':'channel descriptor must be channel:<id>:<accessHash>'}),('channel:bad:2',{'error':'invalid Telegram channel id'}),
   ('9223372036854775808',{'error':'unsupported Telegram chat descriptor'}),
   ('-1000000000042',{'error':'telegram supergroup/channel numeric ids need channel:<id>:<accessHash> from the session setup command'}),
   ('bad',{'error':'unsupported Telegram chat descriptor'}),('',{'error':'unsupported Telegram chat descriptor'}),(' ',{'error':'unsupported Telegram chat descriptor'}),
   ('chat:1_000',{'error':'invalid Telegram chat descriptor'}),('chat:0x20',{'error':'invalid Telegram chat descriptor'}),('chat:1e0',{'error':'invalid Telegram chat descriptor'}),
   ('chat:١',{'error':'invalid Telegram chat descriptor'}),('\ufeffchat:42',{'error':'unsupported Telegram chat descriptor'}),('chat:42\x00',{'error':'invalid Telegram chat descriptor'}),
   ('@',{'error':'telegram username is empty'}),('https://t.me/',{'error':'telegram username is empty'}),('t.me////',{'error':'telegram username is empty'}),
   ('@group',{'kind':'username','username':'group'}),('@/group/',{'kind':'username','username':'group'}),('https://t.me/group/',{'kind':'username','username':'group'}),
   ('http://t.me/@group/',{'kind':'username','username':'group'}),('t.me//group//',{'kind':'username','username':'group'}),('@雪',{'kind':'username','username':'雪'})]
  queries=[]
  for raw,expected in descriptors:
   value=owner(probe,prefix,{'operation':'peer','descriptor':raw});assert value==expected,(raw,value,expected)
   for sdk in ('chat','channel','missing','user','error') if expected.get('kind')=='username' else ('chat',):
    queries.append({'Raw':raw,'Kind':expected.get('kind','invalid'),'ID':expected.get('id',0),'AccessHash':expected.get('accessHash',0),'Username':expected.get('username',''),'SDK':sdk})
  sdk_probe=directory/'sdk-probe';new=transport_probe(source,sdk_probe,queries,prefix)
  for q,row in zip(queries,new['peers'],strict=True):
   expected={'key':'','failed':False,'username':'','calls':0}
   if q['Kind']=='chat':expected['chat']=q['ID']
   elif q['Kind']=='channel':expected.update(channel=q['ID'],hash=q['AccessHash'])
   elif q['Kind']=='invalid':expected.update(failed=True,error='invalid prepared Telegram peer')
   else:
    expected.update(username=q['Username'],calls=1)
    if q['SDK']=='chat':expected['chat']=42
    elif q['SDK']=='channel':expected.update(channel=55,hash=999)
    else:expected.update(failed=True,error={'missing':'resolved Telegram channel without an access hash','user':'Telegram descriptor did not resolve to a group or channel','error':'synthetic SDK failure'}[q['SDK']])
   assert row==expected,(q,row,expected)
  # ResolvePeer also rejects malformed prepared data without invoking the SDK.
  invalid_prepared=[{'Kind':'chat','ID':0},{'Kind':'channel','ID':0,'AccessHash':999},{'Kind':'channel','ID':55,'AccessHash':0},{'Kind':'username','Username':''},{'Kind':'user','ID':42}]
  result=command(prefix+[str(sdk_probe),'-test.run=^TestTransportProbe$'],input=json.dumps(invalid_prepared),text=True,timeout=10)
  assert json.loads(result.splitlines()[0])['peers']==[{'key':'','failed':True,'username':'','calls':0,'error':'invalid prepared Telegram peer'}]*len(invalid_prepared)
  configured_queries=[{'raw':raw,'peer':{'kind':'invalid'},'inputError':value['error'],'auth':auth} for raw,value in descriptors if raw and 'error'in value for auth in ('authorized','unauthorized','failure')]
  result=command(prefix+[str(sdk_probe),'-test.run=^TestConfiguredPeerProbe$','-test.timeout=10s'],input=json.dumps(configured_queries),text=True,timeout=12)
  for query,row in zip(configured_queries,json.loads(result.splitlines()[0]),strict=True):
   expected=query['inputError'] if query['auth']=='authorized' else 'synthetic auth status failure' if query['auth']=='failure' else 'Telegram account session is not authorized'
   assert row=={'callback':expected,'calls':1,'response':{'error':'telegram collection failed','code':'session_unauthorized' if query['auth']=='unauthorized' else 'processing_failed'}},(query,row)
  malformed=[{'raw':'chat:42','peer':{'kind':'invalid'},'inputError':'','auth':'authorized'}]
  result=command(prefix+[str(sdk_probe),'-test.run=^TestConfiguredPeerProbe$','-test.timeout=10s'],input=json.dumps(malformed),text=True,timeout=12)
  assert json.loads(result.splitlines()[0])==[{'callback':'invalid prepared Telegram peer','calls':1,'response':{'error':'telegram collection failed','code':'processing_failed'}}]
  key=directory/'key.pem';command(['openssl','genrsa','-out',str(key),'2048']);key.chmod(0o600)
  for auth,expected in (('Authorized','invalid Telegram channel id'),('Unauthorized','Telegram account session is not authorized'),('Failure','synthetic auth status failure')):
   home=directory/('worker-'+auth);home.mkdir(mode=0o700)
   adapter=home/'adapter';adapter.write_text(f'#!/bin/sh\nexec "{sdk_probe}" -test.run=^Test{auth}WorkerAdapter$ -test.timeout=5s\n');adapter.chmod(0o755)
   environment=env('http://127.0.0.1:1','owned-unused-database',key)|{'HOME':str(home),'SATIKSME_CHAT_ANALYZER_CHAT_ID':'channel:bad:0','SATIKSME_CHAT_ANALYZER_SESSION_FILE':str(home/'session')}
   result=owner(probe,prefix,{'operation':'collect','executable':str(adapter)},environment)
   assert result=={'error':'Telegram account session is not authorized' if auth=='Unauthorized' else 'Telegram collection failed','calls':[]},(auth,result)
   assert json.loads((home/'callback.json').read_text())=={'callback':expected,'calls':1},auth
   assert not (home/'session').exists() and (home/'callback.json').stat().st_mode&0o777==0o600
  responses=[{}, {'peer':{}},{'peer':{'kind':'user','id':42}},{'peer':{'kind':'chat','id':'42'}},{'peer':{'kind':'chat','id':9223372036854775808}}]
  responses += [{'peer':{'kind':kind,'id':identifier}} for kind in ('chat','channel') for identifier in (0,-9223372036854775808,9223372036854775807)]
  for i,response in enumerate(responses):
   home=directory/f'checkpoint-{i}';home.mkdir(mode=0o700);adapter=home/'adapter'
   adapter.write_text('#!'+sys.executable+'\nimport json,sys\nfor line in sys.stdin:\n q=json.loads(line);op=q["operation"]\n row={"configured":True} if op=="configure" else '+repr(response)+' if op=="start" else {"messages":[{"id":1,"text":""}]} if op=="history" else {"finished":True}\n print(json.dumps(row),flush=True)\n');adapter.chmod(0o755)
   environment=env('http://127.0.0.1:1','owned-unused-database',key)|{'HOME':str(home),'SATIKSME_CHAT_ANALYZER_CHAT_ID':'chat:42','SATIKSME_CHAT_ANALYZER_SESSION_FILE':str(home/'session')}
   result=owner(probe,prefix,{'operation':'collect','executable':str(adapter)},environment)
   if i<5:assert result=={'error':'Telegram adapter did not resolve checkpoint identity','calls':[]},(response,result)
   else:
    peer=response['peer'];identity=f'{peer["kind"]}:{peer["id"]}'
    assert result=={'calls':[[identity]],'value':{'messages':[],'checkpointMessageIds':{identity:1},'skippedStale':0}},(response,result)
  assert new['users']==[0,42,0,0]
  assert new['codes']==['','session_unauthorized','timeout','canceled','timeout','session_unauthorized','model_rate_limited','processing_failed']
  assert new['storage']=={'missing':True,'emptyRejected':True,'afterEmpty':'first','atomicReplacement':True,'mode':0o600,'loaded':'second','securedRead':0o600,'failedCommit':True,'stagedRemaining':0}
  for min_id,limit,offset,minimum,bounded,add in new['requests']:
   wanted=25 if limit<=0 else min(limit,100)
   assert (offset,minimum,bounded,add)==((min_id,min_id,wanted,-wanted) if min_id>0 else (0,0,wanted,0))
  expected=[{'id':106,'date':0,'senderId':0,'replyToMessageId':0,'text':''},{'id':107,'date':0,'senderId':0,'replyToMessageId':0,'text':''},{'id':108,'date':123,'senderId':42,'replyToMessageId':7,'text':'synthetic text'}]
  assert new['history']==[expected,expected,expected,[]]
  print(json.dumps({'passedProtocolCases':checks,'descriptorCases':len(descriptors),'SDKCases':len(queries)+len(invalid_prepared),'checkpointCases':len(responses),'authPolicyCases':len(configured_queries)+4,'network':'verified operating-system denial','liveTelegramRequests':0}))
if __name__=='__main__':main()
