// Retained old wire signatures keep the current source's reload rejection and auth order.
import {SenderError,t} from 'spacetimedb/server';
import {db} from './schema';
import {requireService} from './auth';
import {requireLegacyPhoneAdmission} from './admission';

export const ticketremote_member_request_control_code=db.reducer({ticketId:t.string(),backendId:t.string(),sessionId:t.string(),digits:t.string(),expectedFastRevision:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_request_ticket_reset=db.reducer({ticketId:t.string(),backendId:t.string(),resetRequestId:t.string(),reason:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_request_ticket_reset_v2=db.reducer({ticketId:t.string(),backendId:t.string(),resetRequestId:t.string(),reason:t.string(),attemptId:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_request_ticket_action_v3=db.reducer({version:t.u32(),ticketId:t.string(),backendId:t.string(),actionId:t.string(),target:t.string(),source:t.string(),reason:t.string(),attemptId:t.string(),expectedInteractionRevision:t.string(),scheduleId:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_activate_ticket_button=db.reducer({ticketId:t.string(),backendId:t.string(),interactionRevision:t.string(),controlId:t.string(),inputSequence:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_activate_ticket_button_v2=db.reducer({ticketId:t.string(),backendId:t.string(),interactionRevision:t.string(),controlId:t.string(),inputSequence:t.string(),attemptId:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_claim_ticket_slider=db.reducer({ticketId:t.string(),backendId:t.string(),interactionRevision:t.string(),controlId:t.string(),initialInputSequence:t.string(),holdDurationMillis:t.u32(),horizontalTravelCss:t.u32(),verticalTravelCss:t.u32(),initialProgress:t.u32()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_claim_ticket_slider_v2=db.reducer({ticketId:t.string(),backendId:t.string(),interactionRevision:t.string(),controlId:t.string(),initialInputSequence:t.string(),holdDurationMillis:t.u32(),horizontalTravelCss:t.u32(),verticalTravelCss:t.u32(),initialProgress:t.u32(),attemptId:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_update_ticket_slider=db.reducer({ticketId:t.string(),backendId:t.string(),interactionRevision:t.string(),controlId:t.string(),inputSequence:t.string(),inputPhase:t.string(),progress:t.u32()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_owner_request_vivi_reauth=db.reducer({version:t.u32(),ticketId:t.string(),backendId:t.string(),requestId:t.string(),credentialRevision:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_owner_request_vivi_reauth_full_reset=db.reducer({version:t.u32(),ticketId:t.string(),backendId:t.string(),requestId:t.string(),credentialRevision:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_owner_request_vivi_reauth_logout_login=db.reducer({version:t.u32(),ticketId:t.string(),backendId:t.string(),requestId:t.string(),credentialRevision:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_request_keyframe=db.reducer({ticketId:t.string(),backendId:t.string(),reason:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_member_recover_stream=db.reducer({ticketId:t.string(),backendId:t.string(),reason:t.string()},(ctx,{ticketId})=>{requireLegacyPhoneAdmission(ctx,ticketId);});

export const ticketremote_schedule_latest_ticket_reselect=db.reducer({ticketId:t.string(),backendId:t.string(),scheduleId:t.string(),scheduledAtMicros:t.i64(),phoneLocalTime:t.string(),phoneTimeZone:t.string(),requestedBy:t.string(),nowArg:t.string()},(ctx)=>{requireService(ctx);throw new SenderError('ticket_client_reload_required');});

export const ticketremote_schedule_activation_expiry_reset=db.reducer({ticketId:t.string(),backendId:t.string(),activationRevision:t.string(),nowArg:t.string()},(ctx)=>{requireService(ctx);throw new SenderError('ticket_client_reload_required');});

export const ticketremote_commit_ticket_activation=db.reducer({ticketId:t.string(),backendId:t.string(),attemptId:t.string(),interactionRevision:t.string(),activationRevision:t.string()},(ctx)=>{requireService(ctx);throw new SenderError('ticket_worker_reload_required');});

export const ticketremote_finalize_ticket_activation_refresh=db.reducer({ticketId:t.string(),backendId:t.string(),activationRevision:t.string(),interactionRevision:t.string(),reason:t.string()},(ctx)=>{requireService(ctx);throw new SenderError('ticket_worker_reload_required');});

export const ticketremote_finalize_ticket_activation_attempt=db.reducer({ticketId:t.string(),backendId:t.string(),attemptId:t.string(),outcome:t.string(),reason:t.string()},(ctx)=>{requireService(ctx);throw new SenderError('ticket_worker_reload_required');});

export const ticketremote_update_ticket_interaction=db.reducer({ticketId:t.string(),backendId:t.string(),status:t.string(),interactionRevision:t.string(),activationRevision:t.string(),activationAt:t.string(),scheduledResetAt:t.string(),resetRequestId:t.string(),streamEpoch:t.string(),frameSequence:t.string(),phoneDisplayWidth:t.u32(),phoneDisplayHeight:t.u32(),sliderBoundsJson:t.string(),ownerPublicId:t.string(),controlId:t.string(),leasePhase:t.string(),leaseExpiresAt:t.string(),latestInputSequence:t.string(),latestInputPhase:t.string(),latestProgress:t.u32(),lastAppliedSequence:t.string(),lastAppliedProgress:t.u32(),reason:t.string(),nowArg:t.string()},(ctx)=>{requireService(ctx);throw new SenderError('ticket_worker_reload_required');});
