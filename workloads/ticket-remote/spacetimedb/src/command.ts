import {SenderError,t} from 'spacetimedb/server';
import {db} from './schema';
import {resultActor} from './auth';
import {ensureTicket} from './ticket';
import {canonicalBackend,mutationLaneConflict,controlRequestInProgress} from './admission';
import {requireNewPhoneAdmission} from './maintenance';
import {memberLimitEventId} from './limits';
import {actionIsActivation,actionCommandId} from './action_records';
import {requestAction} from './action_state';
import {admitControlRequest} from './control_code_state';
import {reauthMode,type ReauthMode} from './reauth_state';
import {ownerRequestReauth} from './reauth';
import {queueIntent} from './queue';
import {reserveInvitationAction} from './invitation_state';
import {recordAttempt} from './statistics';
import {requireCommandVersion,commandPayload,commandFingerprint,commandTimeValid} from './command_envelope';
import {actionId,validScheduleIdentifier,byteLength,addMillis,now} from './primitives';

export const ticketremote_member_command=db.reducer({version:t.u32(),ticketId:t.string(),backendId:t.string(),commandId:t.string(),operation:t.string(),contextRevision:t.string(),issuedAt:t.string(),payloadJson:t.string()},(ctx,args)=>{
  requireCommandVersion(args.version);const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=resultActor(ctx,ticket.id),backend=canonicalBackend(ctx,ticket.id,args.backendId);
  if(!validScheduleIdentifier(args.commandId))throw new SenderError('invalid_ticket_command_id');if(byteLength(args.contextRevision)>160)throw new SenderError('invalid_phone_control_context');
  const payload=commandPayload(args.operation,args.payloadJson),fingerprint=commandFingerprint(args.operation,args.contextRevision,args.issuedAt,payload),id=actionId(ticket.id,backend,args.commandId),receipt=ctx.db.ticketremote_command_receipt.id.find(id);
  if(receipt){if(receipt.requestedEmail===email&&receipt.fingerprint===fingerprint)return;throw new SenderError('ticket_command_id_reused');}
  // Admission survives receipt expiry and cannot authorize another physical dispatch.
  if(['opening','registration','control_code'].some(kind=>ctx.db.ticketremote_member_limit_event.id.find(memberLimitEventId(ticket.id,email,kind,args.commandId))))throw new SenderError('ticket_command_id_reused');
  if(['show_recent_activated','return_to_latest_unactivated'].includes(args.operation))throw new SenderError('invalid_ticket_action_target');
  reserveInvitationAction(ctx,ticket.id,backend,args.commandId,email,args.operation);requireNewPhoneAdmission(ctx,ticket.id);if(!commandTimeValid(args.issuedAt,clock))throw new SenderError('ticket_command_expired');const field=(key:string)=>payload[key]??'';
  if(args.operation==='control_code'){
    if(!args.contextRevision.startsWith('pc-'))throw new SenderError('phone_control_context_required');const digits=field('digits'),session=field('sessionId');
    if(!/^[0-9]{2,8}$/.test(digits))throw new SenderError('invalid_code');if(!validScheduleIdentifier(session))throw new SenderError('invalid_session_id');if(controlRequestInProgress(ctx,ticket.id,clock))throw new SenderError('request_in_progress');
    if(mutationLaneConflict(ctx,ticket.id,backend,clock))queueIntent(ctx,ticket.id,backend,args.commandId,email,clock,{kind:'control_code',session,digits,expectedContext:args.contextRevision});else admitControlRequest(ctx,ticket.id,backend,session,digits,args.contextRevision,email,args.commandId,clock);
  }else if(['vivi_full_reset','vivi_logout_login','vivi_logout_login_redetect'].includes(args.operation)){
    const mode:ReauthMode=args.operation==='vivi_full_reset'?'full_reset_v2':args.operation==='vivi_logout_login'?'logout_login_v3':'logout_login_redetect_v4';if(reauthMode(args.commandId)!==mode)throw new SenderError('vivi_reauth_request_mode_mismatch');ownerRequestReauth(ctx,ticket.id,backend,args.commandId,field('credentialRevision'),mode);
  }else{
    if(args.operation==='register_current'&&!args.contextRevision.startsWith('pc-'))throw new SenderError('phone_control_context_required');if(field('source')==='ticket_remote_schedule')throw new SenderError('invalid_ticket_action_source');
    requestAction(ctx,3,ticket.id,backend,args.commandId,args.operation,field('source'),field('reason'),actionIsActivation(args.operation)?args.commandId:'',args.contextRevision,'',email,clock);
  }
  const accepted=!actionIsActivation(args.operation)||!!ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket.id,backend,args.commandId)),statisticsKind=accepted?recordAttempt(ctx,ticket.id,email,args.operation):undefined;
  ctx.db.ticketremote_command_receipt.insert({id,ticketId:ticket.id,backendId:backend,commandId:args.commandId,requestedEmail:email,fingerprint,createdAt:clock,expiresAt:addMillis(clock,21600000n),statisticsKind,statisticsSucceeded:false});
});
