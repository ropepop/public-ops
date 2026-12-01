import {actionReason,actionTarget,actionView,actionTerminal,actionIsActivation,actionCommandId,liveSwitchAnchor,pendingAction,finishActionWithoutCommand} from './action_records';
import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {requireService} from './auth';
import {ensureTicket} from './ticket';
import {canonicalBackend,mutationLaneConflict} from './admission';
import {phoneControlRegistrationReady,phoneControlRecoveryPending} from './phone_readiness';
import {yieldUnstartedRefresh} from './activation_refresh';
import {activationAdmission,recordActivationRejection} from './activation_history';
import {admitLimitEvent} from './limits';
import {insertStreamCommand} from './stream';
import {queueIntent} from './queue';
import {trim,validScheduleIdentifier,cleanBackend,phoneId,jsonObject,actionId,allowlisted,safeToken,boundedText,frameOrdinal,parseMillis,nowOr,addMillis} from './primitives';

export function requestAction(ctx:Context,version:number,ticketId:string,backendId:string,request:string,target:string,source:string,reason:string,attempt:string,expectedContext:string,schedule:string,email:string,clock:string){
  if(version!==3)throw new SenderError('unsupported_ticket_action_version');const ticket=ensureTicket(ctx,ticketId,'',clock),backend=canonicalBackend(ctx,ticket.id,backendId);request=trim(request);
  if(!validScheduleIdentifier(request))throw new SenderError('invalid_ticket_action_id');target=actionTarget(target);if(!target||['refresh_current_ticket','prepare_registration'].includes(target))throw new SenderError('invalid_ticket_action_target');
  source=allowlisted(source,['browser_button','browser_slider','browser_smart_switch','browser_auto_proof','ticket_remote_admin','ticket_remote_schedule'],'');if(!source)throw new SenderError('invalid_ticket_action_source');
  reason=actionReason(reason,'ticket_action_requested');if(trim(schedule)&&!validScheduleIdentifier(trim(schedule)))throw new SenderError('invalid_ticket_action_schedule_id');
  const activation=actionIsActivation(target);attempt=trim(attempt);if(activation&&attempt!==request)throw new SenderError('ticket_action_attempt_id_mismatch');
  expectedContext=boundedText(expectedContext,160);if(target==='register_current'&&!expectedContext)throw new SenderError('ticket_action_interaction_revision_required');
  const existing=ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket.id,backend,request));if(existing){if(existing.target===target)return;throw new SenderError('ticket_action_id_reused');}
  if(['show_recent_activated','return_to_latest_unactivated'].includes(target))throw new SenderError('invalid_ticket_action_target');
  const observation=ctx.db.ticketremote_phone_control_state.id.find(phoneId(ticket.id,backend));
  yieldUnstartedRefresh(ctx,ticket.id,backend,clock);
  const lane=mutationLaneConflict(ctx,ticket.id,backend,clock);
  const slider=target==='register_current'&&source==='browser_slider';
  const flow=slider?'manual_slider':target==='register_current'?'menu_activate':'reset_and_activate';
  const refusal=phoneControlRecoveryPending(observation)?'ticket_action_recovery_pending':
    slider&&lane?'ticket_action_v3_phone_lane_busy':
    !lane&&target==='register_current'&&!phoneControlRegistrationReady(observation,Number(parseMillis(clock)),expectedContext)?'slider_proof_stale':'';
  if(refusal){
    if(activation)recordActivationRejection(ctx,ticket.id,backend,flow,refusal,clock);
    finishActionWithoutCommand(ctx,pendingAction(ctx,ticket.id,backend,request,target,reason,clock),refusal,clock);return;
  }
  if(lane)return queueIntent(ctx,ticket.id,backend,request,email,clock,{kind:'ticket_action_v3',target,source,reason,attempt,expectedContext,schedule:trim(schedule)});
  const revision=target==='register_current'?expectedContext:request;
  const row=pendingAction(ctx,ticket.id,backend,request,target,reason,clock),anchor=liveSwitchAnchor(ctx,ticket.id,backend,clock);
  if(target==='open_latest_unactivated'&&source!=='ticket_remote_schedule'&&!trim(schedule)){
    const admission=admitLimitEvent(ctx,ticket.id,email,'opening',request,clock);if(!admission.allowed){finishActionWithoutCommand(ctx,row,admission.reason,clock);return;}
  }
  if(activation){const admission=activationAdmission(ctx,ticket.id,backend,email,flow,attempt,revision,clock);if(!admission.allowed){finishActionWithoutCommand(ctx,row,admission.reason,clock);return;}}
  const payload=jsonObject({version:3,actionId:request,target,source,reason,attemptId:activation?attempt:'',expectedInteractionRevision:target==='register_current'?expectedContext:'',scheduleId:trim(schedule),switchExpiresAt:anchor?.expiresAt??'',policyRevision:anchor?.policyRevision??''});
  insertStreamCommand(ctx,ticket.id,backend,actionCommandId(ticket.id,backend,request),'ticket_action_v3',revision,reason,payload,600000n,clock);
}

export const ticketremote_update_ticket_action_v3=db.reducer({ticketId:t.string(),backendId:t.string(),actionId:t.string(),target:t.string(),status:t.string(),phase:t.string(),currentView:t.string(),switchAvailable:t.bool(),switchExpiresAt:t.string(),streamEpoch:t.string(),frameSequence:t.string(),reason:t.string(),completedAt:t.string(),nowArg:t.string()},(ctx,args)=>{
  requireService(ctx);if(!['pending','running'].includes(args.status))throw new SenderError('ticket_action_atomic_finalization_required');
  const clock=nowOr(ctx,args.nowArg),ticket=ensureTicket(ctx,args.ticketId,'',clock),backend=cleanBackend(args.backendId),request=trim(args.actionId);
  if(!validScheduleIdentifier(request))throw new SenderError('invalid_ticket_action_id');
  const target=actionTarget(args.target);if(!target)throw new SenderError('invalid_ticket_action_update');
  const table=ctx.db.ticketremote_ticket_action_v3,existing=table.id.find(actionId(ticket.id,backend,request));
  if(!existing)throw new SenderError('ticket_action_not_found');
  if(existing.target!==target)throw new SenderError('ticket_action_target_mismatch');
  if(actionTerminal(existing.status))throw new SenderError('ticket_action_already_terminal');
  // Progress fields cannot grant switch authority or settle a terminal outcome.
  table.id.update({...existing,status:args.status,phase:boundedText(safeToken(args.phase,'running'),80),currentView:actionView(args.currentView),streamEpoch:frameOrdinal(args.streamEpoch),frameSequence:frameOrdinal(args.frameSequence),reason:actionReason(args.reason,'ticket_action_updated'),completedAt:'',updatedAt:clock,expiresAt:addMillis(clock,21600000n)});
});
