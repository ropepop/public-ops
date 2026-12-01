import {SenderError,ScheduleAt,Range,t} from 'spacetimedb/server';
import {db,tables,type Context} from './schema';
import {TicketremoteActivationCleanupSchedule,TicketremoteActivationCleanupCatchup} from './types';
import {requireService} from './auth';
import {ensureTicket} from './ticket';
import {failActionForCommand} from './reconciliation';
import {attemptForCommand,finishReauthAttempt} from './reauth_state';
import {updateScheduleResult} from './schedules';
import {upsertCommandSignal} from './stream';
import {expireUnissuedGuestIntent,queuedCommandId} from './queue';
import {promoteQueue} from './queue_promotion';
import {deleteControlRequest} from './control_code_state';
import {cleanTicket,phoneId,canonicalTime,parseMillis,saturatingI64,addMillis,now,nowOr} from './primitives';

const through=(value:string)=>new Range<string>(undefined,{tag:'included',value});
function boundedRows<T>(rows:Iterable<T>,limit:number){
  const result:T[]=[],iterator=rows[Symbol.iterator]();while(result.length<limit){const next=iterator.next();if(next.done)break;result.push(next.value);}return result;
}
export function ensureCleanupSchedule(ctx:Context,ticket:string,clock:string){
  const table=ctx.db.ticketremote_cleanup_schedule,existing=Array.from(table.ticketId.filter(ticket))[0],scheduled_at=ScheduleAt.interval(60000000n);
  if(existing)table.scheduled_id.update({...existing,scheduled_at,batchSize:500,updatedAt:clock});else table.insert({scheduled_id:0n,scheduled_at,ticketId:cleanTicket(ticket),batchSize:500,createdAt:clock,updatedAt:clock});
}
export function ensureActivationCleanupSchedule(ctx:Context,clock:string){
  const table=ctx.db.ticketremote_activation_cleanup_schedule,existing=boundedRows(table.iter(),1)[0],scheduled_at=ScheduleAt.interval(86400000000n);
  if(existing)table.scheduled_id.update({...existing,scheduled_at,updatedAt:clock});else table.insert({scheduled_id:0n,scheduled_at,createdAt:clock,updatedAt:clock});
}
function scheduleActivationCatchup(ctx:Context,clock:string){
  if(boundedRows(ctx.db.ticketremote_activation_cleanup_catchup.iter(),1).length)return;
  ctx.db.ticketremote_activation_cleanup_catchup.insert({scheduled_id:0n,scheduled_at:ScheduleAt.time(saturatingI64(ctx.timestamp.microsSinceUnixEpoch+60000000n)),createdAt:clock});
}
export function cleanupActivationHistory(ctx:Context,clock:string,batch:number){
  const bound=canonicalTime(clock),limit=Math.min(batch,10000);if(!limit)return {deleted:0,saturated:false};
  const histories=boundedRows(ctx.db.ticketremote_activation_history.expiresAt.filter(through(bound)),limit+1);let saturated=histories.length>limit,deleted=0;
  for(const row of histories.slice(0,limit)){ctx.db.ticketremote_activation_history.id.delete(row.id);deleted++;}
  if(deleted<limit){
    const remaining=limit-deleted,decisions:ReturnType<typeof ctx.db.ticketremote_activation_decision.id.find>[]=[];
    for(const row of ctx.db.ticketremote_activation_decision.iter()){if(parseMillis(row.expiresAt)<=parseMillis(bound))decisions.push(row);if(decisions.length>remaining)break;}
    saturated=saturated||decisions.length>remaining;for(const row of decisions.slice(0,remaining)){if(row){ctx.db.ticketremote_activation_decision.id.delete(row.id);deleted++;}}
  }
  return {deleted,saturated};
}
export const ticketremote_scheduled_activation_cleanup=db.reducer({onSchedule:tables.ticketremote_activation_cleanup_schedule},{_arg:TicketremoteActivationCleanupSchedule},ctx=>{
  if(ctx.connectionId!==null)throw new SenderError('internal role required');const clock=now(ctx),result=cleanupActivationHistory(ctx,clock,10000);if(result.saturated)scheduleActivationCatchup(ctx,clock);
});
export const ticketremote_scheduled_activation_cleanup_catchup=db.reducer({onSchedule:tables.ticketremote_activation_cleanup_catchup},{arg:TicketremoteActivationCleanupCatchup},(ctx,{arg})=>{
  if(ctx.connectionId!==null)throw new SenderError('internal role required');ctx.db.ticketremote_activation_cleanup_catchup.scheduled_id.delete(arg.scheduled_id);const clock=now(ctx),result=cleanupActivationHistory(ctx,clock,10000);if(result.saturated)scheduleActivationCatchup(ctx,clock);
});
export function purgeExpiredViewerFocus(ctx:Context,ticket:string,clock:string,batch:number){
  const table=ctx.db.ticketremote_stream_viewer_focus,rows=boundedRows(table.ticketExpiresAt.filter([cleanTicket(ticket),through(canonicalTime(clock))]),batch);for(const row of rows)table.id.delete(row.id);return rows.length;
}
export function purgeExpiredCommands(ctx:Context,ticket:string,clock:string,batch:number){
  ticket=cleanTicket(ticket);const table=ctx.db.ticketremote_stream_command,rows=boundedRows(table.ticketExpiresAt.filter([ticket,through(canonicalTime(clock))]),batch),touched=new Set<string>();
  for(const row of rows){
    if(row.status==='queued'){
      const intent=ctx.db.ticketremote_ticket_action_v3_queued_intent.id.find(phoneId(ticket,row.backendId));
      if(intent&&row.id===queuedCommandId(ticket,row.backendId,intent.actionId,intent.kind)&&expireUnissuedGuestIntent(ctx,intent,clock)){
        touched.add(row.backendId);continue;
      }
    }
    if(row.commandType==='ticket_action_v3'&&row.status==='expired'){table.id.delete(row.id);continue;}touched.add(row.backendId);
    if(row.commandType==='ticket_action_v3')failActionForCommand(ctx,row,'command_expired',clock);
    if(row.commandType==='vivi_reauth'){
      const attempt=attemptForCommand(ctx,row);if(attempt)try{finishReauthAttempt(ctx,attempt,attempt.status==='running'?'needs_attention':'failed','complete','command_expired','spacetimedb','0','0',clock);}catch(error){if(!(error instanceof SenderError))throw error;}
    }
    updateScheduleResult(ctx,row.id,'expired','command_expired','expired','spacetimedb_command_ttl',clock,true);
    // Delayed terminal results keep their correlation; expired commands cannot execute.
    if(row.commandType==='ticket_action_v3'&&['pending','dispatched','running'].includes(row.status))table.id.update({...row,status:'expired',reason:'command_expired',updatedAt:clock,expiresAt:addMillis(clock,21600000n)});else table.id.delete(row.id);
  }
  for(const backend of touched)upsertCommandSignal(ctx,ticket,backend,clock,clock);for(const backend of touched)promoteQueue(ctx,ticket,backend,clock);return rows.length;
}
export function cleanupExpired(ctx:Context,ticketId:string,clock:string,batch:number){
  const ticket=ensureTicket(ctx,ticketId,'',clock),bound=canonicalTime(clock),limit=batch===0?500:Math.min(batch,500);let deleted=purgeExpiredCommands(ctx,ticket.id,clock,limit);
  if(deleted<limit)deleted+=purgeExpiredViewerFocus(ctx,ticket.id,clock,limit-deleted);
  for(const name of ['ticketremote_control_code_request','ticketremote_control_code_owner'] as const){
    const table=ctx.db[name],paired=name==='ticketremote_control_code_request'?ctx.db.ticketremote_control_code_owner:ctx.db.ticketremote_control_code_request,rows=boundedRows<{id:string}>(table.ticketExpiresAt.filter([ticket.id,through(bound)]),limit-deleted);
    for(const row of rows){const cost=1+(paired.id.find(row.id)?1:0);if(limit-deleted<cost)break;deleteControlRequest(ctx,row.id);deleted+=cost;}
  }
  // Terminal actions are removed before schedules because replay uses their correlation.
  for(const name of ['ticketremote_control_code_fast_state','ticketremote_safe_operational_log','ticketremote_ticket_interaction','ticketremote_ticket_action_v3_queued_intent','ticketremote_ticket_action_v3','ticketremote_activation_refresh_receipt','ticketremote_latest_ticket_reselect_schedule','ticketremote_vivi_reauth_attempt','ticketremote_vivi_reauth_owner','ticketremote_ticket_slider_region_v3','ticketremote_member_limit_event','ticketremote_member_daily_activity','ticketremote_member_daily_actions'] as const){
    const table=ctx.db[name],rows=boundedRows<{id:string}>(table.ticketExpiresAt.filter([ticket.id,through(bound)]),limit-deleted);for(const row of rows){table.id.delete(row.id);deleted++;}
  }
  const receipts=boundedRows(ctx.db.ticketremote_command_receipt.ticketExpiresAt.filter([ticket.id,through(bound)]),limit-deleted);for(const row of receipts)ctx.db.ticketremote_command_receipt.id.delete(row.id);return deleted+receipts.length;
}
export const ticketremote_cleanup_expired=db.reducer({ticketId:t.string(),nowArg:t.string(),batchSize:t.u32()},(ctx,args)=>{requireService(ctx);cleanupExpired(ctx,cleanTicket(args.ticketId),nowOr(ctx,args.nowArg),args.batchSize);});
