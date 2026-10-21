import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremoteControlCodeRequest,TicketremoteControlCodeOwner,TicketremoteControlCodeOffer} from './types';
import {requireService,resultActor} from './auth';
import {ensureTicket} from './ticket';
import {recordSuccess} from './statistics';
import {settleInvitationAction,conclusiveCodeFailure} from './invitations';
import {insertStreamCommand} from './stream';
import {updateCommandStatus} from './reconciliation';
import {promoteQueue} from './queue';
import {phoneControlReady,phoneControlRecoveryPending} from './phone_control';
import {admitLimitEvent} from './limits';
import {cleanTicket,cleanBackend,cleanEmail,phoneId,publicId,jsonObject,trim,boundedText,nonEmpty,allowlisted,safeToken,frameOrdinal,frameOrdinalNumber,parseMillis,saturatingI64,iso,addMillis,now,nowOr} from './primitives';

const REQUEST_TTL=300000n,RESULT_TTL=60000n,COMMAND_TTL=120000n,MAX_OFFERS=6,U64_MAX=(1n<<64n)-1n;
const terminalFailure=(status:string)=>['closed','expired','failed'].includes(status);
const cleanupReason=(reason:string)=>['ticket_detail','return_to_raw_complete','browser_capture_confirmed','control_code_cleanup_attention_needed','rs_monthly_ticket_cleanup_attention_needed'].includes(reason);
const resultProof=(proof:string)=>allowlisted(proof,['phone_root','phone_visual','phone_visual_root_confirmed','phone_visual_generated_inline','phone_visual_generated_with_close','phone_visual_raw_ticket_after_submit','phone_root_image','browser_frame'],'');
export function deleteControlRequest(ctx:Context,id:string){ctx.db.ticketremote_control_code_request.id.delete(id);ctx.db.ticketremote_control_code_owner.id.delete(id);}
export function admitControlRequest(ctx:Context,ticket:string,backend:string,session:string,digits:string,expectedContext:string,email:string,request:string|undefined,clock:string){
  backend=cleanBackend(backend);const observation=ctx.db.ticketremote_phone_control_state.id.find(phoneId(ticket,backend));
  if(phoneControlRecoveryPending(observation))throw new SenderError('ticket_action_navigation_dispatch_uncertain');
  if(!expectedContext.startsWith('pc-')||!observation||!phoneControlReady(observation,expectedContext,clock))throw new SenderError('phone_control_context_changed');
  request=request??`${cleanTicket(ticket)}:${trim(session)}:${clock.replace(/[^A-Za-z0-9]/g,'')||'time'}:control_code`;
  const admission=admitLimitEvent(ctx,ticket,email,'control_code',request,clock);if(!admission.allowed)throw new SenderError(admission.reason);
  ctx.db.ticketremote_control_code_owner.insert({id:request,ticketId:cleanTicket(ticket),sessionId:session,email,digits,requestedAt:clock,expiresAt:addMillis(clock,REQUEST_TTL),resultOffers:undefined});
  insertPublicRequest(ctx,ticket,request,publicId(email),clock);
  insertStreamCommand(ctx,ticket,backend,`${request}:generate_control_code`,'generate_control_code',clock,'control_code_request',jsonObject({requestId:request,digits,fastRevision:boundedText(expectedContext,160)}),105000n,clock);
}
function statusUpdateAllowed(current:string,incoming:string){
  const rank=(status:string)=>status==='queued'?1:status==='running'?2:status==='generated'?3:['succeeded','failed'].includes(status)?4:['closed','expired'].includes(status)?5:0;
  if(terminalFailure(current)&&incoming!==current)return terminalFailure(incoming)&&rank(incoming)>=rank(current);
  return rank(incoming)>=rank(current)&&rank(incoming)>0;
}
export function resultMarker(request:TicketremoteControlCodeRequest){return {
  epoch:frameOrdinal(request.resultFrameEpoch!=='0'?request.resultFrameEpoch:request.streamEpoch),
  sequence:frameOrdinal(request.resultMinFrameSequence!=='0'?request.resultMinFrameSequence:request.minFrameSequence!=='0'?request.minFrameSequence:request.frameSequence)};}
