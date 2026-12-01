import {SenderError} from 'spacetimedb/server';
import {db,tables} from './schema';
import {TicketremotePolicyBoundaryTimer} from './types';
import {isMember,isGuestActor} from './auth';
import {refreshLimits} from './limits';
import {runActivationRefresh} from './activation_refresh';
import {expireCheckin} from './checkin';
import {phoneId,limitStateId,canonicalTime,parseMicros,now} from './primitives';

export const ticketremote_scheduled_policy_boundary=db.reducer({onSchedule:tables.ticketremote_policy_boundary_timer},{arg:TicketremotePolicyBoundaryTimer},(ctx,{arg})=>{
  if(ctx.connectionId!==null)throw new SenderError('internal role required');ctx.db.ticketremote_policy_boundary_timer.scheduled_id.delete(arg.scheduled_id);const clock=now(ctx);
  if(arg.subjectKind==='member'){
    if(isMember(ctx,arg.ticketId,arg.subjectId)||isGuestActor(ctx,arg.ticketId,arg.subjectId))refreshLimits(ctx,arg.ticketId,arg.subjectId,clock);
    else{ctx.db.ticketremote_member_limit_state.id.delete(limitStateId(arg.ticketId,arg.subjectId));ctx.db.ticketremote_member_opening_limit_state.id.delete(limitStateId(arg.ticketId,arg.subjectId));}
  }else if(arg.subjectKind==='activation_refresh'){
    runActivationRefresh(ctx,arg.ticketId,arg.subjectId,clock);
  }else if(arg.subjectKind==='switch'){
    const id=phoneId(arg.ticketId,arg.subjectId),anchor=ctx.db.ticketremote_ticket_switch_anchor.id.find(id);if(anchor&&anchor.expiresAt===canonicalTime(arg.boundaryAt)&&parseMicros(anchor.expiresAt)<=parseMicros(clock))ctx.db.ticketremote_ticket_switch_anchor.id.delete(id);
  }else if(arg.subjectKind==='checkin')expireCheckin(ctx,arg.ticketId,arg.subjectId);else throw new SenderError('invalid_policy_boundary_subject');
});
