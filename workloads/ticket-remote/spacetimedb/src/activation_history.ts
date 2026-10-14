import {SenderError} from 'spacetimedb/server';
import type {Context} from './schema';
import type {TicketremoteActivationHistory,TicketremoteLatestTicketReselectSchedule} from './types';
import {canonicalBackend} from './admission';
import {ensureSwitchAnchor} from './action_state';
import {scheduleActivationRefresh} from './schedules';
import {ensureTicket} from './ticket';
import {admitLimitEvent,type LimitAdmission} from './limits';
import {cleanTicket,cleanBackend,trim,parseMillis,parseMicros,validScheduleIdentifier,canonicalTime,iso,saturatingI64,publicHash,boundedText,safeToken,allowlisted,digest,addMillis} from './primitives';

const LEDGER_TTL=2592000000n;
export const activationHistoryId=(ticket:string,backend:string,attempt:string)=>`activation:${cleanTicket(ticket)}:${cleanBackend(backend)}:${trim(attempt)}`;
export function activationHistoryForAttempt(ctx:Context,ticket:string,attempt:string){return Array.from(ctx.db.ticketremote_activation_history.ticketAttempt.filter([cleanTicket(ticket),trim(attempt)]))[0];}
function minuteBucket(clock:string){
  const millis=parseMillis(clock);return millis<=0n?canonicalTime(clock):iso(saturatingI64((millis-millis%60000n)*1000n));
}
export function recordActivationRejection(ctx:Context,ticket:string,backend:string,flow:string,reason:string,clock:string){
  ticket=cleanTicket(ticket);backend=cleanBackend(backend);flow=allowlisted(flow,['manual_slider','menu_activate','reset_and_activate'],'');reason=safeToken(boundedText(reason,80),'activation_policy_rejected');
  const bucket=minuteBucket(clock),id=`activation-rejection:${publicHash(`${ticket}|${backend}|${flow}|${reason}|${bucket}`,20)}`,table=ctx.db.ticketremote_activation_history,existing=table.id.find(id);
  if(existing){table.id.update({...existing,updatedAt:clock,occurrenceCount:Math.min(0xffffffff,existing.occurrenceCount+1)});return;}
  table.insert({id,ticketId:ticket,backendId:backend,flow,admission:'rejected',outcome:'rejected',reason,occurredAt:bucket,occurrenceDay:canonicalTime(clock).slice(0,10),admittedAt:'',updatedAt:clock,completedAt:clock,attemptId:'',interactionRevision:'',interactionCorrelation:'',activationRevision:'',inputFingerprint:'',refreshDueAt:'',refreshCompletedAt:'',refreshOutcome:'',refreshRetryAt:'',refreshAttempt:0,occurrenceCount:1,expiresAt:addMillis(clock,LEDGER_TTL)});
}
export function activationAdmission(ctx:Context,ticket:string,backend:string,email:string,flow:string,attempt:string,context:string,clock:string):LimitAdmission{
  // This retained fingerprint contains only six strings, avoiding numeric JSON ambiguity.
  const fingerprint=digest(JSON.stringify([ticket,backend,email,flow,attempt,context])),history=activationHistoryForAttempt(ctx,ticket,attempt);
  if(history){if(history.inputFingerprint!==fingerprint)throw new SenderError('activation_attempt_id_reused');return {allowed:history.admission==='admitted',reason:history.reason,retry_at:''};}
  const admission=admitLimitEvent(ctx,ticket,email,'registration',attempt,clock);
  if(!admission.allowed){recordActivationRejection(ctx,ticket,backend,flow,admission.reason,clock);return admission;}
  ctx.db.ticketremote_activation_history.insert({id:activationHistoryId(ticket,backend,attempt),ticketId:ticket,backendId:backend,flow,admission:'admitted',outcome:'pending',reason:'activation_admitted',occurredAt:clock,occurrenceDay:canonicalTime(clock).slice(0,10),admittedAt:clock,updatedAt:clock,completedAt:'',attemptId:attempt,interactionRevision:context,interactionCorrelation:attempt,activationRevision:'',inputFingerprint:fingerprint,refreshDueAt:'',refreshCompletedAt:'',refreshOutcome:'',refreshRetryAt:'',refreshAttempt:0,occurrenceCount:1,expiresAt:addMillis(clock,LEDGER_TTL)});
  return admission;
}
export function finalizeActivationFailureChecked(ctx:Context,ticket:string,backend:string,attempt:string,outcome:string,reason:string,context:string,completedAt:string,clock:string){
  attempt=trim(attempt);if(!validScheduleIdentifier(attempt))throw new SenderError('invalid_activation_attempt_id');ticket=cleanTicket(ticket);backend=canonicalBackend(ctx,ticket,backend);
  const history=activationHistoryForAttempt(ctx,ticket,attempt);if(!history)throw new SenderError('activation_admission_not_found');
  context=boundedText(context,160);completedAt=canonicalTime(completedAt);
  if(history.backendId!==backend||history.admission!=='admitted'||history.interactionRevision!==context)throw new SenderError('activation_admission_mismatch');
  outcome=trim(outcome)==='expired'?'expired':'failed';reason=safeToken(boundedText(reason,80),outcome==='expired'?'activation_expired':'activation_failed');
  if(history.outcome!=='pending'){if(history.outcome===outcome&&history.reason===reason&&canonicalTime(history.completedAt)===completedAt)return;throw new SenderError('activation_terminal_conflict');}
  ctx.db.ticketremote_activation_history.id.update({...history,outcome,reason,completedAt,refreshOutcome:'not_scheduled',refreshCompletedAt:'',refreshRetryAt:'',updatedAt:clock});
}
export function finalizeActivationFailure(ctx:Context,ticket:string,backend:string,attempt:string,outcome:string,reason:string,clock:string){
  const context=activationHistoryForAttempt(ctx,ticket,attempt)?.interactionRevision??'';
  try{finalizeActivationFailureChecked(ctx,ticket,backend,attempt,outcome,reason,context,clock,clock);}catch(error){if(!(error instanceof SenderError))throw error;}
}
export function historyForRevision(ctx:Context,ticket:string,backend:string,revision:string){
  ticket=cleanTicket(ticket);backend=cleanBackend(backend);revision=trim(revision);
  return Array.from(ctx.db.ticketremote_activation_history.iter()).find(row=>row.ticketId===ticket&&row.backendId===backend&&row.admission==='admitted'&&row.activationRevision===revision);
}
export function historyLatestSuccess(ctx:Context,authority:TicketremoteActivationHistory){
  return !Array.from(ctx.db.ticketremote_activation_history.iter()).some(row=>row.ticketId===authority.ticketId&&row.backendId===authority.backendId&&row.admission==='admitted'&&row.outcome==='succeeded'&&row.activationRevision!==authority.activationRevision&&(parseMicros(row.completedAt)>parseMicros(authority.completedAt)||parseMicros(row.completedAt)===parseMicros(authority.completedAt)&&row.id>authority.id));
}
export function historyMatchesRefresh(history:TicketremoteActivationHistory,schedule:TicketremoteLatestTicketReselectSchedule){
  const revision=schedule.activationRevision??'',attempt=schedule.activationAttemptId??'',original=schedule.originalDueAt??schedule.scheduledAt;
  return schedule.purpose==='activation_expiry_reset'&&history.ticketId===schedule.ticketId&&history.backendId===schedule.backendId&&history.admission==='admitted'&&history.outcome==='succeeded'&&revision!==''&&history.activationRevision===revision&&(!attempt||history.attemptId===attempt)&&history.refreshDueAt!==''&&history.refreshDueAt===schedule.scheduledAt&&history.refreshDueAt===original;
}
export function historyAuthorizesRefresh(history:TicketremoteActivationHistory,schedule:TicketremoteLatestTicketReselectSchedule){return history.refreshOutcome==='pending'&&historyMatchesRefresh(history,schedule);}
export function refreshHistory(ctx:Context,schedule:TicketremoteLatestTicketReselectSchedule){
  const history=historyForRevision(ctx,schedule.ticketId,schedule.backendId,schedule.activationRevision??'');return history&&historyAuthorizesRefresh(history,schedule)&&historyLatestSuccess(ctx,history)?history:undefined;
}
export function markRefreshTerminal(ctx:Context,ticket:string,backend:string,revision:string,outcome:string,clock:string){
  const history=historyForRevision(ctx,ticket,backend,revision);if(!history||history.refreshOutcome==='succeeded')return;
  ctx.db.ticketremote_activation_history.id.update({...history,refreshOutcome:safeToken(outcome,'failed'),refreshCompletedAt:clock,refreshRetryAt:'',updatedAt:clock});
}
export function activeRefreshForRevision(ctx:Context,ticket:string,backend:string,revision:string){
  ticket=cleanTicket(ticket);backend=cleanBackend(backend);revision=trim(revision);if(!revision)return;
  return Array.from(ctx.db.ticketremote_latest_ticket_reselect_schedule.iter()).find(row=>row.ticketId===ticket&&row.backendId===backend&&['queued','running'].includes(row.status)&&row.purpose==='activation_expiry_reset'&&row.activationRevision===revision&&!!refreshHistory(ctx,row));
}
export function commitActivation(ctx:Context,ticketId:string,backendId:string,attempt:string,context:string,revision:string,completedAt:string,clockArg:string){
  const clock=canonicalTime(clockArg);completedAt=canonicalTime(completedAt);const ticket=ensureTicket(ctx,ticketId,'',clock),backend=canonicalBackend(ctx,ticket.id,backendId);attempt=trim(attempt);context=boundedText(context,160);revision=boundedText(revision,160);
  if(!validScheduleIdentifier(attempt))throw new SenderError('invalid_activation_attempt_id');if(!revision)throw new SenderError('activation_revision_required');
  const history=activationHistoryForAttempt(ctx,ticket.id,attempt);if(!history)throw new SenderError('activation_admission_not_found');
  if(history.backendId!==backend||history.admission!=='admitted'||history.interactionRevision!==context)throw new SenderError('activation_admission_mismatch');
  const existing=historyForRevision(ctx,ticket.id,backend,revision);if(existing&&existing.attemptId!==attempt)throw new SenderError('activation_revision_reused');
  if(history.outcome==='succeeded'){if(history.activationRevision!==revision)throw new SenderError('activation_revision_mismatch');ensureSwitchAnchor(ctx,ticket.id,backend,history.attemptId,history.activationRevision,history.completedAt,clock);return;}
  if(history.outcome!=='pending')throw new SenderError('activation_admission_not_pending');const due=iso(saturatingI64(saturatingI64(parseMillis(completedAt)+3600000n)*1000n));
  scheduleActivationRefresh(ctx,ticket.id,backend,attempt,revision,due,clock);
  ctx.db.ticketremote_activation_history.id.update({...history,outcome:'succeeded',reason:'activation_succeeded',activationRevision:revision,completedAt,refreshDueAt:due,refreshCompletedAt:'',refreshOutcome:'pending',refreshRetryAt:'',refreshAttempt:0,updatedAt:clock});
  ensureSwitchAnchor(ctx,ticket.id,backend,attempt,revision,completedAt,clock);
}
