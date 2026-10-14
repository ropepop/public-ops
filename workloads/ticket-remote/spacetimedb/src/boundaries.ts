import {ScheduleAt,SenderError} from 'spacetimedb/server';
import {db,tables,type Context} from './schema';
import {TicketremotePolicyBoundaryTimer} from './types';
import {isMember} from './auth';
import {refreshLimits} from './limits';
import {expireCheckin} from './checkin';
import {cleanTicket,phoneId,limitStateId,canonicalTime,parseMicros,iso,saturatingI64,safeToken,trim,parseMillis,now} from './primitives';

export function deletePolicyTimers(ctx:Context,ticket:string,kind:string,subject:string){
  for(const row of Array.from(ctx.db.ticketremote_policy_boundary_timer.ticketSubject.filter([cleanTicket(ticket),safeToken(kind,'member'),trim(subject)])))ctx.db.ticketremote_policy_boundary_timer.scheduled_id.delete(row.scheduled_id);
}
export function replacePolicyTimer(ctx:Context,ticket:string,kind:string,subject:string,millis:bigint,clock:string){
  deletePolicyTimers(ctx,ticket,kind,subject);
  if(millis<=parseMillis(clock))return;
  const micros=saturatingI64(millis*1000n);
  ctx.db.ticketremote_policy_boundary_timer.insert({scheduled_id:0n,scheduled_at:ScheduleAt.time(micros),ticketId:cleanTicket(ticket),subjectKind:safeToken(kind,'member'),subjectId:trim(subject),boundaryAt:iso(micros),createdAt:clock});
}
export const ticketremote_scheduled_policy_boundary=db.reducer({onSchedule:tables.ticketremote_policy_boundary_timer},{arg:TicketremotePolicyBoundaryTimer},(ctx,{arg})=>{
  if(ctx.connectionId!==null)throw new SenderError('internal role required');ctx.db.ticketremote_policy_boundary_timer.scheduled_id.delete(arg.scheduled_id);const clock=now(ctx);
  if(arg.subjectKind==='member'){
    if(isMember(ctx,arg.ticketId,arg.subjectId))refreshLimits(ctx,arg.ticketId,arg.subjectId,clock);
    else{ctx.db.ticketremote_member_limit_state.id.delete(limitStateId(arg.ticketId,arg.subjectId));ctx.db.ticketremote_member_opening_limit_state.id.delete(limitStateId(arg.ticketId,arg.subjectId));}
  }else if(arg.subjectKind==='switch'){
    const id=phoneId(arg.ticketId,arg.subjectId),anchor=ctx.db.ticketremote_ticket_switch_anchor.id.find(id);if(anchor&&anchor.expiresAt===canonicalTime(arg.boundaryAt)&&parseMicros(anchor.expiresAt)<=parseMicros(clock))ctx.db.ticketremote_ticket_switch_anchor.id.delete(id);
  }else if(arg.subjectKind==='checkin')expireCheckin(ctx,arg.ticketId,arg.subjectId);else throw new SenderError('invalid_policy_boundary_subject');
});
