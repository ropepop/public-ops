import {SenderError} from 'spacetimedb/server';
import {phoneControlReady,phoneControlRecoveryPending} from './phone_readiness';
import {admitLimitEvent} from './limits';
import {insertStreamCommand} from './stream';
import {cleanTicket,cleanBackend,phoneId,publicId,jsonObject,trim,boundedText,parseMillis,saturatingI64,addMillis} from './primitives';
import type {Context} from './schema';
import type {TicketremoteControlCodeRequest} from './types';

export const REQUEST_TTL=300000n,RESULT_TTL=60000n,COMMAND_TTL=120000n;
export function deleteControlRequest(ctx:Context,id:string){ctx.db.ticketremote_control_code_request.id.delete(id);ctx.db.ticketremote_control_code_owner.id.delete(id);}
export function admitControlRequest(ctx:Context,ticket:string,backend:string,session:string,digits:string,expectedContext:string,email:string,request:string|undefined,clock:string){
  backend=cleanBackend(backend);const observation=ctx.db.ticketremote_phone_control_state.id.find(phoneId(ticket,backend));
  if(phoneControlRecoveryPending(observation))throw new SenderError('ticket_action_recovery_pending');
  if(!phoneControlReady(observation,Number(parseMillis(clock)),expectedContext))throw new SenderError('phone_control_context_changed');
  request=request??`${cleanTicket(ticket)}:${trim(session)}:${clock.replace(/[^A-Za-z0-9]/g,'')||'time'}:control_code`;
  const admission=admitLimitEvent(ctx,ticket,email,'control_code',request,clock);if(!admission.allowed)throw new SenderError(admission.reason);
  ctx.db.ticketremote_control_code_owner.insert({id:request,ticketId:cleanTicket(ticket),sessionId:session,email,digits,requestedAt:clock,expiresAt:addMillis(clock,REQUEST_TTL),resultOffers:undefined});
  insertPublicRequest(ctx,ticket,request,publicId(email),clock);
  insertStreamCommand(ctx,ticket,backend,`${request}:generate_control_code`,'generate_control_code',clock,'control_code_request',jsonObject({requestId:request,digits,fastRevision:boundedText(expectedContext,160)}),105000n,clock);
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
