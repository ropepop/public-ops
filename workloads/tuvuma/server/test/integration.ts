// Real HTTP and SpacetimeDB boundary test. Never runs against Maincloud.
import assert from 'node:assert/strict';
import {spawn,execFileSync} from 'node:child_process';
import {randomUUID} from 'node:crypto';
import {setTimeout as delay} from 'node:timers/promises';
import sharp from 'sharp';
import {WebSocket} from 'ws';
import {DbConnection} from '../src/module_bindings/index';

const db=process.env.SPACETIME_URL||'http://127.0.0.1:9350';
const name=`tuvuma-test-${randomUUID()}`;
assert(['127.0.0.1','localhost'].includes(new URL(db).hostname),'Integration test requires loopback database');
execFileSync('spacetime',['publish',name,'--server',db,'--bin-path','../spacetimedb/target/wasm32-unknown-unknown/release/tuvuma.opt.wasm','--yes','--delete-data=never'],{stdio:'pipe'});
const port=9361,base=`http://127.0.0.1:${port}`;
type Client={conn:DbConnection,token:string};
const connections:DbConnection[]=[];
const sockets:WebSocket[]=[];
async function connect(token?:string):Promise<Client>{return new Promise((yes,no)=>{DbConnection.builder().withUri(db).withDatabaseName(name).withToken(token).withCompression('none').onConnect((conn,_id,token)=>{connections.push(conn);yes({conn,token});}).onConnectError((_ctx,e)=>no(e)).build();});}
async function subscription(c:DbConnection,table:string){let handle:any;await new Promise<void>((yes,no)=>{handle=c.subscriptionBuilder().onApplied(()=>yes()).onError(ctx=>no(ctx.event)).subscribe(`SELECT * FROM ${table}`);});return handle;}
const uploader=await connect();
const measuredStart=performance.now(),measure=process.env.TUVUMA_MEASURE==='1';
let readyMs=0,coldGuestMs=0,coldProcess='';
const processSample=()=>execFileSync('ps',['-p',String(server.pid),'-o','rss=','-o','time='],{encoding:'utf8'}).trim();
const server=spawn(process.env.TUVUMA_SERVER_BINARY||'./target/debug/tuvuma-server',[],{cwd:process.cwd(),env:{...process.env,PORT:String(port),HOST:'127.0.0.1',SPACETIME_URL:db,SPACETIME_DATABASE:name,MEDIA_UPLOAD_TOKEN:uploader.token,OIDC_CLIENT_ID:'',PUBLIC_ORIGIN:'',COOKIE_SECRET:''},stdio:['ignore','pipe','pipe']});
let output='';server.stdout.on('data',b=>output+=b);server.stderr.on('data',b=>output+=b);
async function api(cookie:string,path:string,data?:unknown,headers:Record<string,string>={}){const r=await fetch(base+path,{method:data===undefined?'GET':'POST',headers:{...(cookie?{Cookie:cookie}:{}),...(data===undefined?{}:{'Content-Type':'application/json',Origin:base}),...headers},body:data===undefined?undefined:JSON.stringify(data)});const value=await r.json();return {r,value};}
async function guest(){const{r,value}=await api('','/api/session',{adult:true,language:'lv'});assert.equal(r.status,200,JSON.stringify(value));return {cookie:r.headers.getSetCookie()[0].split(';')[0],id:value.profile.id};}
async function act(cookie:string,type:string,args:Record<string,unknown>={}){return api(cookie,'/api/action',{type,...args});}
let a:Awaited<ReturnType<typeof guest>>|undefined,b:Awaited<ReturnType<typeof guest>>|undefined,c:Awaited<ReturnType<typeof guest>>|undefined;
try{
  for(let n=0;n<80;n++){try{const r=await fetch(base+'/healthz');if(r.ok)break;}catch{}await delay(100);if(n===79)throw new Error(`Server unavailable: ${output}`);}
  if(measure){readyMs=performance.now()-measuredStart;coldProcess=processSample();}
  assert.equal((await api('','/api/session',{adult:false})).r.status,400);
  const guestStart=performance.now();a=await guest();coldGuestMs=performance.now()-guestStart;b=await guest();c=await guest();
  const alice=await connect(a.cookie.split('=')[1]);const bob=await connect(b.cookie.split('=')[1]);
  execFileSync('spacetime',['call',name,'configure',alice.conn.identity!.toHexString(),uploader.conn.identity!.toHexString(),'""','""','--server',db],{stdio:'pipe'});
  // Older clients send default coordinates with profile edits; these must never count as a location choice.
  for(const[user,label]of[[a,'Alice synthetic'],[b,'Bob synthetic'],[c,'Cara synthetic']] as const){assert.equal((await act(user.cookie,'profile',{name:label,age:29,bio:'Synthetic verification',interests:['Coffee'],language:'lv',lat:56.951234,lng:24.113456})).r.status,200);}
  let snap=(await api(a.cookie,'/api/snapshot')).value;
  assert(!snap.profiles.some((p:any)=>p.id===b!.id),'Naming a profile must not fabricate a discoverable location');
  assert.equal(snap.me.locationSet,false);assert.equal(snap.me.locationSource,'');assert.equal(snap.me.locationUpdatedAt,0);
  assert.equal((await act(c.cookie,'profile',{name:'Cara synthetic',age:29,bio:'Synthetic verification',interests:['Coffee'],language:'lv'})).r.status,200,'Ordinary profile edits do not require coordinates');
  assert.equal((await act(a.cookie,'location',{lat:56.961234,lng:24.123456,source:'guessed'})).value.error,'invalid_location_source');
  assert.equal((await act(a.cookie,'location',{lat:40,lng:24.1,source:'device'})).value.error,'location_outside_latvia');
  assert.equal((await api(a.cookie,'/api/snapshot')).value.me.locationSet,false,'Rejected location must leave metadata unset');
  for(const[user,source]of[[a,'device'],[b,'city'],[c,'map']] as const){assert.equal((await act(user.cookie,'location',{lat:56.961234,lng:24.123456,source})).r.status,200);}
  snap=(await api(a.cookie,'/api/snapshot')).value;
  assert.equal(snap.me.lat,56.96);assert.equal(snap.me.lng,24.12);assert.equal(snap.me.locationSet,true);assert.equal(snap.me.locationSource,'device');assert(snap.me.locationUpdatedAt>0);
  const locatedBob=snap.profiles.find((p:any)=>p.id===b!.id);assert(locatedBob);assert.equal(locatedBob.locationSet,true);assert(!('locationSource' in locatedBob));assert(!('locationUpdatedAt' in locatedBob));
  const locationUpdatedAt=snap.me.locationUpdatedAt;
  assert.equal((await act(a.cookie,'profile',{name:'Alice edited elsewhere',age:29,bio:'Synthetic verification',interests:['Coffee'],language:'lv',lat:56.95,lng:24.11})).r.status,200);
  snap=(await api(a.cookie,'/api/snapshot')).value;
  assert.equal(snap.me.lat,56.96);assert.equal(snap.me.lng,24.12);assert.equal(snap.me.locationUpdatedAt,locationUpdatedAt,'Stale profile edit must not move location or rewrite its confirmation');
  const persistedLocation=()=>execFileSync('spacetime',['sql',name,`SELECT id FROM profile_location WHERE id = '${a!.id}'`,'--server',db],{encoding:'utf8',stdio:['ignore','pipe','pipe']});
  assert(persistedLocation().includes(a.id),'Chosen location metadata must exist durably');
  const unicodeName='Я'.repeat(60),unicodeInterest='Ļ'.repeat(40);
  const localized=await act(a.cookie,'profile',{name:unicodeName,age:29,bio:'Vārdi ar garumzīmēm un кириллица',interests:[unicodeInterest],language:'ru'});
  assert.equal(localized.r.status,200,`Supported-language text within character limits must be accepted: ${localized.value.error}`);
  const localizedProfile=(await api(a.cookie,'/api/snapshot')).value.me;
  assert.equal(localizedProfile.name,unicodeName);assert.deepEqual(localizedProfile.interests,[unicodeInterest]);
  assert.equal((await act(a.cookie,'favorite',{target:b.id,enabled:true})).r.status,200);
  assert((await api(a.cookie,'/api/snapshot')).value.favorites.includes(b.id));
  const wrongOrigin=await act(a.cookie,'profile',{name:'bad'});assert.equal(wrongOrigin.r.status,400);
  const csrf=await api(a.cookie,'/api/action',{type:'deleteAccount'},{Origin:'https://attacker.invalid'});assert.equal(csrf.r.status,403);
  const privateRead=await fetch(`${db}/v1/database/${name}/sql`,{method:'POST',headers:{Authorization:`Bearer ${alice.token}`,'Content-Type':'text/plain'},body:'SELECT * FROM profile'});assert(!privateRead.ok,'Raw private table must be inaccessible');
  const png=await sharp({create:{width:256,height:256,channels:3,background:'#af3151'}}).png().toBuffer();
  // Compare real upload/download output against the previous Sharp pipeline, including metadata privacy.
  const pixels=(width:number,height:number,alpha=false)=>{const channels=alpha?4:3,raw=Buffer.alloc(width*height*channels);for(let y=0;y<height;y++)for(let x=0;x<width;x++){const i=(y*width+x)*channels;raw[i]=x*255/width;raw[i+1]=y*255/height;raw[i+2]=(x+y)%256;if(alpha)raw[i+3]=x*255/width;}return sharp(raw,{raw:{width,height,channels:channels as 3|4}});};
  const imageCases=[
    ['rotated-jpeg',await pixels(83,151).withMetadata({orientation:6}).jpeg().toBuffer(),'image/jpeg'],
    ['large-jpeg',await pixels(2049,1027).jpeg().toBuffer(),'image/jpeg'],
    ['large-rotated-jpeg',await pixels(2049,1027).withMetadata({orientation:8}).jpeg().toBuffer(),'image/jpeg'],
    ['small-alpha',await pixels(31,17,true).png().toBuffer(),'image/png'],
    ['profile-cmyk',await pixels(241,129).toColourspace('cmyk').withMetadata().jpeg().toBuffer(),'image/jpeg'],
    ['profile-p3',await pixels(347,213).withIccProfile('p3').png().toBuffer(),'image/png'],
    ['sixteen-bit',await pixels(117,83).toColourspace('rgb16').png().toBuffer(),'image/png'],
    ['mirrored-jpeg',await pixels(127,83).withMetadata({orientation:5}).jpeg().toBuffer(),'image/jpeg'],
    ['webp',await pixels(1801,911).webp().toBuffer(),'image/webp']
  ] as const;
  const parity=[] as {name:string,exact:boolean,mean:number,max:number}[];
  for(const[label,input,type]of imageCases){
    const response:Response=await fetch(base+'/api/media?private=1',{method:'POST',headers:{Cookie:a.cookie,Origin:base,'Content-Type':type},body:input});const item=await response.json();assert.equal(response.status,200,label+': '+JSON.stringify(item));
    for(const thumb of [false,true]){
      const reply:Response=await fetch(base+`/api/media/${item.id}${thumb?'?thumb=1':''}`,{headers:{Cookie:a.cookie}});assert.equal(reply.status,200);const actual=Buffer.from(await reply.arrayBuffer());
      const expected=await (thumb?sharp(input).rotate().resize(192,192,{fit:'cover'}).webp({quality:60}):sharp(input).rotate().resize({width:1600,height:1600,fit:'inside',withoutEnlargement:true}).webp({quality:78})).toBuffer();
      const metadata=await sharp(actual).metadata(),expectedMetadata=await sharp(expected).metadata();assert.equal(metadata.width,expectedMetadata.width,label);assert.equal(metadata.height,expectedMetadata.height,label);assert.equal(metadata.format,'webp');assert(!metadata.exif&&!metadata.icc&&!metadata.xmp&&!metadata.iptc&&!metadata.orientation,`${label}: Uploaded metadata must be removed (${JSON.stringify({exif:metadata.exif?.length,icc:metadata.icc?.length,xmp:metadata.xmp?.length,iptc:metadata.iptc?.length,orientation:metadata.orientation})})`);
      const actualRaw=await sharp(actual).ensureAlpha().raw().toBuffer(),expectedRaw=await sharp(expected).ensureAlpha().raw().toBuffer();let sum=0,max=0;for(let n=0;n<actualRaw.length;n++){const difference=Math.abs(actualRaw[n]-expectedRaw[n]);sum+=difference;max=Math.max(max,difference);}parity.push({name:label+(thumb?'-thumb':''),exact:actual.equals(expected),mean:sum/actualRaw.length,max});
    }
    assert.equal((await act(a.cookie,'deleteMedia',{id:item.id})).r.status,200);
  }
  console.log('Image parity:',JSON.stringify(parity));
  assert(parity.every(result=>result.exact),'Rust image conversion must retain the previous pipeline output');
  const frames=Buffer.alloc(16*32*3,127);frames.fill(255,16*16*3);
  const animated=await sharp(frames,{raw:{width:16,height:32,channels:3,pageHeight:16}}).webp().toBuffer();assert.equal((await sharp(animated,{animated:true}).metadata()).pages,2);
  const oversize=await sharp({create:{width:5001,height:5000,channels:3,background:'#777'}}).png().toBuffer();
  for(const input of [Buffer.from('not an image'),png.subarray(0,40),animated,oversize,Buffer.alloc(10*1024*1024+1)]){const reply:Response=await fetch(base+'/api/media',{method:'POST',headers:{Cookie:a.cookie,Origin:base,'Content-Type':'image/png'},body:input});assert.equal(reply.status,400);assert.equal((await reply.json()).error,'invalid_image');}
  await assert.rejects(()=>alice.conn.reducers.upload({owner:alice.conn.identity!,id:randomUUID(),private:false,bytes:new Uint8Array(png),thumbnail:new Uint8Array(png)}),/upload_service_required/);
  async function upload(cookie:string,isPrivate:boolean){const r=await fetch(base+`/api/media?private=${isPrivate?1:0}`,{method:'POST',headers:{Cookie:cookie,Origin:base,'Content-Type':'image/png'},body:png});const data=await r.json();assert.equal(r.status,200,JSON.stringify(data));return data.id;}
  const publicPhoto=await upload(a.cookie,false);
  assert.equal((await fetch(base+`/api/media/${publicPhoto}`,{headers:{Cookie:b.cookie}})).status,404,'Pending public photos stay private');
  assert.equal((await act(a.cookie,'approveMedia',{id:publicPhoto,approved:true})).r.status,200);
  assert.equal((await fetch(base+`/api/media/${publicPhoto}?thumb=1`,{headers:{Cookie:b.cookie}})).status,200);
  const privatePhoto=await upload(a.cookie,true);
  const firstNonce=randomUUID();assert.equal((await act(a.cookie,'message',{target:b.id,text:'Photo',mediaId:privatePhoto,nonce:firstNonce})).value.error,'photo_consent_required');
  assert.equal((await act(b.cookie,'consent',{target:a.id,enabled:true})).r.status,200);
  assert.equal((await act(a.cookie,'message',{target:b.id,text:'Photo',mediaId:privatePhoto,nonce:firstNonce})).r.status,200);
  assert.equal((await act(a.cookie,'message',{target:b.id,text:'Photo',mediaId:privatePhoto,nonce:firstNonce})).r.status,200);
  snap=(await api(b.cookie,`/api/snapshot?conversation=${a.id}`)).value;assert.equal(snap.messages.length,1);assert.equal(snap.messages[0].mediaId,privatePhoto);
  assert.equal((await fetch(base+`/api/media/${privatePhoto}`,{headers:{Cookie:b.cookie}})).status,200);
  assert.equal((await fetch(base+`/api/media/${privatePhoto}`,{headers:{Cookie:c.cookie}})).status,404);
  // Image selection must preserve the current conversation, and thumbnails must not carry full bytes.
  await bob.conn.reducers.select({west:23.8,south:56.8,east:24.4,north:57.1,conversation:a.id,before:0n,media:'',thumbnail:false});
  await bob.conn.reducers.selectMedia({media:publicPhoto,thumbnail:true});const thumbs=await subscription(bob.conn,'authorized_media');
  const thumbnail=[...bob.conn.db.authorized_media.iter()][0];assert(thumbnail.bytes.length<1000);assert.equal(Object.keys(thumbnail).length,2);
  const states=await subscription(bob.conn,'snapshot');assert.equal(JSON.parse([...bob.conn.db.snapshot.iter()][0].json).conversationProfile.id,a.id);
  thumbs.unsubscribe();states.unsubscribe();
  await act(b.cookie,'consent',{target:a.id,enabled:false});assert.equal((await fetch(base+`/api/media/${privatePhoto}`,{headers:{Cookie:b.cookie}})).status,404);
  assert.equal((await api(b.cookie,`/api/snapshot?conversation=${a.id}`)).value.messages[0].mediaId,'');
  // Two tabs share a cookie, but each HTTP refresh must keep its own chat and viewport.
  await act(c.cookie,'location',{lat:57.39,lng:21.56,source:'city'});
  await act(c.cookie,'message',{target:b.id,text:'Other tab conversation',nonce:randomUUID()});
  async function openTab(conversation:string,bounds:string){
    const socket=new WebSocket(base.replace('http','ws')+'/api/events',{headers:{Cookie:b!.cookie,Origin:base}});sockets.push(socket);
    const tab={socket,events:0,snapshots:[] as any[],error:undefined as unknown,pending:Promise.resolve()};
    const refresh=()=>{tab.pending=tab.pending.then(async()=>{const reply=await api(b!.cookie,`/api/snapshot?conversation=${conversation}&${bounds}`);assert.equal(reply.r.status,200);tab.snapshots.push(reply.value);}).catch(e=>{tab.error=e;});};
    socket.on('message',raw=>{
      try{assert.deepEqual(JSON.parse(raw.toString()),{type:'changed'},'WebSocket must invalidate rather than send another tab\'s snapshot');}catch(e){tab.error=e;return;}
      if(++tab.events>8){tab.error=new Error('Snapshot refresh caused a WebSocket feedback loop');socket.close();return;}
      refresh();
    });
    await new Promise<void>((yes,no)=>{socket.on('open',()=>{refresh();yes();});socket.on('error',no);});return tab;
  }
  const tabs=await Promise.all([openTab(a.id,'west=24&south=56.9&east=24.2&north=57'),openTab(c.id,'west=21.4&south=57.3&east=21.7&north=57.5')]);
  async function tabSnapshots(count:number){
    for(let n=0;n<100;n++){for(const tab of tabs)if(tab.error)throw tab.error;if(tabs.every(tab=>tab.snapshots.length>=count))return;await delay(20);}
    assert.fail('Each tab must refresh after committed changes');
  }
  await tabSnapshots(1);
  assert.equal(tabs[0].snapshots.at(-1).conversationProfile.id,a.id);assert.equal(tabs[1].snapshots.at(-1).conversationProfile.id,c.id);
  assert(tabs[0].snapshots.at(-1).profiles.some((p:any)=>p.id===a!.id));assert(!tabs[0].snapshots.at(-1).profiles.some((p:any)=>p.id===c!.id));
  assert(tabs[1].snapshots.at(-1).profiles.some((p:any)=>p.id===c!.id));assert(!tabs[1].snapshots.at(-1).profiles.some((p:any)=>p.id===a!.id));
  await fetch(base+`/api/media/${publicPhoto}?thumb=1`,{headers:{Cookie:b.cookie}});
  await delay(150);for(const tab of tabs){if(tab.error)throw tab.error;assert.equal(tab.events,0,'Opening a connection or selecting a snapshot or thumbnail must not trigger more refreshes');}
  assert.equal((await act(a.cookie,'message',{target:b.id,text:'Live update',nonce:randomUUID()})).r.status,200);
  await tabSnapshots(2);await delay(150);
  for(const tab of tabs){if(tab.error)throw tab.error;assert.equal(tab.events,1,'A committed message must cause one refresh without a feedback loop');tab.socket.close();}
  assert(tabs[0].snapshots.at(-1).messages.some((m:any)=>m.text==='Live update'));
  assert.equal(tabs[1].snapshots.at(-1).messages.length,1);assert.equal(tabs[1].snapshots.at(-1).messages[0].text,'Other tab conversation');
  await act(b.cookie,'block',{target:a.id,enabled:true});assert.equal((await act(a.cookie,'message',{target:b.id,text:'Blocked',nonce:randomUUID()})).value.error,'conversation_unavailable');
  assert(!(await api(a.cookie,'/api/snapshot')).value.profiles.some((p:any)=>p.id===b!.id));
  await act(b.cookie,'block',{target:a.id,enabled:false});
  for(const startsAt of [undefined,'tomorrow',Date.now()-60000,Date.now()+91*86400000]){
    const denied=await act(a.cookie,'gathering',{title:'Invalid event time',description:'Must not be created',lat:56.95,lng:24.11,startsAt});
    assert.equal(denied.value.error,'invalid_event_time');
  }
  assert(!(await api(a.cookie,'/api/snapshot')).value.gatherings.some((g:any)=>g.title==='Invalid event time'),'Rejected event times must not create a gathering');
  await act(a.cookie,'gathering',{title:'Synthetic walk',description:'Verification only',lat:56.95,lng:24.11,startsAt:Date.now()+3600000});
  const event=(await api(b.cookie,'/api/snapshot')).value.gatherings.find((g:any)=>g.title==='Synthetic walk');assert(event);
  await act(b.cookie,'join',{id:event.id,enabled:true});assert.equal((await api(b.cookie,'/api/snapshot')).value.gatherings.find((g:any)=>g.id===event.id).memberCount,2);
  await act(b.cookie,'gathering',{title:'Host suspension check',description:'Synthetic moderation fixture',lat:56.95731,lng:24.11442,startsAt:Date.now()+3600000});
  const hosted=(await api(c.cookie,'/api/snapshot')).value.gatherings.find((g:any)=>g.title==='Host suspension check');assert(hosted);
  assert.equal(hosted.lat,56.96);assert.equal(hosted.lng,24.11,'Public meeting points stay approximate');
  await act(a.cookie,'suspend',{target:b.id,enabled:true});
  assert(!(await api(c.cookie,'/api/snapshot')).value.gatherings.some((g:any)=>g.id===hosted.id),'Suspended host gatherings must disappear');
  assert.equal((await act(c.cookie,'join',{id:hosted.id,enabled:true})).value.error,'listing_unavailable','A stale gathering card must not bypass host suspension');
  await act(a.cookie,'suspend',{target:b.id,enabled:false});
  assert.equal((await api(c.cookie,'/api/snapshot')).value.gatherings.find((g:any)=>g.id===hosted.id).memberCount,1,'Rejected attendance must not persist');
  assert.equal((await act(c.cookie,'join',{id:hosted.id,enabled:true})).r.status,200,'Joining works after the host is restored');
  await act(b.cookie,'report',{target:a.id,reason:'Synthetic report'});assert((await api(a.cookie,'/api/snapshot')).value.reports.some((r:any)=>r.target===a!.id));
  assert.equal((await act(b.cookie,'suspend',{target:c.id,enabled:true})).r.status,403);
  await act(a.cookie,'suspend',{target:c.id,enabled:true});assert.equal((await act(c.cookie,'message',{target:a.id,text:'not allowed',nonce:randomUUID()})).r.status,401);
  await act(a.cookie,'suspend',{target:c.id,enabled:false});
  await assert.rejects(()=>alice.conn.reducers.claimAccount({secret:'',session:bob.conn.identity!}),/invalid_account_provider/);
  await act(a.cookie,'deleteMedia',{id:publicPhoto});assert.equal((await fetch(base+`/api/media/${publicPhoto}`,{headers:{Cookie:b.cookie}})).status,404);
  await act(a.cookie,'deleteAccount');assert.equal((await api(a.cookie,'/api/session')).value.authenticated,false);
  assert(!persistedLocation().includes(a.id),'Account deletion removes the durable location metadata');
  assert.equal((await fetch(base+`/api/media/${privatePhoto}`,{headers:{Cookie:b.cookie}})).status,404);
  assert(!(await api(b.cookie,'/api/snapshot')).value.conversations.some((x:any)=>x.id===a!.id));
  if(measure){
    const before=processSample(),latencies=[] as number[];
    for(let n=0;n<10;n++){const start=performance.now();assert.equal((await act(b.cookie,'message',{target:c.id,text:'Latency verification',nonce:randomUUID()})).r.status,200);assert((await api(c.cookie,`/api/snapshot?conversation=${b.id}`)).value.messages.some((m:any)=>m.text==='Latency verification'));latencies.push(performance.now()-start);}
    const sorted=[...latencies].sort((a,b)=>a-b);console.log('MEASURE:',JSON.stringify({runtime:'rust',readyMs,coldGuestMs,coldProcess,warmBefore:before,warmAfter:processSample(),journey:'message commit through recipient snapshot',samples:latencies.length,successes:latencies.length,p50Ms:sorted[4],p90Ms:sorted[8],maxMs:sorted[9]}));
  }
  console.log('PASS: real HTTP and DB adult gate, coarse location, favorites, private-table denial, uploader grant, moderation, consent/revocation, media isolation, idempotent chat, live WebSocket delivery, image selection, blocking, gatherings, reports, admin authorization, suspension and complete deletion.');
}finally{
  for(const socket of sockets)socket.terminate();
  for(const user of[a,b,c])if(user)await act(user.cookie,'deleteAccount').catch(()=>{});
  for(const conn of connections)conn.disconnect();server.kill('SIGTERM');execFileSync('spacetime',['delete',name,'--server',db,'--yes'],{stdio:'pipe'});
}
