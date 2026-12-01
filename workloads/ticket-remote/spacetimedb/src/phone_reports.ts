import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {requireService,viewerActor} from './auth';
import {ensureTicket} from './ticket';
import {maintenancePaused} from './maintenance';
import {coldTicketBlocked,predatesColdBoundary} from './cold_state';
import {noteColdLiveReport} from './cold_restart';
import {reconcileIdle} from './idle_refresh';
import {insertStreamCommand} from './stream';
import {cleanTicket,cleanBackend,cleanEmail,phoneId,publicId,publicHash,trim,nonEmpty,safeToken,safeJsonString,boundedText,parseJson,jsonWithIntegers,parseMillis,saturatingI64,I64_MIN,I64_MAX,addMillis,now,nowOr} from './primitives';
import type {TicketremoteRelayCurrentReport} from './types';

export function clearPhoneBackends(ctx:Context,ticket:string){for(const row of Array.from(ctx.db.ticketremote_phone_backend.ticketId.filter(ticket)))ctx.db.ticketremote_phone_backend.id.delete(row.id);}
function compactPhoneState(desired:string,health:string){
  desired=nonEmpty(desired,'idle');if(!trim(health))return desired;let parsed:unknown;try{parsed=parseJson(trim(health));}catch{return desired;}
  const object=parsed&&typeof parsed==='object'&&!Array.isArray(parsed)?parsed as Record<string,unknown>:{},data=Object.hasOwn(object,'data')?object.data:parsed,fields=data&&typeof data==='object'&&!Array.isArray(data)?data as Record<string,unknown>:{};
  for(const key of ['streamVerdict','streamState','captureState'])if(typeof fields[key]==='string'&&trim(fields[key] as string))return trim(fields[key] as string);
  if(fields.streamActive===true||fields.connected===true)return 'streaming';if(fields.streamActive===false)return 'idle';return desired;
}
export function applyPhoneUpdate(ctx:Context,ticketId:string,backendId:string,attach:string,baseUrl:string,desired:string,health:string,error:string,clock:string){
  const ticket=ensureTicket(ctx,ticketId,'',clock),backend=cleanBackend(backendId),id=phoneId(ticket.id,backend),table=ctx.db.ticketremote_phone_backend,existing=table.id.find(id);attach=nonEmpty(attach,backend);desired=nonEmpty(desired,'idle');const stream=compactPhoneState(desired,health);
  if(existing&&existing.attachName===attach&&existing.baseUrl===trim(baseUrl)&&existing.desiredState===desired&&existing.streamState===stream&&existing.healthJson===health&&existing.lastError===error&&saturatingI64(parseMillis(clock)-parseMillis(existing.lastSeenAt))<60000n)return;
  if(existing)table.id.delete(id);table.insert({id,ticketId:ticket.id,backendId:backend,attachName:attach,baseUrl:trim(baseUrl),desiredState:desired,streamState:stream,healthJson:health,lastError:error,lastSeenAt:clock});
}
export function upsertPhoneReport(ctx:Context,ticketId:string,backendId:string,stream:string,desired:boolean,commandId:string,revision:string,status:string,clock:string){
  const ticket=ensureTicket(ctx,ticketId,'',clock),backend=cleanBackend(backendId),id=phoneId(ticket.id,backend),table=ctx.db.ticketremote_phone_current_report,row={id,ticketId:ticket.id,backendId:backend,streamState:nonEmpty(stream,'idle'),desiredActive:desired,lastCommandId:trim(commandId),lastCommandRevision:trim(revision),statusJson:safeJsonString(status,4096),updatedAt:clock},existing=table.id.find(id);
  if(existing&&existing.streamState===row.streamState&&existing.desiredActive===row.desiredActive&&existing.lastCommandId===row.lastCommandId&&existing.lastCommandRevision===row.lastCommandRevision&&existing.statusJson===row.statusJson)return;
  if(existing)table.id.update(row);else table.insert(row);
}
export function relayLiveForBackground(report:TicketremoteRelayCurrentReport,clock:string){
  if(report.videoClients===0||report.streamVerdict!=='live')return false;const millis=parseMillis(clock),updated=parseMillis(report.updatedAt);if(millis<=0n||updated<=0n||updated>millis||millis-updated>5000n)return false;
  const frame=parseMillis(trim(report.lastFrameAt??''));if(frame<=0n||frame>millis)return false;const visualAge=millis-frame;
  let parsed:ReturnType<typeof jsonWithIntegers>;try{parsed=jsonWithIntegers(report.statusJson,true);}catch{return false;}
  const status=parsed.value&&typeof parsed.value==='object'&&!Array.isArray(parsed.value)?parsed.value as Record<string,unknown>:{},integer=(key:string)=>{const value=parsed.integer(key);return value!==undefined&&value>=I64_MIN&&value<=I64_MAX?value:undefined;},clients=integer('activeVideoClients')??BigInt(report.videoClients);
  let maximum=3000n;if(Object.hasOwn(status,'liveFrameMaxAgeMillis')){const value=integer('liveFrameMaxAgeMillis');if(value===undefined||value<0n)return false;maximum=value<maximum?value:maximum;}
  const reportedAge=integer('lastFrameVisualAgeMillis');return status.live===true&&status.freshnessState==='LIVE_FRESH'&&status.lastFrameVisualAgeKnown===true&&status.phoneClockBoundedCalibrated===true&&status.frameEnvelope==='tsf3'&&clients>0n&&reportedAge!==undefined&&reportedAge>=0n&&reportedAge<=maximum&&visualAge<=maximum;
}
export function upsertRelayReport(ctx:Context,ticketId:string,backendId:string,clients:number,verdict:string,frameAt:string,forwarded:string,status:string,clock:string){
  const ticket=ensureTicket(ctx,ticketId,'',clock),backend=cleanBackend(backendId),id=phoneId(ticket.id,backend),table=ctx.db.ticketremote_relay_current_report,row={id,ticketId:ticket.id,backendId:backend,videoClients:clients,streamVerdict:safeToken(verdict,'unknown'),lastFrameAgoMillis:0,framesForwarded:nonEmpty(forwarded,'0'),statusJson:safeJsonString(status,4096),updatedAt:clock,lastFrameAt:boundedText(trim(frameAt),80)},existing=table.id.find(id);
  if(row.streamVerdict==='live'&&!relayLiveForBackground(row,clock))row.streamVerdict='stale_recovering';
  noteColdLiveReport(ctx,ticket.id,backend,row.streamVerdict,row.lastFrameAt,clock);
  if(existing&&existing.videoClients===row.videoClients&&existing.streamVerdict===row.streamVerdict&&existing.lastFrameAgoMillis===row.lastFrameAgoMillis&&existing.lastFrameAt===row.lastFrameAt&&existing.framesForwarded===row.framesForwarded&&existing.statusJson===row.statusJson)return;
  if(existing)table.id.update(row);else table.insert(row);
}
function upsertViewerFocus(ctx:Context,ticket:string,backend:string,session:string,email:string,active:boolean,clock:string){
  ticket=cleanTicket(ticket);backend=cleanBackend(backend);const scope=publicId(email),stamp=publicHash(`${ticket}:${backend}:${trim(session)}`,8),id=`${ticket}:${backend}:${trim(scope)}:${stamp}`,table=ctx.db.ticketremote_stream_viewer_focus;
  if(!active){table.id.delete(id);reconcileIdle(ctx,ticket,backend,clock);return;}
  const row={id,ticketId:ticket,backendId:backend,publicId:scope,active:true,lastSeenAt:clock,expiresAt:addMillis(clock,90000n),email:cleanEmail(email)};
  if(table.id.find(id))table.id.update(row);else table.insert(row);reconcileIdle(ctx,ticket,backend,clock);
}
export const ticketremote_member_set_stream_focus=db.reducer({ticketId:t.string(),backendId:t.string(),sessionId:t.string(),active:t.bool(),reason:t.string()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=viewerActor(ctx,ticket.id),session=nonEmpty(args.sessionId,ctx.connectionId===null?ctx.sender.toHexString():`ConnectionId(${ctx.connectionId.toHexString()})`),backend=cleanBackend(args.backendId);upsertViewerFocus(ctx,ticket.id,backend,session,email,args.active,clock);
  const table=ctx.db.ticketremote_stream_viewer_focus,expired=[];for(const row of table.ticketBackend.filter([ticket.id,backend])){if(!row.active||parseMillis(row.expiresAt)<=parseMillis(clock))expired.push(row);if(expired.length===100)break;}for(const row of expired)table.id.delete(row.id);
});
export const ticketremote_update_phone=db.reducer({ticketId:t.string(),backendId:t.string(),attachName:t.string(),baseUrl:t.string(),desiredState:t.string(),healthJson:t.string(),lastError:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);applyPhoneUpdate(ctx,args.ticketId,args.backendId,args.attachName,args.baseUrl,args.desiredState,args.healthJson,args.lastError,nowOr(ctx,args.nowArg));
});
export const ticketremote_update_phone_current_report=db.reducer({ticketId:t.string(),backendId:t.string(),streamState:t.string(),desiredActive:t.bool(),lastCommandId:t.string(),lastCommandRevision:t.string(),statusJson:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock);upsertPhoneReport(ctx,ticket.id,args.backendId,args.streamState,args.desiredActive,args.lastCommandId,args.lastCommandRevision,args.statusJson,clock);
});
export const ticketremote_update_relay_current_report=db.reducer({ticketId:t.string(),backendId:t.string(),videoClients:t.u32(),streamVerdict:t.string(),lastFrameAt:t.string(),framesForwarded:t.string(),statusJson:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock);upsertRelayReport(ctx,ticket.id,args.backendId,args.videoClients,args.streamVerdict,args.lastFrameAt,args.framesForwarded,args.statusJson,clock);
});
export const ticketremote_append_stream_command=db.reducer({ticketId:t.string(),backendId:t.string(),commandId:t.string(),commandType:t.string(),revision:t.string(),reason:t.string(),payloadJson:t.string(),ttlMillis:t.u32(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);if(maintenancePaused(ctx,args.ticketId)&&!['stop','control_exit','control_code_browser_capture'].includes(args.commandType))return;if(coldTicketBlocked(ctx,args.ticketId))return;
  const clock=nowOr(ctx,args.nowArg),type=nonEmpty(args.commandType,'command'),reason=nonEmpty(args.reason,'stream_command');if(predatesColdBoundary(ctx,args.ticketId,args.backendId,clock))return;if(type!=='start')throw new SenderError('ticket_client_reload_required');
  const id=phoneId(args.ticketId,args.backendId),desired=ctx.db.ticketremote_stream_desired_state.id.find(id),idle=!!desired&&!desired.desiredActive&&desired.viewerCount===0,report=ctx.db.ticketremote_relay_current_report.id.find(id),opening=['stream_prewarm','index_auth_prewarm','video_socket_open'].includes(reason);
  if(report&&relayLiveForBackground(report,clock)||idle&&!opening)return;insertStreamCommand(ctx,args.ticketId,args.backendId,args.commandId,type,args.revision,reason,args.payloadJson,BigInt(args.ttlMillis),clock);
});
