import assert from 'node:assert/strict';
import {generateKeyPairSync,createHash,createPublicKey,verify} from 'node:crypto';
import {writeFileSync,rmSync,mkdtempSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {Config,tokenTTL} from '../src/config.ts';
const privateDir=pathToFileURL(mkdtempSync(join(tmpdir(),'ticket-sidecar-signing-'))+'/');
const token=new URL('synthetic-token',privateDir),key=new URL('synthetic-rsa',privateDir);
writeFileSync(token,'synthetic-private-sidecar-token-of-enough-bytes',{mode:0o600});
let count=0;
try {
  for(const type of ['pkcs1','pkcs8']) {
    const {privateKey,publicKey}=generateKeyPairSync('rsa',{modulusLength:2048});
    writeFileSync(key,privateKey.export({format:'pem',type}),{mode:0o600});
    const cfg=new Config({TICKET_REMOTE_SPACETIME_DATABASE:'synthetic',TICKET_REMOTE_SPACETIME_JWT_PRIVATE_KEY_FILE:key.pathname,TICKET_REMOTE_SPACETIME_SIDECAR_WRITE_TOKEN_FILE:token.pathname,TICKET_REMOTE_SPACETIME_OIDC_ISSUER:'synthetic-issuer'});
    const kid=createHash('sha256').update(createPublicKey(privateKey).export({type:'pkcs1',format:'der'})).digest('hex').slice(0,16);
    for(const [kind,jwt] of [['service',cfg.serviceToken()],['member',cfg.memberToken('user@example.invalid').token],['guest',cfg.guestToken('invite-1','session-1').token]]) {
      const [head,body,sig]=jwt.split('.');
      assert(verify('RSA-SHA256',Buffer.from(`${head}.${body}`),publicKey,Buffer.from(sig,'base64url')));
      const h=JSON.parse(Buffer.from(head,'base64url')),c=JSON.parse(Buffer.from(body,'base64url'));
      assert.equal(h.kid,kid);assert.equal(h.alg,'RS256');assert.equal(c.iss,'synthetic-issuer');assert.deepEqual(c.aud,['spacetimedb']);assert.equal(c.exp-c.iat,kind==='service'?300:1800);
      assert.deepEqual(c.roles,[kind==='service'?'ticketremote_service':`ticketremote_${kind}_proxy`]);
      if(kind==='member') {assert.equal(c.sub,'member:user@example.invalid');assert.equal(c.email_verified,true);assert.equal(c.email,'user@example.invalid');}
      if(kind==='guest') {assert.equal(c.sub,'guest:invite-1:session-1');assert.equal(c.invitation_id,'invite-1');assert.equal(c.trial_session_id,'session-1');assert.equal(c.email,undefined);assert.equal(c.email_verified,undefined);}
      ++count;
    }
    cfg.ttl=-1n;
    assert.equal(JSON.parse(Buffer.from(cfg.serviceToken().split('.')[1],'base64url')).exp,undefined);++count;
    const override=new Config({TICKET_REMOTE_SPACETIME_DATABASE:'synthetic',TICKET_REMOTE_SPACETIME_JWT_PRIVATE_KEY_FILE:key.pathname,TICKET_REMOTE_SPACETIME_SIDECAR_WRITE_TOKEN_FILE:token.pathname,TICKET_REMOTE_SPACETIME_PROXY_TOKEN_TTL:'10m'});
    const overrideClaims=JSON.parse(Buffer.from(override.memberToken('user@example.invalid').token.split('.')[1],'base64url'));
    assert.equal(overrideClaims.exp-overrideClaims.iat,600);++count;
    const unbounded=new Config({TICKET_REMOTE_SPACETIME_DATABASE:'synthetic',TICKET_REMOTE_SPACETIME_JWT_PRIVATE_KEY_FILE:key.pathname,TICKET_REMOTE_SPACETIME_SIDECAR_WRITE_TOKEN_FILE:token.pathname,TICKET_REMOTE_SPACETIME_PROXY_TOKEN_TTL:'never'});
    assert.notEqual(JSON.parse(Buffer.from(unbounded.memberToken('user@example.invalid').token.split('.')[1],'base64url')).exp,undefined);++count;
  }
  for(const [text,expected] of [['',300n],['never',-1n],[' no-expiry ',-1n],['5m',300n],['1s',60n],['500ms',60n],['300000ms',300n],['-100',60n],['999999999999999999999h',1080000n],['9223372036854775807h',9223372036854775807n]]) {assert.equal(tokenTTL(text),expected);++count;}
  console.log(`PASS ${count} inherited signing/TTL contract cases using synthetic PKCS1/PKCS8 keys; no database`);
}finally {rmSync(privateDir,{recursive:true,force:true});}
