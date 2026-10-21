import {DbConnection,type EventContext} from './module_bindings/index';
import {parseJSON} from './json';
import type {WebSocket} from 'ws';
import {WebSocket as NativeWebSocket} from 'ws';
// The pinned SDK owns decompression; the producer resolves its unexported adapter.
import {WebsocketDecompressAdapter} from 'tuvuma-sdk-decompression';

export function wait<T>(promise:Promise<T>,milliseconds=10000,signal?:AbortSignal,cancel?:()=>void):Promise<T> {
  return new Promise((yes,no)=>{
    let timer:ReturnType<typeof setTimeout>|undefined,finished=false;
    const done=(error?:unknown,value?:T)=>{if(finished)return;finished=true;clearTimeout(timer);signal?.removeEventListener('abort',abort);error?no(error):yes(value as T);};
    const abort=()=>{cancel?.();done(Error('database_unavailable'));};
    if(milliseconds)timer=setTimeout(abort,milliseconds);
    signal?.addEventListener('abort',abort,{once:true});
    promise.then(value=>done(undefined,value),error=>done(error));
    if(signal?.aborted)abort();
  });
}
type Client={socket:WebSocket,queue:string[],sending:boolean,lagged:boolean};
export type Subscription=ReturnType<ReturnType<DbConnection['subscriptionBuilder']>['subscribe']>;
type PendingSubscription={promise:Promise<Subscription>,controller:AbortController,waiters:number,complete:boolean};
export class Session {
  last=Date.now();serial:Promise<unknown>=Promise.resolve();clients=new Set<Client>();
  private ready?:PendingSubscription;private statusReady?:Promise<Subscription>;private closed=false;
  constructor(readonly conn:DbConnection,readonly token:string) {
    conn.db.snapshot_view.onInsert(ctx=>this.changed(ctx));conn.db.snapshot_view.onUpdate(ctx=>this.changed(ctx));conn.db.snapshot_view.onDelete(ctx=>this.changed(ctx));
    conn.db.account_status_view.onInsert(ctx=>this.changed(ctx));conn.db.account_status_view.onUpdate(ctx=>this.changed(ctx));conn.db.account_status_view.onDelete(ctx=>this.changed(ctx));
  }
  get active(){return !this.closed&&this.conn.isActive&&!this.conn.isDisconnectRequested;}
  touch(){this.last=Date.now();}
  disconnect(code=1013,reason='Database connection interrupted') {
    this.closed=true;this.conn.disconnect();
    for(const client of this.clients)client.socket.close(code,reason);
  }
  ended(){for(const client of this.clients)client.socket.close();}
  private changed(ctx:EventContext) {
    if(!this.active)return;
    const event=ctx.event;
    if(event.tag==='SubscribeApplied'||event.tag==='Reducer'&&['select','select_media'].includes(event.value.reducer.name))return;
    // Cached views may arrive in different updates during suspension/restoration.
    // Only the caller's authoritative status read can decide that a binding ended.
    const message=JSON.stringify({type:'changed'});
    for(const client of this.clients){if(client.queue.length>=64)client.lagged=true;else client.queue.push(message);void this.send(client);}
  }
  private async send(client:Client) {
    if(client.sending)return;client.sending=true;
    try {
      while(client.queue.length&&client.socket.readyState===1) {
        if(client.lagged){client.socket.close(1013,'Database connection interrupted');break;}
        const value=client.queue.shift()!;
        await wait(new Promise<void>((yes,no)=>client.socket.send(value,error=>error?no(error):yes())),10000);
      }
    }catch{client.socket.terminate();}finally{client.sending=false;}
  }
  addClient(socket:WebSocket) {
    const client:Client={socket,queue:[],sending:false,lagged:false};this.clients.add(client);
    socket.once('close',()=>this.clients.delete(client));socket.once('error',()=>this.clients.delete(client));
  }
  async status(signal?:AbortSignal){
    if(!this.active)throw Error('database_unavailable');
    if(!this.statusReady){this.statusReady=subscribe(this,'SELECT * FROM account_status');this.statusReady.catch(()=>{this.statusReady=undefined;});}
    await wait(this.statusReady,10000,signal);
    try{const data=await this.account({statusOnly:true},signal);return {...data.profile,restricted:data.restricted,admin:data.admin};}
    catch(error){if(/not_authenticated/.test(error instanceof Error?error.message:String(error)))throw Error('not_authenticated');throw error;}
  }
  async account(payload:object,signal?:AbortSignal){return parseJSON(await wait(this.conn.procedures.accountRead({payload:JSON.stringify(payload)}),10000,signal));}
  async snapshot(signal?:AbortSignal) {
    if(!this.active)throw Error('database_unavailable');
    let pending=this.ready;
    if(!pending){const controller=new AbortController();pending={promise:subscribe(this,'SELECT * FROM snapshot',controller.signal),controller,waiters:0,complete:false};this.ready=pending;
      const current=pending;pending.promise.then(()=>{current.complete=true;},()=>{if(this.ready===current)this.ready=undefined;});}
    pending.waiters++;
    try{await wait(pending.promise,0,signal);}finally{
      pending.waiters--;
      if(!pending.complete&&!pending.waiters){pending.controller.abort();if(this.ready===pending)this.ready=undefined;}
    }
    if(!this.active)throw Error('database_unavailable');
    const row=[...this.conn.db.snapshot_view.iter()][0];
    if(!row){const status=await this.status(signal);throw Error(status.restricted?'account_suspended':'database_unavailable');}
    return parseJSON(row.json);
  }
}
export async function connect(uri:string,database:string,token?:string,signal?:AbortSignal,seconds=10,compression:'brotli'|'none'='brotli'):Promise<Session> {
  let connection:DbConnection|undefined,session:Session|undefined,settled=false;const transport=new AbortController();
  const promise=new Promise<Session>((yes,no)=>{
    try{if(new URL(uri).search)throw Error();connection=DbConnection.builder().withUri(uri).withDatabaseName(database).withToken(token).withCompression(compression)
      .withWSFn(async args=>{
        const url=new URL(args.url);url.pathname=url.pathname.replace(/\/?$/,'/')+`v1/database/${args.nameOrAddress}/subscribe`;
        url.searchParams.set('compression',args.compression==='brotli'?'Brotli':'None');
        if(args.confirmedReads!==undefined)url.searchParams.set('confirmed',String(args.confirmedReads));
        const socket=new NativeWebSocket(url,'v2.bsatn.spacetimedb',{headers:args.authToken?{Authorization:`Bearer ${args.authToken}`}:{}});socket.binaryType='arraybuffer';
        socket.on('error',()=>{});const abort=()=>socket.terminate();transport.signal.addEventListener('abort',abort,{once:true});
        socket.once('close',()=>transport.signal.removeEventListener('abort',abort));if(transport.signal.aborted)abort();
        return new WebsocketDecompressAdapter(socket);
      })
      .onConnect((conn,_identity,saved)=>{if(settled||signal?.aborted){conn.disconnect();return;}session=new Session(conn,saved);yes(session);})
      .onConnectError(()=>no(Error('database_unavailable')))
      .onDisconnect(()=>{session?.disconnect();no(Error('database_unavailable'));}).build();
    }catch{no(Error('database_unavailable'));}
  });
  try{return await wait(promise,seconds*1000,signal,()=>{transport.abort();connection?.disconnect();});}
  catch{transport.abort();connection?.disconnect();throw Error('database_unavailable');}
  finally{settled=true;}
}
export async function subscribe(session:Session,query:string,signal?:AbortSignal):Promise<Subscription> {
  if(!session.active)throw Error('database_unavailable');
  let handle:Subscription|undefined;
  try {
    await wait(new Promise<void>((yes,no)=>{handle=session.conn.subscriptionBuilder().onApplied(()=>yes()).onError(()=>no(Error('database_unavailable'))).subscribe(query);}),10000,signal);
    if(!session.active)throw Error('database_unavailable');return handle!;
  }catch{handle?.unsubscribe();throw Error('database_unavailable');}
}
export async function reducer(session:Session,invoke:()=>Promise<unknown>,signal?:AbortSignal) {
  if(!session.active||signal?.aborted)throw Error('database_unavailable');
  return wait(invoke(),10000,signal);
}
export function serial<T>(session:Session,invoke:()=>Promise<T>,signal?:AbortSignal):Promise<T> {
  const run=()=>{if(signal?.aborted)throw Error('database_unavailable');return invoke();};
  const result=session.serial.then(run,run);session.serial=result.catch(()=>{});return wait(result,0,signal);
}
