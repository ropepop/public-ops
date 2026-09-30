// Real sockets protect deadlines that HTTP response mocks cannot exercise.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {connect} from 'node:net';
import {createServer,request} from 'node:http';
import {setTimeout as delay} from 'node:timers/promises';
import {WebSocketServer} from 'ws';
const port=9365,base=`http://127.0.0.1:${port}`;
const upstream=createServer(),ws=new WebSocketServer({server:upstream});
await new Promise(yes=>upstream.listen(0,'127.0.0.1',yes));
const child=spawn(process.env.TUVUMA_SERVER_BINARY||'./target/debug/tuvuma-server',[],{env:{...process.env,HOST:'127.0.0.1',PORT:String(port),SPACETIME_URL:`http://127.0.0.1:${upstream.address().port}`,SPACETIME_DATABASE:'tuvuma-transport-test',OIDC_CLIENT_ID:'',PUBLIC_ORIGIN:'',COOKIE_SECRET:'',MEDIA_UPLOAD_TOKEN:''},stdio:'pipe'});
const sockets=[];
let output='';child.stdout.on('data',b=>output+=b);child.stderr.on('data',b=>output+=b);
function socket(request){const client=connect(port,'127.0.0.1',()=>client.write(request));sockets.push(client);client.on('error',()=>{});client.on('data',()=>{});return client;}
async function boundedClose(client,label){const start=performance.now();await new Promise((yes,no)=>{const timer=setTimeout(()=>no(new Error(`${label} remained open beyond 17 seconds`)),17000);client.once('close',()=>{clearTimeout(timer);yes();});});assert(performance.now()-start<17000,label);}
try{
  for(let n=0;n<100;n++){try{const response=await fetch(base+'/api/session');if(response.ok)break;}catch{}await delay(50);if(n===99)throw new Error(output);}
  assert.equal((await fetch(base+'/api/events')).status,404,'Plain HTTP cannot open the event stream');
  const slowHeaders=socket('GET /api/session HTTP/1.1\r\nHost: 127.0.0.1\r\n');
  const slowBody=socket(`POST /api/action HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\nOrigin: ${base}\r\nContent-Type: application/json\r\nContent-Length: 100\r\nConnection: close\r\n\r\n{`);
  await Promise.all([boundedClose(slowHeaders,'Incomplete headers'),boundedClose(slowBody,'Incomplete body')]);
  assert.equal((await fetch(base+'/api/session')).status,200,'Timeouts must leave the listener usable');
  // A socket accepts the database handshake but withholds the identity reply.
  // Aborting the browser request must release that otherwise orphaned upstream.
  const connected=new Promise(yes=>ws.once('connection',yes));
  const abandoned=request(base+'/api/session',{method:'POST',headers:{Origin:base,'Content-Type':'application/json'}});abandoned.on('error',()=>{});abandoned.end(JSON.stringify({adult:true,language:'lv'}));
  const upstreamSocket=await Promise.race([connected,delay(5000).then(()=>{throw Error('Database handshake was never opened');})]);
  const closed=new Promise((yes,no)=>{const timer=setTimeout(()=>no(new Error('Aborted request retained its upstream connection')),12000);upstreamSocket.once('close',()=>{clearTimeout(timer);yes();});});abandoned.destroy();await closed;assert.equal(ws.clients.size,0);
  // This v2 BSATN peer acknowledges identity but withholds SubscribeApplied.
  // Canceling an HTTP read must unsubscribe the same pending query set.
  let subscribed,unsubscribed,subscriptionSocket;
  const subscription=new Promise(yes=>subscribed=yes),unsubscribe=new Promise(yes=>unsubscribed=yes);
  ws.once('connection',client=>{
    subscriptionSocket=client;
    const token=Buffer.from('disposable-token'),length=Buffer.alloc(4);length.writeUInt32LE(token.length);
    client.send(Buffer.concat([Buffer.from([0,0]),Buffer.alloc(32,1),Buffer.alloc(16,2),length,token]));
    client.on('message',data=>{if(data[0]===0)subscribed(data);if(data[0]===1)unsubscribed(data);});
  });
  const pendingRead=request(base+'/api/session',{headers:{Cookie:'tuvuma_session=disposable-token'}});pendingRead.on('error',()=>{});pendingRead.end();
  const selected=await Promise.race([subscription,delay(5000).then(()=>{throw Error('Snapshot subscription was never opened');})]);pendingRead.destroy();
  const removed=await Promise.race([unsubscribe,delay(12000).then(()=>{throw Error('Aborted read retained its pending subscription');})]);
  assert.equal(removed.length,10);assert.deepEqual(removed.subarray(5,9),selected.subarray(5,9),'Cancellation must remove the same query set');subscriptionSocket.close();
  const pending=socket(`POST /api/action HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\nOrigin: ${base}\r\nContent-Length: 100\r\n\r\n{`);
  await new Promise(yes=>pending.once('connect',yes));
  const start=performance.now();const exit=new Promise((yes,no)=>{const timer=setTimeout(()=>no(new Error('SIGTERM exceeded the three-second stop budget')),4000);child.once('exit',(code,signal)=>{clearTimeout(timer);assert.equal(code,0);assert.equal(signal,null);yes();});});child.kill('SIGTERM');await exit;assert(performance.now()-start<3500,'Busy connection cannot stall shutdown');
  console.log('PASS: real incomplete headers/body expire, listener stays usable, canceled connection/subscription setup releases upstream resources, SIGTERM with an active request finishes within three seconds.');
}finally{for(const client of sockets)client.destroy();for(const client of ws.clients)client.terminate();ws.close();upstream.close();if(child.exitCode===null)child.kill('SIGKILL');}
