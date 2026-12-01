import {SenderError,ScheduleAt,t} from 'spacetimedb/server';
import {db,tables,type Context} from './schema';
import {TicketremoteLatestTicketReselectTimer,type TicketremoteLatestTicketReselectSchedule} from './types';
import {requireService,clientEmail,requireAdmin} from './auth';
import {ensureTicket} from './ticket';
import {requireNewPhoneAdmission,maintenancePaused} from './maintenance';
import {coldTicketBlocked} from './cold_state';
import {mutationLaneConflict} from './admission';
import {phoneControlRecoveryPending} from './phone_readiness';
import {actionTarget,actionTerminal,actionCommandId,pendingAction,liveSwitchAnchor} from './action_records';
import {insertStreamCommand} from './stream';
import {hasLegacyRefresh,legacyRefreshHistory} from './activation_history';
import {cleanTicket,cleanBackend,trim,validScheduleIdentifier,validPublicIdentifier,publicId,actionId,phoneId,boundedText,nonEmpty,safeToken,parseMicros,iso,saturatingI64,jsonObject,addMillis,now,nowOr} from './primitives';

export const scheduledTarget=(purpose:string)=>['','latest_ticket_reselect','ticket_action_v3_redetect_latest'].includes(purpose)?'redetect_latest':'';
const purposeClass=(purpose:string)=>['latest_ticket_reselect','ticket_action_v3_redetect_latest'].includes(purpose)?'latest_ticket_reselect':purpose;
const reusableStatus=(status:string)=>!['canceled','replaced','expired','failed'].includes(status);
function insertScheduleTimer(ctx:Context,row:TicketremoteLatestTicketReselectSchedule,micros:bigint,clock:string){
  ctx.db.ticketremote_latest_ticket_reselect_timer.insert({scheduled_id:0n,scheduled_at:ScheduleAt.time(micros),ticketId:row.ticketId,backendId:row.backendId,scheduleId:row.id,createdAt:clock});
}
export function scheduleLatest(ctx:Context,ticketId:string,backendId:string,id:string,micros:bigint,localTime:string,timeZone:string,requestedBy:string,purposeArg:string,revision:string,target:string,clock:string){
  const ticket=ensureTicket(ctx,ticketId,'',clock),backend=cleanBackend(backendId);id=trim(id);requestedBy=trim(requestedBy);
  if(!validScheduleIdentifier(id))throw new SenderError('invalid_schedule_id');if(!validPublicIdentifier(requestedBy))throw new SenderError('invalid_requested_by');
  const requestedPurpose=safeToken(purposeArg,'latest_ticket_reselect');revision=boundedText(revision,160);target=trim(target)?actionTarget(target):'';let purpose:string;
  if(requestedPurpose==='latest_ticket_reselect'&&target==='')purpose='latest_ticket_reselect';
  else if(requestedPurpose==='latest_ticket_reselect'&&target==='redetect_latest')purpose='ticket_action_v3_redetect_latest';
  else throw new SenderError('invalid_scheduled_ticket_action_target');
  localTime=boundedText(trim(localTime),80);timeZone=boundedText(trim(timeZone),80);
  if(['latest_ticket_reselect','ticket_action_v3_redetect_latest'].includes(purpose)&&(!localTime||!timeZone))throw new SenderError('phone_local_time_required');
  const scheduledAt=iso(micros),table=ctx.db.ticketremote_latest_ticket_reselect_schedule,existing=table.id.find(id);
  if(existing){
    if(existing.ticketId===ticket.id&&existing.backendId===backend&&existing.scheduledAt===scheduledAt&&existing.phoneLocalTime===localTime&&existing.phoneTimeZone===timeZone&&existing.requestedBy===requestedBy&&(existing.purpose??'')===purpose&&(existing.activationRevision??'')===revision){if(reusableStatus(existing.status))return;throw new SenderError('schedule_id_not_reusable');}
    throw new SenderError('schedule_id_conflict');
  }
  if(micros<=ctx.timestamp.microsSinceUnixEpoch)throw new SenderError('scheduled_time_must_be_future');
  if(saturatingI64(micros-ctx.timestamp.microsSinceUnixEpoch)>7776000000000n)throw new SenderError('scheduled_time_too_far');
  if(['queued','running'].some(status=>Array.from(table.ticketBackendStatus.filter([ticket.id,backend,status])).some(row=>purposeClass(row.purpose??'')===purposeClass(purpose))))throw new SenderError('latest_ticket_reselect_already_in_progress');
  for(const row of Array.from(table.ticketBackendStatus.filter([ticket.id,backend,'pending'])).filter(row=>purposeClass(row.purpose??'')===purposeClass(purpose)))settleSchedule(ctx,row,'replaced','replaced_by_new_schedule','replaced','admin',clock,clock);
  const row=table.insert({id,ticketId:ticket.id,backendId:backend,scheduledAt,phoneLocalTime:localTime,phoneTimeZone:timeZone,purpose,activationRevision:revision,status:'pending',commandId:'',resultReason:'',resultPhase:'',proofSource:'',requestedBy,createdAt:clock,updatedAt:clock,triggeredAt:'',completedAt:'',expiresAt:addMillis(scheduledAt,21600000n),activationAttemptId:undefined,originalDueAt:scheduledAt,nextRetryAt:undefined,retryAttempt:0});
  insertScheduleTimer(ctx,row,micros,clock);
}
function retryAt(micros:bigint,attempt:number){const delay=5000000n*(1n<<BigInt(Math.min(attempt,4)));return saturatingI64(micros+(delay<60000000n?delay:60000000n));}
function deferScheduled(ctx:Context,row:TicketremoteLatestTicketReselectSchedule,reason:string,clock:string){
  const micros=retryAt(parseMicros(clock),row.retryAttempt),saved={...row,status:'pending',commandId:'',resultReason:boundedText(reason,240),resultPhase:'retry_wait',proofSource:'spacetimedb_scheduler',updatedAt:clock,triggeredAt:'',completedAt:'',nextRetryAt:iso(micros),retryAttempt:Math.min(0xffffffff,row.retryAttempt+1)};
  deleteScheduleTimers(ctx,row.id);ctx.db.ticketremote_latest_ticket_reselect_schedule.id.update(saved);insertScheduleTimer(ctx,saved,micros,clock);
}
export function reconcileRedetectTimers(ctx:Context,clock:string){
  const micros=parseMicros(clock),table=ctx.db.ticketremote_latest_ticket_reselect_schedule,rows=Array.from(table.iter()).filter(row=>scheduledTarget(row.purpose??'')==='redetect_latest'&&row.status==='pending'&&parseMicros(row.expiresAt)>micros);
  for(const row of rows){
    if(Array.from(ctx.db.ticketremote_latest_ticket_reselect_timer.scheduleId.filter(row.id)).length)continue;
    const desired=row.nextRetryAt!==undefined&&trim(row.nextRetryAt)&&parseMicros(row.nextRetryAt)>0n?parseMicros(row.nextRetryAt):parseMicros(row.scheduledAt),timerAt=desired>micros?desired:retryAt(micros,row.retryAttempt);
    if(row.retryAttempt>0||row.nextRetryAt!==undefined||parseMicros(row.scheduledAt)<=micros)table.id.update({...row,resultReason:nonEmpty(row.resultReason,'scheduled_retry_restored'),resultPhase:'retry_wait',proofSource:'spacetimedb_reconcile',updatedAt:clock,nextRetryAt:iso(timerAt)});
    insertScheduleTimer(ctx,row,timerAt,clock);
  }
}
function retireUnissuedRefresh(ctx:Context,row:TicketremoteLatestTicketReselectSchedule,clock:string){
  if(row.status!=='pending'||row.commandId||row.triggeredAt||row.completedAt)return;
  const untouched=!row.resultPhase&&!row.resultReason&&!row.proofSource;
  const deferred=row.resultPhase==='retry_wait'&&row.resultReason==='ticket_maintenance'&&row.proofSource==='spacetimedb_scheduler';
  if(!untouched&&!deferred)return;
  const {ticketId,backendId,id}=row;
  if(ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticketId,backendId,id))||
     ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticketId,backendId,id))||
     ctx.db.ticketremote_ticket_action_v3_queued_intent.id.find(phoneId(ticketId,backendId))?.actionId===id)return;
  const history=legacyRefreshHistory(ctx,row);
  settleSchedule(ctx,row,'canceled','ride_expiry_preserves_current_ticket','canceled','spacetimedb_scheduler',clock,clock);
  if(history&&!hasLegacyRefresh(ctx,history,history.activationRevision,history.refreshDueAt)){
    ctx.db.ticketremote_activation_history.id.update({...history,refreshOutcome:'canceled',refreshRetryAt:'',refreshCompletedAt:clock,updatedAt:clock});
  }
}
export function reconcileRefreshTimers(ctx:Context,ticket:string,clock:string){
  for(const row of Array.from(ctx.db.ticketremote_latest_ticket_reselect_schedule.ticketId.filter(ticket))){
    if(row.purpose==='activation_expiry_reset'&&row.status==='pending')retireUnissuedRefresh(ctx,row,clock);
  }
}
export function triggerSchedule(ctx:Context,timer:TicketremoteLatestTicketReselectTimer){
  const table=ctx.db.ticketremote_latest_ticket_reselect_schedule,row=table.id.find(timer.scheduleId);if(!row)return;
  if(row.status!=='pending'||row.ticketId!==timer.ticketId||row.backendId!==timer.backendId||row.id!==timer.scheduleId||!Array.from(table.ticketBackendStatus.filter([timer.ticketId,timer.backendId,'pending'])).some(other=>other.id===timer.scheduleId))return;
  const clock=now(ctx),purpose=row.purpose??'',target=scheduledTarget(purpose);
  if(purpose==='activation_expiry_reset'){retireUnissuedRefresh(ctx,row,clock);return;}
  if(target==='redetect_latest'&&parseMicros(row.expiresAt)<=ctx.timestamp.microsSinceUnixEpoch){
    settleSchedule(ctx,row,'expired','schedule_expired','expired','spacetimedb_scheduler',clock,clock);return;
  }
  if(maintenancePaused(ctx,row.ticketId)||coldTicketBlocked(ctx,row.ticketId)){deferScheduled(ctx,row,'ticket_maintenance',clock);return;}
  if(!target)throw new SenderError('invalid_scheduled_ticket_action_target');
  if(target==='redetect_latest'){
    const observation=ctx.db.ticketremote_phone_control_state.id.find(phoneId(row.ticketId,row.backendId));
    const conflict=phoneControlRecoveryPending(observation)?'ticket_action_recovery_pending':mutationLaneConflict(ctx,row.ticketId,row.backendId,clock);
    if(conflict){deferScheduled(ctx,row,conflict,clock);return;}
  }
  const commandId=actionCommandId(row.ticketId,row.backendId,row.id),reason='scheduled_latest_ticket_reselect',revision=`schedule:${row.id}`,existing=ctx.db.ticketremote_ticket_action_v3.id.find(actionId(row.ticketId,row.backendId,row.id));
  if(existing&&actionTerminal(existing.status))throw new SenderError('ticket_action_already_terminal');pendingAction(ctx,row.ticketId,row.backendId,row.id,target,reason,clock);const anchor=liveSwitchAnchor(ctx,row.ticketId,row.backendId,clock);
  const payload=jsonObject({version:3,actionId:row.id,target,source:'ticket_remote_schedule',reason,attemptId:'',expectedInteractionRevision:'',scheduleId:row.id,flow:'',activationRevision:'',activationAttemptId:'',switchExpiresAt:anchor?.expiresAt??'',policyRevision:anchor?.policyRevision??''});
  const command=insertStreamCommand(ctx,row.ticketId,row.backendId,commandId,'ticket_action_v3',revision,reason,payload,600000n,clock);
  table.id.update({...row,status:'queued',commandId:command.id,resultReason:'scheduled_triggered',resultPhase:'queued',proofSource:'spacetimedb_scheduler',updatedAt:clock,triggeredAt:clock,nextRetryAt:undefined,expiresAt:addMillis(clock,21600000n)});
}
export const ticketremote_scheduled_latest_ticket_reselect=db.reducer({onSchedule:tables.ticketremote_latest_ticket_reselect_timer},{arg:TicketremoteLatestTicketReselectTimer},(ctx,{arg})=>{if(ctx.connectionId!==null)throw new SenderError('internal role required');triggerSchedule(ctx,arg);});
export const ticketremote_schedule_latest_ticket_reselect_v3=db.reducer({ticketId:t.string(),backendId:t.string(),scheduleId:t.string(),scheduledAtMicros:t.i64(),phoneLocalTime:t.string(),phoneTimeZone:t.string(),requestedBy:t.string(),target:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);requireNewPhoneAdmission(ctx,args.ticketId);const target=actionTarget(args.target);if(target!=='redetect_latest')throw new SenderError('invalid_scheduled_ticket_action_target');scheduleLatest(ctx,args.ticketId,args.backendId,args.scheduleId,args.scheduledAtMicros,args.phoneLocalTime,args.phoneTimeZone,args.requestedBy,'latest_ticket_reselect','',target,nowOr(ctx,args.nowArg));
});
export const ticketremote_admin_schedule_ticket_action_v3=db.reducer({version:t.u32(),ticketId:t.string(),backendId:t.string(),scheduleId:t.string(),scheduledAtMicros:t.i64(),phoneLocalTime:t.string(),phoneTimeZone:t.string(),target:t.string()},(ctx,args)=>{
  if(args.version!==3)throw new SenderError('unsupported_ticket_action_version');const clock=now(ctx),ticket=ensureTicket(ctx,args.ticketId,'',clock),email=clientEmail(ctx,ticket.id);requireAdmin(ctx,ticket.id,email);requireNewPhoneAdmission(ctx,ticket.id);const target=actionTarget(args.target);if(target!=='redetect_latest')throw new SenderError('invalid_scheduled_ticket_action_target');scheduleLatest(ctx,ticket.id,args.backendId,args.scheduleId,args.scheduledAtMicros,args.phoneLocalTime,args.phoneTimeZone,publicId(email),'latest_ticket_reselect','',target,clock);
});
export const ticketremote_cancel_latest_ticket_reselect=db.reducer({ticketId:t.string(),backendId:t.string(),scheduleId:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);const ticket=cleanTicket(args.ticketId),backend=cleanBackend(args.backendId),id=trim(args.scheduleId);if(!validScheduleIdentifier(id))throw new SenderError('invalid_schedule_id');const row=ctx.db.ticketremote_latest_ticket_reselect_schedule.id.find(id);if(!row)return;
  if(row.ticketId!==ticket||row.backendId!==backend)throw new SenderError('schedule_mismatch');if(scheduledTarget(row.purpose??'')!=='redetect_latest')throw new SenderError('schedule_not_manual_redetection');if(row.status==='canceled')return;if(row.status!=='pending')throw new SenderError('schedule_not_pending');const clock=nowOr(ctx,args.nowArg);settleSchedule(ctx,row,'canceled','canceled_by_admin','canceled','admin',clock,clock);
});

