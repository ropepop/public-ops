import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremoteTicketActionV3,TicketremoteStreamCommand,TicketremoteActivationHistory} from './types';
import {requireService} from './auth';
import {ensureTicket} from './ticket';
import {canonicalBackend} from './admission';
import {actionTarget,actionStatus,actionTerminal,actionIsActivation,actionReason,actionCommandId,noteSwitchVisualResult} from './action_state';
import {activationHistoryForAttempt,commitActivation,finalizeActivationFailureChecked,activeRefreshForRevision,refreshHistory} from './activation_history';
import {scheduledTarget,settleSchedule} from './schedules';
import {idleCancelledResultMatches,idlePurgedResultMatches} from './idle_refresh';
import {settleInvitationAction,conclusiveActivationFailure} from './invitations';
import {recordSuccess} from './statistics';
import {upsertCommandSignal} from './stream';
import {promoteQueue} from './queue';
import {trim,validScheduleIdentifier,allowlisted,boundedText,frameOrdinal,canonicalTime,parseMicros,parseMillis,saturatingI64,actionId,jsonWithIntegers,parseJson,digest,addMillis,nowOr} from './primitives';

type TerminalFacts={target:string,status:string,phase:string,current_view:string,stream_epoch:string,frame_sequence:string,reason:string,completed_at:string,attempt_id:string,interaction_revision:string,activation_revision:string};
function terminalFacts(target:string,status:string,phase:string,view:string,epoch:string,sequence:string,reason:string,completedAt:string,attempt:string,context:string,revision:string,clock:string):TerminalFacts{
  target=actionTarget(target);status=actionStatus(status);if(!target||!actionTerminal(status))throw new SenderError('ticket_action_terminal_result_invalid');view=trim(view);
  if(!['latest_unactivated','recent_activated','activated_current','unknown'].includes(view))throw new SenderError('ticket_action_terminal_view_invalid');
  phase=allowlisted(phase,['activation_proven','complete','failed','needs_attention','no_transition','not_dispatched','outcome_unknown','retry_not_dispatched','startup_reconcile'],'');if(!phase)throw new SenderError('ticket_action_terminal_phase_invalid');
  reason=actionReason(reason,'ticket_action_v3_failed');const activation=actionIsActivation(target);
  const matches=phase==='activation_proven'?activation&&status==='succeeded':phase==='complete'?!activation&&status==='succeeded':phase==='failed'?status==='failed':phase==='needs_attention'?status==='needs_attention':['no_transition','retry_not_dispatched'].includes(phase)?activation&&status==='needs_attention'&&view==='latest_unactivated':phase==='not_dispatched'?activation&&status!=='succeeded':phase==='outcome_unknown'?activation&&status==='needs_attention':phase==='startup_reconcile'?status==='failed':false;
  if(!matches)throw new SenderError('ticket_action_terminal_phase_result_mismatch');completedAt=canonicalTime(completedAt);
  if(parseMicros(completedAt)<=0n||parseMicros(completedAt)>saturatingI64(parseMicros(clock)+60000000n))throw new SenderError('ticket_action_terminal_time_invalid');epoch=frameOrdinal(epoch);sequence=frameOrdinal(sequence);attempt=trim(attempt);
  if(attempt&&!validScheduleIdentifier(attempt))throw new SenderError('invalid_activation_attempt_id');context=boundedText(trim(context),160);if(!context)throw new SenderError('ticket_action_interaction_revision_required');revision=boundedText(trim(revision),160);
  if(activation){if(!attempt)throw new SenderError('ticket_action_attempt_id_mismatch');if(status==='succeeded'){if(!revision||view!=='activated_current')throw new SenderError('ticket_action_activation_proof_invalid');}else if(revision)throw new SenderError('ticket_action_unproved_activation_revision');}
  return {target,status,phase,current_view:view,stream_epoch:epoch,frame_sequence:sequence,reason,completed_at:completedAt,attempt_id:attempt,interaction_revision:context,activation_revision:revision};
}
function payloadMatches(command:TicketremoteStreamCommand,request:string,facts:TerminalFacts){
  if(command.commandType!=='ticket_action_v3'||command.revision!==facts.interaction_revision||saturatingI64(parseMicros(facts.completed_at)+60000000n)<parseMicros(command.createdAt))return false;
  let parsed:ReturnType<typeof jsonWithIntegers>;try{parsed=jsonWithIntegers(command.payloadJson);}catch{throw new SenderError('ticket_action_command_payload_invalid');}
  const payload=parsed.value&&typeof parsed.value==='object'&&!Array.isArray(parsed.value)?parsed.value as Record<string,unknown>:{},text=(field:string)=>typeof payload[field]==='string'?payload[field] as string:'';
  if(parsed.integer('version')!==3n||typeof payload.actionId!=='string'||trim(payload.actionId)!==request||typeof payload.target!=='string'||trim(payload.target)!==facts.target)return false;
  const attempt=trim(text('attemptId')),schedule=trim(text('scheduleId')),refresh=text('flow')==='activation_expiry_reset';
  if(actionIsActivation(facts.target))return facts.attempt_id===request&&attempt===facts.attempt_id&&!schedule&&text('expectedInteractionRevision')===(facts.target==='register_current'?facts.interaction_revision:'');
  if(refresh)return schedule===request&&text('activationAttemptId')===facts.attempt_id&&text('activationRevision')===facts.activation_revision&&!!facts.attempt_id&&!!facts.activation_revision;
  return !attempt&&!facts.attempt_id&&!facts.activation_revision&&(!schedule||schedule===request);
}
function commandMatches(command:TicketremoteStreamCommand,action:TicketremoteTicketActionV3,facts:TerminalFacts){
  if(command.ticketId!==action.ticketId||command.backendId!==action.backendId||!!(action.parentActionId??'')||(action.rootActionId??action.actionId)!==action.actionId||action.retryOrdinal!==0)return false;return payloadMatches(command,action.actionId,facts);
}
function payloadText(command:TicketremoteStreamCommand,key:string){
  let parsed:unknown;try{parsed=parseJson(command.payloadJson);}catch{return '';}
  const value=parsed&&typeof parsed==='object'&&!Array.isArray(parsed)?(parsed as Record<string,unknown>)[key]:undefined;return typeof value==='string'?trim(value):'';
}
function admissionMatches(history:TicketremoteActivationHistory,action:TicketremoteTicketActionV3,facts:TerminalFacts){
  return history.ticketId===action.ticketId&&history.backendId===action.backendId&&history.admission==='admitted'&&history.attemptId===action.actionId&&history.attemptId===facts.attempt_id&&history.interactionRevision===facts.interaction_revision&&history.interactionCorrelation===action.actionId;
}
function finalizeRefresh(ctx:Context,action:TicketremoteTicketActionV3,facts:TerminalFacts,clock:string){
  const schedule=activeRefreshForRevision(ctx,action.ticketId,action.backendId,facts.activation_revision);if(!schedule)throw new SenderError('activation_refresh_schedule_not_active');
  if(schedule.id!==action.actionId||schedule.activationAttemptId!==facts.attempt_id||facts.interaction_revision!==`schedule:${schedule.id}`)throw new SenderError('activation_refresh_correlation_mismatch');
  const success=facts.status==='succeeded';if(success&&(facts.target!=='open_latest_unactivated'||facts.current_view!=='latest_unactivated'))throw new SenderError('activation_refresh_visual_proof_invalid');const outcome=success?'succeeded':'failed',history=refreshHistory(ctx,schedule);if(!history)throw new SenderError('activation_refresh_history_mismatch');
  ctx.db.ticketremote_activation_history.id.update({...history,refreshOutcome:outcome,refreshCompletedAt:facts.completed_at,refreshRetryAt:'',updatedAt:clock});settleSchedule(ctx,schedule,outcome,facts.reason,facts.phase,'phone_worker',facts.completed_at,clock);
}
function finalizeScheduled(ctx:Context,command:TicketremoteStreamCommand,action:TicketremoteTicketActionV3,facts:TerminalFacts,clock:string){
  const id=payloadText(command,'scheduleId');if(!id)return;if(id!==action.actionId)throw new SenderError('ticket_action_schedule_id_mismatch');
  const schedule=Array.from(ctx.db.ticketremote_latest_ticket_reselect_schedule.commandId.filter(command.id)).find(row=>['queued','running'].includes(row.status));if(!schedule)throw new SenderError('ticket_action_schedule_not_active');
  if(schedule.id!==id||schedule.ticketId!==action.ticketId||schedule.backendId!==action.backendId||scheduledTarget(schedule.purpose??'')!=='redetect_latest')throw new SenderError('ticket_action_schedule_mismatch');settleSchedule(ctx,schedule,facts.status==='succeeded'?'succeeded':'failed',facts.reason,facts.phase,'phone_worker',facts.completed_at,clock);
}
function agedResultMatches(request:string,facts:TerminalFacts,clock:string){
  if(facts.target==='refresh_current_ticket')return idlePurgedResultMatches(request,facts,clock);if(saturatingI64(parseMillis(clock)-parseMillis(facts.completed_at))<21600000n)return false;
  if(actionIsActivation(facts.target))return facts.attempt_id===request&&(facts.target==='register_current'?facts.interaction_revision.startsWith('pc-'):facts.interaction_revision===request);
  const scheduled=facts.interaction_revision===`schedule:${request}`;return (facts.interaction_revision===request||scheduled)&&(!facts.attempt_id&&!facts.activation_revision||scheduled&&facts.target==='open_latest_unactivated'&&!!facts.attempt_id&&!!facts.activation_revision);
}
export const ticketremote_finalize_ticket_action_v3=db.reducer({ticketId:t.string(),backendId:t.string(),commandId:t.string(),actionId:t.string(),target:t.string(),status:t.string(),phase:t.string(),currentView:t.string(),streamEpoch:t.string(),frameSequence:t.string(),reason:t.string(),completedAt:t.string(),attemptId:t.string(),interactionRevision:t.string(),activationRevision:t.string(),hasSliderRegion:t.bool(),leftBasisPoints:t.u32(),topBasisPoints:t.u32(),rightBasisPoints:t.u32(),bottomBasisPoints:t.u32(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=canonicalTime(nowOr(ctx,args.nowArg)),ticket=ensureTicket(ctx,args.ticketId,'',clock),backend=canonicalBackend(ctx,ticket.id,args.backendId),request=trim(args.actionId);if(!validScheduleIdentifier(request))throw new SenderError('invalid_ticket_action_id');const commandId=actionCommandId(ticket.id,backend,request);if(trim(args.commandId)!==commandId)throw new SenderError('ticket_action_command_id_mismatch');
  const facts=terminalFacts(args.target,args.status,args.phase,args.currentView,args.streamEpoch,args.frameSequence,args.reason,args.completedAt,args.attemptId,args.interactionRevision,args.activationRevision,clock),id=actionId(ticket.id,backend,request),table=ctx.db.ticketremote_ticket_action_v3,action=table.id.find(id),commands=ctx.db.ticketremote_stream_command,command=commands.id.find(commandId);
  // Aged transport delivery cannot recreate business state or affect a retained live identity.
  if((!command||command.status==='expired'&&command.ticketId===ticket.id&&command.backendId===backend&&parseMillis(command.expiresAt)<=parseMillis(clock))&&(!action||actionTerminal(action.status)&&action.reason==='command_expired'&&action.terminalFingerprint===undefined&&action.target===facts.target&&parseMillis(action.expiresAt)<=parseMillis(clock))&&(agedResultMatches(request,facts,clock)||!action&&idlePurgedResultMatches(request,facts,clock))){
    if(command){if(!payloadMatches(command,request,facts))throw new SenderError('ticket_action_command_mismatch');commands.id.delete(commandId);}return;
  }
  if(!action)throw new SenderError('ticket_action_not_found');if(action.target!==facts.target)throw new SenderError('ticket_action_target_mismatch');
  const fingerprint=digest(JSON.stringify([commandId,request,facts.target,facts.status,facts.phase,facts.current_view,facts.stream_epoch,facts.frame_sequence,facts.reason,facts.completed_at,facts.attempt_id,facts.interaction_revision,facts.activation_revision,args.hasSliderRegion,args.leftBasisPoints,args.topBasisPoints,args.rightBasisPoints,args.bottomBasisPoints]));
  if(actionTerminal(action.status)){
    if(action.reason==='command_expired'&&action.terminalFingerprint===undefined&&command?.status==='expired'){
      if(!commandMatches(command,action,facts))throw new SenderError('ticket_action_command_mismatch');
      if(actionIsActivation(facts.target)){const history=activationHistoryForAttempt(ctx,ticket.id,facts.attempt_id);if(!history)throw new SenderError('activation_admission_not_found');if(!admissionMatches(history,action,facts))throw new SenderError('activation_admission_mismatch');}
      table.id.update({...action,terminalFingerprint:fingerprint});commands.id.delete(commandId);return;
    }
    if(idleCancelledResultMatches(action,facts)){table.id.update({...action,terminalFingerprint:fingerprint,updatedAt:clock,expiresAt:addMillis(clock,21600000n)});commands.id.delete(commandId);upsertCommandSignal(ctx,ticket.id,backend,request,clock);promoteQueue(ctx,ticket.id,backend,clock);return;}
    if(!command&&action.terminalFingerprint===fingerprint)return;throw new SenderError('ticket_action_terminal_conflict');
  }
  if(!['pending','running'].includes(action.status))throw new SenderError('ticket_action_not_dispatched');if(!command)throw new SenderError('ticket_action_command_not_found');if(!['pending','dispatched','running'].includes(command.status)||!commandMatches(command,action,facts))throw new SenderError('ticket_action_command_mismatch');
  const refresh=payloadText(command,'flow')==='activation_expiry_reset';
  if(actionIsActivation(facts.target)){const history=activationHistoryForAttempt(ctx,ticket.id,facts.attempt_id);if(!history)throw new SenderError('activation_admission_not_found');if(!admissionMatches(history,action,facts))throw new SenderError('activation_admission_mismatch');}
  // Every business result, retirement, signal and promotion remains one transaction.
  if(actionIsActivation(facts.target)){
    if(facts.status==='succeeded')commitActivation(ctx,ticket.id,backend,facts.attempt_id,facts.interaction_revision,facts.activation_revision,facts.completed_at,clock);
    else finalizeActivationFailureChecked(ctx,ticket.id,backend,facts.attempt_id,'failed',facts.reason,facts.interaction_revision,facts.completed_at,clock);
  }else if(refresh)finalizeRefresh(ctx,action,facts,clock);else finalizeScheduled(ctx,command,action,facts,clock);
  settleInvitationAction(ctx,ticket.id,request,facts.status==='succeeded',conclusiveActivationFailure(facts.status,facts.phase,facts.reason));if(facts.status==='succeeded')recordSuccess(ctx,ticket.id,backend,request);
  const terminal={...action,status:facts.status,phase:facts.phase,currentView:facts.current_view,streamEpoch:facts.stream_epoch,frameSequence:facts.frame_sequence,reason:facts.reason,completedAt:facts.completed_at,terminalFingerprint:fingerprint,updatedAt:clock,expiresAt:addMillis(clock,21600000n)};
  noteSwitchVisualResult(ctx,terminal,clock);table.id.update(terminal);commands.id.delete(commandId);upsertCommandSignal(ctx,ticket.id,backend,command.revision,clock);promoteQueue(ctx,ticket.id,backend,clock);
});
