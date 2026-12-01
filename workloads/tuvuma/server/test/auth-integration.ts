// Exercises the real callback, JWT verification, account reducers, and scoped views.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {generateKeyPair,exportJWK,SignJWT} from 'jose';
import {createHash,randomBytes,randomUUID} from 'node:crypto';
import {spawn,execFileSync,type ChildProcess} from 'node:child_process';
import {mkdtemp,writeFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import {DbConnection} from '../src/module_bindings/index';
import sharp from 'sharp';
const db=process.env.SPACETIME_URL||'http://127.0.0.1:9350',name=`tuvuma-auth-test-${randomUUID()}`;
assert(['127.0.0.1','localhost'].includes(new URL(db).hostname));
const temporary=await mkdtemp(join(tmpdir(),'tuvuma-auth-'));
const config=join(temporary,'cli.toml');
const cli=(args:string[])=>execFileSync('spacetime',['--config-path',config,...args,'--server',db,'--no-config'],{stdio:'pipe'});
const connections:DbConnection[]=[];
let uploadToken='',server:ChildProcess|undefined,provider:ReturnType<typeof createServer>|undefined,current='',published=false,deleted=false,cleaning:Promise<void>|undefined,passed=false,cancelled=false;
const writes=new Set<Promise<unknown>>();
const live=()=>{if(cancelled)throw new Error('Auth integration test cancelled');};
async function stop(child?:ChildProcess){
  if(!child||child.exitCode!==null||child.signalCode!==null)return;
  const exited=new Promise(done=>child.once('exit',done));
  child.kill('SIGTERM');
  const timer=setTimeout(()=>child.kill('SIGKILL'),4000);
  await exited;clearTimeout(timer);
}
function cleanup(){
  return cleaning??=(async()=>{
    if(current)await json('/api/action',current,{type:'deleteAccount'}).catch(()=>{});
    for(const c of connections)c.disconnect();
    try{
      await stop(server);
      if(provider?.listening){provider.closeAllConnections();await new Promise(done=>provider!.close(done));}
      if(published&&!deleted){cli(['delete',name,'--yes']);deleted=true;}
    }finally{await Promise.allSettled(writes);await rm(temporary,{recursive:true,force:true});}
  })();
}
for(const[signal,code]of[['SIGINT',130],['SIGTERM',143]] as const)process.once(signal,()=>{cancelled=true;cleanup().finally(()=>process.exit(code));});
const base='http://127.0.0.1:9363',audience='tuvuma-security-test';
let keys:Awaited<ReturnType<typeof generateKeyPair>>,jwk:Awaited<ReturnType<typeof exportJWK>>;
const codes=new Map<string,{nonce:string,challenge:string,redirect:string}>();
let issuer='',pkceVerified=false,tokenFault='';
const token=(aud:string|string[],nonce='')=>new SignJWT({nonce}).setProtectedHeader({alg:'RS256',kid:jwk.kid}).setIssuer(issuer).setAudience(aud).setSubject('same-synthetic-account').setIssuedAt().setExpirationTime('10m').sign(keys.privateKey);
provider=createServer(async(req,res)=>{
  const url=new URL(req.url!,issuer);res.setHeader('Content-Type','application/json');
  if(url.pathname.includes('openid-configuration')){return res.end(JSON.stringify({issuer,jwks_uri:issuer+'/keys',authorization_endpoint:issuer+'/authorize',token_endpoint:issuer+'/token'}));}
  if(url.pathname==='/keys'){return res.end(JSON.stringify({keys:[jwk]}));}
  if(url.pathname==='/authorize'){
    const code=randomUUID();codes.set(code,{nonce:url.searchParams.get('nonce')!,challenge:url.searchParams.get('code_challenge')!,redirect:url.searchParams.get('redirect_uri')!});
    const redirect=new URL(url.searchParams.get('redirect_uri')!);redirect.search=new URLSearchParams({code,state:url.searchParams.get('state')!}).toString();res.writeHead(302,{Location:redirect.toString()});return res.end();
  }
  if(url.pathname==='/token'){
    let body='';for await(const c of req)body+=c;const form=new URLSearchParams(body),code=form.get('code')||'',saved=codes.get(code);codes.delete(code);
    if(!saved||saved.redirect!==form.get('redirect_uri')||saved.challenge!==createHash('sha256').update(form.get('code_verifier')||'').digest('base64url')){res.statusCode=400;return res.end('{}');}
    pkceVerified=true;
    const idToken = await token(tokenFault === 'audience' ? 'other-client' : audience, saved.nonce);
    return res.end(JSON.stringify({id_token:idToken,token_type:'Bearer'}));
  }
  res.statusCode=404;res.end('{}');
});
async function connect(token?:string):Promise<{conn:DbConnection,token:string}>{live();return new Promise((yes,no)=>DbConnection.builder().withUri(db).withDatabaseName(name).withToken(token).withCompression('none').onConnect((conn,_id,token)=>{if(cancelled){conn.disconnect();return no(new Error('Auth integration test cancelled'));}connections.push(conn);yes({conn,token});}).onConnectError((_ctx,error)=>no(error)).build());}
async function rows(conn:DbConnection){let h:any;await new Promise<void>((yes,no)=>{h=conn.subscriptionBuilder().onApplied(()=>yes()).onError(ctx=>no(ctx.event)).subscribe('SELECT * FROM snapshot');});const result=[...conn.db.snapshot_view.iter()];h.unsubscribe();return result;}
const cookieSecret=randomBytes(32).toString('hex');
let output='';
function launch(){live();const binary=process.env.TUVUMA_SERVER_BINARY||'./dist/tuvuma-server';const child=spawn(binary,[],{env:{...process.env,PORT:'9363',HOST:'127.0.0.1',SPACETIME_URL:db,SPACETIME_DATABASE:name,MEDIA_UPLOAD_TOKEN:uploadToken,OIDC_CLIENT_ID:audience,OIDC_ISSUER:issuer,PUBLIC_ORIGIN:base,COOKIE_SECRET:cookieSecret},stdio:'pipe'});child.stdout?.on('data',b=>output+=b);child.stderr?.on('data',b=>output+=b);return child;}
async function ready(){for(let n=0;n<100;n++){try{if((await fetch(base+'/healthz')).ok)return;}catch{}await delay(100);}throw new Error(output);}
async function restart(){await stop(server);server=launch();await ready();}
const json=async(path:string,cookie='',data?:unknown)=>{const r=await fetch(base+path,{method:data===undefined?'GET':'POST',headers:{Cookie:cookie,Origin:base,'Content-Type':'application/json'},body:data===undefined?undefined:JSON.stringify(data)});return{r,v:await r.json()};};
const sessionCookie=(r:Response)=>r.headers.getSetCookie().find(x=>x.startsWith('tuvuma_session='))!.split(';')[0];
async function login(cookie='',badState=false){
  const start=await fetch(base+'/auth/login',{headers:{Cookie:cookie},redirect:'manual'});assert.equal(start.status,302);
  const authCookie=start.headers.getSetCookie().find(x=>x.startsWith('tuvuma_auth='))!.split(';')[0];
  const auth=await fetch(start.headers.get('location')!,{redirect:'manual'});
  const callback=new URL(auth.headers.get('location')!);
  if(badState)callback.searchParams.set('state','tampered');
  return fetch(callback,{headers:{Cookie:[cookie,authCookie].filter(Boolean).join('; ')},redirect:'manual'});
}
try{
  keys=await generateKeyPair('RS256');jwk=await exportJWK(keys.publicKey);jwk.kid=randomUUID();
  live();const configured=writeFile(config,'',{mode:0o600});writes.add(configured);await configured;
  live();published=true;
  cli(['publish',name,'--js-path','../spacetimedb/dist/bundle.js','--yes','--delete-data=never']);
  live();await new Promise<void>(yes=>provider!.listen(0,'127.0.0.1',yes));issuer=`http://127.0.0.1:${(provider!.address() as any).port}`;
  const uploader=await connect();uploadToken=uploader.token;
  const account=await connect(await token(audience));
  cli(['call',name,'configure',account.conn.identity!.toHexString(),uploader.conn.identity!.toHexString(),JSON.stringify(issuer),JSON.stringify(audience)]);
  server=launch();
  await ready();
  for(const adult of [false,'false',null,[],1,undefined]){
    const denied=await json('/api/session','',{adult,language:'lv'});
    assert.equal(denied.r.status,400,'Adult entry requires the literal boolean true');assert.equal(denied.v.error,'adults_only');
    assert(!denied.r.headers.getSetCookie().length,'Rejected attestation must not create a guest session');
  }
  const guest=await json('/api/session','',{adult:true,language:'lv'});current=sessionCookie(guest.r);const originalId=guest.v.profile.id;
  await json('/api/action',current,{type:'profile',name:'Account test',age:32,ageDisclosed:true,bio:'Preserve me',interests:[],language:'lv'});
  await json('/api/action',current,{type:'location',lat:56.961234,lng:24.123456,source:'city'});
  const oldGuest=await connect(current.split('=')[1]);
  const failedReturn=(response:Response,status='failed')=>{assert.equal(response.status,302);assert.equal(response.headers.get('location'),'/?signin='+status);assert(!response.headers.getSetCookie().some(value=>value.startsWith('tuvuma_session=')),'A failed sign-in never replaces or clears the guest cookie');assert(response.headers.getSetCookie().some(value=>value.startsWith('tuvuma_auth=;')&&value.includes('Max-Age=0')),'Temporary auth cookie is cleared');};
  const rejected=await login(current,true);failedReturn(rejected);
  tokenFault='audience';
  failedReturn(await login(current));
  tokenFault='';
  const result=await login(current);
  assert.equal(result.status,302);
  assert(pkceVerified);
  current=sessionCookie(result);
  await restart();
  const recovered=await json('/api/session',current);assert.equal(recovered.v.profile.id,originalId);assert.equal(recovered.v.profile.bio,'Preserve me');assert.equal(recovered.v.profile.account,true);assert.equal(recovered.v.admin,true);
  assert.equal(recovered.v.profile.locationSet,true);assert.equal(recovered.v.profile.locationSource,'city');assert.equal(recovered.v.profile.lat,56.96);assert.equal(recovered.v.profile.lng,24.12);
  assert.equal((await rows(oldGuest.conn)).length,0,'Old guest capability is revoked after linking');
  assert.equal((await rows(account.conn)).length,0,'OIDC identity has no profile-read binding');
  const wrong=await connect(await token('another-client'));
  assert.equal(wrong.conn.identity!.toHexString(),account.conn.identity!.toHexString(),'Independent same iss/sub identity contract');
  assert.equal((await rows(wrong.conn)).length,0,'Another client audience must not read profile views');
  await assert.rejects(()=>wrong.conn.reducers.enter({adult:true,locale:'lv'}),/account_session_required/);
  const fresh=await connect();await assert.rejects(()=>wrong.conn.reducers.claimAccount({secret:'',session:fresh.conn.identity!}),/invalid_account_provider/);
  const extraAudience=await connect(await token([audience,'untrusted-client']));
  await assert.rejects(()=>extraAudience.conn.reducers.claimAccount({secret:'',session:fresh.conn.identity!}),/invalid_account_provider/,'Direct database account claims must reject an untrusted additional audience');
  const copied=await connect(current.split('=')[1]);assert.equal((await rows(copied.conn)).length,1);
  assert.equal((await json('/auth/logout',current,{})).r.status,200);assert.equal((await rows(copied.conn)).length,0,'Logout revokes copied native token at DB boundary');current='';
  const again=await login();assert.equal(again.status,302,await again.text());current=sessionCookie(again);
  const after=await json('/api/session',current);assert.equal(after.v.profile.id,originalId);assert.equal(after.v.profile.bio,'Preserve me');assert.equal(after.v.admin,true,'Stable account keeps moderation role on recovery');
  const reviewGuest=await json('/api/session','',{adult:true,language:'lv'}),reviewCookie=sessionCookie(reviewGuest.r),reviewer=await connect(reviewCookie.split('=')[1]);
  const stranger = await json('/api/session', '', {adult: true, language: 'lv'});
  const image = await sharp({create: {width: 10, height: 10, channels: 3, background: 'blue'}}).png().toBuffer();
  const upload = await fetch(base + '/api/media?private=1', {
    method: 'POST', headers: {Cookie: current, Origin: base, 'Content-Type': 'image/png'}, body: new Uint8Array(image)
  });
  assert.equal(upload.status, 200);
  const {id: mediaId} = await upload.json();
  const photo = {type: 'message', target: reviewGuest.v.profile.id, text: 'Synthetic photo', mediaId, nonce: randomUUID()};
  const consent = {type: 'consent', target: originalId};
  const mediaStatus = async (cookie: string) => (await fetch(base + '/api/media/' + mediaId, {headers: {Cookie: cookie}})).status;
  assert.equal((await json('/api/action', current, photo)).v.error, 'photo_consent_required');
  assert.equal((await json('/api/action', reviewCookie, {...consent, enabled: true})).r.status, 200);
  assert.equal((await json('/api/action', current, photo)).r.status, 200);
  assert.equal((await json('/api/action', current, photo)).r.status, 200);
  const conversation = await json('/api/snapshot?conversation=' + originalId, reviewCookie);
  assert.deepEqual(conversation.v.messages.map((message: {mediaId: string}) => message.mediaId), [mediaId]);
  assert.equal(await mediaStatus(reviewCookie), 200);
  assert.equal(await mediaStatus(sessionCookie(stranger.r)), 404);
  assert.equal((await json('/api/action', reviewCookie, {...consent, enabled: false})).r.status, 200);
  assert.equal(await mediaStatus(reviewCookie), 404);
  cli(['call',name,'configure',reviewer.conn.identity!.toHexString(),uploader.conn.identity!.toHexString(),JSON.stringify(issuer),JSON.stringify(audience)]);
  assert.equal((await json('/api/action',reviewCookie,{type:'suspend',target:originalId,enabled:true,reason:'Synthetic linked restriction'})).r.status,200);
  const restricted=await json('/api/session',current);assert.equal(restricted.v.authenticated,true);assert.equal(restricted.v.restricted,true);assert.equal(restricted.v.profile.id,originalId);assert.equal(restricted.r.headers.getSetCookie().length,0);
  await json('/auth/logout',current,{});current='';
  assert.equal((await json('/api/action',reviewCookie,{type:'deleteAccount'})).r.status,200);
  passed=true;
  console.log('PASS local login, session revocation, private photo consent and moderation');
}finally{
  await cleanup().catch(error=>{if(passed)throw error;console.error('Cleanup also failed:',error);});
}
