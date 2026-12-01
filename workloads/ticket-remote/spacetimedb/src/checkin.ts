import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {viewerActor,isMember,isGuestActor} from './auth';
import {cleanTicket,memberId,validIdentifier,now} from './primitives';
import {replacePolicyTimer} from './policy_timers';
import type {TicketremoteTrainCheckinAccount} from './types';

const ACTIVE_MS=2400000n,HISTORY_MS=7200000n;
function account(ctx:Context,id:string):TicketremoteTrainCheckinAccount{
  return ctx.db.ticketremote_train_checkin_account.id.find(id)??{id,revision:'',noticePageId:'',noticeUntilMs:0n};
}
function storeAccount(ctx:Context,row:TicketremoteTrainCheckinAccount){
  const table=ctx.db.ticketremote_train_checkin_account;
  if(table.id.find(row.id))table.id.update(row);else table.insert(row);
}
export const ticketremote_member_checkin_action_v2=db.reducer({ticketId:t.string(),requestId:t.string(),expectedRevision:t.string(),operation:t.string(),direction:t.string(),carriage:t.u8()},(ctx,args)=>{
  const {ticketId,requestId,expectedRevision,operation,direction,carriage}=args;
  const ticket=cleanTicket(ticketId),email=viewerActor(ctx,ticket),id=memberId(ticket,email),state=account(ctx,id);
  if(!validIdentifier(requestId))throw new SenderError('checkin_invalid_request');
  if(!['check_in','update','renew','check_out'].includes(operation))throw new SenderError('checkin_invalid_operation');
  if(operation==='check_in'||operation==='update'){
    if(!['','towards_riga','away_from_riga'].includes(direction)||carriage>4||(!direction&&carriage!==0))throw new SenderError('checkin_invalid_selection');
  }else if(direction!==''||carriage!==0)throw new SenderError('checkin_invalid_selection');
  if(state.revision===requestId)return;
  if(state.revision!==expectedRevision)throw new SenderError('checkin_changed');
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n,table=ctx.db.ticketremote_train_checkin,previous=table.id.find(id);
  const active=previous?.status==='active'&&previous.activeUntilMs>clock;
  if(operation==='check_in'&&active)throw new SenderError('checkin_already_active');
  if((operation==='update'||operation==='renew')&&!active)throw new SenderError('checkin_inactive');
  state.revision=requestId;storeAccount(ctx,state);
  if(operation==='check_out'){
    if(previous){
      if(previous.historyUntilMs<=clock)table.id.delete(id);
      else{previous.requestId=requestId;previous.status='checked_out';table.id.update(previous);}
      replacePolicyTimer(ctx,ticket,'checkin',email,previous.historyUntilMs,now(ctx));
    }
    return;
  }
  const row=operation==='check_in'?{id,ticketId:ticket,email,requestId,direction,carriage,checkedInAtMs:clock,activeUntilMs:clock+ACTIVE_MS,historyUntilMs:clock+HISTORY_MS,status:'active'}:previous!;
  row.requestId=requestId;
  if(operation==='update'){row.direction=direction;row.carriage=carriage;}
  if(operation==='renew'){row.checkedInAtMs=clock;row.activeUntilMs=clock+ACTIVE_MS;row.historyUntilMs=clock+HISTORY_MS;}
  if(previous)table.id.update(row);else table.insert(row);
  replacePolicyTimer(ctx,ticket,'checkin',email,row.activeUntilMs,now(ctx));
});
export const ticketremote_member_check_in=db.reducer({ticketId:t.string(),requestId:t.string(),expectedRevision:t.string(),direction:t.string(),carriage:t.u8()},(ctx,{ticketId})=>{
  viewerActor(ctx,cleanTicket(ticketId));throw new SenderError('checkin_refresh_required');
});
export const ticketremote_member_check_out=db.reducer({ticketId:t.string(),expectedRevision:t.string()},(ctx,{ticketId})=>{
  viewerActor(ctx,cleanTicket(ticketId));throw new SenderError('checkin_refresh_required');
});
export const ticketremote_member_claim_checkin_notice=db.reducer({ticketId:t.string(),pageId:t.string()},(ctx,{ticketId,pageId})=>{
  if(!validIdentifier(pageId))throw new SenderError('checkin_invalid_request');
  const ticket=cleanTicket(ticketId),email=viewerActor(ctx,ticket),clock=ctx.timestamp.microsSinceUnixEpoch/1000n,state=account(ctx,memberId(ticket,email));
  if(state.noticeUntilMs>clock)return;
  if(!Array.from(ctx.db.ticketremote_train_checkin.ticketId.filter(ticket)).some(row=>row.email!==email&&row.status==='active'&&row.activeUntilMs>clock&&(isMember(ctx,ticket,row.email)||isGuestActor(ctx,ticket,row.email))))return;
  state.noticePageId=pageId;state.noticeUntilMs=clock+HISTORY_MS;storeAccount(ctx,state);
});
export function expireCheckin(ctx:Context,ticket:string,email:string){
  const table=ctx.db.ticketremote_train_checkin,row=table.id.find(memberId(ticket,email));if(!row)return;
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n;
  if(clock>=row.historyUntilMs){table.id.delete(row.id);return;}
  if(clock>=row.activeUntilMs&&row.status==='active')row.status='expired';
  const next=row.status==='active'?row.activeUntilMs:row.historyUntilMs;
  table.id.update(row);replacePolicyTimer(ctx,ticket,'checkin',email,next,now(ctx));
}
