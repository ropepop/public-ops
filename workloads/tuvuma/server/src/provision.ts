import {openSync,writeFileSync,fsyncSync,closeSync,linkSync,unlinkSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {randomUUID} from 'node:crypto';
import {connect,type Session} from './database';

export async function provision(args:string[]) {
  if(args.length<3||args.slice(0,3).some(s=>!s))throw Error('Usage: tsx provision-uploader.ts <server-url> <database> <new-token-file>');
  const controller=new AbortController();let session:Session|undefined,temporary:string|undefined;
  const cleanup=()=>{controller.abort();session?.disconnect();if(temporary)try{unlinkSync(temporary);}catch{}};
  const term=()=>{cleanup();process.exit(143);},interrupt=()=>{cleanup();process.exit(130);},fileLimit=()=>{};
  process.once('SIGTERM',term);process.once('SIGINT',interrupt);process.on('SIGXFSZ',fileLimit);
  const timer=setTimeout(()=>{cleanup();console.error('Uploader provisioning timed out');process.exit(1);},15000);
  try {
    session=await connect(args[0],args[1],undefined,controller.signal,15,'none');const target=args[2];temporary=join(dirname(target),`.tuvuma-uploader-${randomUUID()}.tmp`);
    let fd:number|undefined;try{fd=openSync(temporary,'wx',0o600);writeFileSync(fd,session.token);fsyncSync(fd);linkSync(temporary,target);}finally{if(fd!==undefined)closeSync(fd);}
    unlinkSync(temporary);temporary=undefined;console.log(JSON.stringify({uploaderIdentity:session.conn.identity!.toHexString()}));
  }catch{throw Error('Uploader provisioning failed');}
  finally{clearTimeout(timer);cleanup();process.off('SIGTERM',term);process.off('SIGINT',interrupt);process.off('SIGXFSZ',fileLimit);}
}
