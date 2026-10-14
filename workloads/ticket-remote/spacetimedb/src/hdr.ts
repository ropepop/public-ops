import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {clientEmail,viewerActor,isMember,isGuestActor,requireOwner} from './auth';
import {ensureTicket} from './ticket';
import {cleanTicket,cleanEmail,accountScope,memberId,now} from './primitives';

const displayBoost=(value:number)=>[2,3,4,5,6].includes(value)?value:4;
export function refreshHdr(ctx:Context,ticket:string,email:string,clock:string){
  ticket=cleanTicket(ticket);email=cleanEmail(email);const table=ctx.db.ticketremote_member_hdr_state,id=`${ticket}:${accountScope(email)}:member-hdr`;
  if(!isMember(ctx,ticket,email)&&!isGuestActor(ctx,ticket,email)){table.id.delete(id);return;}
  const row={id,ticketId:ticket,accountScopeId:accountScope(email),enabled:ctx.db.ticketremote_member_hdr_preference.id.find(memberId(ticket,email))?.enabled??false,updatedAt:clock,serverAt:clock};
  if(table.id.find(id))table.id.update(row);else table.insert(row);
}
export function refreshHdrBoost(ctx:Context,ticket:string,email:string,clock:string){
  ticket=cleanTicket(ticket);email=cleanEmail(email);const table=ctx.db.ticketremote_member_hdr_boost_state,id=`${ticket}:${accountScope(email)}:member-hdr-boost`;
  if(!isMember(ctx,ticket,email)&&!isGuestActor(ctx,ticket,email)){table.id.delete(id);return;}
  const row={id,ticketId:ticket,accountScopeId:accountScope(email),selectedDisplayBoost:displayBoost(ctx.db.ticketremote_member_hdr_boost_preference.id.find(memberId(ticket,email))?.selectedDisplayBoost??4),updatedAt:clock,serverAt:clock};
  if(table.id.find(id))table.id.update(row);else table.insert(row);
}
export const ticketremote_member_set_hdr_preference=db.reducer({ticketId:t.string(),enabled:t.bool()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=viewerActor(ctx,ticket.id),id=memberId(ticket.id,email),table=ctx.db.ticketremote_member_hdr_preference,existing=table.id.find(id);
  if(existing)table.id.update({...existing,enabled:args.enabled,updatedAt:clock});else table.insert({id,ticketId:ticket.id,email,enabled:args.enabled,createdAt:clock,updatedAt:clock});refreshHdr(ctx,ticket.id,email,clock);
});
export const ticketremote_member_refresh_hdr_state=db.reducer({ticketId:t.string()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=viewerActor(ctx,ticket.id);refreshHdr(ctx,ticket.id,email,clock);
});
export const ticketremote_owner_set_hdr_display_boost=db.reducer({ticketId:t.string(),selectedDisplayBoost:t.u32()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=viewerActor(ctx,ticket.id),id=memberId(ticket.id,email),table=ctx.db.ticketremote_member_hdr_boost_preference,existing=table.id.find(id),selectedDisplayBoost=displayBoost(args.selectedDisplayBoost);
  if(existing)table.id.update({...existing,selectedDisplayBoost,updatedAt:clock});else table.insert({id,ticketId:ticket.id,email,selectedDisplayBoost,createdAt:clock,updatedAt:clock});refreshHdrBoost(ctx,ticket.id,email,clock);
});
export const ticketremote_member_refresh_hdr_boost_state=db.reducer({ticketId:t.string()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=viewerActor(ctx,ticket.id);refreshHdrBoost(ctx,ticket.id,email,clock);
});
export const ticketremote_owner_set_hdr_engine=db.reducer({ticketId:t.string(),engine:t.string()},(ctx,args)=>{
  const ticket=cleanTicket(args.ticketId),email=clientEmail(ctx,ticket);requireOwner(ctx,ticket,email);
});
export const ticketremote_member_refresh_hdr_engine_state=db.reducer({ticketId:t.string()},(ctx,args)=>{
  const ticket=cleanTicket(args.ticketId),email=clientEmail(ctx,ticket);if(!isMember(ctx,ticket,email))throw new SenderError('membership_required');
});
