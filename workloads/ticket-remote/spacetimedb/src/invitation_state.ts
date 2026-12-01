import {SenderError} from 'spacetimedb/server';
import {guestActor} from './auth';
import {cleanTicket,actionId,now} from './primitives';
import type {Context} from './schema';

export function reserveInvitationAction(ctx:Context,ticket:string,backend:string,command:string,actor:string,operation:string){
  if(!actor.startsWith('guest:'))return;guestActor(ctx,ticket,true);
  if(!['control_code','register_current','open_latest_and_register','open_latest_unactivated','show_recent_activated','return_to_latest_unactivated','redetect_latest'].includes(operation))throw new SenderError('invitation_operation_forbidden');
  const kind=operation==='control_code'?'control_code':['register_current','open_latest_and_register'].includes(operation)?'activation':'view',id=actionId(ticket,backend,command);if(ctx.db.ticketremote_invitation_action.id.find(id))return;
  const row=ctx.db.ticketremote_invitation.id.find(actor.slice(6));if(!row||row.ticketId!==cleanTicket(ticket))throw new SenderError('invitation_invalid');if(kind==='activation')row.activationsReserved++;else if(kind==='control_code')row.controlCodesReserved++;
  const until=ctx.timestamp.microsSinceUnixEpoch/1000n+(kind==='control_code'?105000n:600000n)+60000n;if(until>row.resultDeliveryUntilMs)row.resultDeliveryUntilMs=until;ctx.db.ticketremote_invitation.id.update(row);
  ctx.db.ticketremote_invitation_action.insert({id,ticketId:cleanTicket(ticket),invitationId:actor.slice(6),commandId:command,kind,status:'reserved',createdAt:now(ctx),completedAt:''});
}

export function settleInvitationAction(ctx:Context,ticket:string,command:string,succeeded:boolean,provenFailure:boolean){
  if(!succeeded&&!provenFailure)return;
  for(const reservation of Array.from(ctx.db.ticketremote_invitation_action.ticketCommand.filter([ticket,command]))){
    if(reservation.status!=='reserved')continue;
    const row=ctx.db.ticketremote_invitation.id.find(reservation.invitationId);
    if(row){
      if(reservation.kind==='activation'){row.activationsReserved=Math.max(0,row.activationsReserved-1);if(succeeded)row.activationsUsed++;}
      else if(reservation.kind==='control_code'){row.controlCodesReserved=Math.max(0,row.controlCodesReserved-1);if(succeeded)row.controlCodesUsed++;}
      if(!Array.from(ctx.db.ticketremote_invitation_action.invitationId.filter(row.id)).some(other=>other.id!==reservation.id&&other.status==='reserved'))row.resultDeliveryUntilMs=ctx.timestamp.microsSinceUnixEpoch/1000n+60000n;
      ctx.db.ticketremote_invitation.id.update(row);
    }
    reservation.status=succeeded?'succeeded':'refunded';reservation.completedAt=now(ctx);ctx.db.ticketremote_invitation_action.id.update(reservation);
  }
}
export const conclusiveActivationFailure=(_status:string,phase:string,_reason:string)=>['not_dispatched','no_transition','retry_not_dispatched'].includes(phase);
export const conclusiveCodeFailure=(status:string,reason:string)=>status==='failed'&&['missing_request_id','invalid_code','phone_control_context_changed','ticket_action_navigation_dispatch_uncertain','ticket_action_recovery_pending','control_code_cleanup_pending','control_code_keyboard_cleanup_pending','control_code_panel_dark_unavailable','control_code_keyboard_clamp_unavailable'].includes(reason);
