import {SenderError} from 'spacetimedb/server';
import type {Context} from './schema';
import {isMember,isOwner,isGuestActor} from './auth';
import {coldTicketBlocked} from './cold_restart';
import {mutationLaneConflict} from './admission';
import {actionCommandId,pendingAction,finishActionWithoutCommand,requestAction} from './action_state';
import {insertReauthAttempt,reauthCommandId,reauthAttemptId,reauthIntent,queuedReauthFields,reauthMode,finishReauthAttempt,admitReauth,type ReauthMode} from './reauth';
import {insertPublicRequest,updatePublicRequest,deleteControlRequest,admitControlRequest} from './control_code';
import {settleInvitationAction} from './invitations';
import {cleanTicket,cleanBackend,phoneId,actionId,publicId,jsonObject,trim,parseMillis,parseJson,safeJsonString,safeToken,boundedText,addMillis} from './primitives';

type PhoneIntent={kind:'vivi_reauth',revision:string,mode:ReauthMode}|{kind:'ticket_action_v3',target:string,source:string,reason:string,attempt:string,expectedContext:string,schedule:string}|{kind:'control_code',session:string,digits:string,expectedContext:string};
const queuedCommandId=(ticket:string,backend:string,request:string,kind:string)=>kind==='vivi_reauth'?reauthCommandId(ticket,backend,request):kind==='control_code'?`${request}:generate_control_code`:actionCommandId(ticket,backend,request);
export function queueIntent(ctx:Context,ticket:string,backend:string,request:string,email:string,clock:string,intent:PhoneIntent){
  const id=phoneId(ticket,backend),table=ctx.db.ticketremote_ticket_action_v3_queued_intent,existing=table.id.find(id);
  if(existing&&parseMillis(existing.expiresAt)>parseMillis(clock))throw new SenderError('ticket_action_queue_full');table.id.delete(id);
  const row={id,ticketId:cleanTicket(ticket),backendId:cleanBackend(backend),actionId:request,requestedEmail:email,createdAt:clock,kind:'',target:'',source:'',reason:'',attemptId:'',expectedInteractionRevision:'',scheduleId:'',privatePayloadJson:'{}',expiresAt:''};
  let commandType:string,revision:string,reason:string,payload:string,ttl:bigint;
  if(intent.kind==='vivi_reauth'){
    insertReauthAttempt(ctx,ticket,backend,request,intent.revision,email,'queued','waiting_for_phone_lane','queued',clock);
    row.kind='vivi_reauth';row.source='ticket_remote_admin';row.reason='vivi_reauth_queued';row.privatePayloadJson=jsonObject(reauthIntent(intent.revision,intent.mode));
    commandType='vivi_reauth';revision=intent.revision;reason='vivi_reauth_queued';payload=jsonObject({requestId:request,credentialRevision:revision,queueSlot:'1'});ttl=180000n;
  }else if(intent.kind==='ticket_action_v3'){
    const action=pendingAction(ctx,ticket,backend,request,intent.target,intent.reason,clock);ctx.db.ticketremote_ticket_action_v3.id.update({...action,status:'queued',phase:'waiting_for_phone_lane',reason:'ticket_action_queued'});
    row.kind='ticket_action_v3';row.target=intent.target;row.source=intent.source;row.reason=intent.reason;row.attemptId=intent.attempt;row.expectedInteractionRevision=intent.expectedContext;row.scheduleId=intent.schedule;
    commandType='ticket_action_v3';revision=request;reason='ticket_action_queued';payload=jsonObject({version:3,actionId:request,target:intent.target,source:intent.source,reason:'ticket_action_queued',attemptId:intent.attempt,expectedInteractionRevision:intent.expectedContext,scheduleId:intent.schedule,queueSlot:1});ttl=600000n;
  }else{
    row.kind='control_code';row.source='browser_spacetime';row.reason='control_code_queued';row.privatePayloadJson=safeJsonString(jsonObject({sessionId:intent.session,digits:intent.digits,expectedFastRevision:intent.expectedContext}),4096);
    insertPublicRequest(ctx,ticket,request,publicId(email),clock);commandType='generate_control_code';revision=request;reason='control_code_queued';payload=jsonObject({requestId:request,queueSlot:'1'});ttl=105000n;
  }
  row.expiresAt=addMillis(clock,ttl);
  ctx.db.ticketremote_stream_command.insert({id:queuedCommandId(ticket,backend,request,row.kind),ticketId:row.ticketId,backendId:row.backendId,commandType,status:'queued',revision,reason,payloadJson:safeJsonString(payload,4096),createdAt:clock,updatedAt:clock,expiresAt:row.expiresAt});table.insert(row);
}
function finishQueuedCode(ctx:Context,ticket:string,request:string,email:string,reason:string,clock:string){
  settleInvitationAction(ctx,ticket,request,false,true);insertPublicRequest(ctx,ticket,request,publicId(email),clock);
  updatePublicRequest(ctx,request,{status:'failed',reason:safeToken(boundedText(reason,120),'request_rejected'),captureRequired:false,cleanupPending:false,expiresAt:addMillis(clock,120000n)},clock);
}
export function promoteQueue(ctx:Context,ticket:string,backend:string,clock:string){
  if(coldTicketBlocked(ctx,ticket))return;const id=phoneId(ticket,backend),table=ctx.db.ticketremote_ticket_action_v3_queued_intent,intent=table.id.find(id);if(!intent)return;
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
