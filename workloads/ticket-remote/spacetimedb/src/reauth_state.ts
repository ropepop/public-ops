import {SenderError} from 'spacetimedb/server';
import {insertStreamCommand} from './stream';
import {cleanTicket,cleanBackend,cleanEmail,phoneId,jsonObject,trim,boundedText,publicId,frameOrdinal,parseJson,addMillis} from './primitives';
import type {Context} from './schema';
import type {TicketremoteViviReauthAttempt,TicketremoteStreamCommand} from './types';
export type ReauthMode='full_reset_v2'|'logout_login_v3'|'logout_login_redetect_v4';
export const reauthAttemptId=(ticket:string,backend:string,request:string)=>`vivi-reauth:${cleanTicket(ticket)}:${cleanBackend(backend)}:${trim(request)}`;
export const reauthCommandId=(ticket:string,backend:string,request:string)=>`${cleanTicket(ticket)}:${cleanBackend(backend)}:vivi_reauth:${trim(request)}`;
export const reauthTerminal=(status:string)=>['succeeded','failed','needs_attention'].includes(status);
export function credentialRevision(value:string){value=trim(value);if(!/^[A-Za-z0-9_:-]{1,160}$/.test(value))throw new SenderError('invalid_vivi_credential_revision');return value;}
export function reauthRequest(value:string){value=trim(value);if(!/^[A-Za-z0-9_:-]{1,160}$/.test(value))throw new SenderError('invalid_vivi_reauth_request_id');return value;}
export function reauthMode(request:string):ReauthMode|undefined{
  request=trim(request);const prefixes:readonly [string,ReauthMode][]=[['vivi-full-reset-','full_reset_v2'],['vivi-logout-login-','logout_login_v3'],['vivi-logout-redetect-login-','logout_login_redetect_v4']];
  return prefixes.find(([prefix])=>request.startsWith(prefix)&&request.length>prefix.length)?.[1];
}
const reauthValue=(value:string,allowed:readonly string[],error:string)=>{value=trim(value);if(!allowed.includes(value))throw new SenderError(error);return value;};
export const statusValue=(value:string)=>reauthValue(value,['queued','pending','running','succeeded','failed','needs_attention'],'invalid_vivi_reauth_status');
export const phaseValue=(value:string)=>reauthValue(value,['queued','waiting_for_phone_lane','opening_vivi','resetting_vivi','detecting_login','opening_account_controls','requesting_logout','verifying_signed_out','entering_credentials','submitting','verifying_signed_in','redetecting_latest_ticket','complete'],'invalid_vivi_reauth_phase');
export const reasonValue=(value:string)=>reauthValue(value,['requested','queued','running','signed_in_proven','saved_credentials_sign_in_proven','saved_credentials_original_ticket_restored','saved_credentials_latest_ticket_redetected','saved_credentials_no_ticket_proven','credentials_rejected','login_required','login_screen_not_detected','login_fields_not_detected','additional_verification_required','device_link_required','profile_selection_required','captcha_required','onboarding_required','logout_control_not_detected','logout_transition_not_proven','logout_action_uncertain','visual_proof_failed','credential_missing','credential_revision_stale','command_expired','owner_role_required','internal_failure'],'invalid_vivi_reauth_reason');
export const proofValue=(value:string)=>reauthValue(value,['','phone_visual','phone_worker','spacetimedb'],'invalid_vivi_reauth_proof_source');
export function saveCredentialState(ctx:Context,ticket:string,backend:string,configured:boolean,revision:string,clock:string){
  const table=ctx.db.ticketremote_vivi_credential_state,id=phoneId(ticket,backend),row={id,ticketId:cleanTicket(ticket),backendId:cleanBackend(backend),configured,revision:boundedText(trim(revision),160),updatedAt:clock};
  return table.id.find(id)?table.id.update(row):table.insert(row);
}
export function attemptForCommand(ctx:Context,command:TicketremoteStreamCommand){
  if(command.commandType!=='vivi_reauth')return;const prefix=`${cleanTicket(command.ticketId)}:${cleanBackend(command.backendId)}:vivi_reauth:`;if(!command.id.startsWith(prefix))return;
  let request:string;try{request=reauthRequest(command.id.slice(prefix.length));}catch{return;}
  return ctx.db.ticketremote_vivi_reauth_attempt.id.find(reauthAttemptId(command.ticketId,command.backendId,request));
}
export function insertReauthAttempt(ctx:Context,ticket:string,backend:string,request:string,revision:string,email:string,status:string,phase:string,reason:string,clock:string){
  const table=ctx.db.ticketremote_vivi_reauth_attempt,id=reauthAttemptId(ticket,backend,request),existing=table.id.find(id);
  if(existing){if(existing.requestId===trim(request)&&existing.credentialRevision===trim(revision))return existing;throw new SenderError('vivi_reauth_request_id_reused');}
  const row=table.insert({id,requestId:trim(request),ticketId:cleanTicket(ticket),backendId:cleanBackend(backend),credentialRevision:boundedText(trim(revision),160),ownerPublicId:publicId(email),status:statusValue(status),phase:phaseValue(phase),reason:reasonValue(reason),proofSource:'',streamEpoch:'0',frameSequence:'0',createdAt:clock,updatedAt:clock,completedAt:'',expiresAt:addMillis(clock,21600000n)});
  const owners=ctx.db.ticketremote_vivi_reauth_owner,owner={id,ticketId:row.ticketId,backendId:row.backendId,requestId:row.requestId,ownerEmail:cleanEmail(email),expiresAt:addMillis(clock,21600000n)};
  if(owners.id.find(id))owners.id.update(owner);else owners.insert(owner);return row;
}
export function finishReauthAttempt(ctx:Context,row:TicketremoteViviReauthAttempt,status:string,phase:string,reason:string,proof:string,epoch:string,sequence:string,clock:string){
  const saved={...row,status:statusValue(status),phase:phaseValue(phase),reason:reasonValue(reason),proofSource:proofValue(proof),streamEpoch:frameOrdinal(epoch),frameSequence:frameOrdinal(sequence),updatedAt:clock,expiresAt:addMillis(clock,21600000n)};
  if(reauthTerminal(saved.status))saved.completedAt=clock;
  ctx.db.ticketremote_vivi_reauth_attempt.id.update(saved);if(reauthTerminal(saved.status))ctx.db.ticketremote_vivi_reauth_owner.id.delete(saved.id);
}
export function reauthIntent(revision:string,mode:ReauthMode){
  return {credentialRevision:revision,...mode==='full_reset_v2'?{resetAppData:true}:{logoutInApp:true},...mode==='logout_login_redetect_v4'?{redetectAfterLogin:true}:{}};
}
export function queuedReauthFields(payload:string):{revision:string,mode:ReauthMode}|undefined{
  let value:unknown;try{value=parseJson(payload);}catch{return;}
  if(!value||typeof value!=='object'||Array.isArray(value))return;const object=value as Record<string,unknown>;if(typeof object.credentialRevision!=='string')return;
  let revision:string;try{revision=credentialRevision(object.credentialRevision);}catch{return;}
  const length=Object.keys(object).length;
  if(length===2&&object.resetAppData===true&&object.logoutInApp===undefined&&object.redetectAfterLogin===undefined)return {revision,mode:'full_reset_v2'};
  if(length===2&&object.resetAppData===undefined&&object.logoutInApp===true&&object.redetectAfterLogin===undefined)return {revision,mode:'logout_login_v3'};
  if(length===3&&object.resetAppData===undefined&&object.logoutInApp===true&&object.redetectAfterLogin===true)return {revision,mode:'logout_login_redetect_v4'};
}
export function admitReauth(ctx:Context,ticket:string,backend:string,request:string,revision:string,mode:ReauthMode,email:string,clock:string){
  const attempt=insertReauthAttempt(ctx,ticket,backend,request,revision,email,'pending','queued','requested',clock);if(attempt.status!=='pending')return;
  const payload=jsonObject({...reauthIntent(revision,mode),requestId:request,version:mode==='full_reset_v2'?2:mode==='logout_login_v3'?3:4});
  insertStreamCommand(ctx,ticket,backend,reauthCommandId(ticket,backend,request),'vivi_reauth',revision,'vivi_reauth_requested',payload,180000n,clock);
}
