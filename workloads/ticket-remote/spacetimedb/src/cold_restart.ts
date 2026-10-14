import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremoteStreamDesiredState,TicketremoteStreamCommand} from './types';
import {requireService,requireOwner} from './auth';
import {maintenancePaused} from './maintenance';
import {ensureTicket} from './ticket';
import {mutationLaneConflict} from './admission';
import {upsertCommandSignal,upsertDesiredState,purgeIdleBackgroundCommands,insertStreamCommand} from './stream';
import {cleanTicket,cleanBackend,cleanEmail,phoneId,parseMillis,saturatingI64,trim,byteLength,now} from './primitives';

const SHUTDOWN_DEADLINE_MS=15000n;
export const coldBlocks=(phase:string|undefined)=>phase!==undefined&&['quiescing','stopping','confirmed','failed'].includes(phase);
export function coldTicketBlocked(ctx:Context,ticket:string){return Array.from(ctx.db.ticketremote_stream_desired_state.ticketBackend.filter(cleanTicket(ticket))).some(row=>coldBlocks(row.coldRestartPhase));}
export function predatesColdBoundary(ctx:Context,ticket:string,backend:string,clock:string){
  const start=ctx.db.ticketremote_stream_desired_state.id.find(phoneId(ticket,backend))?.coldRestartStartedAt;
  return start!==undefined&&parseMillis(clock)<=parseMillis(start);
}
function withinDeadline(row:TicketremoteStreamDesiredState,clock:string){
  const start=parseMillis(row.coldRestartStartedAt??''),age=saturatingI64(parseMillis(clock)-start);return start>0n&&age>=0n&&age<SHUTDOWN_DEADLINE_MS;
}
function save(ctx:Context,row:TicketremoteStreamDesiredState){
  ctx.db.ticketremote_stream_desired_state.id.update(row);upsertCommandSignal(ctx,row.ticketId,row.backendId,row.revision,row.updatedAt);
}
export const ticketremote_begin_cold_restart=db.reducer({ticketId:t.string(),backendId:t.string(),operationId:t.string(),actorEmail:t.string()},(ctx,{ticketId,backendId,operationId,actorEmail})=>{
  requireService(ctx);const clock=now(ctx),ticket=ensureTicket(ctx,ticketId,'',clock);requireOwner(ctx,ticket.id,cleanEmail(actorEmail));
  if(!trim(operationId)||byteLength(operationId)>100)throw new SenderError('invalid_cold_restart_id');
  const backend=cleanBackend(backendId),prior=ctx.db.ticketremote_stream_desired_state.id.find(phoneId(ticket.id,backend));
  if(prior?.coldRestartId===operationId)return;
  if(prior?.coldRestartPhase!==undefined&&['quiescing','stopping','confirmed','reloading'].includes(prior.coldRestartPhase))return;
  if(maintenancePaused(ctx,ticket.id))throw new SenderError('ticket_maintenance');
  const conflict=mutationLaneConflict(ctx,ticket.id,backend,clock);if(conflict)throw new SenderError(conflict);
  if(ctx.db.ticketremote_ticket_action_v3_queued_intent.id.find(phoneId(ticket.id,backend)))throw new SenderError('phone_work_queued');
  const row=prior??upsertDesiredState(ctx,ticket.id,backend,false,0,'cold_restart',operationId,'owner',clock);
  row.desiredActive=false;row.viewerCount=0;row.reason='cold_restart';row.revision=operationId;row.updatedAt=clock;row.updatedBy='owner';
  row.coldRestartId=operationId;row.coldRestartPhase='quiescing';row.coldRestartStartedAt=clock;row.coldRestartError=undefined;
  purgeIdleBackgroundCommands(ctx,ticket.id,backend,operationId,clock);save(ctx,row);
});
export const ticketremote_advance_cold_restart=db.reducer({ticketId:t.string(),backendId:t.string(),operationId:t.string(),phase:t.string()},(ctx,{ticketId,backendId,operationId,phase})=>{
  requireService(ctx);const row=ctx.db.ticketremote_stream_desired_state.id.find(phoneId(cleanTicket(ticketId),cleanBackend(backendId)));
  if(!row)throw new SenderError('cold_restart_missing');if(row.coldRestartId!==operationId)throw new SenderError('cold_restart_superseded');
  const clock=now(ctx);
  if(phase==='failed'&&!coldBlocks(row.coldRestartPhase))throw new SenderError('cold_restart_already_released');
  if(phase==='failed'||coldBlocks(row.coldRestartPhase)&&!withinDeadline(row,clock)){row.coldRestartPhase='failed';row.coldRestartError='cold_shutdown_unproved';}
  else if(row.coldRestartPhase==='quiescing'&&phase==='stopping'){
    insertStreamCommand(ctx,row.ticketId,row.backendId,`cold-stop:${operationId}`,'cold_stop',operationId,'owner_cold_restart','{}',SHUTDOWN_DEADLINE_MS-(parseMillis(clock)-parseMillis(row.coldRestartStartedAt??'')),clock);
    row.coldRestartPhase='stopping';
  }else if(row.coldRestartPhase==='confirmed'&&['reloading','asleep'].includes(phase))row.coldRestartPhase=phase;
  else if(row.coldRestartPhase==='reloading'&&phase==='live')row.coldRestartPhase=phase;
  else if(row.coldRestartPhase!==undefined&&row.coldRestartPhase===phase)return;
  else throw new SenderError('cold_restart_invalid_transition');
  row.updatedAt=clock;save(ctx,row);
});
export function acknowledgeColdRestart(ctx:Context,command:TicketremoteStreamCommand,status:string,reason:string,clock:string){
  if(command.commandType!=='cold_stop'||status==='dispatched')return;
  const row=ctx.db.ticketremote_stream_desired_state.id.find(phoneId(command.ticketId,command.backendId));
  if(!row||row.coldRestartId!==command.revision||row.coldRestartPhase!=='stopping')return;
  const proved=status==='acknowledged'&&reason==='cold_capture_released'&&withinDeadline(row,clock);
  row.coldRestartPhase=proved?'confirmed':'failed';row.coldRestartError=proved?undefined:'cold_shutdown_unproved';row.updatedAt=clock;save(ctx,row);
}
export function noteColdLiveReport(ctx:Context,ticket:string,backend:string,verdict:string,frameAt:string,clock:string){
  if(verdict!=='live')return;const row=ctx.db.ticketremote_stream_desired_state.id.find(phoneId(ticket,backend));
  if(!row||row.coldRestartPhase===undefined||!['reloading','asleep'].includes(row.coldRestartPhase)||parseMillis(frameAt)<=parseMillis(row.updatedAt))return;
  row.coldRestartPhase='live';row.updatedAt=clock;save(ctx,row);
}
