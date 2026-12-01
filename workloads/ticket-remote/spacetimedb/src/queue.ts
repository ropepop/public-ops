import {SenderError} from 'spacetimedb/server';
import {actionCommandId,pendingAction,finishActionWithoutCommand} from './action_records';
import {insertReauthAttempt,reauthCommandId,reauthIntent,type ReauthMode} from './reauth_state';
import {settleInvitationAction} from './invitation_state';
import type {TicketremoteTicketActionV3QueuedIntent} from './types';
import {insertPublicRequest,updatePublicRequest} from './control_code_state';
import {cleanTicket,cleanBackend,phoneId,actionId,publicId,jsonObject,parseMillis,safeJsonString,addMillis} from './primitives';
import type {Context} from './schema';

type PhoneIntent={kind:'vivi_reauth',revision:string,mode:ReauthMode}|{kind:'ticket_action_v3',target:string,source:string,reason:string,attempt:string,expectedContext:string,schedule:string}|{kind:'control_code',session:string,digits:string,expectedContext:string};
export const queuedCommandId=(ticket:string,backend:string,request:string,kind:string)=>kind==='vivi_reauth'?reauthCommandId(ticket,backend,request):kind==='control_code'?`${request}:generate_control_code`:actionCommandId(ticket,backend,request);
export function expireUnissuedGuestIntent(ctx: Context, intent: TicketremoteTicketActionV3QueuedIntent, clock: string) {
  const {id, ticketId, backendId, actionId: request, kind, requestedEmail} = intent;
  if (!requestedEmail.startsWith('guest:') || parseMillis(intent.expiresAt) > parseMillis(clock)) return false;

  const commands = ctx.db.ticketremote_stream_command;
  const marker = commands.id.find(queuedCommandId(ticketId, backendId, request, kind));
  const actionKey = actionId(ticketId, backendId, request);
  const reservation = ctx.db.ticketremote_invitation_action.id.find(actionKey);
  if (marker?.status !== 'queued' || marker.revision !== request || marker.ticketId !== ticketId ||
      marker.backendId !== backendId || marker.expiresAt !== intent.expiresAt) return false;
  if (reservation?.status !== 'reserved' || reservation.invitationId !== requestedEmail.slice('guest:'.length)) return false;

  if (kind === 'ticket_action_v3' && marker.commandType === 'ticket_action_v3') {
    const action = ctx.db.ticketremote_ticket_action_v3.id.find(actionKey);
    if (action?.status !== 'queued' || action.target !== intent.target) return false;
    finishActionWithoutCommand(ctx, action, 'command_expired', clock);
  } else if (kind === 'control_code' && marker.commandType === 'generate_control_code') {
    const code = ctx.db.ticketremote_control_code_request.id.find(request);
    if (code?.status !== 'queued' || code.ticketId !== ticketId || code.ownerPublicId !== publicId(requestedEmail) ||
        ctx.db.ticketremote_control_code_owner.id.find(request)) return false;
    settleInvitationAction(ctx, ticketId, request, false, true);
    updatePublicRequest(ctx, request, {status: 'failed', reason: 'command_expired', expiresAt: addMillis(clock, 120000n)}, clock);
  } else {
    return false;
  }
  commands.id.delete(marker.id);
  ctx.db.ticketremote_ticket_action_v3_queued_intent.id.delete(id);
  return true;
}
export function queueIntent(ctx:Context,ticket:string,backend:string,request:string,email:string,clock:string,intent:PhoneIntent){
  const id=phoneId(ticket,backend),table=ctx.db.ticketremote_ticket_action_v3_queued_intent,existing=table.id.find(id);
  if(existing){
    if(parseMillis(existing.expiresAt)>parseMillis(clock))throw new SenderError('ticket_action_queue_full');
    if(!expireUnissuedGuestIntent(ctx,existing,clock))table.id.delete(id);
  }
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
