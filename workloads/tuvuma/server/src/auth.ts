import {randomBytes,createHash,createCipheriv,createDecipheriv,timingSafeEqual} from 'node:crypto';
import {decodeProtectedHeader,importJWK,compactVerify} from 'jose';
import {connect,reducer,wait} from './database';
import {parseJSON,unsignedField} from './json';
import {cookie,param,redirect,type App,type Reply} from './index';
import type {IncomingMessage} from 'node:http';

const random=()=>randomBytes(32).toString('base64url');
const hash=(value:string)=>createHash('sha256').update(value).digest();
const field=(value:any,key:string):string=>{if(typeof value?.[key]!=='string')throw Error('invalid_login');return value[key];};
function seal(secret:string,value:unknown) {
  const iv=randomBytes(12),cipher=createCipheriv('aes-256-gcm',hash(secret),iv);
  const encrypted=Buffer.concat([cipher.update(JSON.stringify(value)),cipher.final()]);
  return Buffer.concat([iv,cipher.getAuthTag(),encrypted]).toString('base64url');
}
function unseal(secret:string,value:string) {
  try {
    if(!/^[A-Za-z0-9_-]*$/.test(value))throw Error();
    const bytes=Buffer.from(value,'base64url');if(bytes.length<28||bytes.toString('base64url')!==value)throw Error();
    const decipher=createDecipheriv('aes-256-gcm',hash(secret),bytes.subarray(0,12));decipher.setAuthTag(bytes.subarray(12,28));
    return parseJSON(Buffer.concat([decipher.update(bytes.subarray(28)),decipher.final()]));
  }catch{throw Error('invalid_login');}
}
async function requestJSON(url:string,options:RequestInit,signal:AbortSignal,code:string) {
  try {const response=await fetch(url,{...options,signal:AbortSignal.any([signal,AbortSignal.timeout(10000)])});
    if(!response.ok)throw Error();return parseJSON(Buffer.from(await response.arrayBuffer()));
  }catch{throw Error(code);}
}
async function discovery(app:App,signal:AbortSignal) {
  const read=async()=>{if(signal.aborted)throw Error('authentication_unavailable');
    if(!app.discovery){const data=await requestJSON(app.config.issuer+'/.well-known/openid-configuration',{},signal,'authentication_unavailable');
      if(data?.issuer!==app.config.issuer)throw Error('authentication_unavailable');app.discovery=data;}
    return app.discovery;};
  const result=app.discoverySerial.then(read,read);app.discoverySerial=result.catch(()=>{});return wait(result,0,signal);
}
export async function login(app:App,request:IncomingMessage,signal:AbortSignal):Promise<Reply> {
  if(!app.config.clientId)throw Error('authentication_not_configured');
  const state=random(),verifier=random(),nonce=random();let link='',clear=false;
  if(cookie(request,'tuvuma_session')) {
    try {const s=await app.getSession(request,signal),data=await s.status(signal);
      if(data?.account!==true&&!data?.restricted){link=random();await reducer(s,()=>s.conn.reducers.beginLink({secretHash:hash(link).toString('hex')}),signal);}
    }catch(error){if(error instanceof Error&&error.message==='not_authenticated')clear=true;else throw error;}
  }
  const saved=seal(app.config.secret,{state,verifier,nonce,link,expires:Date.now()+600000});
  const data=await discovery(app,signal);let url:URL;
  try{url=new URL(field(data,'authorization_endpoint'));}catch{throw Error('authentication_unavailable');}
  url.search='';url.search=new URLSearchParams({client_id:app.config.clientId,response_type:'code',redirect_uri:app.origin(request)+'/auth/callback',
    scope:'openid profile email',state,nonce,code_challenge:hash(verifier).toString('base64url'),code_challenge_method:'S256'}).toString();
  const response=redirect(url.toString());if(clear)app.setCookie(request,response,'tuvuma_session','',0);
  app.setCookie(request,response,'tuvuma_auth',saved,600);return response;
}
export async function callback(app:App,request:IncomingMessage,url:URL,signal:AbortSignal):Promise<Reply> {
  if(!app.config.clientId)throw Error('authentication_not_configured');
  const saved=unseal(app.config.secret,cookie(request,'tuvuma_auth')),state=Buffer.from(param(url,'state')),expected=Buffer.from(field(saved,'state'));
  const expires=unsignedField(saved,'expires'),code=param(url,'code');
  if(expires===undefined||expires<BigInt(Date.now())||state.length!==expected.length||!timingSafeEqual(state,expected))throw Error('invalid_login');
  if(param(url,'error')==='access_denied')throw Error('authentication_cancelled');
  if(param(url,'error')||!code)throw Error('invalid_login');
  const data=await discovery(app,signal),form=new URLSearchParams({grant_type:'authorization_code',client_id:app.config.clientId,code,
    redirect_uri:app.origin(request)+'/auth/callback',code_verifier:field(saved,'verifier')});
  if(process.env.OIDC_CLIENT_SECRET)form.set('client_secret',process.env.OIDC_CLIENT_SECRET);
  const tokens=await requestJSON(field(data,'token_endpoint'),{method:'POST',body:form},signal,'authentication_failed'),token=field(tokens,'id_token');
  const keys=await requestJSON(field(data,'jwks_uri'),{},signal,'authentication_failed');
  if(!Array.isArray(keys?.keys)||keys.keys.some((key:any)=>{
    if(!key||typeof key!=='object'||Array.isArray(key))return true;
    if(['use','alg','kid','x5u','x5t','x5t#S256'].some(k=>key[k]!=null&&typeof key[k]!=='string')||['key_ops','x5c'].some(k=>key[k]!=null&&(!Array.isArray(key[k])||!key[k].every((v:unknown)=>typeof v==='string'))))return true;
    const required:Record<string,string[]>={RSA:['n','e'],EC:['x','y','crv'],OKP:['x','crv'],oct:['k']};
    return typeof key.kty!=='string'||!Object.hasOwn(required,key.kty)||required[key.kty].some(k=>typeof key[k]!=='string')||['EC','OKP'].includes(key.kty)&&!['P-256','P-384','P-521','Ed25519'].includes(key.crv);
  }))throw Error('authentication_failed');
  let header:ReturnType<typeof decodeProtectedHeader>,claims:any;
  try {parseJSON(Buffer.from(token.split('.')[0],'base64url'));header=decodeProtectedHeader(token);
    if(Object.hasOwn(header,'crit')||!['RS256','RS384','RS512','PS256','PS384','PS512','ES256','ES384','EdDSA'].includes(header.alg??''))throw Error();
    for(const key of keys.keys) {
      if(header.kid!==undefined&&key.kid!==header.kid||key.use!=null&&key.use!=='sig'||key.key_ops!=null&&!key.key_ops.includes('verify')||key.alg!=null&&key.alg!==header.alg)continue;
      try {
        // The current owner imports public coordinates and selects their curve from the signed algorithm.
        const publicKey=key.kty==='RSA'?{kty:'RSA',n:key.n,e:key.e}:key.kty==='EC'?{kty:'EC',x:key.x,y:key.y,crv:header.alg==='ES256'?'P-256':'P-384'}:key.kty==='OKP'?{kty:'OKP',x:key.x,crv:'Ed25519'}:{kty:'oct',k:key.k};
        const verified=await compactVerify(token,await importJWK(publicKey,header.alg),{algorithms:[header.alg!]});
        claims=parseJSON(Buffer.from(verified.payload));break;
      }catch{}
    }
    const audienceMatches=(value:unknown)=>value===app.config.clientId||Array.isArray(value)&&value.length===1&&value[0]===app.config.clientId;
    const now=BigInt(Math.floor(Date.now()/1000)),exp=unsignedField(claims,'exp');
    if(!claims||claims.iss!==app.config.issuer||!audienceMatches(claims.aud)||claims.nonce!==saved.nonce||exp===undefined||exp<=now)throw Error();
    if(Object.hasOwn(claims,'nbf')) {
      const integer=unsignedField(claims,'nbf'),n=claims.nbf;
      const nbf=integer??(typeof n==='number'&&Number.isFinite(n)&&n>=0&&n<2**64?BigInt(Math.round(n)):undefined);
      if(nbf===undefined||nbf>now)throw Error();
    }
  }catch{throw Error('invalid_login');}
  const oidc=await connect(app.config.dbUrl,app.config.database,token,signal);let s;
  try {s=await connect(app.config.dbUrl,app.config.database,undefined,signal);
    await reducer(oidc,()=>oidc.conn.reducers.claimAccount({secret:typeof saved.link==='string'?saved.link:'',session:s!.conn.identity!}),signal);
    await s.status(signal);const response=redirect('/');app.setCookie(request,response,'tuvuma_session',s.token,30*86400);
    app.setCookie(request,response,'tuvuma_auth','',0);app.retain(s);return response;
  }catch(error){s?.disconnect();throw error;}finally{oidc.disconnect();}
}
