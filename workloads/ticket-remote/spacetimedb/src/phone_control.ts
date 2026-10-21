import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremotePhoneControlState} from './types';
import {requireService} from './auth';
import {mutationLaneConflict} from './admission';
import {cleanTicket,cleanBackend,phoneId,parseMillis,saturatingI64,addMillis,now} from './primitives';

const TTL_MS=3000n,U64_MAX=(1n<<64n)-1n;
const controlIdentifier=(value:string)=>/^[A-Za-z0-9_:-]{1,160}$/.test(value);
const validBounds=(left:number,top:number,right:number,bottom:number)=>right<=10000&&bottom<=10000&&left<right&&top<bottom;
function beginSession(current:TicketremotePhoneControlState|undefined,ticket:string,backend:string,session:string,expectedPrevious:string,clock:string):TicketremotePhoneControlState{
  if(!controlIdentifier(session))throw new SenderError('invalid_phone_control_session');
  if(current){
    if(current.sessionId===session)return {...current,clockAt:clock};
    if(current.sessionId!==expectedPrevious)throw new SenderError('phone_control_session_changed');
    if(current.sessionGeneration===U64_MAX)throw new SenderError('phone_control_session_exhausted');
    return {...current,sessionId:session,sessionGeneration:current.sessionGeneration+1n,contextRevision:'',observationSequence:0n,view:'unknown',ready:false,busy:false,reason:'phone_session_started',leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,observedAt:'',expiresAt:clock,updatedAt:clock,clockAt:clock};
  }
  if(expectedPrevious)throw new SenderError('phone_control_session_changed');
  return {id:phoneId(ticket,backend),ticketId:ticket,backendId:backend,sessionId:session,sessionGeneration:1n,contextRevision:'',observationSequence:0n,view:'unknown',ready:false,busy:false,reason:'phone_session_started',leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,observedAt:'',expiresAt:clock,updatedAt:clock,clockAt:clock};
}
export const ticketremote_begin_phone_control_session=db.reducer({ticketId:t.string(),backendId:t.string(),sessionId:t.string(),expectedPreviousSessionId:t.string()},(ctx,{ticketId,backendId,sessionId,expectedPreviousSessionId})=>{
  requireService(ctx);const ticket=cleanTicket(ticketId),backend=cleanBackend(backendId),table=ctx.db.ticketremote_phone_control_state,previous=table.id.find(phoneId(ticket,backend)),row=beginSession(previous??undefined,ticket,backend,sessionId,expectedPreviousSessionId,now(ctx));
  if(previous)table.id.update(row);else table.insert(row);
});
function validateObservation(current:TicketremotePhoneControlState,candidate:TicketremotePhoneControlState,clock:string){
  if(candidate.sessionId!==current.sessionId)throw new SenderError('phone_control_session_changed');
  if(candidate.observationSequence<=current.observationSequence)throw new SenderError('phone_control_observation_superseded');
  if(!controlIdentifier(candidate.contextRevision)||!candidate.contextRevision.startsWith(`${candidate.sessionId}:`))throw new SenderError('invalid_phone_control_context');
  if(!['unactivated_detail','activated_detail','ticket_list','login_required','blocked','unknown'].includes(candidate.view))throw new SenderError('invalid_phone_control_view');
  if(!/^[a-z0-9_]{0,120}$/.test(candidate.reason))throw new SenderError('invalid_phone_control_reason');
  if(candidate.ready){
    const observed=parseMillis(candidate.observedAt),previous=parseMillis(current.observedAt),millis=parseMillis(clock);
    if(observed<=0n||observed<=previous||observed>millis||saturatingI64(millis-observed)>=TTL_MS)throw new SenderError('phone_control_observation_expired');
    if(candidate.busy||!['unactivated_detail','activated_detail'].includes(candidate.view))throw new SenderError('phone_control_not_ready');
    if(candidate.view==='unactivated_detail'&&!validBounds(candidate.leftBasisPoints,candidate.topBasisPoints,candidate.rightBasisPoints,candidate.bottomBasisPoints))throw new SenderError('invalid_phone_control_geometry');
  }
}
export const ticketremote_publish_phone_control_state=db.reducer({ticketId:t.string(),backendId:t.string(),sessionId:t.string(),contextRevision:t.string(),observationSequence:t.u64(),view:t.string(),ready:t.bool(),busy:t.bool(),reason:t.string(),leftBasisPoints:t.u32(),topBasisPoints:t.u32(),rightBasisPoints:t.u32(),bottomBasisPoints:t.u32(),observedAt:t.string()},(ctx,args)=>{
  requireService(ctx);const ticket=cleanTicket(args.ticketId),backend=cleanBackend(args.backendId),table=ctx.db.ticketremote_phone_control_state,previous=table.id.find(phoneId(ticket,backend));
  if(!previous)throw new SenderError('phone_control_session_required');
  const clock=now(ctx),{ticketId,backendId,...observation}=args,candidate={...previous,...observation};
  const fields:readonly (keyof TicketremotePhoneControlState)[]=['sessionId','contextRevision','observationSequence','view','ready','busy','reason','leftBasisPoints','topBasisPoints','rightBasisPoints','bottomBasisPoints','observedAt'];
  // An exact duplicate acknowledges its old lease; it cannot renew readiness.
  if(fields.every(field=>candidate[field]===previous[field]))return;
  validateObservation(previous,candidate,clock);candidate.busy=candidate.busy||!!mutationLaneConflict(ctx,ticket,backend,clock);candidate.ready=candidate.ready&&!candidate.busy;
  candidate.expiresAt=candidate.ready?addMillis(candidate.observedAt,TTL_MS):clock;candidate.updatedAt=clock;table.id.update(candidate);
});
export function phoneControlReady(row:TicketremotePhoneControlState,expectedContext:string,clock:string){
  return row.ready&&!row.busy&&['unactivated_detail','activated_detail'].includes(row.view)&&row.contextRevision===expectedContext&&parseMillis(row.observedAt)>0n&&parseMillis(row.observedAt)<=parseMillis(clock)&&parseMillis(row.expiresAt)>parseMillis(clock);
}
export const phoneControlRecoveryPending=(row:TicketremotePhoneControlState|undefined|null)=>row?.reason==='ticket_action_navigation_dispatch_uncertain';
export function phoneControlRegistrationReady(row:TicketremotePhoneControlState,expectedContext:string,clock:string){return phoneControlReady(row,expectedContext,clock)&&row.view==='unactivated_detail'&&validBounds(row.leftBasisPoints,row.topBasisPoints,row.rightBasisPoints,row.bottomBasisPoints);}
