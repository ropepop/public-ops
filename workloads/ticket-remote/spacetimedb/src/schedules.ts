import {SenderError,ScheduleAt,t} from 'spacetimedb/server';
import {db,tables,type Context} from './schema';
import {TicketremoteLatestTicketReselectTimer,type TicketremoteLatestTicketReselectSchedule} from './types';
import {requireService,clientEmail,requireAdmin} from './auth';
import {ensureTicket} from './ticket';
import {requireNewPhoneAdmission,maintenancePaused} from './maintenance';
import {coldTicketBlocked} from './cold_restart';
import {mutationLaneConflict} from './admission';
import {actionTarget,actionTerminal,actionCommandId,pendingAction,liveSwitchAnchor} from './action_state';
import {insertStreamCommand,upsertCommandSignal} from './stream';
import {refreshHistory,historyAuthorizesRefresh,markRefreshTerminal} from './activation_history';
import {cleanTicket,cleanBackend,trim,validScheduleIdentifier,validPublicIdentifier,publicId,actionId,boundedText,nonEmpty,safeToken,parseMicros,iso,saturatingI64,jsonObject,addMillis,now,nowOr} from './primitives';

export const scheduledTarget=(purpose:string)=>purpose==='activation_expiry_reset'?'open_latest_unactivated':['','latest_ticket_reselect','ticket_action_v3_redetect_latest'].includes(purpose)?'redetect_latest':'';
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
  else if(requestedPurpose==='activation_expiry_reset'&&['','open_latest_unactivated'].includes(target))purpose='activation_expiry_reset';
  else throw new SenderError('invalid_scheduled_ticket_action_target');
  localTime=boundedText(trim(localTime),80);timeZone=boundedText(trim(timeZone),80);
  if(['latest_ticket_reselect','ticket_action_v3_redetect_latest'].includes(purpose)&&(!localTime||!timeZone))throw new SenderError('phone_local_time_required');
  if(purpose==='activation_expiry_reset'&&!revision)throw new SenderError('activation_revision_required');const scheduledAt=iso(micros),table=ctx.db.ticketremote_latest_ticket_reselect_schedule,existing=table.id.find(id);
  if(existing){
    if(purpose==='activation_expiry_reset'&&existing.ticketId===ticket.id&&existing.backendId===backend&&(existing.activationRevision??'')===revision&&reusableStatus(existing.status))return;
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
export function scheduleActivationRefresh(ctx:Context,ticket:string,backend:string,attempt:string,revision:string,due:string,clock:string){
  const micros=parseMicros(due);if(micros<=ctx.timestamp.microsSinceUnixEpoch)throw new SenderError('activation_refresh_deadline_invalid');
  const stamp=safeToken(revision,'activation').replace(/[^A-Za-z0-9]/g,'')||'time',id=`${cleanTicket(ticket)}:${cleanBackend(backend)}:activation_expiry:${stamp}`;
  scheduleLatest(ctx,ticket,backend,id,micros,'','','pixel_activation','activation_expiry_reset',revision,'open_latest_unactivated',clock);
  const table=ctx.db.ticketremote_latest_ticket_reselect_schedule,row=table.id.find(id);if(row)table.id.update({...row,activationAttemptId:trim(attempt),originalDueAt:due,nextRetryAt:undefined,retryAttempt:0,updatedAt:clock});
}
function retryAt(micros:bigint,attempt:number){const delay=5000000n*(1n<<BigInt(Math.min(attempt,4)));return saturatingI64(micros+(delay<60000000n?delay:60000000n));}
function deferScheduled(ctx:Context,row:TicketremoteLatestTicketReselectSchedule,reason:string,clock:string){
  const micros=retryAt(parseMicros(clock),row.retryAttempt),saved={...row,status:'pending',commandId:'',resultReason:boundedText(reason,240),resultPhase:'retry_wait',proofSource:'spacetimedb_scheduler',updatedAt:clock,triggeredAt:'',completedAt:'',nextRetryAt:iso(micros),retryAttempt:Math.min(0xffffffff,row.retryAttempt+1)};
  deleteScheduleTimers(ctx,row.id);ctx.db.ticketremote_latest_ticket_reselect_schedule.id.update(saved);insertScheduleTimer(ctx,saved,micros,clock);
}
function cancelQueuedRefreshCommand(ctx:Context,row:TicketremoteLatestTicketReselectSchedule,clock:string){
  if(!trim(row.commandId))return;const table=ctx.db.ticketremote_stream_command,command=table.id.find(row.commandId);if(!command||!['pending','queued'].includes(command.status))return;table.id.delete(command.id);upsertCommandSignal(ctx,command.ticketId,command.backendId,command.revision,clock);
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
export function reconcileRefreshTimers(ctx:Context,clock:string){
  const rows=Array.from(ctx.db.ticketremote_latest_ticket_reselect_schedule.iter()).filter(row=>row.purpose==='activation_expiry_reset'&&['pending','queued','running'].includes(row.status));
  for(const row of rows){
    let status:string,reason:string;
    if(!refreshHistory(ctx,row)){cancelQueuedRefreshCommand(ctx,row,clock);status='canceled';reason='activation_state_replaced';}
    else{
      const hasTimer=Array.from(ctx.db.ticketremote_latest_ticket_reselect_timer.scheduleId.filter(row.id)).length>0,command=ctx.db.ticketremote_stream_command.id.find(row.commandId);
      if(hasTimer||command&&['pending','queued','dispatched','running'].includes(command.status))continue;status='failed';reason='activation_refresh_command_missing';
    }
    markRefreshTerminal(ctx,row.ticketId,row.backendId,row.activationRevision??'',status,clock);settleSchedule(ctx,row,status,reason,status,'spacetimedb_bootstrap',clock,clock);
  }
}
export function triggerSchedule(ctx:Context,timer:TicketremoteLatestTicketReselectTimer){
  const table=ctx.db.ticketremote_latest_ticket_reselect_schedule,row=table.id.find(timer.scheduleId);if(!row)return;
  if(row.status!=='pending'||row.ticketId!==timer.ticketId||row.backendId!==timer.backendId||row.id!==timer.scheduleId||!Array.from(table.ticketBackendStatus.filter([timer.ticketId,timer.backendId,'pending'])).some(other=>other.id===timer.scheduleId))return;
  const clock=now(ctx);
  if(row.purpose==='activation_expiry_reset'&&!refreshHistory(ctx,row)){markRefreshTerminal(ctx,row.ticketId,row.backendId,row.activationRevision??'','canceled',clock);settleSchedule(ctx,row,'canceled','activation_state_replaced','canceled','spacetimedb',clock,clock);return;}
  if(maintenancePaused(ctx,row.ticketId)||coldTicketBlocked(ctx,row.ticketId)){deferScheduled(ctx,row,'ticket_maintenance',clock);return;}
  const purpose=row.purpose??'',target=scheduledTarget(purpose);if(!target)throw new SenderError('invalid_scheduled_ticket_action_target');
  if(target==='redetect_latest'){const conflict=mutationLaneConflict(ctx,row.ticketId,row.backendId,clock);if(conflict){deferScheduled(ctx,row,conflict,clock);return;}}
  const commandId=actionCommandId(row.ticketId,row.backendId,row.id),activation=purpose==='activation_expiry_reset',reason=activation?'activation_expiry_reset':'scheduled_latest_ticket_reselect',revision=`schedule:${row.id}`,existing=ctx.db.ticketremote_ticket_action_v3.id.find(actionId(row.ticketId,row.backendId,row.id));
  if(existing&&actionTerminal(existing.status))throw new SenderError('ticket_action_already_terminal');pendingAction(ctx,row.ticketId,row.backendId,row.id,target,reason,clock);const anchor=liveSwitchAnchor(ctx,row.ticketId,row.backendId,clock);
  const payload=jsonObject({version:3,actionId:row.id,target,source:'ticket_remote_schedule',reason,attemptId:'',expectedInteractionRevision:'',scheduleId:row.id,flow:activation?purpose:'',activationRevision:activation?row.activationRevision??'':'',activationAttemptId:activation?row.activationAttemptId??'':'',switchExpiresAt:anchor?.expiresAt??'',policyRevision:anchor?.policyRevision??''});
  const command=insertStreamCommand(ctx,row.ticketId,row.backendId,commandId,'ticket_action_v3',revision,reason,payload,600000n,clock);
  table.id.update({...row,status:'queued',commandId:command.id,resultReason:'scheduled_triggered',resultPhase:'queued',proofSource:'spacetimedb_scheduler',updatedAt:clock,triggeredAt:clock,expiresAt:addMillis(clock,21600000n)});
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
  deleteScheduleTimers(ctx,row.id);ctx.db.ticketremote_latest_ticket_reselect_schedule.id.update({...row,status,resultReason:reason,resultPhase:phase,proofSource:proof,updatedAt:clock,completedAt,expiresAt:addMillis(clock,21600000n)});
}
export function updateScheduleResult(ctx:Context,command:string,status:string,reason:string,phase:string,proof:string,clock:string,terminal:boolean){
  const table=ctx.db.ticketremote_latest_ticket_reselect_schedule,rows=Array.from(table.commandId.filter(command)).filter(row=>['queued','running'].includes(row.status));
  for(const row of rows){
    if(row.purpose==='activation_expiry_reset'&&terminal&&['failed','expired'].includes(status)){
      const history=refreshHistory(ctx,row),authorized=!!history&&historyAuthorizesRefresh(history,row),outcome=authorized?'failed':'canceled',resultReason=authorized?boundedText(nonEmpty(reason,'activation_refresh_failed'),240):'activation_state_replaced',resultProof=authorized?safeToken(proof,'phone_worker'):'spacetimedb';
      markRefreshTerminal(ctx,row.ticketId,row.backendId,row.activationRevision??'',outcome,clock);settleSchedule(ctx,row,outcome,resultReason,outcome,resultProof,clock,clock);continue;
    }
    if(terminal){settleSchedule(ctx,row,status,boundedText(reason,240),safeToken(phase,status),safeToken(proof,''),clock,clock);continue;}
    table.id.update({...row,status,resultReason:boundedText(reason,240),resultPhase:safeToken(phase,status),proofSource:safeToken(proof,''),updatedAt:clock,completedAt:'',expiresAt:addMillis(clock,21600000n)});
  }
}
