import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremoteTrainCheckinAccount} from './types';
import {viewerActor,isMember,isGuestActor} from './auth';
import {cleanTicket,memberId,validIdentifier,now} from './primitives';
import {replacePolicyTimer} from './boundaries';

const ACTIVE_MS=2400000n,HISTORY_MS=7200000n;
function account(ctx:Context,id:string):TicketremoteTrainCheckinAccount{
  return ctx.db.ticketremote_train_checkin_account.id.find(id)??{id,revision:'',noticePageId:'',noticeUntilMs:0n};
}
function storeAccount(ctx:Context,row:TicketremoteTrainCheckinAccount){
  const table=ctx.db.ticketremote_train_checkin_account;
  if(table.id.find(row.id))table.id.update(row);else table.insert(row);
}
export const ticketremote_member_check_in=db.reducer({ticketId:t.string(),requestId:t.string(),expectedRevision:t.string(),direction:t.string(),carriage:t.u8()},(ctx,args)=>{
  const {ticketId,requestId,expectedRevision,direction,carriage}=args;
  if(!['towards_riga','away_from_riga'].includes(direction)||carriage<1||carriage>4)throw new SenderError('checkin_invalid_selection');
  if(!validIdentifier(requestId))throw new SenderError('checkin_invalid_request');
  const ticket=cleanTicket(ticketId),email=viewerActor(ctx,ticket),id=memberId(ticket,email),state=account(ctx,id);
  if(state.revision===requestId)return;
  if(state.revision!==expectedRevision)throw new SenderError('checkin_changed');
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n;
  state.revision=requestId;storeAccount(ctx,state);
  const table=ctx.db.ticketremote_train_checkin,row={id,ticketId:ticket,email,requestId,direction,carriage,checkedInAtMs:clock,activeUntilMs:clock+ACTIVE_MS,historyUntilMs:clock+HISTORY_MS,status:'active'};
  if(table.id.find(id))table.id.update(row);else table.insert(row);
  replacePolicyTimer(ctx,ticket,'checkin',email,clock+ACTIVE_MS,now(ctx));
});
export const ticketremote_member_check_out=db.reducer({ticketId:t.string(),expectedRevision:t.string()},(ctx,{ticketId,expectedRevision})=>{
  const ticket=cleanTicket(ticketId),email=viewerActor(ctx,ticket),id=memberId(ticket,email);
  if(account(ctx,id).revision!==expectedRevision)throw new SenderError('checkin_changed');
  const table=ctx.db.ticketremote_train_checkin,row=table.id.find(id);
  if(row?.status==='active'){
    row.status='checked_out';table.id.update(row);
    replacePolicyTimer(ctx,ticket,'checkin',email,row.historyUntilMs,now(ctx));
  }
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
