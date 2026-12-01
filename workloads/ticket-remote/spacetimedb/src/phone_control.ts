import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremotePhoneControlState} from './types';
import {requireService} from './auth';
import {phoneLaneUnavailable} from './admission';
import {cleanTicket,cleanBackend,phoneId,parseMillis,saturatingI64,addMillis,now} from './primitives';

import {PHONE_CONTROL_TTL_MS, validRegistrationBounds, phoneControlReady} from './phone_readiness';

const TTL_MS=BigInt(PHONE_CONTROL_TTL_MS),U64_MAX=(1n<<64n)-1n;
const controlIdentifier=(value:string)=>/^[A-Za-z0-9_:-]{1,160}$/.test(value);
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
  if(previous?.sessionId!==sessionId)ctx.db.ticketremote_phone_control_picture.id.delete(row.id);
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
    if(!phoneControlReady({...candidate,expiresAt:addMillis(candidate.observedAt,TTL_MS)},Number(millis)))throw new SenderError('phone_control_not_ready');
    if(candidate.view==='unactivated_detail'&&!validRegistrationBounds(candidate))throw new SenderError('invalid_phone_control_geometry');
  }
}
const observationArgs={ticketId:t.string(),backendId:t.string(),sessionId:t.string(),contextRevision:t.string(),observationSequence:t.u64(),view:t.string(),ready:t.bool(),busy:t.bool(),reason:t.string(),leftBasisPoints:t.u32(),topBasisPoints:t.u32(),rightBasisPoints:t.u32(),bottomBasisPoints:t.u32(),observedAt:t.string()};
function publishObservation(ctx:Context,args:Pick<TicketremotePhoneControlState,keyof typeof observationArgs>,pictureContext:string){
  requireService(ctx);
  if(pictureContext&&!/^[0-9a-f]{32}$/.test(pictureContext))throw new SenderError('invalid_phone_control_picture_context');
  const {ticketId,backendId,...observation}=args,ticket=cleanTicket(ticketId),backend=cleanBackend(backendId),id=phoneId(ticket,backend);
  const table=ctx.db.ticketremote_phone_control_state,previous=table.id.find(id);
  if(!previous)throw new SenderError('phone_control_session_required');
  const clock=now(ctx),candidate={...previous,...observation};
  // Older phones can send ready alongside an unresolved recovery reason.
  if(candidate.reason)candidate.ready=false;
  const fields=Object.keys(observation) as (keyof typeof observation)[];
  // A retry can't bind a different picture or renew the original lease.
  if(fields.every(field=>candidate[field]===previous[field] ||
    previous.busy && !previous.ready && (field==='ready'||field==='busy')))return;
  validateObservation(previous,candidate,clock);candidate.busy=candidate.busy||phoneLaneUnavailable(ctx,ticket,backend,clock);candidate.ready=candidate.ready&&!candidate.busy;
  candidate.expiresAt=candidate.ready?addMillis(candidate.observedAt,TTL_MS):clock;candidate.updatedAt=clock;table.id.update(candidate);
  const pictures=ctx.db.ticketremote_phone_control_picture;
  if(!pictureContext||!candidate.ready||candidate.view!=='unactivated_detail'){pictures.id.delete(id);return;}
  const {sessionId,contextRevision,observationSequence,expiresAt}=candidate;
  const picture={id,sessionId,contextRevision,observationSequence,pictureContext,expiresAt};
  if(pictures.id.find(id))pictures.id.update(picture);else pictures.insert(picture);
}
export const ticketremote_publish_phone_control_state=db.reducer(observationArgs,(ctx,args)=>publishObservation(ctx,args,''));
export const ticketremote_publish_phone_control_observation_v2=db.reducer({...observationArgs,pictureContext:t.string()},(ctx,{pictureContext,...args})=>publishObservation(ctx,args,pictureContext));
