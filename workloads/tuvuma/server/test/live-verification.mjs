// Explicitly invoked public-interface acceptance fixture. Never changes roles,
// database configuration, browser cookies, or anyone else's account.
import assert from 'node:assert/strict';
import {randomUUID} from 'node:crypto';
import {open,readFile,writeFile,rename,unlink,mkdir,stat,lstat} from 'node:fs/promises';
import {dirname,isAbsolute} from 'node:path';
import sharp from 'sharp';
import {WebSocket} from 'ws';

const [phase,...args]=process.argv.slice(2);
const statePath=phase==='seed'?args[1]:args[0];
assert(['seed','status','verify','privacy','contact','reply','cleanup'].includes(phase),'Use seed ORIGIN STATE RELEASE, or status|verify|privacy|contact|reply|cleanup STATE [TARGET].');
assert(statePath&&isAbsolute(statePath),'STATE must be an absolute path inside a private directory.');
await mkdir(dirname(statePath),{recursive:true,mode:0o700});
const directory=await stat(dirname(statePath));
assert.equal(directory.uid,process.getuid(),'Fixture directory must belong to this user.');
assert.equal(directory.mode&0o077,0,'Fixture directory must be private (0700).');
const lockPath=statePath+'.lock';
try{const old=JSON.parse(await readFile(lockPath,'utf8'));try{process.kill(old.pid,0);throw Error('Another fixture command is running.');}catch(error){if(error.code!=='ESRCH')throw error;}await unlink(lockPath);}catch(error){if(error.code!=='ENOENT')throw error;}
const lock=await open(lockPath,'wx',0o600);await lock.writeFile(JSON.stringify({pid:process.pid}));await lock.close();
let state;
const sockets=new Set();
async function save(){const file=await open(statePath+'.next','w',0o600);try{await file.writeFile(JSON.stringify(state,null,2)+'\n');await file.sync();}finally{await file.close();}await rename(statePath+'.next',statePath);}
async function record(name){state.checks.push({name,at:new Date().toISOString()});await save();}
function guest(key){assert(['a','b'].includes(key));return state.guests[key];}
async function request(key,path,data,extra={}){
  const response=await fetch(state.origin+path,{method:data===undefined?'GET':'POST',redirect:'error',signal:AbortSignal.timeout(15000),headers:{...(key?{Cookie:guest(key).cookie}:{}),...(data===undefined?{}:{Origin:state.origin,'Content-Type':'application/json'}),...extra},body:data===undefined?undefined:JSON.stringify(data)});
  const value=await response.json();return {response,value};
}
async function action(key,type,args={},status=200){const result=await request(key,'/api/action',{type,...args});assert.equal(result.response.status,status,`${type}: expected ${status}, received ${result.response.status} (${result.value.error||'response'})`);return result.value;}
async function snapshot(key,conversation=''){const result=await request(key,'/api/snapshot'+(conversation?'?conversation='+encodeURIComponent(conversation):''));assert.equal(result.response.status,200,'Snapshot must remain available');return result.value;}
async function media(key,id,status){const response=await fetch(state.origin+'/api/media/'+encodeURIComponent(id),{headers:key?{Cookie:guest(key).cookie}:{},redirect:'error',signal:AbortSignal.timeout(15000)});const bytes=Buffer.from(await response.arrayBuffer());assert.equal(response.status,status,`Media ${id}: expected ${status}, received ${response.status}`);return bytes;}
async function owned(key){const g=guest(key),result=await request(key,'/api/session');assert.equal(result.response.status,200);assert.equal(result.value.authenticated,true,'Fixture session is unavailable; do not substitute another account.');assert.equal(result.value.profile.id,g.id,'Refusing to touch an identity not created by this fixture');assert.equal(result.value.profile.account,false);assert.equal(result.value.admin,false);if(g.profileSaved)assert.equal(result.value.profile.name,g.name);assert.equal(result.value.profile.locationSet,false,'Fixture must not acquire a public map location');return result.value;}
function summary(){console.log(JSON.stringify({run:state.run,origin:state.origin,release:state.release,guests:Object.entries(state.guests).map(([key,g])=>({key,id:g.id,name:g.name,deleted:!!g.deleted})),publicMedia:state.media.public,privateMedia:state.media.private,preview:statePath+'.preview.png',replyPhrase:`UI reply ${state.run}`,checks:state.checks},null,2));}
async function createGuest(key){
  const g=guest(key);
  if(!g.cookie){
    assert(!g.creationStarted,'A guest creation lost its acknowledgement. Do not create another account automatically; retain this record and clean up known fixtures.');
    g.creationStarted=true;await save();
    const response=await fetch(state.origin+'/api/session',{method:'POST',redirect:'error',signal:AbortSignal.timeout(15000),headers:{Origin:state.origin,'Content-Type':'application/json'},body:JSON.stringify({adult:true,language:'en'})});
    assert.equal(response.status,200,'Guest creation failed; its recorded attempt will not be replayed automatically.');
    g.cookie=response.headers.getSetCookie().find(c=>c.startsWith('tuvuma_session='))?.split(';')[0];assert(g.cookie,'Guest creation returned no capability');await save();
    const value=await response.json();g.id=value.profile.id;await save();
  }
  if(!g.id){const result=await request(key,'/api/session');assert.equal(result.value.authenticated,true);assert.equal(result.value.admin,false);assert.equal(result.value.profile.account,false);g.id=result.value.profile.id;await save();}
  await owned(key);
  await action(key,'profile',{name:g.name,age:29,bio:'Temporary Rust migration verification; this profile will be deleted after the check.',interests:[],language:'en'});
  g.profileSaved=true;await save();await owned(key);
}
async function upload(kind,png){
  if(state.media[kind])return;
  if(state.uploadAttempt===kind){
    const candidates=(await snapshot('a')).ownMedia.filter(m=>m.private===(kind==='private')&&!Object.values(state.media).includes(m.id));
    assert.equal(candidates.length,1,'An upload acknowledgement is uncertain; do not replay it. Cleanup can remove all media belonging to these fresh fixtures.');
    state.media[kind]=candidates[0].id;state.uploadAttempt=null;await save();return;
  }
  state.uploadAttempt=kind;await save();
  const response=await fetch(state.origin+'/api/media?private='+(kind==='private'?1:0),{method:'POST',headers:{Cookie:guest('a').cookie,Origin:state.origin,'Content-Type':'image/png'},body:png,redirect:'error',signal:AbortSignal.timeout(15000)});
  assert.equal(response.status,200,'Upload failed; its attempt is recorded for inspection, not automatic replay.');state.media[kind]=(await response.json()).id;state.uploadAttempt=null;await save();
}
async function events(key){const socket=new WebSocket(state.origin.replace(/^http/,'ws')+'/api/events',{headers:{Cookie:guest(key).cookie,Origin:state.origin}});sockets.add(socket);await new Promise((yes,no)=>{const timer=setTimeout(()=>no(Error('WebSocket did not open')),10000);socket.once('open',()=>{clearTimeout(timer);yes();});socket.once('error',e=>{clearTimeout(timer);no(e);});});return socket;}
async function changedBy(socket,work){let listener,timer;const changed=new Promise((yes,no)=>{timer=setTimeout(()=>no(Error('Committed message did not reach the live stream')),10000);listener=data=>{if(JSON.parse(data.toString()).type==='changed')yes();};socket.on('message',listener);});try{await Promise.all([changed,work()]);}finally{clearTimeout(timer);socket.off('message',listener);}}
async function close(socket){await new Promise(yes=>{const timer=setTimeout(()=>socket.terminate(),3000);socket.once('close',()=>{clearTimeout(timer);yes();});socket.close();});sockets.delete(socket);}
async function message(key,target,text,nonce,mediaId=''){return action(key,'message',{target,text,nonce,mediaId});}

