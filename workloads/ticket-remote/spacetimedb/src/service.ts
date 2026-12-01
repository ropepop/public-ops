import {SenderError,t} from 'spacetimedb/server';
import {db,tables} from './schema';
import {TicketremoteCleanupSchedule} from './types';
import {requireService,clientEmail,hasService,isMember,connectGuest,registerServiceIdentity,upsertMemberIdentity,OPERATOR_IDENTITY} from './auth';
import {ensureTicket} from './ticket';
import {refreshLimits} from './limits';
import {refreshHdr,refreshHdrBoost} from './hdr';
import {updateCommandStatus} from './reconciliation';
import {upsertDesiredState} from './stream';
import {ensureCleanupSchedule,ensureActivationCleanupSchedule,cleanupExpired} from './cleanup';
import {reconcileRedetectTimers,reconcileRefreshTimers} from './schedules';
import {clearPhoneBackends,upsertPhoneReport,upsertRelayReport} from './phone_reports';
import {reconcileIdleTicket} from './idle_refresh';
import {ensureTracking} from './statistics';
import {checkMonitoringDue} from './monitoring';
import {cleanTicket,cleanEmail,cleanBackend,memberId,phoneId,trim,nonEmpty,parseMillis,now,nowOr} from './primitives';

export const init=db.init(ctx=>{const clock=now(ctx);ensureCleanupSchedule(ctx,'example-service-10',clock);ensureActivationCleanupSchedule(ctx,clock);});
export const identity_connected=db.clientConnected(ctx=>{
  if(hasService(ctx)||ctx.sender.toHexString()===OPERATOR_IDENTITY)return;if(connectGuest(ctx))return;
  const email=clientEmail(ctx,'example-service-10'),clock=now(ctx);upsertMemberIdentity(ctx,'example-service-10',email,clock);refreshLimits(ctx,'example-service-10',email,clock);refreshHdr(ctx,'example-service-10',email,clock);refreshHdrBoost(ctx,'example-service-10',email,clock);
});
export const identity_disconnected=db.clientDisconnected(()=>{});
export const ticketremote_register_service_identity=db.reducer({ticketId:t.string(),now:t.string()},(ctx,args)=>{requireService(ctx);registerServiceIdentity(ctx,cleanTicket(args.ticketId),nowOr(ctx,args.now));});
export const ticketremote_ack_stream_command=db.reducer({commandId:t.string(),status:t.string(),reason:t.string(),nowArg:t.string()},(ctx,args)=>{requireService(ctx);updateCommandStatus(ctx,args.commandId,args.status,args.reason,nowOr(ctx,args.nowArg));});
export const ticketremote_set_stream_desired_state=db.reducer({ticketId:t.string(),backendId:t.string(),desiredActive:t.bool(),viewerCount:t.u32(),reason:t.string(),revision:t.string(),updatedBy:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock);upsertDesiredState(ctx,ticket.id,args.backendId,args.desiredActive,args.viewerCount,args.reason,args.revision,args.updatedBy,clock);
});
export const ticketremote_member_append_safe_operational_log=db.reducer({id:t.string(),ticketId:t.string(),level:t.string(),event:t.string(),correlationId:t.string(),detailJson:t.string()},(ctx,args)=>{
  const ticket=ensureTicket(ctx,args.ticketId,'',now(ctx));clientEmail(ctx,ticket.id);throw new SenderError('legacy_operational_log_writer_inactive');
});
export const ticketremote_append_safe_operational_log=db.reducer({id:t.string(),ticketId:t.string(),source:t.string(),level:t.string(),event:t.string(),correlationId:t.string(),detailJson:t.string(),nowArg:t.string()},ctx=>{
  requireService(ctx);throw new SenderError('legacy_operational_log_writer_inactive');
});
export const ticketremote_purge_sensitive_operational_logs=db.reducer({ticketId:t.string()},(ctx,args)=>{
  requireService(ctx);const table=ctx.db.ticketremote_safe_operational_log,rows=Array.from(table.ticketId.filter(cleanTicket(args.ticketId))).filter(row=>['pixel_ticket_control_code_result','pixel_ticket_control_code_request_result_detected'].includes(row.event));for(const row of rows)table.id.delete(row.id);
});
export const ticketremote_service_bootstrap=db.reducer({ticketId:t.string(),displayName:t.string(),adminEmail:t.string(),phoneBackendId:t.string(),phoneBaseUrl:t.string(),phoneAttachName:t.string(),authIssuer:t.string(),authAudience:t.string()},(ctx,args)=>{
  requireService(ctx);const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,args.displayName,clock);ensureTracking(ctx,ticket.id);registerServiceIdentity(ctx,ticket.id,clock);const email=cleanEmail(args.adminEmail),members=ctx.db.ticketremote_ticket_member;
  if(email&&!members.id.find(memberId(ticket.id,email)))members.insert({id:memberId(ticket.id,email),ticketId:ticket.id,email,role:'owner',active:true,pauseMessage:undefined,createdAt:clock,updatedAt:clock});
  if(email&&isMember(ctx,ticket.id,email)){refreshLimits(ctx,ticket.id,email,clock);refreshHdr(ctx,ticket.id,email,clock);refreshHdrBoost(ctx,ticket.id,email,clock);}
  if(trim(args.phoneBackendId)){
    const backend=cleanBackend(args.phoneBackendId);clearPhoneBackends(ctx,ticket.id);ctx.db.ticketremote_phone_backend.insert({id:phoneId(ticket.id,backend),ticketId:ticket.id,backendId:backend,attachName:nonEmpty(args.phoneAttachName,backend),baseUrl:trim(args.phoneBaseUrl),desiredState:'idle',streamState:'idle',healthJson:'',lastError:'',lastSeenAt:clock});
    upsertDesiredState(ctx,ticket.id,backend,false,0,'bootstrap',clock,'service_bootstrap',clock);if(!ctx.db.ticketremote_phone_current_report.id.find(phoneId(ticket.id,backend)))upsertPhoneReport(ctx,ticket.id,backend,'idle',false,'','','{}',clock);upsertRelayReport(ctx,ticket.id,backend,0,'idle','','0','{}',clock);
  }
  const issuer=trim(args.authIssuer),audience=trim(args.authAudience);if(issuer&&audience){const table=ctx.db.ticketremote_auth_config,row={ticketId:ticket.id,issuer,audience,updatedAt:clock};if(table.ticketId.find(ticket.id))table.ticketId.update(row);else table.insert(row);}
  ensureCleanupSchedule(ctx,ticket.id,clock);ensureActivationCleanupSchedule(ctx,clock);reconcileRedetectTimers(ctx,clock);reconcileRefreshTimers(ctx,ticket.id,clock);cleanupExpired(ctx,ticket.id,clock,500);reconcileIdleTicket(ctx,ticket.id,clock);
});
export const ticketremote_scheduled_cleanup_expired=db.reducer({onSchedule:tables.ticketremote_cleanup_schedule},{arg:TicketremoteCleanupSchedule},(ctx,{arg})=>{
  if(ctx.connectionId!==null&&!hasService(ctx))throw new SenderError('internal role required');const clock=now(ctx);reconcileRedetectTimers(ctx,clock);cleanupExpired(ctx,arg.ticketId,clock,arg.batchSize===0?500:Math.min(arg.batchSize,500));reconcileIdleTicket(ctx,arg.ticketId,clock);checkMonitoringDue(ctx,arg.ticketId,parseMillis(clock));
});
