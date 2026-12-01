import {SenderError} from 'spacetimedb/server';
import {isMember,isOwner,isGuestActor} from './auth';
import {coldTicketBlocked} from './cold_state';
import {mutationLaneConflict} from './admission';
import {pendingAction,finishActionWithoutCommand} from './action_records';
import {requestAction} from './action_state';
import {reauthAttemptId,queuedReauthFields,reauthMode,finishReauthAttempt,admitReauth} from './reauth_state';
import {insertPublicRequest,updatePublicRequest,deleteControlRequest,admitControlRequest} from './control_code_state';
import {settleInvitationAction} from './invitation_state';
import {queuedCommandId,expireUnissuedGuestIntent} from './queue';
import {phoneId,actionId,publicId,parseMillis,parseJson,safeToken,boundedText,addMillis} from './primitives';
import type {Context} from './schema';

function finishQueuedCode(ctx:Context,ticket:string,request:string,email:string,reason:string,clock:string){
  settleInvitationAction(ctx,ticket,request,false,true);insertPublicRequest(ctx,ticket,request,publicId(email),clock);
  updatePublicRequest(ctx,request,{status:'failed',reason:safeToken(boundedText(reason,120),'request_rejected'),captureRequired:false,cleanupPending:false,expiresAt:addMillis(clock,120000n)},clock);
}
export function promoteQueue(ctx:Context,ticket:string,backend:string,clock:string){
  if(coldTicketBlocked(ctx,ticket))return;const id=phoneId(ticket,backend),table=ctx.db.ticketremote_ticket_action_v3_queued_intent,intent=table.id.find(id);if(!intent)return;
  if(intent.requestedEmail.startsWith('guest:')&&parseMillis(intent.expiresAt)<=parseMillis(clock)){
    expireUnissuedGuestIntent(ctx,intent,clock);return;
  }
  if(mutationLaneConflict(ctx,ticket,backend,clock,intent.kind==='control_code'?intent.actionId:''))return;
  table.id.delete(id);ctx.db.ticketremote_stream_command.id.delete(queuedCommandId(ticket,backend,intent.actionId,intent.kind));
  if(intent.kind==='vivi_reauth'){
    const attemptId=reauthAttemptId(ticket,backend,intent.actionId),attempt=ctx.db.ticketremote_vivi_reauth_attempt.id.find(attemptId);if(!attempt)return;
    const fields=queuedReauthFields(intent.privatePayloadJson),credentials=ctx.db.ticketremote_vivi_credentials.id.find(phoneId(ticket,backend));
    const rejection=parseMillis(intent.expiresAt)<=parseMillis(clock)?'command_expired':!fields?'credential_revision_stale':reauthMode(intent.actionId)!==fields.mode?'internal_failure':!isOwner(ctx,ticket,intent.requestedEmail)?'owner_role_required':credentials?.revision!==fields.revision?'credential_revision_stale':undefined;
    if(rejection){try{finishReauthAttempt(ctx,attempt,'failed','complete',rejection,'spacetimedb','0','0',clock);}catch(error){if(!(error instanceof SenderError))throw error;}return;}
    ctx.db.ticketremote_vivi_reauth_attempt.id.delete(attemptId);
    try{admitReauth(ctx,ticket,backend,intent.actionId,fields!.revision,fields!.mode,intent.requestedEmail,clock);}catch(error){if(!(error instanceof SenderError))throw error;}return;
  }
  const rejection=parseMillis(intent.expiresAt)<=parseMillis(clock)?'command_expired':!isMember(ctx,ticket,intent.requestedEmail)&&!isGuestActor(ctx,ticket,intent.requestedEmail)?'membership_required':undefined;
  if(intent.kind==='control_code'){
    deleteControlRequest(ctx,intent.actionId);if(rejection){finishQueuedCode(ctx,ticket,intent.actionId,intent.requestedEmail,rejection,clock);return;}
    let payload:unknown;try{payload=parseJson(intent.privatePayloadJson);}catch{payload={};}
    const fields=payload&&typeof payload==='object'&&!Array.isArray(payload)?payload as Record<string,unknown>:{},text=(key:string)=>typeof fields[key]==='string'?fields[key] as string:'';
    try{admitControlRequest(ctx,ticket,backend,text('sessionId'),text('digits'),text('expectedFastRevision'),intent.requestedEmail,intent.actionId,clock);}
    catch(error){if(!(error instanceof SenderError))throw error;finishQueuedCode(ctx,ticket,intent.actionId,intent.requestedEmail,error.message,clock);}return;
  }
  ctx.db.ticketremote_ticket_action_v3.id.delete(actionId(ticket,backend,intent.actionId));let rejected=rejection;
  if(!rejected)try{requestAction(ctx,3,ticket,backend,intent.actionId,intent.target,intent.source,intent.reason,intent.attemptId,intent.expectedInteractionRevision,intent.scheduleId,intent.requestedEmail,clock);}catch(error){if(!(error instanceof SenderError))throw error;rejected='ticket_action_rejected';}
  if(rejected)finishActionWithoutCommand(ctx,pendingAction(ctx,ticket,backend,intent.actionId,intent.target,rejected,clock),rejected,clock);
}
