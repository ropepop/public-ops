import {cleanTicket,phoneId,parseMillis} from './primitives';
import type {Context} from './schema';
export const coldBlocks=(phase:string|undefined)=>phase!==undefined&&['quiescing','stopping','confirmed','failed'].includes(phase);
export function coldTicketBlocked(ctx:Context,ticket:string){return Array.from(ctx.db.ticketremote_stream_desired_state.ticketBackend.filter(cleanTicket(ticket))).some(row=>coldBlocks(row.coldRestartPhase));}
export function predatesColdBoundary(ctx:Context,ticket:string,backend:string,clock:string){
  const start=ctx.db.ticketremote_stream_desired_state.id.find(phoneId(ticket,backend))?.coldRestartStartedAt;
  return start!==undefined&&parseMillis(clock)<=parseMillis(start);
}
