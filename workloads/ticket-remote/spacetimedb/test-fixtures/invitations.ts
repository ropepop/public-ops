// Added only to the disposable complete module by tests/test_invitations.py.
import {t,SenderError} from 'spacetimedb/server';
import {db} from './schema';
import {SERVICE_OIDC_ISSUER,SERVICE_OIDC_AUDIENCE,SERVICE_OIDC_SUBJECT,SERVICE_ROLE,MEMBER_PROXY_ROLE,connectGuest,upsertMemberIdentity,viewerActor,resultActor,requireService} from './auth';
import {reserveInvitationAction,settleInvitationAction} from './invitations';
import {deactivateMember,authorizeMemberUpsert} from './members';
import {ticketremote_member_command} from './command';
import {actionCommandId,pendingAction,finishActionWithoutCommand,requestAction} from './action_state';
import {promoteQueue} from './queue';
import {ticketremote_member_confirm_control_code_browser_capture} from './control_code';
import {memberLimitEventId,admitLimitEvent} from './limits';
import {actionId,phoneId,publicId,parseMillis,now,addMillis,digest,commandCanonical,jsonWithIntegers} from './primitives';

const ticket='vivi-default',backend='pixel';
const assert=(condition:boolean,message:string)=>{if(!condition)throw Error(message);};
export const fixture_bind=db.reducer({kind:t.string(),actor:t.string(),session:t.string()},(ctx,{kind,actor,session})=>{
  const common={iss:SERVICE_OIDC_ISSUER,aud:SERVICE_OIDC_AUDIENCE};
  const payload=kind==='service'?{...common,sub:SERVICE_OIDC_SUBJECT,roles:[SERVICE_ROLE]}:
    kind==='guest'?{...common,sub:`guest:${actor}:${session}`,roles:['ticketremote_guest_proxy'],invitation_id:actor,trial_session_id:session}:
    kind==='member'?{...common,sub:`member:${actor}`,roles:[MEMBER_PROXY_ROLE],email:actor,email_verified:true}:{};
  const table=ctx.db.fixture_auth,row={identity:ctx.sender,payload:JSON.stringify(payload)};
  if(table.identity.find(ctx.sender))table.identity.update(row);else table.insert(row);
  if(kind==='guest')connectGuest(ctx);if(kind==='member')upsertMemberIdentity(ctx,ticket,actor,now(ctx));
});
export const fixture_age_invitation=db.reducer({invitation:t.string()},(ctx,{invitation})=>{
  const table=ctx.db.ticketremote_invitation,row=table.id.find(invitation)!;table.id.update({...row,expiresAt:addMillis(now(ctx),-1n)});
});
export const fixture_reserve_action=db.reducer({command:t.string(),operation:t.string(),rollback:t.bool()},(ctx,{command,operation,rollback})=>{
  reserveInvitationAction(ctx,ticket,backend,command,viewerActor(ctx,ticket),operation);if(rollback)throw new SenderError('fixture_rollback');
});
export const fixture_settle_action=db.reducer({command:t.string(),succeeded:t.bool(),provenFailure:t.bool()},(ctx,{command,succeeded,provenFailure})=>{
  requireService(ctx);settleInvitationAction(ctx,ticket,command,succeeded,provenFailure);
});
export const fixture_deactivate=db.reducer({email:t.string()},(ctx,{email})=>{requireService(ctx);deactivateMember(ctx,ticket,email,now(ctx));});
export const fixture_manual_member=db.reducer({email:t.string()},(ctx,{email})=>{requireService(ctx);authorizeMemberUpsert(ctx,ticket,'user@example.invalid',email,'member',now(ctx));});
export const fixture_command=db.reducer({id:t.string(),operation:t.string()},(ctx,{id,operation})=>{
  ticketremote_member_command(ctx,{version:2,ticketId:ticket,backendId:backend,commandId:id,operation,contextRevision:'pc-fixture:1',issuedAt:now(ctx),payloadJson:'{"source":"browser_button","reason":"user_request"}'});
});
export const fixture_no_guest_members=db.reducer(ctx=>{assert(!Array.from(ctx.db.ticketremote_ticket_member.iter()).some(row=>row.email.startsWith('guest:')),'fixture guest member');});
export const fixture_retired_receipt=db.reducer({id:t.string(),operation:t.string(),issued:t.string()},(ctx,{id,operation,issued})=>{
  ctx.db.ticketremote_command_receipt.insert({id:actionId(ticket,backend,id),ticketId:ticket,backendId:backend,commandId:id,requestedEmail:resultActor(ctx,ticket),fingerprint:digest(commandCanonical(operation,'pc-fixture:1',issued,{source:'browser_button',reason:'user_request'})),createdAt:issued,expiresAt:addMillis(now(ctx),21600000n),statisticsKind:undefined,statisticsSucceeded:false});
  finishActionWithoutCommand(ctx,pendingAction(ctx,ticket,backend,id,operation,'historical',now(ctx)),'ticket_view_switch_unavailable',now(ctx));
});
export const fixture_no_retired_effect=db.reducer({id:t.string()},(ctx,{id})=>{
  const row=actionId(ticket,backend,id);
  assert(!ctx.db.ticketremote_command_receipt.id.find(row),'fixture receipt');
  assert(!ctx.db.ticketremote_ticket_action_v3.id.find(row),'fixture action');
  assert(!ctx.db.ticketremote_invitation_action.id.find(row),'fixture invitation action');
  assert(!Array.from(ctx.db.ticketremote_ticket_action_v3_queued_intent.iter()).some(value=>value.actionId===id),'fixture queued action');
  assert(!ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,backend,id)),'fixture stream command');
});
export const fixture_execution=db.reducer({id:t.string(),target:t.string()},(ctx,{id,target})=>{requestAction(ctx,3,ticket,backend,id,target,'browser_button','user_request','','pc-fixture:1','',resultActor(ctx,ticket),now(ctx));});
export const fixture_limit_event=db.reducer({email:t.string(),id:t.string(),ageMillis:t.i64()},(ctx,{email,id,ageMillis})=>{requireService(ctx);assert(admitLimitEvent(ctx,ticket,email,'registration',id,addMillis(now(ctx),-ageMillis)).allowed,'fixture registration admission');});
export const fixture_code_request=db.reducer({id:t.string(),session:t.string()},(ctx,{id,session})=>{
  const clock=now(ctx),table=ctx.db.ticketremote_phone_control_state,row={id:phoneId(ticket,backend),ticketId:ticket,backendId:backend,sessionId:'pc-fixture',sessionGeneration:1n,contextRevision:'pc-fixture:1',observationSequence:1n,view:'unactivated_detail',ready:true,busy:false,reason:'fixture',leftBasisPoints:100,topBasisPoints:100,rightBasisPoints:5000,bottomBasisPoints:2000,observedAt:clock,expiresAt:addMillis(clock,3000n),updatedAt:clock,clockAt:clock};
  if(table.id.find(row.id))table.id.update(row);else table.insert(row);
  ticketremote_member_command(ctx,{version:2,ticketId:ticket,backendId:backend,commandId:id,operation:'control_code',contextRevision:'pc-fixture:1',issuedAt:clock,payloadJson:JSON.stringify({sessionId:session,digits:'73142658'})});
});
export const fixture_spend_trial=db.reducer({id:t.string(),expireDelivery:t.bool()},(ctx,{id,expireDelivery})=>{
  requireService(ctx);const table=ctx.db.ticketremote_invitation,row=table.id.find(id)!;table.id.update({...row,streamUsedMs:row.streamAllowanceMs,resultDeliveryUntilMs:expireDelivery?ctx.timestamp.microsSinceUnixEpoch/1000n-1n:row.resultDeliveryUntilMs});
});
export const fixture_ack_rollback=db.reducer({id:t.string(),session:t.string(),epoch:t.string(),sequence:t.string()},(ctx,{id,session,epoch,sequence})=>{
  ticketremote_member_confirm_control_code_browser_capture(ctx,{ticketId:ticket,backendId:backend,sessionId:session,requestId:id,candidateFrameEpoch:epoch,candidateFrameSequence:sequence,markerRevision:`${epoch}:${sequence}`,acceptedReason:'browser_capture_confirmed'});throw new SenderError('fixture_ack_rollback');
});
export const fixture_assert_capture=db.reducer({id:t.string(),expiry:t.string(),epoch:t.i64(),sequence:t.i64()},(ctx,{id,expiry,epoch,sequence})=>{
  requireService(ctx);const owner=ctx.db.ticketremote_control_code_owner.id.find(id)!;assert(parseMillis(owner.expiresAt)===parseMillis(expiry),'fixture owner expiry');
  const command=ctx.db.ticketremote_stream_command.id.find(`${id}:control_code_browser_capture`)!;const payload=jsonWithIntegers(command.payloadJson);assert(payload.integer('candidateFrameEpoch')===epoch,'fixture candidate epoch');assert(payload.integer('candidateFrameSequence')===sequence,'fixture candidate sequence');
});
export const fixture_expire_code_owner=db.reducer({id:t.string()},(ctx,{id})=>{requireService(ctx);const table=ctx.db.ticketremote_control_code_owner,row=table.id.find(id)!;table.id.update({...row,expiresAt:addMillis(now(ctx),-1n)});});
export const fixture_limit_history=db.reducer({email:t.string(),kind:t.string(),id:t.string(),ageMillis:t.i64()},(ctx,{email,kind,id,ageMillis})=>{
  requireService(ctx);const clock=now(ctx);ctx.db.ticketremote_member_limit_event.insert({id:memberLimitEventId(ticket,email,kind,id),ticketId:ticket,email,ownerPublicId:publicId(email),kind,correlationId:id,counted:true,enforcementMode:'enforced',admittedAt:addMillis(clock,-ageMillis),updatedAt:clock,expiresAt:addMillis(clock,2592000000n)});
});
export const fixture_limit_admission=db.reducer({email:t.string(),kind:t.string(),id:t.string(),allowed:t.bool(),retryMillis:t.i64()},(ctx,{email,kind,id,allowed,retryMillis})=>{requireService(ctx);assert(admitLimitEvent(ctx,ticket,email,kind,id,addMillis(now(ctx),retryMillis)).allowed===allowed,'fixture limit admission');});
export const fixture_snapshot_limits=db.reducer({compare:t.bool()},(ctx,{compare})=>{
  requireService(ctx);const rows=Array.from(ctx.db.ticketremote_member_limit_event.iter()).map(row=>[row.id,row.ticketId,row.email,row.ownerPublicId,row.kind,row.correlationId,row.counted,row.enforcementMode,row.admittedAt,row.updatedAt,row.expiresAt]).sort((a,b)=>String(a[0])<String(b[0])?-1:String(a[0])>String(b[0])?1:0),rowsJson=JSON.stringify(rows),table=ctx.db.fixture_ledger_snapshot;
  if(compare)assert(table.id.find('limits')!.rowsJson===rowsJson,'fixture unchanged admission ledger');else{table.id.delete('limits');table.insert({id:'limits',rowsJson});}
});
export const fixture_finish_open=db.reducer({id:t.string(),dispatched:t.bool()},(ctx,{id,dispatched})=>{
  requireService(ctx);const table=ctx.db.ticketremote_ticket_action_v3,row=table.id.find(actionId(ticket,backend,id))!,command=actionCommandId(ticket,backend,id);assert(!!ctx.db.ticketremote_stream_command.id.find(command)===dispatched,'fixture command dispatch');
  if(dispatched){table.id.update({...row,status:'succeeded'});ctx.db.ticketremote_stream_command.id.delete(command);promoteQueue(ctx,ticket,backend,now(ctx));}else assert(row.reason==='opening_window_limit','fixture opening window limit');
});
export const fixture_retire_command=db.reducer({id:t.string()},(ctx,{id})=>{requireService(ctx);const row=actionId(ticket,backend,id);ctx.db.ticketremote_command_receipt.id.delete(row);ctx.db.ticketremote_ticket_action_v3.id.delete(row);assert(!ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,backend,id)),'fixture retired stream command');});
