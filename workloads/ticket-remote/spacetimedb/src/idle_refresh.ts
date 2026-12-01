import {SenderError,ScheduleAt,t} from 'spacetimedb/server';
import {db,tables,type Context} from './schema';
import {TicketremoteIdleTicketRefresh,type TicketremoteTicketActionV3} from './types';
import {requireService} from './auth';
import {requireNewPhoneAdmission} from './maintenance';
import {PREPARE_REGISTRATION,refreshSelection} from './activation_refresh';
import {phoneControlRecoveryPending} from './phone_readiness';
import {mutationLaneConflict,controlRequestInProgress} from './admission';
import {pendingAction,finishActionWithoutCommand,actionCommandId} from './action_records';
import {insertStreamCommand} from './stream';
import {updateCommandStatus} from './reconciliation';
import {cleanTicket,cleanBackend,phoneId,actionId,parseMillis,saturatingI64,I64_MAX,I64_MIN,jsonObject,parseJson,addMillis,now} from './primitives';

const FIRST_IDLE=2400000n,REPEAT=1800000n,DELIVERY=120000n,TARGET='refresh_current_ticket';
type IdleResult={target:string,status:string,interaction_revision:string,attempt_id:string,activation_revision:string};
function visibleUntil(ctx:Context,ticket:string,backend:string,clock:bigint){
  let latest=0n;for(const row of ctx.db.ticketremote_stream_viewer_focus.ticketBackend.filter([ticket,backend]))if(row.active){const expiry=parseMillis(row.expiresAt);if(expiry>clock&&expiry>latest)latest=expiry;}return latest;
}
function admissionBlocked(ctx:Context,ticket:string,backend:string){
  try{requireNewPhoneAdmission(ctx,ticket);}catch(error){if(!(error instanceof SenderError))throw error;return true;}
  return ctx.db.ticketremote_stream_desired_state.id.find(phoneId(ticket,backend))?.coldRestartPhase==='asleep';
}
export function idleCancelledResultMatches(action:TicketremoteTicketActionV3,facts:IdleResult){
  return action.actionId.startsWith('idle-refresh-')&&action.target===TARGET&&action.status==='failed'&&['idle_refresh_viewer_returned','command_expired'].includes(action.reason)&&action.terminalFingerprint===undefined&&facts.target===TARGET&&(facts.status!=='succeeded'||action.reason==='command_expired')&&facts.interaction_revision===action.actionId&&!facts.attempt_id&&!facts.activation_revision;
}
export function idlePurgedResultMatches(request:string,facts:IdleResult,clock:string){
  const match=/^idle-refresh-([+]?[0-9]+)-([+-]?[0-9]+)$/.exec(request);if(!match)return false;const id=BigInt(match[1]),due=BigInt(match[2]);
  return id>0n&&id<(1n<<64n)&&due>0n&&due>=I64_MIN&&due<=I64_MAX&&saturatingI64(parseMillis(clock)-due)>=21600000n&&facts.target===TARGET&&facts.interaction_revision===request&&!facts.attempt_id&&!facts.activation_revision;
}
function replaceIdle(ctx:Context,row:TicketremoteIdleTicketRefresh){
  const table=ctx.db.ticketremote_idle_ticket_refresh;table.scheduled_id.delete(row.scheduled_id);table.insert({...row,scheduled_id:0n,scheduled_at:ScheduleAt.time(saturatingI64((row.viewerExpiresMs>0n?row.viewerExpiresMs:row.nextDueMs)*1000n))});
}
export function reconcileIdleTicket(ctx:Context,ticket:string,clock:string){for(const phone of ctx.db.ticketremote_phone_backend.ticketId.filter(ticket))reconcileIdle(ctx,ticket,phone.backendId,clock);}
export function reconcileIdle(ctx:Context,ticket:string,backend:string,clock:string){
  const millis=parseMillis(clock),id=phoneId(ticket,backend),table=ctx.db.ticketremote_idle_ticket_refresh;
  if(!ctx.db.ticketremote_phone_backend.id.find(id)){table.phoneId.delete(id);return;}
  const previous=table.phoneId.find(id);
  if(refreshSelection(ctx,ticket,backend,clock).dueMs){
    if(previous){
      table.phoneId.delete(id);
      if(previous.actionId&&!previous.startedAt)updateCommandStatus(ctx,actionCommandId(ticket,backend,previous.actionId),'expired','command_expired',clock);
    }
    return;
  }
  const viewers=visibleUntil(ctx,ticket,backend,millis);
  if(!previous){replaceIdle(ctx,{scheduled_id:0n,scheduled_at:ScheduleAt.time(ctx.timestamp.microsSinceUnixEpoch),phoneId:id,ticketId:ticket,backendId:backend,idleSinceMs:viewers>0n?0n:millis,nextDueMs:viewers>0n?0n:saturatingI64(millis+FIRST_IDLE),viewerExpiresMs:viewers,actionId:'',startedAt:''});return;}
  const row={...previous};
  if(viewers>0n){
    if(row.actionId&&!row.startedAt){updateCommandStatus(ctx,actionCommandId(ticket,backend,row.actionId),'failed','idle_refresh_viewer_returned',clock);row.actionId='';}
    if(row.viewerExpiresMs===viewers&&row.idleSinceMs===0n)return;row.idleSinceMs=0n;row.nextDueMs=0n;row.viewerExpiresMs=viewers;replaceIdle(ctx,row);return;
  }
  if(row.idleSinceMs===0n){row.idleSinceMs=row.viewerExpiresMs>0n&&row.viewerExpiresMs<=millis?row.viewerExpiresMs:millis;row.nextDueMs=saturatingI64(row.idleSinceMs+FIRST_IDLE);row.viewerExpiresMs=0n;replaceIdle(ctx,row);return;}
  if(row.nextDueMs>millis)return;const due=row.nextDueMs,request=`idle-refresh-${row.scheduled_id}-${due}`,blocked=saturatingI64(millis-due)>=DELIVERY?'idle_refresh_missed_cycle':admissionBlocked(ctx,ticket,backend)?'idle_refresh_blocked':mutationLaneConflict(ctx,ticket,backend,clock)||ctx.db.ticketremote_ticket_action_v3_queued_intent.id.find(id)?'idle_refresh_phone_busy':undefined;
  const action=pendingAction(ctx,ticket,backend,request,TARGET,'idle_refresh_requested',clock);
  if(blocked)finishActionWithoutCommand(ctx,action,blocked,clock);
  else{
    const payload=jsonObject({version:3,actionId:request,target:TARGET,source:'ticket_remote_idle_refresh',flow:'idle_ticket_refresh',reason:'idle_refresh_requested',attemptId:'',expectedInteractionRevision:'',scheduleId:'',switchExpiresAt:'',policyRevision:''});
    insertStreamCommand(ctx,ticket,backend,actionCommandId(ticket,backend,request),'ticket_action_v3',request,'idle_refresh_requested',payload,DELIVERY,clock);row.actionId=request;row.startedAt='';
  }
  row.nextDueMs=saturatingI64(due+saturatingI64((saturatingI64(millis-due)/REPEAT+1n)*REPEAT));replaceIdle(ctx,row);
}
export const ticketremote_scheduled_idle_ticket_refresh=db.reducer({onSchedule:tables.ticketremote_idle_ticket_refresh},{arg:TicketremoteIdleTicketRefresh},(ctx,{arg})=>{
  if(ctx.connectionId!==null)throw new SenderError('internal role required');if(ctx.db.ticketremote_idle_ticket_refresh.phoneId.find(arg.phoneId)?.scheduled_id===arg.scheduled_id)reconcileIdle(ctx,arg.ticketId,arg.backendId,now(ctx));
});
export const ticketremote_begin_idle_ticket_refresh=db.reducer({ticketId:t.string(),backendId:t.string(),actionId:t.string(),sessionId:t.string()},(ctx,args)=>{
  requireService(ctx);const ticket=cleanTicket(args.ticketId),backend=cleanBackend(args.backendId),clock=now(ctx),id=phoneId(ticket,backend);if(admissionBlocked(ctx,ticket,backend))throw new SenderError('idle_refresh_blocked');const selection=refreshSelection(ctx,ticket,backend,clock),renewal=!!selection.dueMs&&selection.actionId===args.actionId&&!!args.actionId;
  if(!renewal&&visibleUntil(ctx,ticket,backend,parseMillis(clock))>0n)throw new SenderError('idle_refresh_viewer_returned');
  const table=ctx.db.ticketremote_idle_ticket_refresh,idle=table.phoneId.find(id);
  if(!renewal&&(!idle||selection.dueMs))throw new SenderError('idle_refresh_not_scheduled');
  const schedule=renewal?selection:idle!;
  if(schedule.actionId!==args.actionId||!args.actionId)throw new SenderError('idle_refresh_superseded');
  if(schedule.startedAt)throw new SenderError('idle_refresh_already_started');
  if(!args.sessionId||ctx.db.ticketremote_phone_control_state.id.find(id)?.sessionId!==args.sessionId)throw new SenderError('phone_control_session_changed');
  const action=ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket,backend,args.actionId));if(!action)throw new SenderError('ticket_action_not_found');if(action.target!==(renewal?PREPARE_REGISTRATION:TARGET)||!['pending','running'].includes(action.status))throw new SenderError('idle_refresh_not_pending');
  const command=ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,backend,args.actionId));if(!command)throw new SenderError('idle_refresh_command_missing');if(!['pending','dispatched'].includes(command.status)||parseMillis(command.expiresAt)<=parseMillis(clock))throw new SenderError('idle_refresh_command_expired');
  const another=['pending','running'].some(status=>Array.from(ctx.db.ticketremote_ticket_action_v3.ticketBackendStatus.filter([ticket,backend,status])).some(other=>other.actionId!==args.actionId)),reauth=['pending','running'].some(status=>Array.from(ctx.db.ticketremote_vivi_reauth_attempt.ticketBackendStatus.filter([ticket,backend,status])).length>0);
  if(another||controlRequestInProgress(ctx,ticket,clock)||reauth||ctx.db.ticketremote_ticket_action_v3_queued_intent.id.find(id))throw new SenderError('idle_refresh_phone_busy');
  let payloadJson=command.payloadJson;
  if(renewal){
    if(phoneControlRecoveryPending(ctx.db.ticketremote_phone_control_state.id.find(id)))throw new SenderError('ticket_action_recovery_pending');
    ctx.db.ticketremote_activation_ticket_refresh.id.update({...selection,startedAt:clock});
    ctx.db.ticketremote_ticket_action_v3.id.update({...action,expiresAt:addMillis(clock,21600000n)});
    const payload=parseJson(command.payloadJson) as Record<string,unknown>;
    payloadJson=jsonObject({...payload,activationRefreshClaimedAt:clock});
  }else table.scheduled_id.update({...idle!,startedAt:clock});
  ctx.db.ticketremote_stream_command.id.update({...command,payloadJson,expiresAt:addMillis(clock,600000n)});
});
