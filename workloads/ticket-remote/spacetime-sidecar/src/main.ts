import {createServer, type IncomingMessage, type ServerResponse} from 'node:http';
import {setGlobalLogLevel} from 'spacetimedb';
import {Config,stringify} from './config';
import {App} from './app';
import {HttpError} from './errors';

setGlobalLogLevel('error');
let cfg:Config;
try {cfg=new Config(process.env);} catch(error) {
  console.error(`ticket_remote_spacetime_sidecar config error: ${error instanceof Error?error.message:'invalid configuration'}`);process.exit(2);
}
const app=new App(cfg);
void app.connectLoop();
const jsonHeaders={'Content-Type':'application/json','Cache-Control':'no-store','X-Content-Type-Options':'nosniff','Connection':'close'};
function respond(res:ServerResponse,status:number,value:unknown) {
  if(res.destroyed)return;
  const body=Buffer.from(stringify(value));
  res.writeHead(status,{...jsonHeaders,'Content-Length':body.length});res.end(body);
}
async function events(res:ServerResponse,kind:'control'|'monitoring') {
  res.shouldKeepAlive=false;res.useChunkedEncodingByDefault=false;
  res.writeHead(200,{'Content-Type':'application/x-ndjson','Cache-Control':'no-store','Connection':'close'});
  res.flushHeaders();
  let seen=-1n;
  while(!res.destroyed) {
    app.ensureReady();
    const generation=app.generations[kind];
    let data='\n';
    if(seen!==generation) {
      data=kind==='control'?stringify(app.authority()):'{"changed":true}';
      if(kind==='control' && Buffer.byteLength(data)>=1024*1024)throw Error('stream authority exceeded message limit');
      data+='\n';seen=generation;
    }
    await new Promise<void>((resolve,reject)=>{
      const finish=(error?:Error)=>{clearTimeout(timer);res.off('close',closed);error?reject(error):resolve();};
      const closed=()=>finish(Error('event stream closed'));
      const timer=setTimeout(()=>res.destroy(),5000);
      res.once('close',closed);res.write(data,error=>finish(error??undefined));
    });
    await new Promise<void>(resolve=>{
      const done=()=>{clearTimeout(timer);app.changed.off(kind,done);res.off('close',done);resolve();};
      const timer=setTimeout(done,5000);
      app.changed.once(kind,done);res.once('close',done);
      if(app.generations[kind]!==seen || res.destroyed)done();
    });
  }
}
async function handle(req:IncomingMessage,res:ServerResponse) {
  req.socket.setTimeout(3000,()=>req.destroy());
  try {
    const headers:Record<string,string>=Object.create(null);
    for(let i=0;i<req.rawHeaders.length;i+=2) {
      const utf8=(s:string)=>new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(Buffer.from(s,'latin1'));
      const name=utf8(req.rawHeaders[i]).trim().toLowerCase();
      if(!name || Object.hasOwn(headers,name))throw new HttpError(400,'invalid HTTP request');
      headers[name]=utf8(req.rawHeaders[i+1]).trim();
    }
    if(headers['transfer-encoding'])throw new HttpError(400,'invalid HTTP request');
    const contentLength=headers['content-length']??'0';
    if(!/^\+?\d+$/.test(contentLength))throw new HttpError(400,'invalid HTTP request');
    if(BigInt(contentLength)>65536n)throw new HttpError(413,'request body too large');
    const chunks:Buffer[]=[];let bytes=0;
    for await(const chunk of req) {bytes+=chunk.length;if(bytes>65536)throw new HttpError(413,'request body too large');chunks.push(chunk);}
    if(bytes!==Number(contentLength))throw new HttpError(400,'invalid HTTP request');
    req.socket.setTimeout(0);
    const target=new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(Buffer.from(req.url??'','latin1'));
    const [path,query='']=target.split(/\?(.*)/s),method=req.method??'';
    const request={method,path,query:new URLSearchParams(query),headers,body:Buffer.concat(chunks)};
    if(method==='GET' && ['/internal/v1/stream-control/events','/internal/v1/monitoring/events'].includes(path)) {
      app.authorize(request);app.ensureReady();
      await events(res,path==='/internal/v1/monitoring/events'?'monitoring':'control');return;
    }
    respond(res,200,await app.route(request));
  }catch(error) {
    if(res.headersSent) {res.destroy();return;}
    const known=error instanceof HttpError;
    respond(res,known?error.status:400,{error:known?error.message:'invalid HTTP request'});
  }
}
const server=createServer({maxHeaderSize:16*1024,requestTimeout:3000,headersTimeout:3000},(req,res)=>void handle(req,res));
server.maxHeadersCount=0;
server.on('checkContinue',(req,res)=>void handle(req,res));
server.on('clientError',(_error,socket)=>{
  if(!socket.writable)return;
  const body=JSON.stringify({error:'invalid HTTP request'});
  socket.end(`HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: ${Buffer.byteLength(body)}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n${body}`);
});
server.on('error',()=>{console.error('ticket_remote_spacetime_sidecar http error: bind or accept failed');process.exit(1);});
const address=cfg.bindAddr.match(/^(?:\[([^\]]+)\]|([^:]+)):(\d+)$/);
if(!address) {console.error('ticket_remote_spacetime_sidecar http error: invalid bind address');process.exit(1);}
server.listen(Number(address[3]),address[1]??address[2],()=>console.error(`ticket_remote_spacetime_sidecar listening on ${cfg.bindAddr}`));
