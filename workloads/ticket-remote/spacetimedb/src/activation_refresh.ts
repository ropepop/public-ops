import {SenderError} from 'spacetimedb/server';
import {actionCommandId,actionIsActivation,pendingAction} from './action_records';
import {mutationLaneConflict} from './admission';
import {maintenancePaused} from './maintenance';
import {coldTicketBlocked} from './cold_state';
import {phoneControlRecoveryPending} from './phone_readiness';
import {deletePolicyTimers,replacePolicyTimer} from './policy_timers';
import {updateCommandStatus} from './reconciliation';
import {insertStreamCommand} from './stream';
import {actionId,digest,jsonObject,parseMicros,parseMillis,phoneId} from './primitives';
import type {Context} from './schema';
import type {TicketremoteActivationTicketRefresh as Renewal,TicketremoteStreamCommand} from './types';

const PERIOD=40n*60000n,RETRY=30000n,DELIVERY=6n*3600000n,KIND='activation_refresh';
export const PREPARE_REGISTRATION='prepare_registration';
export const RENEWAL_FLOW='activation_ticket_refresh';
export const RENEWAL_SOURCE='ticket_remote_activation_refresh';

function wake(ctx:Context,row:Renewal,at:bigint,clock:string){
  const now=parseMillis(clock);
  replacePolicyTimer(ctx,row.ticketId,KIND,row.backendId,at<=now?now+1n:at,clock);
}
function nextBoundary(due:bigint,now:bigint){
  return due+(now<due?1n:(now-due)/PERIOD+1n)*PERIOD;
}
export function selectsUnused(target:string,view:string){
  return view==='latest_unactivated'&&['open_latest_unactivated','redetect_latest','return_to_latest_unactivated'].includes(target);
}
export function refreshSelection(ctx:Context,ticket:string,backend:string,clock:string):Renewal{
  const table=ctx.db.ticketremote_activation_ticket_refresh,id=phoneId(ticket,backend),existing=table.id.find(id);
  if(existing)return existing;
  // Adopt the most recent physical completion once when upgrading a populated database.
  const row={id,ticketId:ticket,backendId:backend,selectionAt:'',activationAttemptId:'',activationRevision:'',dueMs:0n,actionId:'',startedAt:'',lastReloadFingerprint:''};
  for(const h of ctx.db.ticketremote_activation_history.ticketBackendAdmitted.filter([ticket,backend,'admitted'])){
    if(h.outcome==='succeeded'&&h.attemptId&&h.activationRevision&&parseMicros(h.completedAt)>parseMicros(row.selectionAt)){
      row.selectionAt=h.completedAt;row.activationAttemptId='';row.activationRevision='';
      // A retired switch cannot be ruled out beyond the six-hour action retention.
      const proof=ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket,backend,h.attemptId));
      if(parseMillis(clock)-parseMillis(h.completedAt)<DELIVERY&&proof?.status==='succeeded'&&proof.terminalFingerprint&&
         actionIsActivation(proof.target)&&proof.phase==='activation_proven'&&proof.currentView==='activated_current'&&
         proof.completedAt===h.completedAt&&proof.actionId===h.attemptId&&proof.ticketId===ticket&&proof.backendId===backend){
        row.activationAttemptId=h.attemptId;row.activationRevision=h.activationRevision;
      }
    }
  }
  let nextAfterPreparation=0n;
  for(const action of ctx.db.ticketremote_ticket_action_v3.ticketBackendStatus.filter([ticket,backend,'succeeded'])){
    if(selectsUnused(action.target,action.currentView)&&parseMicros(action.completedAt)>=parseMicros(row.selectionAt)){
      row.selectionAt=action.completedAt;row.activationAttemptId='';row.activationRevision='';
    }else if(action.target===PREPARE_REGISTRATION&&action.phase==='registration_ready'&&action.terminalFingerprint&&
        renewalResultMatches(ticket,backend,action.actionId,row.activationAttemptId,row.activationRevision)){
      const next=nextBoundary(BigInt(action.actionId.split('-')[1]),parseMillis(action.updatedAt));
      if(next>nextAfterPreparation)nextAfterPreparation=next;
    }
  }
  if(row.activationAttemptId){
    const first=parseMillis(row.selectionAt)+PERIOD,now=parseMillis(clock);
    row.dueMs=now>first?first+((now-first)/PERIOD)*PERIOD:first;
    if(nextAfterPreparation>row.dueMs)row.dueMs=nextAfterPreparation;
    wake(ctx,row,row.dueMs,clock);
  }
  return table.insert(row);
}
export function yieldUnstartedRefresh(ctx:Context,ticket:string,backend:string,clock:string){
  const table=ctx.db.ticketremote_activation_ticket_refresh,row=table.id.find(phoneId(ticket,backend));
  if(!row?.actionId||row.startedAt)return;
  table.id.update({...row,actionId:''});
  wake(ctx,row,parseMillis(clock)+RETRY,clock);
  updateCommandStatus(ctx,actionCommandId(ticket,backend,row.actionId),'expired','command_expired',clock);
}
export function recordRefreshSelection(ctx:Context,ticket:string,backend:string,at:string,attempt:string,revision:string,clock:string){
  const row=refreshSelection(ctx,ticket,backend,clock);
  const order=parseMicros(at)-parseMicros(row.selectionAt);
  if(order<0n||order===0n&&(attempt!==''||!row.activationAttemptId))return;
  yieldUnstartedRefresh(ctx,ticket,backend,clock);
  const selected={...row,selectionAt:at,activationAttemptId:attempt,activationRevision:revision,
    dueMs:attempt?parseMillis(at)+PERIOD:0n,actionId:'',startedAt:''};
  ctx.db.ticketremote_activation_ticket_refresh.id.update(selected);
  if(attempt)wake(ctx,selected,selected.dueMs,clock);
  else deletePolicyTimers(ctx,ticket,KIND,backend);
}
export function declineActivationRefresh(ctx:Context,command:TicketremoteStreamCommand,clock:string){
  const table=ctx.db.ticketremote_activation_ticket_refresh,row=table.id.find(phoneId(command.ticketId,command.backendId));
  if(!row?.actionId||row.startedAt||command.id!==actionCommandId(command.ticketId,command.backendId,row.actionId))return;
  const dueMs=nextBoundary(row.dueMs,parseMillis(clock));
  table.id.update({...row,actionId:'',dueMs});wake(ctx,row,dueMs,clock);
}
function correlation(ticket:string,backend:string,due:string,nonce:string,attempt:string,revision:string){
  return digest(JSON.stringify([ticket,backend,due,nonce,attempt,revision])).slice(0,24);
}
export function renewalResultMatches(ticket:string,backend:string,request:string,attempt:string,revision:string){
  const parts=/^prepare-([0-9]{1,16})-([a-f0-9-]{36})-([a-f0-9]{24})$/.exec(request);
  return !!parts&&!!attempt&&!!revision&&parts[3]===correlation(ticket,backend,parts[1],parts[2],attempt,revision);
}
export function agedRenewalResultMatches(ticket:string,backend:string,request:string,facts:Result,clock:string){
  return facts.target===PREPARE_REGISTRATION&&facts.interaction_revision===request&&
    renewalResultMatches(ticket,backend,request,facts.attempt_id,facts.activation_revision)&&parseMillis(clock)-BigInt(request.split('-')[1])>=DELIVERY;
}
export function runActivationRefresh(ctx:Context,ticket:string,backend:string,clock:string){
  const id=phoneId(ticket,backend),table=ctx.db.ticketremote_activation_ticket_refresh,row=table.id.find(id),now=parseMillis(clock);
  if(!row?.dueMs||!ctx.db.ticketremote_phone_backend.id.find(id))return;
  if(row.dueMs>now){wake(ctx,row,row.dueMs,clock);return;}
  // A claimed attempt keeps ownership across a timeout/restart until its phone result arrives.
  if(row.startedAt)return;
  if(row.actionId){
    const commandId=actionCommandId(ticket,backend,row.actionId),command=ctx.db.ticketremote_stream_command.id.find(commandId);
    if(command&&['pending','dispatched','running'].includes(command.status)){
      if(parseMillis(command.expiresAt)>now){wake(ctx,row,parseMillis(command.expiresAt),clock);return;}
      updateCommandStatus(ctx,commandId,'expired','command_expired',clock);
    }
  }
  const phone=ctx.db.ticketremote_phone_control_state.id.find(id);
  if(!phone||phoneControlRecoveryPending(phone)||maintenancePaused(ctx,ticket)||coldTicketBlocked(ctx,ticket)||
     ctx.db.ticketremote_stream_desired_state.id.find(id)?.coldRestartPhase==='asleep'||
     mutationLaneConflict(ctx,ticket,backend,clock)||ctx.db.ticketremote_ticket_action_v3_queued_intent.id.find(id)){
    if(row.actionId)table.id.update({...row,actionId:''});
    wake(ctx,row,now+RETRY,clock);return;
  }
  const due=row.dueMs.toString(),nonce=ctx.newUuidV4().toString(),reason='activation_refresh_requested';
  const request=`prepare-${due}-${nonce}-${correlation(ticket,backend,due,nonce,row.activationAttemptId,row.activationRevision)}`;
  const target=PREPARE_REGISTRATION;
  const payload=jsonObject({version:3,actionId:request,target,source:RENEWAL_SOURCE,flow:RENEWAL_FLOW,reason,attemptId:'',
    activationAttemptId:row.activationAttemptId,activationRevision:row.activationRevision,expectedInteractionRevision:'',scheduleId:'',switchExpiresAt:'',policyRevision:''});
  pendingAction(ctx,ticket,backend,request,target,reason,clock);
  const command=insertStreamCommand(ctx,ticket,backend,actionCommandId(ticket,backend,request),'ticket_action_v3',request,reason,payload,DELIVERY,clock);
  table.id.update({...row,actionId:request});
  wake(ctx,row,parseMillis(command.expiresAt),clock);
}

