import type {Context} from './schema';
import {ensureTicket} from './ticket';
import {coldBlocks} from './cold_restart';
import {cleanTicket,cleanBackend,phoneId,parseMillis,nonEmpty,boundedText,safeToken,safeJsonString,addMillis,saturatingU32} from './primitives';

export function upsertCommandSignal(ctx:Context,ticket:string,backend:string,revision:string,clock:string){
  const id=phoneId(ticket,backend),pendingCount=Array.from(ctx.db.ticketremote_stream_command.ticketBackendStatus.filter([ticket,backend,'pending'])).filter(row=>parseMillis(row.expiresAt)>parseMillis(clock)).length>>>0;
  const table=ctx.db.ticketremote_stream_command_signal,row={id,ticketId:cleanTicket(ticket),backendId:cleanBackend(backend),revision:nonEmpty(revision,clock),pendingCount,updatedAt:clock},existing=table.id.find(id);
  if(existing&&existing.pendingCount===row.pendingCount&&existing.revision===row.revision)return;
  if(existing)table.id.update(row);else table.insert(row);
}
export function purgeIdleBackgroundCommands(ctx:Context,ticket:string,backend:string,revision:string,clock:string){
  ticket=cleanTicket(ticket);backend=cleanBackend(backend);
  const rows=Array.from(ctx.db.ticketremote_stream_command.ticketBackendStatus.filter([ticket,backend,'pending'])).filter(row=>row.commandType==='start');
  for(const row of rows)ctx.db.ticketremote_stream_command.id.delete(row.id);
  if(rows.length)upsertCommandSignal(ctx,ticket,backend,revision,clock);
  return saturatingU32(rows.length);
}
export function upsertDesiredState(ctx:Context,ticketId:string,backendId:string,desiredActive:boolean,viewerCount:number,reason:string,revision:string,updatedBy:string,clock:string){
  const ticket=ensureTicket(ctx,ticketId,'',clock),backend=cleanBackend(backendId),id=phoneId(ticket.id,backend),table=ctx.db.ticketremote_stream_desired_state,previous=table.id.find(id);
  if(previous&&(coldBlocks(previous.coldRestartPhase)||previous.coldRestartStartedAt!==undefined&&parseMillis(clock)<=parseMillis(previous.coldRestartStartedAt)))return previous;
  const row={id,ticketId:ticket.id,backendId:backend,desiredActive,viewerCount,reason:boundedText(reason,240),revision:nonEmpty(revision,clock),updatedBy:boundedText(updatedBy,120),updatedAt:clock,coldRestartId:previous?.coldRestartId,coldRestartPhase:previous?.coldRestartPhase,coldRestartStartedAt:previous?.coldRestartStartedAt,coldRestartError:previous?.coldRestartError};
  if(!row.desiredActive&&row.viewerCount===0)purgeIdleBackgroundCommands(ctx,row.ticketId,row.backendId,row.revision,clock);
  const existing=table.id.find(id);
  if(existing&&existing.desiredActive===row.desiredActive&&existing.viewerCount===row.viewerCount&&existing.reason===row.reason&&existing.revision===row.revision&&existing.updatedBy===row.updatedBy)return existing;
  const saved=existing?table.id.update(row):table.insert(row);upsertCommandSignal(ctx,saved.ticketId,saved.backendId,saved.revision,clock);return saved;
}
export function insertStreamCommand(ctx:Context,ticketId:string,backendId:string,commandId:string,commandType:string,revision:string,reason:string,payloadJson:string,ttlMillis:bigint,clock:string){
  const ticket=ensureTicket(ctx,ticketId,'',clock),backend=cleanBackend(backendId),type=safeToken(commandType,'unknown'),table=ctx.db.ticketremote_stream_command;
  if(type==='start'){
    const existing=Array.from(table.ticketBackendStatus.filter([ticket.id,backend,'pending'])).find(row=>row.commandType===type&&parseMillis(row.expiresAt)>parseMillis(clock));
    if(existing)return existing;
  }
  revision=nonEmpty(revision,clock);const id=nonEmpty(commandId,`${ticket.id}:${backend}:${revision}:${type}`),existing=table.id.find(id);if(existing)return existing;
  const row=table.insert({id,ticketId:ticket.id,backendId:backend,commandType:type,status:'pending',revision,reason:boundedText(reason,240),payloadJson:safeJsonString(payloadJson,4096),createdAt:clock,updatedAt:clock,expiresAt:addMillis(clock,ttlMillis<=0n||ttlMillis>21600000n?21600000n:ttlMillis)});
  upsertCommandSignal(ctx,ticket.id,backend,revision,clock);return row;
}
