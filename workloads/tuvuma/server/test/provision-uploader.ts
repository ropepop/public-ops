// Actual documented CLI -> owned database -> scoped upload; no live credentials.
import assert from 'node:assert/strict';
import {spawn,execFileSync} from 'node:child_process';
import {mkdtemp,writeFile,readFile,stat,readdir,rm,chmod,symlink,mkdir} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {resolve,join} from 'node:path';
import {randomUUID,createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {setTimeout as delay} from 'node:timers/promises';
import sharp from 'sharp';
import {DbConnection} from '../src/module_bindings/index';

const root=resolve('.'),own=await mkdtemp(join(tmpdir(),'tuvuma-uploader-e2e.'));
await chmod(own,0o700);
const frozen=join(root,`.provision-uploader-frozen-${randomUUID()}.ts`);
await writeFile(frozen,execFileSync('git',['show','be01e299:workloads/tuvuma/server/provision-uploader.ts']),{mode:0o600});
const native=resolve('target/debug/tuvuma-server'),name=`tuvuma-uploader-test-${randomUUID()}`;
const children=new Set<ReturnType<typeof spawn>>(),connections:DbConnection[]=[];
const config=join(own,'cli.toml');
let checks=0;let success=false;const timings:{kind:string,ms:number}[]=[];
function check(value:unknown,message:string){assert(value,message);checks++;}
async function port(){const s=createServer();await new Promise<void>(yes=>s.listen(0,'127.0.0.1',yes));const p=(s.address() as any).port;await new Promise<void>(yes=>s.close(()=>yes()));return p;}
const db=`http://127.0.0.1:${await port()}`,base=`http://127.0.0.1:${await port()}`;
function child(command:string,args:string[],env=process.env){const p=spawn(command,args,{cwd:root,env,stdio:['ignore','pipe','pipe']});children.add(p);p.once('exit',()=>children.delete(p));return p;}
async function stop(p:ReturnType<typeof spawn>){if(p.exitCode===null&&p.signalCode===null){const done=new Promise<void>(yes=>p.once('exit',()=>yes()));p.kill('SIGTERM');await done;}check(!children.has(p),'Owned process reaped');}
function cli(args:string[]){return execFileSync('spacetime',['--config-path',config,...args],{cwd:root,stdio:['ignore','pipe','pipe']});}
async function run(kind:string,args:string[],signal?:string){
  const command=kind==='old'||kind==='shim'?process.execPath:native;
  const argv=kind==='old'?['--import','tsx',frozen,...args]:kind==='shim'?['--import','tsx','provision-uploader.ts',...args]:['provision-uploader',...args];
  const start=performance.now(),p=child(command,argv);let out='',err='';
  p.stdout!.on('data',b=>out+=b);p.stderr!.on('data',b=>err+=b);
  if(signal)setTimeout(()=>p.kill(signal as NodeJS.Signals),400);
  const code=await new Promise<number|null>(yes=>p.once('exit',yes));
  return {code,signal:p.signalCode,out,err,ms:performance.now()-start,pid:p.pid};
}
function identity(output:string){
  const rows=output.split(/\r?\n/).flatMap(line=>{try{return[JSON.parse(line)];}catch{return[];}}).filter(value=>typeof value?.uploaderIdentity==='string');
  check(rows.length===1&&Object.keys(rows[0]).join(',')==='uploaderIdentity','Exactly one identity result with no credential fields');
  return rows[0].uploaderIdentity as string;
}
async function connect(token?:string){return new Promise<DbConnection>((yes,no)=>DbConnection.builder().withUri(db).withDatabaseName(name).withToken(token).withCompression('none').onConnect((conn)=>{connections.push(conn);yes(conn);}).onConnectError((_ctx,e)=>no(e)).build());}
const instance=child('spacetime',['--config-path',config,'start','--listen-addr',new URL(db).host,'--data-dir',join(own,'db'),'--page_pool_max_size','67108864','--non-interactive']);
let web:ReturnType<typeof spawn>|undefined;
try{
  for(let n=0;;n++){try{if((await fetch(db+'/v1/ping')).ok)break;}catch{}assert(n<150,'Owned DB did not start');await delay(100);}
  cli(['publish',name,'--server',db,'--bin-path','../spacetimedb/target/wasm32-unknown-unknown/release/tuvuma.opt.wasm','--yes','--delete-data=never']);
  const issued:{kind:string,path:string,id:string,token:string}[]=[];
  for(const kind of ['old','native','old','shim']){
    const path=join(own,`token-${issued.length}`),r=await run(kind,[db,name,path,'ignored-extra']);
    check(r.code===0&&r.signal===null,`${kind} actual provisioning succeeds`);
    const id=identity(r.out),token=await readFile(path,'utf8');
    check(/^[a-f0-9]{64}$/.test(id),'Only64-digit identity in result');
    check((await stat(path)).mode%512===0o600,'Secret file600');
    check(!r.out.includes(token)&&!r.err.includes(token),'Secret never printed');
    const c=await connect(token);check(c.identity!.toHexString()===id,'Saved token reconnects to printed identity');
    const denied=await fetch(`${db}/v1/database/${name}/sql`,{method:'POST',headers:{Authorization:`Bearer ${token}`},body:'SELECT * FROM profile'});
    check(!denied.ok,'New identity cannot read private profiles');
    issued.push({kind,path,id,token});
    timings.push({kind,ms:r.ms});
  }
  check(new Set(issued.map(x=>x.id)).size===4,'Provisioning identities are distinct');
  const file=join(own,'existing');await writeFile(file,'unchanged',{mode:0o600});
  const link=join(own,'link');await symlink(file,link);
  const deniedDir=join(own,'denied');await import('node:fs/promises').then(fs=>fs.mkdir(deniedDir,{mode:0o000}));
  for(const kind of ['old','native']){
    for(const path of [file,link,join(own,'missing','token'),join(deniedDir,'token')]){
      const r=await run(kind,[db,name,path]);check(r.code!==0&&!r.out.includes('uploaderIdentity'),`${kind} refuses invalid output target`);
      check(await readFile(file,'utf8')==='unchanged','Existing target and symlink destination preserved');
      check(!(await readdir(own)).some(n=>n.startsWith('.tuvuma-uploader-')),'No partial staging token');
    }
    check((await run(kind,[])).code!==0,'Missing arguments denied');
    check((await run(kind,[db,'does-not-exist',join(own,'absent')])).code!==0,'Missing database denied');
    check((await run(kind,['not a url',name,join(own,'bad-url')])).code!==0,'Malformed URL denied');
  }
  const sizeControls=[];
  for(const kind of ['old','native']){
    const directory=join(own,'size-'+kind);await mkdir(directory,{mode:0o700});const path=join(directory,'token');
    const executable=kind==='old'?process.execPath:native,args=kind==='old'?['--import','tsx',frozen,db,name,path]:['provision-uploader',db,name,path];
    // Python normally ignores SIGXFSZ; explicitly restore its default before
    // exec so the control observes the target runtime's real signal policy.
    const p=child('python3',['-c','import os,resource,signal,sys; signal.signal(signal.SIGXFSZ,signal.SIG_DFL); resource.setrlimit(resource.RLIMIT_FSIZE,(100,100)); os.execv(sys.argv[1],sys.argv[1:])',executable,...args]);
    let out='',err='';p.stdout!.on('data',b=>out+=b);p.stderr!.on('data',b=>err+=b);
    const code=await new Promise<number|null>(yes=>p.once('exit',yes)),files=await readdir(directory);
    sizeControls.push({kind,code,signal:p.signalCode,files});
    check(code!==0||p.signalCode!==null,'Actual100-byte file limit refuses credential publication');
    check(!out.includes('uploaderIdentity'),'Failed file-limit command prints no identity');
    await mkdir(resolve('../../../output/rust-migration'),{recursive:true});
    await writeFile(resolve('../../../output/rust-migration/tuvuma-uploader-file-limit.json'),JSON.stringify(sizeControls,null,2)+'\n',{mode:0o600});
    if(kind==='native')check(files.length===0,'Native file-limit failure removes partial staging token');
  }
  // Both real SDKs encounter an ordinary TCP peer that never completes setup.
  const sockets=new Set<import('node:net').Socket>(),stall=createServer(socket=>{sockets.add(socket);socket.once('close',()=>sockets.delete(socket));});
  await new Promise<void>(yes=>stall.listen(0,'127.0.0.1',yes));const stalled=`http://127.0.0.1:${(stall.address() as any).port}`;
  try{
    for(const kind of ['old','native']){
      const timeout=await run(kind,[stalled,name,join(own,'timeout')]);
      check(timeout.code===1&&timeout.err.includes('Uploader provisioning timed out'),'Whole connection deadline');
      check(timeout.ms>=14900&&timeout.ms<18000,'Actual15-second timeout');
      for(const signal of ['SIGTERM','SIGINT']){
        const r=await run(kind,[stalled,name,join(own,'interrupted')],signal);
        check(r.code!==0||r.signal!==null,'Interrupted command exits');
        check(r.ms<2500,'Interruption promptly reaps owner');
      }
    }
    check(!(await readdir(own)).some(n=>['timeout','interrupted'].includes(n)||n.startsWith('.tuvuma-uploader-')),'No incomplete output after timeout or interruption');
  }finally{for(const s of sockets)s.destroy();await new Promise<void>(yes=>stall.close(()=>yes()));}
  const uploader=issued[1];
  web=child(native,[],{...process.env,PORT:new URL(base).port,HOST:'127.0.0.1',SPACETIME_URL:db,SPACETIME_DATABASE:name,MEDIA_UPLOAD_TOKEN:uploader.token,OIDC_CLIENT_ID:'',PUBLIC_ORIGIN:'',COOKIE_SECRET:''});
  for(let n=0;;n++){try{if((await fetch(base+'/healthz')).ok)break;}catch{}assert(n<100,'Owned web did not start');await delay(100);}
  const g=await fetch(base+'/api/session',{method:'POST',headers:{'Content-Type':'application/json',Origin:base},body:JSON.stringify({adult:true,language:'lv'})});
  check(g.ok,'Actual guest session');const cookie=g.headers.getSetCookie()[0].split(';')[0],guest=await connect(cookie.split('=')[1]);
  const png=await sharp({create:{width:16,height:16,channels:3,background:'#aaaaaa'}}).png().toBuffer();
  const upload=()=>fetch(base+'/api/media?private=1',{method:'POST',headers:{Cookie:cookie,Origin:base,'Content-Type':'image/png'},body:png});
  check(!(await upload()).ok,'Initially unprivileged uploader cannot upload');
  cli(['call',name,'configure',guest.identity!.toHexString(),uploader.id,'""','""','--server',db]);
  const sent=await upload();check(sent.ok,'Exact saved credential uploads after owner grants it');const media=await sent.json();
  const retrieved=await fetch(base+`/api/media/${media.id}`,{headers:{Cookie:cookie}});
  check(retrieved.ok&&retrieved.headers.get('content-type')==='image/webp','Owner retrieves actual converted media');
  const full=await sharp(Buffer.from(await retrieved.arrayBuffer())).metadata();
  check(full.format==='webp'&&full.width===16&&full.height===16,'Private PNG is actually converted to expected WebP');
  const thumbnail=await fetch(base+`/api/media/${media.id}?thumb=1`,{headers:{Cookie:cookie}});
  check(thumbnail.ok&&(await sharp(Buffer.from(await thumbnail.arrayBuffer())).metadata()).format==='webp','Owner retrieves actual converted thumbnail');
  check(!(await fetch(base+`/api/media/${media.id}`)).ok,'Anonymous media access denied');
  const stored=cli(['sql',name,'SELECT id FROM media_meta','--server',db]).toString();check(stored.includes(media.id),'Uploaded result stored durably');
  for(const table of ['media_blob','media_thumbnail'])check(cli(['sql',name,`SELECT id FROM ${table}`,'--server',db]).toString().includes(media.id),'Both converted outputs stored durably');
  const privateRead=await fetch(`${db}/v1/database/${name}/sql`,{method:'POST',headers:{Authorization:`Bearer ${uploader.token}`},body:'SELECT * FROM profile'});check(!privateRead.ok,'Upload grant does not expose profile data');
  await stop(web);web=undefined;
  // Exercise the existing web auth owner after the shared SDK connector change.
  // Its unchanged CLI calls use this private config through an owned PATH shim.
  const commands=join(own,'commands');await mkdir(commands,{mode:0o700});
  const spacetime=execFileSync('sh',['-c','command -v spacetime'],{encoding:'utf8'}).trim();
  const quote=(value:string)=>"'"+value.replaceAll("'","'\\''")+"'";
  await writeFile(join(commands,'spacetime'),`#!/bin/sh\nexec ${quote(spacetime)} --config-path ${quote(config)} "$@"\n`,{mode:0o700});
  const auth=child(process.execPath,['--import','tsx','test/auth-integration.ts'],{...process.env,SPACETIME_URL:db,TUVUMA_SERVER_BINARY:native,PATH:commands+':'+process.env.PATH});
  let authOut='',authErr='';auth.stdout!.on('data',b=>authOut+=b);auth.stderr!.on('data',b=>authErr+=b);
  const authCode=await new Promise<number|null>(yes=>auth.once('exit',yes));
  check(authCode===0&&authOut.includes('PASS:'),'Existing real HTTP/OIDC/recovery/denial regression succeeds');
  check(!authOut.includes(uploader.token)&&!authErr.includes(uploader.token),'Web regression does not print credential');
  await writeFile(resolve('../../../output/rust-migration/tuvuma-uploader-auth-regression.log'),authOut+authErr,{mode:0o600});
  success=true;
}finally{
  await chmod(join(own,'denied'),0o700).catch(()=>{});
  for(const c of connections)c.disconnect();
  for(const p of [...children])await stop(p);
  await rm(frozen,{force:true});await rm(own,{recursive:true,force:true});
  check(children.size===0,'All owned processes gone');
}
if(success){
  const receipt={baseline:'be01e299bf068e5805064776d05c5a6d93c10269',checks,timings,nativeSha256:createHash('sha256').update(await readFile(native)).digest('hex'),ownedCleanup:true,productionEffects:false,existingWebAuthRegression:'passed'};
  await writeFile(resolve('../../../output/rust-migration/tuvuma-uploader-proof.json'),JSON.stringify(receipt,null,2)+'\n',{mode:0o600});
  console.log(`PASS ${checks} actual provisioning/file/SDK/deadline/interruption/upload/auth/cleanup checks`);
}