type Result={target:string,status:string,phase:string,current_view:string,stream_epoch:string,frame_sequence:string,
  reason:string,completed_at:string,attempt_id:string,activation_revision:string,interaction_revision:string};
export function validRenewalProof(facts:Result,claimedAt:string){
  return facts.status!=='succeeded'||!!claimedAt&&facts.target===PREPARE_REGISTRATION&&facts.reason==='ticket_action_registration_ready'&&
    facts.phase==='registration_ready'&&facts.current_view==='unactivated_detail'&&facts.stream_epoch==='0'&&facts.frame_sequence==='0'&&
    parseMicros(facts.completed_at)+60000000n>=parseMicros(claimedAt);
}
export function settleActivationRefresh(ctx:Context,ticket:string,backend:string,request:string,facts:Result,clock:string){
  const table=ctx.db.ticketremote_activation_ticket_refresh,row=table.id.find(phoneId(ticket,backend));
  if(!row||row.actionId!==request)return;
  if(row.activationAttemptId!==facts.attempt_id||row.activationRevision!==facts.activation_revision||
      !renewalResultMatches(ticket,backend,request,facts.attempt_id,facts.activation_revision))throw new SenderError('activation_refresh_correlation_mismatch');
  if(!validRenewalProof(facts,row.startedAt))throw new SenderError('activation_refresh_visual_proof_invalid');
  if(facts.reason==='activation_refresh_selection_ended'){
    table.id.update({...row,actionId:'',startedAt:''});
    recordRefreshSelection(ctx,ticket,backend,facts.completed_at,'','',clock);return;
  }
  const retry=!row.startedAt&&['activation_refresh_deferred','ticket_action_v3_phone_lane_busy','ticket_action_current_physical_touch_active',
    'ticket_action_physical_touch_preempted_before_dispatch','ticket_action_v3_service_stopping','ticket_action_current_stream_unavailable'].includes(facts.reason);
  const now=parseMillis(clock);
  // A late success skips missed boundaries. Each new trip stays on the user's activation clock.
  const dueMs=retry?row.dueMs:nextBoundary(row.dueMs,facts.status==='succeeded'?now:parseMillis(facts.completed_at));
  // Repeat pre-claim phone refusals progressively less often, up to five minutes.
  const age=now>row.dueMs?now-row.dueMs:0n,delay=age>=270000n?300000n:RETRY+age;
  table.id.update({...row,dueMs,actionId:'',startedAt:''});wake(ctx,row,retry?now+delay:dueMs,clock);
}
