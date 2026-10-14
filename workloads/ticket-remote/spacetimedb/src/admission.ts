import {SenderError} from 'spacetimedb/server';
import type {Context} from './schema';
import {clientEmail} from './auth';
import {requireNewPhoneAdmission} from './maintenance';
import {cleanTicket,cleanBackend,trim,parseMillis} from './primitives';

export function canonicalBackend(ctx:Context,ticket:string,requested:string){
  const rows=Array.from(ctx.db.ticketremote_phone_backend.ticketId.filter(cleanTicket(ticket)));
  if(rows.length!==1||rows[0].backendId!==cleanBackend(requested))throw new SenderError('backend_not_registered');
  return rows[0].backendId;
}
export function mutationLaneConflict(ctx:Context,ticket:string,backend:string,clock:string,ignoredControlRequest=''){
  ticket=cleanTicket(ticket);backend=cleanBackend(backend);ignoredControlRequest=trim(ignoredControlRequest);
  if(controlRequestInProgress(ctx,ticket,clock,ignoredControlRequest))return 'control_code_in_progress';
  if(['pending','running'].some(status=>Array.from(ctx.db.ticketremote_ticket_action_v3.ticketBackendStatus.filter([ticket,backend,status])).length>0))return 'ticket_action_in_progress';
  if(['pending','running'].some(status=>Array.from(ctx.db.ticketremote_vivi_reauth_attempt.ticketBackendStatus.filter([ticket,backend,status])).length>0))return 'vivi_reauth_in_progress';
}
export function controlRequestInProgress(ctx:Context,ticket:string,clock:string,ignored=''){
  return Array.from(ctx.db.ticketremote_control_code_request.ticketId.filter(cleanTicket(ticket))).some(row=>row.id!==trim(ignored)&&parseMillis(row.expiresAt)>parseMillis(clock)&&!['closed','expired','failed'].includes(row.status)
    &&(['queued','running','generated'].includes(row.status)||row.status==='succeeded'&&(row.cleanupPending||row.captureRequired&&!row.captureAcknowledged)));
}
export function requireLegacyPhoneAdmission(ctx:Context,ticket:string){
  clientEmail(ctx,ticket);requireNewPhoneAdmission(ctx,ticket);throw new SenderError('ticket_client_reload_required');
}
