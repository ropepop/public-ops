import {ScheduleAt} from 'spacetimedb/server';
import {cleanTicket,iso,parseMillis,safeToken,saturatingI64,trim} from './primitives';
import type {Context} from './schema';
export function deletePolicyTimers(ctx:Context,ticket:string,kind:string,subject:string){
  for(const row of Array.from(ctx.db.ticketremote_policy_boundary_timer.ticketSubject.filter([cleanTicket(ticket),safeToken(kind,'member'),trim(subject)])))ctx.db.ticketremote_policy_boundary_timer.scheduled_id.delete(row.scheduled_id);
}
export function replacePolicyTimer(ctx:Context,ticket:string,kind:string,subject:string,millis:bigint,clock:string){
  deletePolicyTimers(ctx,ticket,kind,subject);
  if(millis<=parseMillis(clock))return;
  const micros=saturatingI64(millis*1000n);
  ctx.db.ticketremote_policy_boundary_timer.insert({scheduled_id:0n,scheduled_at:ScheduleAt.time(micros),ticketId:cleanTicket(ticket),subjectKind:safeToken(kind,'member'),subjectId:trim(subject),boundaryAt:iso(micros),createdAt:clock});
}