try{
  try{const info=await lstat(statePath);assert(info.isFile()&&!info.isSymbolicLink());assert.equal(info.uid,process.getuid());assert.equal(info.mode&0o077,0,'Fixture capabilities must stay private');state=JSON.parse(await readFile(statePath,'utf8'));}catch(error){if(error.code!=='ENOENT')throw error;assert.equal(phase,'seed','No fixture state exists');const origin=new URL(args[0]);assert.equal(origin.origin,args[0],'ORIGIN must have no path or trailing slash');assert(origin.protocol==='https:'||['127.0.0.1','localhost'].includes(origin.hostname),'HTTP is allowed only for disposable loopback tests');assert(args[2],'Record the tested release ID');const run=randomUUID().slice(0,8);state={version:1,origin:origin.origin,release:args[2],run,createdAt:new Date().toISOString(),guests:{a:{name:`Rust check A ${run}`},b:{name:`Rust check B ${run}`}},media:{},nonces:{photo:randomUUID(),contact:randomUUID()},checks:[]};await save();}
  assert.equal(state.version,1);
  if(phase==='seed'){
    assert.equal(args[0],state.origin);assert.equal(args[2],state.release);assert(!state.cleaned,'This fixture has already been deleted.');
    await createGuest('a');await createGuest('b');
    const png=await sharp(Buffer.from(`<svg width="512" height="320"><rect width="512" height="320" fill="#194b6e"/><text x="256" y="90" text-anchor="middle" font-family="sans-serif" font-size="34" fill="white">MIGRATION TEST</text><text x="256" y="175" text-anchor="middle" font-family="sans-serif" font-size="48" fill="white">${state.run}</text><text x="256" y="250" text-anchor="middle" font-family="sans-serif" font-size="22" fill="white">temporary neutral test image</text></svg>`)).png().toBuffer();
    await writeFile(statePath+'.preview.png',png,{mode:0o600});await upload('public',png);await upload('private',png);
    await media('b',state.media.public,404);await media('b',state.media.private,404);
    await record('API seed: two fresh guest identities, location unset, pending/private media denied to peer');
  }else if(phase==='verify'){
    await owned('a');await owned('b');
    const owner=await snapshot('a');assert(owner.ownMedia.some(m=>m.id===state.media.public&&m.approved),'Waiting for the existing moderator to approve only the visibly labeled fixture photo.');
    const bytes=await media('b',state.media.public,200),metadata=await sharp(bytes).metadata();assert.equal(metadata.format,'webp');for(const key of ['exif','icc','xmp','iptc','orientation'])assert.equal(metadata[key],undefined);
    await action('b','approveMedia',{id:state.media.public,approved:false},403);
    assert.equal((await request('a','/api/action',{type:'profile'},{Origin:'https://invalid.example'})).response.status,403);
    await media('',state.media.public,401);
    await action('b','consent',{target:guest('a').id,enabled:false});await media('b',state.media.private,404);
    await action('b','consent',{target:guest('a').id,enabled:true});
    await message('a',guest('b').id,`Private media ${state.run}`,state.nonces.photo,state.media.private);
    await message('a',guest('b').id,`Private media ${state.run}`,state.nonces.photo,state.media.private);
    const photo=(await snapshot('b',guest('a').id)).messages.filter(m=>m.text===`Private media ${state.run}`);assert.equal(photo.length,1);assert.equal(photo[0].mediaId,state.media.private);await media('b',state.media.private,200);
    for(const pass of ['live','reconnected']){
      const socket=await events('b'),nonce=randomUUID(),text=`${pass} ${state.run} ${nonce}`;
      await changedBy(socket,()=>message('a',guest('b').id,text,nonce));assert((await snapshot('b',guest('a').id)).messages.some(m=>m.text===text));await close(socket);
    }
    await action('b','consent',{target:guest('a').id,enabled:false});await media('b',state.media.private,404);
    assert.equal((await snapshot('b',guest('a').id)).messages.find(m=>m.text===`Private media ${state.run}`).mediaId,'');
    await record('API verified: persisted approval/media, metadata stripping, unauthorized moderation/origin/read denied, private consent/revocation, idempotent message, live stream and reconnect');
  }else if(phase==='privacy'){
    await owned('a');await owned('b');
    await action('b','suspend',{target:guest('a').id,enabled:true},403);
    await action('b','consent',{target:guest('a').id,enabled:true});await media('b',state.media.private,200);
    try{
      await action('b','block',{target:guest('a').id,enabled:true});
      await media('b',state.media.public,404);await media('b',state.media.private,404);
      const denied=await action('a','message',{target:guest('b').id,text:'This blocked message must not persist',nonce:randomUUID()},503);
      assert.equal(denied.error,'conversation_unavailable');
    }finally{await action('b','block',{target:guest('a').id,enabled:false});}
    await media('b',state.media.public,200);await media('b',state.media.private,404);
    assert(!(await snapshot('b',guest('a').id)).messages.some(m=>m.text==='This blocked message must not persist'));
    await record('API privacy: unauthorized suspension denied; blocking hides both media types and denies delivery; unblocking restores public media without restoring private consent');
  }else if(phase==='contact'){
    await owned('a');const target=args[1];assert(/^[a-f0-9-]{36}$/.test(target||''));assert(!Object.values(state.guests).some(g=>g.id===target));assert(!state.contact||state.contact===target,'Do not redirect a fixture conversation to another person');state.contact=target;await save();
    await message('a',target,`Temporary migration test ${state.run}. Please reply: UI reply ${state.run}. This fixture and conversation will be deleted after verification.`,state.nonces.contact);
    await record('API contact: one explicitly targeted invitation to the existing owned moderator profile');
  }else if(phase==='reply'){
    assert(state.contact,'Run the explicitly targeted contact phase first');await owned('a');const messages=(await snapshot('a',state.contact)).messages;
    assert(messages.some(m=>m.sender===state.contact&&m.text===`UI reply ${state.run}`),'The exact browser reply has not arrived yet');
    await record('API readback: exact reply from the existing moderator persisted; browser click/render proof must be recorded separately');
  }else if(phase==='cleanup'){
    for(const key of ['a','b']){
      const g=guest(key);if(g.deleted||!g.cookie)continue;await owned(key);
      for(const item of (await snapshot(key)).ownMedia){await action(key,'deleteMedia',{id:item.id});await media(key,item.id,404);if(key==='a'&&!guest('b').deleted)await media('b',item.id,404);}
      await action(key,'deleteAccount');const after=await request(key,'/api/session');assert.equal(after.value.authenticated,false);
      if(key==='a'&&guest('b').cookie&&!guest('b').deleted)assert(!(await snapshot('b')).conversations.some(c=>c.id===g.id),'Deleted fixture conversation remained visible');
      g.deleted=true;delete g.cookie;await save();
    }
    assert(Object.values(state.guests).every(g=>g.deleted),'A creation acknowledgement is missing; cleanup cannot claim an unknown identity was deleted');
    state.cleaned=true;await record('API cleanup: own media unavailable, both fresh accounts deleted, sessions ended and peer conversation removed; no live sockets retained');
  }
  summary();
}catch(error){console.error(error.message);process.exitCode=1;}finally{for(const socket of sockets)socket.terminate();await unlink(lockPath);}
