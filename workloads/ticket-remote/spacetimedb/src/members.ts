import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {requireService,clientEmail} from './auth';
import {ensureTicket} from './ticket';
import {cancelUnstartedOwnerReauth} from './reauth';
import {refreshLimits} from './limits';
import {refreshHdr,refreshHdrBoost} from './hdr';
import {deletePolicyTimers} from './policy_timers';
import {cleanTicket,cleanEmail,memberId,limitStateId,accountScope,publicId,trim,now,nowOr} from './primitives';

function activeRole(ctx:Context,ticket:string,email:string){const row=ctx.db.ticketremote_ticket_member.id.find(memberId(ticket,email));return row?.active?row.role:undefined;}
function ownerCount(ctx:Context,ticket:string){return Array.from(ctx.db.ticketremote_ticket_member.ticketId.filter(cleanTicket(ticket))).filter(row=>row.active&&row.role==='owner').length;}
export function upsertMember(ctx:Context,ticket:string,email:string,role:string,clock:string){
  email=cleanEmail(email);if(!email)return;const table=ctx.db.ticketremote_ticket_member,id=memberId(ticket,email),existing=table.id.find(id),createdAt=existing?.createdAt??clock;
  if(existing)table.id.delete(id);table.insert({id,ticketId:cleanTicket(ticket),email,role,active:true,pauseMessage:undefined,createdAt,updatedAt:clock});
  refreshLimits(ctx,ticket,email,clock);refreshHdr(ctx,ticket,email,clock);refreshHdrBoost(ctx,ticket,email,clock);
}
export function deactivateMember(ctx:Context,ticket:string,email:string,clock:string){
  const table=ctx.db.ticketremote_ticket_member,id=memberId(ticket,email),existing=table.id.find(id);if(existing)table.id.update({...existing,active:false,updatedAt:clock});
  ctx.db.ticketremote_member_limit_state.id.delete(limitStateId(ticket,email));ctx.db.ticketremote_member_opening_limit_state.id.delete(limitStateId(ticket,email));ctx.db.ticketremote_member_limit_state.id.delete(`${cleanTicket(ticket)}:${publicId(email)}:member-limits`);
  ctx.db.ticketremote_member_hdr_state.id.delete(`${cleanTicket(ticket)}:${accountScope(email)}:member-hdr`);ctx.db.ticketremote_member_hdr_engine_state.id.delete(`${cleanTicket(ticket)}:${accountScope(email)}:member-hdr-engine`);ctx.db.ticketremote_member_hdr_boost_state.id.delete(`${cleanTicket(ticket)}:${accountScope(email)}:member-hdr-boost`);deletePolicyTimers(ctx,ticket,'member',cleanEmail(email));
}
export function authorizeMemberUpsert(ctx:Context,ticket:string,actor:string,email:string,role:string,clock:string){
  const actorRole=activeRole(ctx,ticket,actor),target=ctx.db.ticketremote_ticket_member.id.find(memberId(ticket,email)),targetRole=target?.role;role=trim(role).replace(/[A-Z]/g,c=>c.toLowerCase());
  if(!['owner','admin','member'].includes(role))throw new SenderError('invalid_role');
  if(actorRole!=='owner'&&!(actorRole==='admin'&&role==='member'&&(targetRole===undefined||targetRole==='member')))throw new SenderError('forbidden');
  if(target?.active&&targetRole==='owner'&&role!=='owner'&&ownerCount(ctx,ticket)<=1)throw new SenderError('owner_protected');
  recordManualSource(ctx,ticket,email,actor,clock);upsertMember(ctx,ticket,email,role,clock);if(targetRole==='owner'&&role!=='owner')cancelUnstartedOwnerReauth(ctx,ticket,email,clock);
}
export function authorizeMemberRemoval(ctx:Context,ticket:string,actor:string,email:string,clock:string){
  const actorRole=activeRole(ctx,ticket,actor),target=ctx.db.ticketremote_ticket_member.id.find(memberId(ticket,email)),targetRole=target?.role;
  if(actorRole!=='owner'&&!(actorRole==='admin'&&(targetRole===undefined||targetRole==='member')))throw new SenderError('forbidden');
  if(target?.active&&targetRole==='owner'&&ownerCount(ctx,ticket)<=1)throw new SenderError('owner_protected');
  deactivateMember(ctx,ticket,email,clock);if(targetRole==='owner')cancelUnstartedOwnerReauth(ctx,ticket,email,clock);
}
export function authorizeMemberDelete(ctx:Context,ticket:string,actor:string,email:string,clock:string){
  email=cleanEmail(email);const actorRole=activeRole(ctx,ticket,actor),table=ctx.db.ticketremote_ticket_member,id=memberId(ticket,email),existing=table.id.find(id);
  if(!existing)return;const role=existing.role;
  if(actorRole!=='owner'&&!(actorRole==='admin'&&role==='member'))throw new SenderError('forbidden');
  if(existing.active&&role==='owner'&&ownerCount(ctx,ticket)<=1)throw new SenderError('owner_protected');
  deactivateMember(ctx,ticket,email,clock);table.id.delete(id);ctx.db.ticketremote_member_source.id.delete(id);if(role==='owner')cancelUnstartedOwnerReauth(ctx,ticket,email,clock);
}
export const ticketremote_member_upsert_member=db.reducer({ticketId:t.string(),email:t.string(),role:t.string()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),actor=clientEmail(ctx,ticket.id);authorizeMemberUpsert(ctx,ticket.id,actor,args.email,args.role,clock);
});
export const ticketremote_member_remove_member=db.reducer({ticketId:t.string(),email:t.string()},(ctx,args)=>{
  const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),actor=clientEmail(ctx,ticket.id);authorizeMemberRemoval(ctx,ticket.id,actor,args.email,clock);
});
export const ticketremote_upsert_member=db.reducer({ticketId:t.string(),actorEmail:t.string(),email:t.string(),role:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock);authorizeMemberUpsert(ctx,ticket.id,args.actorEmail,args.email,args.role,clock);
});
export const ticketremote_remove_member=db.reducer({ticketId:t.string(),actorEmail:t.string(),email:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock);authorizeMemberRemoval(ctx,ticket.id,args.actorEmail,args.email,clock);
});
export const ticketremote_pause_member_with_message=db.reducer({ticketId:t.string(),actorEmail:t.string(),email:t.string(),message:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);if(Array.from(args.message).length>500)throw new SenderError('invalid_pause_message');
  const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock),table=ctx.db.ticketremote_ticket_member,id=memberId(ticket.id,args.email);
  if(table.id.find(id)?.active===false)throw new SenderError('resume_required');
  authorizeMemberRemoval(ctx,ticket.id,args.actorEmail,args.email,clock);
  const row=table.id.find(id);if(row)table.id.update({...row,pauseMessage:args.message||undefined});
});
export const ticketremote_delete_member=db.reducer({ticketId:t.string(),actorEmail:t.string(),email:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock);authorizeMemberDelete(ctx,ticket.id,args.actorEmail,args.email,clock);
});

function recordManualSource(ctx:Context,ticket:string,email:string,actor:string,clock:string){
  const id=memberId(ticket,email);if(ctx.db.ticketremote_ticket_member.id.find(id))return;
  ctx.db.ticketremote_member_source.insert({id,ticketId:cleanTicket(ticket),email:cleanEmail(email),source:'manual',invitationId:'',invitationLabel:'',invitedBy:cleanEmail(actor),registeredAt:clock});
}