export function currentOffer(request:TicketremoteControlCodeRequest):TicketremoteControlCodeOffer|undefined{
  const {epoch,sequence}=resultMarker(request),revision=`${epoch}:${sequence}`;
  if(request.status!=='succeeded'||epoch==='0'||sequence==='0'||request.resultMarkerRevision!==revision||parseMillis(request.resultExpiresAt)<=0n)return;
  return {epoch,sequence,revision,expiresAt:request.resultExpiresAt,proof:request.resultProof??'',proofAt:request.resultProofAt??''};
}
export function ownerDeadline(ctx:Context,owner:TicketremoteControlCodeOwner){
  let deadline=parseMillis(owner.expiresAt);
  if(owner.email.startsWith('guest:')){
    const invitation=ctx.db.ticketremote_invitation.id.find(owner.email.slice(6));
    if(!invitation||invitation.ticketId!==owner.ticketId||invitation.revokedAt||invitation.redeemedAt||invitation.activeSessionId!==owner.sessionId)throw new SenderError('result_session_mismatch');
    if(invitation.resultDeliveryUntilMs<deadline)deadline=invitation.resultDeliveryUntilMs;
  }
  return deadline;
}
function exactAck(ownerSession:string,candidateSession:string,offer:TicketremoteControlCodeOffer,epoch:string,sequence:string,revision:string){
  if(ownerSession!==candidateSession)throw new SenderError('result_session_mismatch');
  const positive=(value:string)=>/^[+]?[0-9]+$/.test(value)&&BigInt(value)>0n&&BigInt(value)<=U64_MAX;
  if(!positive(offer.epoch)||!positive(offer.sequence)||!offer.revision||epoch!==offer.epoch||sequence!==offer.sequence||revision!==offer.revision)throw new SenderError('result_marker_mismatch');
}
function ownedRequest(ctx:Context,ticket:string,email:string,id:string,ownerRequired:boolean){
  const owner=ctx.db.ticketremote_control_code_owner.id.find(id);
  if(!owner){if(ownerRequired)throw new SenderError('not_found');return;}
  if(owner.ticketId!==ticket||cleanEmail(owner.email)!==email)throw new SenderError('not_found');
  return ctx.db.ticketremote_control_code_request.id.find(id);
}
type CodeChanges=Partial<Pick<TicketremoteControlCodeRequest,'status'|'reason'|'message'|'resultExpiresAt'|'resultProof'|'resultProofAt'|'captureRequired'|'captureAcknowledged'|'cleanupPending'|'streamEpoch'|'frameSequence'|'minFrameSequence'|'resultFrameEpoch'|'resultMinFrameSequence'|'captureFrameEpoch'|'captureFrameSequence'|'expiresAt'>>;
export function updatePublicRequest(ctx:Context,id:string,changes:CodeChanges,clock:string){
  const table=ctx.db.ticketremote_control_code_request,row=table.id.find(id);if(!row)return;const previous={...row};
  Object.assign(row,Object.fromEntries(Object.entries(changes).filter(([,value])=>value!==undefined)));
  if(row.resultFrameEpoch!=='0'&&row.resultMinFrameSequence!=='0')row.resultMarkerRevision=`${row.resultFrameEpoch}:${row.resultMinFrameSequence}`;
  row.updatedAt=clock;
  const fields:readonly (keyof TicketremoteControlCodeRequest)[]=['status','reason','message','resultProof','resultProofAt','captureRequired','captureAcknowledged','cleanupPending','streamEpoch','frameSequence','minFrameSequence','resultFrameEpoch','resultMinFrameSequence','captureFrameEpoch','captureFrameSequence'];
  const healthy=saturatingI64(parseMillis(previous.expiresAt)-parseMillis(clock))>COMMAND_TTL/2n&&(previous.status!=='succeeded'||saturatingI64(parseMillis(previous.resultExpiresAt)-parseMillis(clock))>RESULT_TTL/2n);
  if(fields.every(field=>previous[field]===row[field])&&healthy)return;
  table.id.update(row);
}
export function insertPublicRequest(ctx:Context,ticket:string,id:string,ownerPublicId:string,clock:string){
  return ctx.db.ticketremote_control_code_request.insert({id,ticketId:cleanTicket(ticket),ownerPublicId,status:'queued',reason:'requested',message:'',requestedAt:clock,updatedAt:clock,resultExpiresAt:'',resultProof:undefined,resultProofAt:undefined,resultMarkerRevision:undefined,captureRequired:false,captureAcknowledged:false,cleanupPending:false,expiresAt:addMillis(clock,REQUEST_TTL),streamEpoch:'0',frameSequence:'0',minFrameSequence:'0',resultFrameEpoch:'0',resultMinFrameSequence:'0',captureFrameEpoch:'0',captureFrameSequence:'0'});
}
export const ticketremote_update_control_code_request=db.reducer({ticketId:t.string(),requestId:t.string(),status:t.string(),reason:t.string(),message:t.string(),streamEpoch:t.string(),frameSequence:t.string(),minFrameSequence:t.string(),resultFrameEpoch:t.string(),resultMinFrameSequence:t.string(),resultProof:t.string(),resultProofAt:t.string(),cleanupPending:t.bool(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock),existing=ctx.db.ticketremote_control_code_request.id.find(args.requestId);
  if(!existing||existing.ticketId!==ticket.id)return;
  let status=safeToken(args.status,existing.status);if(!statusUpdateAllowed(existing.status,status))return;
  const epoch=frameOrdinal(args.resultFrameEpoch),sequence=frameOrdinal(args.resultMinFrameSequence),previous=resultMarker(existing),hasMarker=epoch!=='0'&&sequence!=='0';
  if(hasMarker&&(epoch!==previous.epoch||sequence!==previous.sequence)&&(existing.captureAcknowledged||existing.status==='succeeded'&&parseMillis(args.resultProofAt)<=parseMillis(existing.resultProofAt??'')))return;
  const reason=boundedText(nonEmpty(args.reason,existing.reason),200),preserveSuccess=existing.status==='succeeded'&&existing.captureAcknowledged&&['succeeded','closed'].includes(status)&&cleanupReason(reason);
  if(preserveSuccess)status=existing.status;
  const preserveFailure=terminalFailure(existing.status)&&status===existing.status&&cleanupReason(reason),succeeded=status==='succeeded';
  let offered:TicketremoteControlCodeOffer|undefined;
  if(succeeded&&hasMarker&&!existing.captureAcknowledged){
    const owner=ctx.db.ticketremote_control_code_owner.id.find(args.requestId);if(!owner)return;
    let deadline:bigint;try{deadline=ownerDeadline(ctx,owner);}catch(error){if(!(error instanceof SenderError))throw error;return;}
    const offers=owner.resultOffers??[],old=currentOffer(existing);if(!offers.length&&old)offers.push(old);
    const revision=`${epoch}:${sequence}`;offered=offers.find(offer=>offer.revision===revision);
    if(!offered){
      if(offers.length>=MAX_OFFERS)return;
      const expiry=[deadline,parseMillis(existing.expiresAt),saturatingI64(parseMillis(clock)+RESULT_TTL)].reduce((a,b)=>a<b?a:b);
      offered={epoch,sequence,revision,expiresAt:iso(saturatingI64(expiry*1000n)),proof:resultProof(args.resultProof),proofAt:boundedText(trim(args.resultProofAt),80)};offers.push(offered);
    }
    ctx.db.ticketremote_control_code_owner.id.update({...owner,resultOffers:offers});
  }
  settleInvitationAction(ctx,ticket.id,trim(args.requestId),succeeded,conclusiveCodeFailure(status,reason));
  if(succeeded){const command=ctx.db.ticketremote_stream_command.id.find(`${trim(args.requestId)}:generate_control_code`);if(command)recordSuccess(ctx,ticket.id,command.backendId,trim(args.requestId));}
  updatePublicRequest(ctx,args.requestId,{status,reason:preserveSuccess||preserveFailure?existing.reason:reason,message:preserveFailure?existing.message:boundedText(args.message,240),streamEpoch:frameOrdinal(nonEmpty(args.streamEpoch,existing.streamEpoch)),frameSequence:frameOrdinal(nonEmpty(args.frameSequence,existing.frameSequence)),minFrameSequence:frameOrdinal(nonEmpty(args.minFrameSequence,existing.minFrameSequence)),resultFrameEpoch:offered?.epoch,resultMinFrameSequence:offered?.sequence,resultProof:offered?.proof,resultProofAt:offered?.proofAt,captureRequired:succeeded&&!existing.captureAcknowledged,cleanupPending:args.cleanupPending,resultExpiresAt:existing.captureAcknowledged?existing.resultExpiresAt:succeeded?offered?.expiresAt??existing.resultExpiresAt:'',expiresAt:addMillis(clock,terminalFailure(status)?COMMAND_TTL:REQUEST_TTL)},clock);
  if(succeeded||terminalFailure(status))updateCommandStatus(ctx,`${trim(args.requestId)}:generate_control_code`,'acknowledged','terminal_request_published',clock);
});
function publishBrowserCapture(ctx:Context,ticket:string,backend:string,id:string,accepted:boolean,reason:string,epoch:string,sequence:string,clock:string){
  // Two known i64 positions stay exact beyond JavaScript's integer range.
  const payload=`{"accepted":${accepted},"candidateFrameEpoch":${frameOrdinalNumber(epoch)},"candidateFrameSequence":${frameOrdinalNumber(sequence)},"reason":${JSON.stringify(reason)},"requestId":${JSON.stringify(id)}}`;
  insertStreamCommand(ctx,ticket,backend,`${id}:control_code_browser_capture${accepted?'':'_closed'}`,'control_code_browser_capture',clock,boundedText(reason,120),payload,COMMAND_TTL,clock);
}
export const ticketremote_member_confirm_control_code_browser_capture=db.reducer({ticketId:t.string(),backendId:t.string(),sessionId:t.string(),requestId:t.string(),candidateFrameEpoch:t.string(),candidateFrameSequence:t.string(),markerRevision:t.string(),acceptedReason:t.string()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=resultActor(ctx,ticket.id),id=trim(args.requestId),current=ownedRequest(ctx,ticket.id,email,id,true);
  if(!current||current.status!=='succeeded')throw new SenderError('request_not_ready');
  const epoch=frameOrdinal(args.candidateFrameEpoch),sequence=frameOrdinal(args.candidateFrameSequence),owner=ctx.db.ticketremote_control_code_owner.id.find(id);
  if(!owner)throw new SenderError('not_found');const deadline=ownerDeadline(ctx,owner);
  if(parseMillis(clock)>=deadline||parseMillis(clock)>=parseMillis(current.expiresAt))throw new SenderError('result_expired');
  const currentResult=currentOffer(current),offer=current.captureAcknowledged?(currentResult?.epoch===current.captureFrameEpoch&&currentResult.sequence===current.captureFrameSequence?currentResult:undefined):
    (owner.resultOffers??[]).find(offer=>offer.revision===args.markerRevision)??(currentResult?.revision===args.markerRevision?currentResult:undefined);
  if(!offer)throw new SenderError('result_marker_mismatch');exactAck(owner.sessionId,args.sessionId,offer,epoch,sequence,args.markerRevision);
  // A replay cannot extend display lifetime or deliver a second cleanup.
  if(current.captureAcknowledged)return;
  if(!current.captureRequired||parseMillis(offer.expiresAt)<=parseMillis(clock))throw new SenderError('result_expired');
  const acceptedReason=nonEmpty(args.acceptedReason,'browser_capture_confirmed');
  const expiry=[parseMillis(current.expiresAt),deadline,saturatingI64(parseMillis(clock)+RESULT_TTL)].reduce((a,b)=>a<b?a:b);
  updatePublicRequest(ctx,id,{captureRequired:false,captureAcknowledged:true,captureFrameEpoch:epoch,captureFrameSequence:sequence,resultFrameEpoch:offer.epoch,resultMinFrameSequence:offer.sequence,resultProof:offer.proof,resultProofAt:offer.proofAt,resultExpiresAt:offer.expiresAt,reason:boundedText(acceptedReason,160),expiresAt:iso(saturatingI64(expiry*1000n))},clock);
  publishBrowserCapture(ctx,ticket.id,cleanBackend(args.backendId),id,true,acceptedReason,epoch,sequence,clock);
});
export const ticketremote_member_close_control_code=db.reducer({ticketId:t.string(),backendId:t.string(),_sessionId:t.string(),requestId:t.string(),reason:t.string()},(ctx,{ticketId,backendId,requestId,reason})=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,ticketId,'',clock),email=resultActor(ctx,ticket.id),id=trim(requestId),current=ownedRequest(ctx,ticket.id,email,id,false);
  if(!current||terminalFailure(current.status)||current.status==='succeeded'&&current.captureAcknowledged)return;
  const closeReason=nonEmpty(reason,'browser_closed'),captureReason=nonEmpty(reason,'browser_capture_closed');
  updatePublicRequest(ctx,id,{status:'closed',reason:boundedText(closeReason,160),message:'',captureRequired:false,cleanupPending:!current.captureAcknowledged,resultExpiresAt:'',expiresAt:addMillis(clock,COMMAND_TTL)},clock);
  publishBrowserCapture(ctx,ticket.id,cleanBackend(backendId),id,false,captureReason,'0','0',clock);
});
export const ticketremote_complete_control_code_cleanup_ready=db.reducer({ticketId:t.string(),backendId:t.string(),requestId:t.string(),revision:t.string(),streamEpoch:t.string(),frameSequence:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock),backend=cleanBackend(args.backendId),id=trim(args.requestId),request=ctx.db.ticketremote_control_code_request.id.find(id);
  if(!request)return;if(request.ticketId!==ticket.id)throw new SenderError('control_code_request_ticket_mismatch');
  if(!request.captureAcknowledged||!['succeeded','closed'].includes(request.status))throw new SenderError('control_code_cleanup_not_authorized');
  if(args.revision.startsWith('pc-')){
    const current=ctx.db.ticketremote_phone_control_state.id.find(phoneId(ticket.id,backend));if(!current)throw new SenderError('phone_control_session_required');
    if(!args.revision.startsWith(`${current.sessionId}:`))throw new SenderError('phone_control_session_changed');
    // Cleanup is a result; only the independent observation publisher grants readiness.
    updatePublicRequest(ctx,id,{captureRequired:false,cleanupPending:false,reason:'phone_visual_cleanup_complete',expiresAt:addMillis(clock,RESULT_TTL)},clock);promoteQueue(ctx,ticket.id,backend,clock);return;
  }
  throw new SenderError('ticket_worker_reload_required');
});
