import {SenderError,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import type {TicketremoteTicketActionV3} from './types';
import {requireService} from './auth';
import {ensureTicket} from './ticket';
import {canonicalBackend,mutationLaneConflict} from './admission';
import {phoneControlRegistrationReady,phoneControlRecoveryPending} from './phone_control';
import {settleInvitationAction} from './invitations';
import {activationAdmission} from './activation_history';
import {admitLimitEvent} from './limits';
import {insertStreamCommand} from './stream';
import {replacePolicyTimer} from './boundaries';
import {queueIntent} from './queue';
import {trim,validScheduleIdentifier,cleanTicket,cleanBackend,phoneId,jsonObject,parseMicros,parseMillis,canonicalTime,publicHash,saturatingI64,actionId,allowlisted,safeToken,boundedText,frameOrdinal,nowOr,addMillis} from './primitives';

const PUBLIC_REASONS=["ticket_action_queued","idle_refresh_requested","idle_refresh_viewer_returned","idle_refresh_missed_cycle","idle_refresh_phone_busy","idle_refresh_blocked","ticket_action_current_ticket_refreshed","ticket_action_idle_refresh_cancelled","ticket_action_idle_refresh_unavailable","ticket_action_requested","ticket_action_updated","ticket_action_rejected","ticket_action_failed","ticket_action_v3_admitted","ticket_action_v3_running","ticket_action_v3_phone_lane_busy","ticket_action_v3_superseded","ticket_action_v3_failed","ticket_action_v3_internal_failure","ticket_action_v3_service_stopping","ticket_action_v3_startup_reconcile_unproved","control_code_cleanup_pending_requires_visual_reopen","ticket_action_current_physical_touch_active","ticket_action_current_stream_unavailable","ticket_action_current_proof_fence_changed","ticket_action_current_activated","ticket_action_current_list","ticket_action_current_tickets_single_use_empty","ticket_action_current_tickets_time_empty","ticket_action_current_vivi_home","ticket_action_current_vivi_profile","ticket_action_current_vivi_other_tab","ticket_action_current_login_required","ticket_action_current_blocked","ticket_action_current_unknown","ticket_action_current_unactivated_proved","ticket_action_visual_stream_unavailable","ticket_action_latest_not_detected","ticket_action_latest_redetected","ticket_action_navigation_dispatch_uncertain","ticket_action_visual_state_login_required","ticket_action_visual_state_blocked","ticket_action_visual_state_unknown","ticket_action_visual_target_ambiguous","ticket_action_visual_tap_uncertain","ticket_action_visual_transition_unproved","ticket_action_visual_unproved","ticket_action_selected_anchor_unproved","ticket_action_selected_anchor_missing","ticket_action_transition_anchor_missing","ticket_action_selected_anchor_conflict","ticket_action_target_not_reached","ticket_action_target_visible","ticket_action_navigation_journal_unproved","ticket_action_navigation_journal_unproved_after_dispatch","ticket_action_slider_unproved","ticket_action_slider_geometry_invalid","ticket_action_interaction_proof_invalid","ticket_action_interaction_revision_unproved","ticket_action_detail_identity_conflict","ticket_action_detail_identity_unproved","ticket_action_current_detail_identity_unproved","ticket_action_register_current_requires_unactivated_detail","ticket_action_accessibility_unavailable","ticket_action_input_window_unproved","ticket_action_exact_input_fence_changed","ticket_action_frame_watermark_unproved","ticket_action_panel_dark_preempted","ticket_action_panel_dark_preempted_after_dispatch","ticket_action_physical_touch_preempted_before_dispatch","ticket_action_physical_touch_preempted_after_dispatch","ticket_action_physical_touch_preempted_after_dispatch_reconciled","ticket_action_physical_touch_preempted_after_dispatch_visual_unproved","ticket_action_activation_dispatch_uncertain","ticket_action_activation_outcome_unknown","ticket_action_activation_checkpoint_unproved","ticket_action_activation_dispatch_checkpoint_unproved","ticket_action_activation_proven_checkpoint_unproved","ticket_action_gesture_start_uncertain","ticket_action_gesture_start_rejected","ticket_action_gesture_rejected","ticket_action_gesture_completion_uncertain","ticket_action_gesture_completed_no_transition","ticket_action_retry_not_dispatched","ticket_action_no_transition_checkpoint_unproved","ticket_action_post_gesture_visual_unproved","ticket_action_activation_visual_unproved","ticket_action_terminal_journal_unproved","ticket_action_terminal_view_unproved","ticket_action_registered","ticket_view_switch_unavailable","slider_proof_stale","activation_policy_rejected","activation_attempt_in_progress","activation_cooldown_active","activation_rate_limited","registration_interval","registration_hour_limit","registration_window_limit","opening_window_limit","activation_requires_unactivated_ticket","activation_proof_stale","activation_attempt_mismatch","command_expired"] as const;
export const actionReason=(value:string,fallback:string)=>allowlisted(value,PUBLIC_REASONS,fallback);
export const actionTarget=(value:string)=>allowlisted(value,['open_latest_unactivated','open_latest_and_register','register_current','show_recent_activated','return_to_latest_unactivated','redetect_latest','refresh_current_ticket'],'');
export const actionView=(value:string)=>allowlisted(value,['latest_unactivated','recent_activated','activated_current','unknown'],'unknown');
export const actionStatus=(value:string)=>allowlisted(value,['queued','pending','running','succeeded','failed','needs_attention'],'');
export const actionTerminal=(value:string)=>['succeeded','failed','needs_attention'].includes(value);
export const actionIsActivation=(value:string)=>['open_latest_and_register','register_current'].includes(value);
export const actionCommandId=(ticket:string,backend:string,request:string)=>`${cleanTicket(ticket)}:${cleanBackend(backend)}:ticket_action_v3:${trim(request)}`;
export function liveSwitchAnchor(ctx:Context,ticket:string,backend:string,clock:string){
  const anchor=ctx.db.ticketremote_ticket_switch_anchor.id.find(phoneId(ticket,backend));
  return anchor&&trim(anchor.policyRevision)&&parseMicros(anchor.expiresAt)<=saturatingI64(parseMicros(anchor.activationAt)+900000000n)&&parseMicros(anchor.expiresAt)>parseMicros(clock)?anchor:undefined;
}
export function ensureSwitchAnchor(ctx:Context,ticket:string,backend:string,attempt:string,revision:string,activatedAt:string,clock:string){
  ticket=cleanTicket(ticket);backend=cleanBackend(backend);const id=phoneId(ticket,backend),activationAt=canonicalTime(activatedAt),expiresAt=addMillis(activationAt,900000n);if(parseMicros(expiresAt)<=parseMicros(clock))return;
  const table=ctx.db.ticketremote_ticket_switch_anchor,existing=table.id.find(id);
  if(existing?.activationRevision===trim(revision)&&existing.activationAttemptId===trim(attempt)){replacePolicyTimer(ctx,ticket,'switch',backend,parseMillis(existing.expiresAt),clock);return;}
  const row={id,ticketId:ticket,backendId:backend,activationAttemptId:trim(attempt),activationRevision:boundedText(revision,160),activationAt,expiresAt,latestUnactivatedProofActionId:'',latestUnactivatedProofAt:'',currentView:'recent_activated',policyRevision:`switch-${publicHash(`${ticket}|${backend}|${trim(attempt)}|${trim(revision)}|${canonicalTime(activationAt)}`,24)}`,updatedAt:clock};
  if(existing)table.id.update(row);else table.insert(row);replacePolicyTimer(ctx,ticket,'switch',backend,parseMillis(expiresAt),clock);
}
export function noteSwitchVisualResult(ctx:Context,action:TicketremoteTicketActionV3,clock:string){
  if(action.status!=='succeeded')return;const anchor=liveSwitchAnchor(ctx,action.ticketId,action.backendId,clock);if(!anchor)return;const row={...anchor};
  if(action.currentView==='latest_unactivated'&&['open_latest_unactivated','return_to_latest_unactivated','redetect_latest'].includes(action.target)&&parseMicros(clock)>parseMicros(anchor.activationAt)){row.latestUnactivatedProofActionId=action.actionId;row.latestUnactivatedProofAt=clock;row.currentView='latest_unactivated';}
  else if(action.currentView==='recent_activated'&&action.target==='show_recent_activated'&&trim(anchor.latestUnactivatedProofActionId)&&parseMicros(anchor.latestUnactivatedProofAt)>parseMicros(anchor.activationAt))row.currentView='recent_activated';
  if(row.currentView!==anchor.currentView||row.latestUnactivatedProofActionId!==anchor.latestUnactivatedProofActionId)ctx.db.ticketremote_ticket_switch_anchor.id.update({...row,updatedAt:clock});
}
export function pendingAction(ctx:Context,ticket:string,backend:string,request:string,target:string,reason:string,clock:string){
  const table=ctx.db.ticketremote_ticket_action_v3,id=actionId(ticket,backend,request),existing=table.id.find(id);if(existing)return existing;
  return table.insert({id,actionId:request,ticketId:cleanTicket(ticket),backendId:cleanBackend(backend),target,parentActionId:undefined,rootActionId:request,retryOrdinal:0,terminalFingerprint:undefined,status:'pending',phase:'queued',currentView:'unknown',switchAvailable:false,switchExpiresAt:'',streamEpoch:'0',frameSequence:'0',reason:actionReason(reason,'ticket_action_queued'),createdAt:clock,updatedAt:clock,completedAt:'',expiresAt:addMillis(clock,21600000n)});
}
export function finishActionWithoutCommand(ctx:Context,row:TicketremoteTicketActionV3,reason:string,clock:string){
  settleInvitationAction(ctx,row.ticketId,row.actionId,false,true);
  ctx.db.ticketremote_ticket_action_v3.id.update({...row,status:'failed',phase:'rejected',reason:actionReason(reason,'ticket_action_rejected'),updatedAt:clock,completedAt:clock,expiresAt:addMillis(clock,21600000n)});
}
export function requestAction(ctx:Context,version:number,ticketId:string,backendId:string,request:string,target:string,source:string,reason:string,attempt:string,expectedContext:string,schedule:string,email:string,clock:string){
  if(version!==3)throw new SenderError('unsupported_ticket_action_version');const ticket=ensureTicket(ctx,ticketId,'',clock),backend=canonicalBackend(ctx,ticket.id,backendId);request=trim(request);
  if(!validScheduleIdentifier(request))throw new SenderError('invalid_ticket_action_id');target=actionTarget(target);if(!target||target==='refresh_current_ticket')throw new SenderError('invalid_ticket_action_target');
  source=allowlisted(source,['browser_button','browser_slider','browser_smart_switch','browser_auto_proof','ticket_remote_admin','ticket_remote_schedule'],'');if(!source)throw new SenderError('invalid_ticket_action_source');
  reason=actionReason(reason,'ticket_action_requested');if(trim(schedule)&&!validScheduleIdentifier(trim(schedule)))throw new SenderError('invalid_ticket_action_schedule_id');
  const activation=actionIsActivation(target);attempt=trim(attempt);if(activation&&attempt!==request)throw new SenderError('ticket_action_attempt_id_mismatch');
  expectedContext=boundedText(expectedContext,160);if(target==='register_current'&&!expectedContext)throw new SenderError('ticket_action_interaction_revision_required');
  const existing=ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket.id,backend,request));if(existing){if(existing.target===target)return;throw new SenderError('ticket_action_id_reused');}
  if(['show_recent_activated','return_to_latest_unactivated'].includes(target))throw new SenderError('invalid_ticket_action_target');
  if(target!=='register_current'&&phoneControlRecoveryPending(ctx.db.ticketremote_phone_control_state.id.find(phoneId(ticket.id,backend)))){
    finishActionWithoutCommand(ctx,pendingAction(ctx,ticket.id,backend,request,target,reason,clock),'ticket_action_navigation_dispatch_uncertain',clock);return;
  }
  if(mutationLaneConflict(ctx,ticket.id,backend,clock))return queueIntent(ctx,ticket.id,backend,request,email,clock,{kind:'ticket_action_v3',target,source,reason,attempt,expectedContext,schedule:trim(schedule)});
  let revision=request;const row=pendingAction(ctx,ticket.id,backend,request,target,reason,clock),anchor=liveSwitchAnchor(ctx,ticket.id,backend,clock);
  if(target==='register_current'){
    const observation=ctx.db.ticketremote_phone_control_state.id.find(phoneId(ticket.id,backend));
    if(!expectedContext.startsWith('pc-')||!observation||!phoneControlRegistrationReady(observation,expectedContext,clock)){finishActionWithoutCommand(ctx,row,'slider_proof_stale',clock);return;}
    revision=expectedContext;
  }
  if(target==='open_latest_unactivated'&&source!=='ticket_remote_schedule'&&!trim(schedule)){
    const admission=admitLimitEvent(ctx,ticket.id,email,'opening',request,clock);if(!admission.allowed){finishActionWithoutCommand(ctx,row,admission.reason,clock);return;}
  }
  if(activation){const admission=activationAdmission(ctx,ticket.id,backend,email,target==='register_current'?'menu_activate':'reset_and_activate',attempt,revision,clock);if(!admission.allowed){finishActionWithoutCommand(ctx,row,admission.reason,clock);return;}}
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