export function deleteScheduleTimers(ctx:Context,id:string){
  for(const timer of Array.from(ctx.db.ticketremote_latest_ticket_reselect_timer.scheduleId.filter(id)))ctx.db.ticketremote_latest_ticket_reselect_timer.scheduled_id.delete(timer.scheduled_id);
}
export function settleSchedule(ctx:Context,row:TicketremoteLatestTicketReselectSchedule,status:string,reason:string,phase:string,proof:string,completedAt:string,clock:string){
  deleteScheduleTimers(ctx,row.id);ctx.db.ticketremote_latest_ticket_reselect_schedule.id.update({...row,status,resultReason:reason,resultPhase:phase,proofSource:proof,updatedAt:clock,completedAt,nextRetryAt:undefined,expiresAt:addMillis(clock,21600000n)});
}
export function updateScheduleResult(ctx:Context,command:string,status:string,reason:string,phase:string,proof:string,clock:string,terminal:boolean){
  const table=ctx.db.ticketremote_latest_ticket_reselect_schedule,rows=Array.from(table.commandId.filter(command)).filter(row=>['queued','running'].includes(row.status));
  for(const row of rows){
    if(row.purpose==='activation_expiry_reset'&&row.commandId!==actionCommandId(row.ticketId,row.backendId,row.id))continue;
    if(row.purpose==='activation_expiry_reset'&&terminal&&['failed','expired'].includes(status)){
      const history=legacyRefreshHistory(ctx,row);
      if(history)ctx.db.ticketremote_activation_history.id.update({...history,refreshOutcome:'failed',refreshCompletedAt:clock,refreshRetryAt:'',updatedAt:clock});
      settleSchedule(ctx,row,'failed',boundedText(nonEmpty(reason,'activation_refresh_failed'),240),'failed',safeToken(proof,'phone_worker'),clock,clock);continue;
    }
    if(terminal){settleSchedule(ctx,row,status,boundedText(reason,240),safeToken(phase,status),safeToken(proof,''),clock,clock);continue;}
    table.id.update({...row,status,resultReason:boundedText(reason,240),resultPhase:safeToken(phase,status),proofSource:safeToken(proof,''),updatedAt:clock,completedAt:'',expiresAt:addMillis(clock,21600000n)});
  }
}
