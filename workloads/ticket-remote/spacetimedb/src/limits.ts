import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {isAdmin,requireAdmin,clientEmail,resultActor} from './auth';
import {ensureTicket} from './ticket';
import {replacePolicyTimer} from './policy_timers';
import {cleanTicket,cleanEmail,memberId,limitStateId,publicId,parseMillis,saturatingI64,saturatingU32,safeToken,boundedText,trim,allowlisted,iso,now,addMillis} from './primitives';
import type {TicketremoteMemberLimitState} from './types';

const REGISTRATION_WINDOW=1800000n,REGISTRATION_INTERVAL=15000n,OPENING_WINDOW=1800000n,CODE_WINDOW=2700000n,LIMIT=5,EVENT_TTL=2592000000n;
export type LimitAdmission={allowed:boolean,reason:string,retry_at:string};
export function memberLimitEventId(ticket:string,email:string,kind:string,correlation:string){return `member-limit:${cleanTicket(ticket)}:${cleanEmail(email)}:${safeToken(kind,'event')}:${boundedText(correlation,160)}`;}
export function hasDurableCommandAdmission(ctx:Context,ticket:string,email:string,command:string){
  return ['opening','registration','control_code'].some(kind=>!!ctx.db.ticketremote_member_limit_event.id.find(memberLimitEventId(ticket,email,kind,command)));
}
export function rollingRetryAt(sortedTimes:readonly bigint[],limit:number,window:bigint){return sortedTimes.length<limit?0n:saturatingI64(sortedTimes[sortedTimes.length-limit]+window);}
const sorted=(times:readonly bigint[])=>Array.from(times).sort((a,b)=>a<b?-1:a>b?1:0);
const minimumFuture=(clock:bigint,times:readonly bigint[])=>times.reduce((best,time)=>time>clock&&(best===0n||time<best)?time:best,0n);
const timestampOrEmpty=(millis:bigint)=>millis>0n?iso(saturatingI64(millis*1000n)):'';
export function memberLimitEvaluation(clock:bigint,registrationsInput:readonly bigint[],codesInput:readonly bigint[],effectiveLimited:boolean){
  const registrations=sorted(registrationsInput.filter(at=>at>saturatingI64(clock-REGISTRATION_WINDOW)&&at<=clock));
  const interval=registrations.length?saturatingI64(registrations[registrations.length-1]+REGISTRATION_INTERVAL):0n;
  const intervalUntil=interval>clock?interval:0n;
  const firstRegistrationRelease=registrations.length?saturatingI64(registrations[0]+REGISTRATION_WINDOW):0n;
  const nextRegistrationRelease=firstRegistrationRelease>clock?firstRegistrationRelease:0n;
  const registrationQuota=rollingRetryAt(registrations,LIMIT,REGISTRATION_WINDOW),registrationRetry=intervalUntil>registrationQuota?intervalUntil:registrationQuota;
  const codes=sorted(codesInput.filter(at=>at>saturatingI64(clock-CODE_WINDOW)&&at<=clock)),codeRetry=rollingRetryAt(codes,LIMIT,CODE_WINDOW);
  return {registration_allowed:!effectiveLimited||registrationRetry<=clock,
    registration_reason:!effectiveLimited?'limits_bypassed':registrationQuota>clock?'registration_window_limit':intervalUntil>clock?'registration_interval':'registration_allowed',
    registration_count:registrations.length,registration_retry_at_ms:registrationRetry,registration_next_release_at_ms:nextRegistrationRelease,
    control_code_allowed:!effectiveLimited||codeRetry<=clock,control_code_reason:!effectiveLimited?'limits_bypassed':codeRetry>clock?'control_code_window_limit':'control_code_allowed',
    control_code_count:codes.length,control_code_retry_at_ms:codeRetry,
    next_boundary_ms:minimumFuture(clock,[intervalUntil,nextRegistrationRelease,codes.length?saturatingI64(codes[0]+CODE_WINDOW):0n])};
}
function effectiveConfig(ctx:Context,ticket:string,email:string){
  const canBypass=isAdmin(ctx,ticket,email),stored=ctx.db.ticketremote_member_limit_preference.id.find(memberId(ticket,email))?.obeyLimits??true;
  const obeyLimits=canBypass?stored:true;return {obeyLimits,canBypass,effectiveLimited:!canBypass||obeyLimits};
}
function countedTimes(ctx:Context,ticket:string,email:string,kind:string,clock:string){
  const millis=parseMillis(clock),window=kind==='registration'?REGISTRATION_WINDOW:kind==='opening'?OPENING_WINDOW:CODE_WINDOW,cutoff=saturatingI64(millis-window);
  return Array.from(ctx.db.ticketremote_member_limit_event.ticketEmailKindAt.filter([cleanTicket(ticket),cleanEmail(email),kind]))
    .filter(row=>row.counted).map(row=>parseMillis(row.admittedAt)).filter(at=>at>cutoff&&at<=millis);
}
export function refreshLimits(ctx:Context,ticket:string,email:string,clock:string):TicketremoteMemberLimitState{
  ticket=cleanTicket(ticket);email=cleanEmail(email);
  const config=effectiveConfig(ctx,ticket,email),evaluation=memberLimitEvaluation(parseMillis(clock),countedTimes(ctx,ticket,email,'registration',clock),countedTimes(ctx,ticket,email,'control_code',clock),config.effectiveLimited);
  const row:TicketremoteMemberLimitState={id:limitStateId(ticket,email),ticketId:ticket,ownerPublicId:publicId(email),...config,
    registrationAllowed:evaluation.registration_allowed,registrationReason:evaluation.registration_reason,registrationCount:saturatingU32(evaluation.registration_count),registrationLimit:LIMIT,registrationIntervalSeconds:Number(REGISTRATION_INTERVAL/1000n),registrationRetryAt:timestampOrEmpty(evaluation.registration_retry_at_ms),registrationNextReleaseAt:timestampOrEmpty(evaluation.registration_next_release_at_ms),
    controlCodeAllowed:evaluation.control_code_allowed,controlCodeReason:evaluation.control_code_reason,controlCodeCount:saturatingU32(evaluation.control_code_count),controlCodeLimit:LIMIT,controlCodeWindowSeconds:Number(CODE_WINDOW/1000n),controlCodeRetryAt:timestampOrEmpty(evaluation.control_code_retry_at_ms),updatedAt:clock,serverAt:clock};
  const table=ctx.db.ticketremote_member_limit_state;
  // Legacy four-character aliases collide; recompute from private durable history.
  table.id.delete(`${ticket}:${publicId(email)}:member-limits`);
  const saved=table.id.find(row.id)?table.id.update(row):table.insert(row);
  const openings=sorted(countedTimes(ctx,ticket,email,'opening',clock)),openingRetry=rollingRetryAt(openings,LIMIT,OPENING_WINDOW),openingAllowed=!config.effectiveLimited||openingRetry<=parseMillis(clock);
  const opening={id:limitStateId(ticket,email),ticketId:ticket,openingAllowed,openingReason:!config.effectiveLimited?'limits_bypassed':openingAllowed?'opening_allowed':'opening_window_limit',openingCount:saturatingU32(openings.length),openingLimit:LIMIT,openingWindowSeconds:Number(OPENING_WINDOW/1000n),openingRetryAt:timestampOrEmpty(openingRetry),updatedAt:clock,serverAt:clock},openingTable=ctx.db.ticketremote_member_opening_limit_state;
  const savedOpening=openingTable.id.find(opening.id);
  // The opening row feeds no control clock; write it only when its meaningful fields change.
  if(savedOpening===null)openingTable.insert(opening);
  else if((['openingAllowed','openingReason','openingCount','openingLimit','openingWindowSeconds','openingRetryAt'] as const).some(field=>String(savedOpening[field])!==String(opening[field])))openingTable.id.update(opening);
  const openingBoundary=openings.length?saturatingI64(openings[0]+OPENING_WINDOW):0n;
  replacePolicyTimer(ctx,ticket,'member',email,minimumFuture(parseMillis(clock),[evaluation.next_boundary_ms,openingBoundary]),clock);return saved;
}
export function admitLimitEvent(ctx:Context,ticket:string,email:string,kind:string,correlation:string,clock:string):LimitAdmission{
  ticket=cleanTicket(ticket);email=cleanEmail(email);kind=allowlisted(kind,['registration','control_code','opening'],'');
  if(!kind)throw new SenderError('invalid_member_limit_kind');
  correlation=boundedText(trim(correlation),160);if(!correlation)throw new SenderError('member_limit_correlation_required');
  const id=memberLimitEventId(ticket,email,kind,correlation),existing=ctx.db.ticketremote_member_limit_event.id.find(id);
  if(existing){
    if(existing.ticketId!==ticket||existing.email!==email||existing.kind!==kind||existing.correlationId!==correlation)throw new SenderError('member_limit_correlation_reused');
    refreshLimits(ctx,ticket,email,clock);return {allowed:true,reason:existing.counted?`${kind}_admitted`:'limits_bypassed',retry_at:''};
  }
  const current=refreshLimits(ctx,ticket,email,clock);let admission:LimitAdmission;
  if(kind==='opening'){
    const row=ctx.db.ticketremote_member_opening_limit_state.id.find(limitStateId(ticket,email));if(!row)throw new SenderError('opening_limit_state_missing');
    admission={allowed:row.openingAllowed,reason:row.openingReason,retry_at:row.openingRetryAt};
  }else admission=kind==='registration'?{allowed:current.registrationAllowed,reason:current.registrationReason,retry_at:current.registrationRetryAt}:{allowed:current.controlCodeAllowed,reason:current.controlCodeReason,retry_at:current.controlCodeRetryAt};
  if(!admission.allowed)return admission;
  ctx.db.ticketremote_member_limit_event.insert({id,ticketId:ticket,email,ownerPublicId:publicId(email),kind,correlationId:correlation,counted:current.effectiveLimited,enforcementMode:current.effectiveLimited?'enforced':'bypassed',admittedAt:clock,updatedAt:clock,expiresAt:addMillis(clock,EVENT_TTL)});
  refreshLimits(ctx,ticket,email,clock);return {allowed:true,reason:current.effectiveLimited?`${kind}_admitted`:'limits_bypassed',retry_at:''};
}
export const ticketremote_member_set_limit_preference=db.reducer({ticketId:t.string(),obeyLimits:t.bool()},(ctx,{ticketId,obeyLimits})=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,ticketId,'',clock),email=clientEmail(ctx,ticket.id);requireAdmin(ctx,ticket.id,email);
  const id=memberId(ticket.id,email),table=ctx.db.ticketremote_member_limit_preference,existing=table.id.find(id);
  if(existing)table.id.update({...existing,obeyLimits,updatedAt:clock});else table.insert({id,ticketId:ticket.id,email,obeyLimits,createdAt:clock,updatedAt:clock});
  refreshLimits(ctx,ticket.id,email,clock);
});
export const ticketremote_member_refresh_limit_state=db.reducer({ticketId:t.string()},(ctx,{ticketId})=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,ticketId,'',clock),email=resultActor(ctx,ticket.id);refreshLimits(ctx,ticket.id,email,clock);
});
