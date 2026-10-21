#!/usr/bin/env python3
"""Real idle-refresh reducers and timers, in a disposable loopback database only.

The fixture replaces authentication and appends its own seed/assert reducers in
a temporary module copy. Production time constants and timer callbacks stay
unchanged. It never connects to a phone or publishes to a configured server.
"""
import os
from pathlib import Path
import runpy
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request

SOURCE = Path(__file__).resolve().parents[1]
HELPERS = runpy.run_path(str(SOURCE.parent / "scripts/test-action-statistics.py"))
run = HELPERS["run"]
replace_function = HELPERS["replace_function"]
stage_typescript_module = HELPERS["stage_typescript_module"]

FIXTURE = r'''
import {SenderError,ScheduleAt,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {now,parseMillis,addMillis,phoneId,actionId} from './primitives';
import {ticketremote_service_bootstrap} from './service';
import {ticketremote_owner_set_maintenance} from './maintenance';
import {reconcileIdle,ticketremote_begin_idle_ticket_refresh,ticketremote_scheduled_idle_ticket_refresh} from './idle_refresh';
import {pendingAction,requestAction,actionCommandId} from './action_state';
import {ticketremote_finalize_ticket_action_v3} from './finalization';
import {scheduleLatest,triggerSchedule} from './schedules';
import {purgeExpiredCommands,cleanupExpired,fixturePurgeTicketHistory} from './cleanup';
import {updateCommandStatus} from './reconciliation';
import {insertStreamCommand} from './stream';
import {upsertViewerFocus} from './phone_reports';
import {admitControlRequest,insertPublicRequest,deleteControlRequest} from './control_code';
import {insertReauthAttempt,reauthAttemptId} from './reauth';
import {queueIntent} from './queue';

const HISTORY_TTL_MS=21600000n,CLEANUP_BATCH_SIZE=500;
function ok(value:boolean,label=''){if(!value)throw Error('idle_fixture_assert:'+label);}
function encoded(value:unknown){return JSON.stringify(value,(_key,value)=>typeof value==='bigint'?{fixtureBigInt:value.toString()}:value);}
function eq(left:unknown,right:unknown,label=''){if(encoded(left)!==encoded(right))throw Error('idle_fixture_equal:'+label);}
function ne(left:unknown,right:unknown,label=''){if(encoded(left)===encoded(right))throw Error('idle_fixture_not_equal:'+label);}
function must<T>(value:T|undefined|null):T{if(value===undefined||value===null)throw Error('idle_fixture_missing');return value;}
function denied(action:()=>void){try{action();return false;}catch(error){if(!(error instanceof SenderError))throw error;return true;}}
function failure(action:()=>void){try{action();}catch(error){if(!(error instanceof SenderError))throw error;return error.message;}throw Error('idle_fixture_expected_error');}

function idle_fixture_seed(ctx:Context,ticket:string){
    ticketremote_service_bootstrap(ctx,{ticketId:ticket,displayName:'Idle fixture',adminEmail:'user@example.invalid',
        phoneBackendId:'pixel',phoneBaseUrl:'http://127.0.0.1:9',phoneAttachName:'fixture',authIssuer:'https://example.test',authAudience:'fixture'});
    const clock=now(ctx),table=ctx.db.ticketremote_phone_control_state;
    const row={id:phoneId(ticket,'pixel'),ticketId:ticket,backendId:'pixel',sessionId:'pc-fixture',sessionGeneration:1n,
        contextRevision:'pc-fixture:1',observationSequence:1n,view:'unactivated_detail',ready:true,busy:false,reason:'fixture',
        leftBasisPoints:100,topBasisPoints:100,rightBasisPoints:5000,bottomBasisPoints:2000,observedAt:clock,
        expiresAt:addMillis(clock,3000n),updatedAt:clock,clockAt:clock};
    if(table.id.find(row.id))table.id.update(row);else table.insert(row);
}
function idle_fixture_row(ctx:Context,ticket:string){return must(ctx.db.ticketremote_idle_ticket_refresh.phoneId.find(phoneId(ticket,'pixel')));}
function idle_fixture_due(ctx:Context,ticket:string,due:bigint,wake:bigint){
    const row=idle_fixture_row(ctx,ticket);
    ctx.db.ticketremote_idle_ticket_refresh.scheduled_id.update({...row,nextDueMs:due,idleSinceMs:due-40n*60000n,scheduled_at:ScheduleAt.time(wake*1000n)});
}
function idle_fixture_actions(ctx:Context,ticket:string){return Array.from(ctx.db.ticketremote_ticket_action_v3.ticketId.filter(ticket));}
function idle_fixture_claim(ctx:Context,ticket:string,action:string,session:string){
    ticketremote_begin_idle_ticket_refresh(ctx,{ticketId:ticket,backendId:'pixel',actionId:action,sessionId:session});
}
function idle_fixture_focus(ctx:Context,ticket:string,session:string,active:boolean,clock:string){
    upsertViewerFocus(ctx,ticket,'pixel',session,'user@example.invalid',active,clock);
}
function idle_fixture_finish(ctx:Context,ticket:string,action:string,view:string,clock:string){
    idle_fixture_result(ctx,ticket,action,'succeeded',view,'ticket_action_current_ticket_refreshed',clock);
    eq(must(ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket,'pixel',action))).reason,'ticket_action_current_ticket_refreshed', 'A001');
}
function idle_fixture_result(ctx:Context,ticket:string,action:string,status:string,view:string,reason:string,clock:string){
    ticketremote_finalize_ticket_action_v3(ctx,{ticketId:ticket,backendId:'pixel',commandId:actionCommandId(ticket,'pixel',action),
        actionId:action,target:'refresh_current_ticket',status,phase:status==='succeeded'?'complete':'failed',currentView:view,
        streamEpoch:'1',frameSequence:'1',reason,completedAt:clock,attemptId:'',interactionRevision:action,activationRevision:'',
        hasSliderRegion:false,leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,nowArg:clock});
}
function idle_fixture_delayed_result(ctx:Context,ticket:string,action:string,status:string,completed:string,received:string,proof:readonly string[]){
    ticketremote_finalize_ticket_action_v3(ctx,{ticketId:ticket,backendId:'pixel',commandId:actionCommandId(ticket,'pixel',action),
        actionId:action,target:'refresh_current_ticket',status,phase:status==='succeeded'?'complete':'failed',
        currentView:status==='succeeded'?'activated_current':'unknown',streamEpoch:'1',frameSequence:'1',
        reason:status==='succeeded'?'ticket_action_current_ticket_refreshed':'command_expired',completedAt:completed,
        attemptId:proof[1],interactionRevision:proof[0],activationRevision:proof[2],hasSliderRegion:false,
        leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,nowArg:received});
}
function idle_fixture_switch(ctx:Context,ticket:string,clock:string){
    return ctx.db.ticketremote_ticket_switch_anchor.insert({id:phoneId(ticket,'pixel'),ticketId:ticket,backendId:'pixel',
        activationAttemptId:'original',activationRevision:'original-revision',activationAt:addMillis(clock,-1000n),
        expiresAt:addMillis(clock,10n*60000n),latestUnactivatedProofActionId:'original-proof',latestUnactivatedProofAt:clock,
        currentView:'latest_unactivated',policyRevision:'fixture',updatedAt:clock});
}
function idle_fixture_current_snapshot(ctx:Context,ticket:string){
    const id=phoneId(ticket,'pixel'),control=ctx.db.ticketremote_phone_control_state.id.find(id),
        desired=ctx.db.ticketremote_stream_desired_state.id.find(id),report=ctx.db.ticketremote_phone_current_report.id.find(id),
        anchor=ctx.db.ticketremote_ticket_switch_anchor.id.find(id);
    return [
        control?[control.contextRevision,control.view,control.updatedAt,control.expiresAt]:null,
        desired?[desired.desiredActive,desired.viewerCount,desired.reason,desired.revision,desired.updatedAt]:null,
        report?[report.streamState,report.statusJson,report.lastCommandId,report.lastCommandRevision,report.updatedAt]:null,
        anchor?[anchor.currentView,anchor.latestUnactivatedProofActionId,anchor.policyRevision,anchor.updatedAt]:null,
        Array.from(ctx.db.ticketremote_activation_history.ticketId.filter(ticket),row=>[row.attemptId,row.outcome,row.activationRevision,row.refreshOutcome,row.completedAt]),
        Array.from(ctx.db.ticketremote_latest_ticket_reselect_schedule.ticketId.filter(ticket),row=>[row.id,row.status,row.resultReason,row.completedAt,row.nextRetryAt]),
        Array.from(ctx.db.ticketremote_member_daily_actions.ticketDay.filter(ticket),row=>[row.accountScopeId,row.registrationAttempts,row.registrationSuccesses,row.controlCodeAttempts,row.controlCodeSuccesses]),
    ];
}
function idle_fixture_conflict(ctx:Context,ticket:string,code:boolean,active:boolean,clock:string){
    const request=`${ticket}-other`;
    if(code){
        if(active){const row=insertPublicRequest(ctx,ticket,request,'fixture',clock);ctx.db.ticketremote_control_code_request.id.update({...row,status:'running'});}
        else deleteControlRequest(ctx,request);
    }else if(active)insertReauthAttempt(ctx,ticket,'pixel',request,'fixture','user@example.invalid','running','verifying_signed_in','running',clock);
    else ctx.db.ticketremote_vivi_reauth_attempt.id.delete(reauthAttemptId(ticket,'pixel',request));
}

export const fixture_idle_case=db.reducer({case:t.string()},(ctx,{case:which})=>{
    const ticket=`idle-${which}`,clock=now(ctx),ms=parseMillis(clock);
    if(!which.endsWith('-assert'))idle_fixture_seed(ctx,ticket);
    switch(which){
        case 'pending-recovery':{
            const table=ctx.db.ticketremote_phone_control_state,row=must(table.id.find(phoneId(ticket,'pixel')));
            table.id.update({...row,reason:'ticket_action_navigation_dispatch_uncertain'});
            const commands=()=>Array.from(ctx.db.ticketremote_stream_command.iter()).filter(row=>row.ticketId===ticket);
            const limits=()=>Array.from(ctx.db.ticketremote_member_limit_event.iter()).filter(row=>row.ticketId===ticket);
            const beforeCommands=commands(),beforeLimits=limits();
            for(const target of ['open_latest_unactivated','open_latest_and_register','redetect_latest']){
                const request=`blocked-${target}`;
                requestAction(ctx,3,ticket,'pixel',request,target,'browser_button','user_request',target==='open_latest_and_register'?request:'','','','user@example.invalid',clock);
                const action=must(ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket,'pixel',request)));
                eq([action.status,action.reason],['failed','ticket_action_navigation_dispatch_uncertain'],'pending_navigation_rejected');
            }
            eq(failure(()=>admitControlRequest(ctx,ticket,'pixel','fixture-session','42','pc-fixture:1','user@example.invalid','blocked-code',clock)),
                'ticket_action_navigation_dispatch_uncertain','pending_code_rejected');
            eq(commands(),beforeCommands,'pending_recovery_no_commands');
            eq(limits(),beforeLimits,'pending_recovery_no_quota_charge');
            ok(ctx.db.ticketremote_control_code_owner.id.find('blocked-code')===null,'pending_recovery_no_code_owner');
            requestAction(ctx,3,ticket,'pixel','current-registration','register_current','browser_slider','user_request','current-registration','pc-fixture:1','','user@example.invalid',clock);
            ok(ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,'pixel','current-registration'))!==null,'pending_recovery_current_registration_admitted');
            break;
        }
        case 'ordinary-late':case 'registration-late':case 'open-registration-late':case 'scheduled-late':
        case 'ordinary-purged':case 'ordinary-batch':case 'ordinary-action-purged':case 'ordinary-reused':{
            const action=`action-${which}`,activation=['registration-late','open-registration-late'].includes(which),scheduled=which==='scheduled-late';
            const target=which==='registration-late'?'register_current':which==='open-registration-late'?'open_latest_and_register':
                which==='scheduled-late'?'redetect_latest':'open_latest_unactivated';
            const scheduled_revision=`schedule:${action}`,revision=target==='register_current'?'pc-fixture:1':scheduled?scheduled_revision:action;
            if(scheduled){
                scheduleLatest(ctx,ticket,'pixel',action,ctx.timestamp.microsSinceUnixEpoch+60000000n,'fixture','Europe/Riga','fixture','latest_ticket_reselect','',target,clock);
                const timer=must(Array.from(ctx.db.ticketremote_latest_ticket_reselect_timer.scheduleId.filter(action))[0]);
                triggerSchedule(ctx,timer);
            }else requestAction(ctx,3,ticket,'pixel',action,target,'browser_button','user_request',activation?action:'','pc-fixture:1','','user@example.invalid',clock);
            const command_id=actionCommandId(ticket,'pixel',action),original=must(ctx.db.ticketremote_stream_command.id.find(command_id));
            const completed=addMillis(clock,1000n),expired=addMillis(clock,10n*60000n+1n);
            eq(purgeExpiredCommands(ctx,ticket,expired,100),1, 'A002');
            const retained=must(ctx.db.ticketremote_stream_command.id.find(command_id));
            eq(retained.status,'expired', 'A003');
            eq(retained.payloadJson,original.payloadJson, 'A004');
            eq(retained.revision,original.revision, 'A005');
            ok(Array.from(ctx.db.ticketremote_stream_command.ticketBackendStatus.filter([ticket,'pixel','pending'])).every(row=>row.id!==command_id), 'A006');
            const row_id=actionId(ticket,'pixel',action),failed=must(ctx.db.ticketremote_ticket_action_v3.id.find(row_id));
            let received=expired;
            if(['ordinary-purged','ordinary-batch','ordinary-action-purged','ordinary-reused'].includes(which)){
                received=addMillis(failed.expiresAt,1n);
                if(which==='ordinary-batch'){
                    purgeExpiredCommands(ctx,ticket,received,1);
                    ok(ctx.db.ticketremote_ticket_action_v3.id.find(row_id)!==null, 'A007');
                }else if(which==='ordinary-action-purged'){
                    const deleted=fixturePurgeTicketHistory(ctx,ticket,received,100);
                    ok(deleted>0, 'A008');
                    ok(ctx.db.ticketremote_ticket_action_v3.id.find(row_id)===null, 'A009');
                    ok(ctx.db.ticketremote_stream_command.id.find(command_id)!==null, 'A010');
                }else{
                    cleanupExpired(ctx,ticket,received,CLEANUP_BATCH_SIZE);
                    ok(ctx.db.ticketremote_ticket_action_v3.id.find(row_id)===null, 'A011');
                }
            }
            if(which==='ordinary-reused')requestAction(ctx,3,ticket,'pixel',action,target,'browser_button','user_request','','pc-fixture:1','','user@example.invalid',received);
            const before=idle_fixture_current_snapshot(ctx,ticket);
            const deliver=(context:string,status:string)=>ticketremote_finalize_ticket_action_v3(ctx,{ticketId:ticket,backendId:'pixel',commandId:command_id,
                actionId:action,target,status,phase:status==='succeeded'?(activation?'activation_proven':'complete'):'failed',
                currentView:activation?'activated_current':'latest_unactivated',streamEpoch:'1',frameSequence:'1',reason:'ticket_action_completed',
                completedAt:completed,attemptId:activation?action:'',interactionRevision:context,activationRevision:activation&&status==='succeeded'?'activation-proof':'',
                hasSliderRegion:false,leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,nowArg:received});
            if(which.endsWith('-late')||which==='ordinary-action-purged')ok(denied(()=>deliver('wrong-context','succeeded')), 'A012');
            if(which==='ordinary-reused'){
                eq(failure(()=>deliver(revision,'succeeded')),'ticket_action_command_mismatch', 'A013');
                eq(must(ctx.db.ticketremote_stream_command.id.find(command_id)).status,'pending', 'A014');
                eq(idle_fixture_current_snapshot(ctx,ticket),before, 'A015');
                return;
            }
            deliver(revision,'succeeded');
            deliver(revision,'succeeded');
            eq(idle_fixture_current_snapshot(ctx,ticket),before, 'A016');
            ok(ctx.db.ticketremote_stream_command.id.find(command_id)===null, 'A017');
            if(which.endsWith('-late')){
                const after=must(ctx.db.ticketremote_ticket_action_v3.id.find(row_id));
                eq([after.status,after.reason,after.currentView,after.completedAt],[failed.status,failed.reason,failed.currentView,failed.completedAt], 'A018');
                ok(denied(()=>deliver(revision,'failed')), 'A019');
                ok(original.payloadJson.includes(action), 'A020');
            }
            break;
        }
        case 'cadence':{
            const row=idle_fixture_row(ctx,ticket);
            eq(row.idleSinceMs,ms, 'A021');
            eq(row.nextDueMs,ms+40n*60000n, 'A022');
            reconcileIdle(ctx,ticket,'pixel',addMillis(clock,40n*60000n-1n));
            ok(idle_fixture_actions(ctx,ticket).length===0, 'A023');
            for(const minute of [40n,70n,100n]){
                const at=addMillis(clock,minute*60000n);
                reconcileIdle(ctx,ticket,'pixel',at);
                const row=idle_fixture_row(ctx,ticket);
                eq(row.nextDueMs,ms+(minute+30n)*60000n, 'A024');
                ok(row.actionId!=='', 'A025');
                // Release the real durable action lane before the next cycle.
                idle_fixture_finish(ctx,ticket,row.actionId,'latest_unactivated',at);
            }
            eq(idle_fixture_actions(ctx,ticket).length,3, 'A026');
            break;
        }
        case 'presence':{
            const initial=idle_fixture_row(ctx,ticket),table=ctx.db.ticketremote_stream_desired_state;
            let desired=must(table.id.find(phoneId(ticket,'pixel')));
            desired={...desired,desiredActive:true,viewerCount:99}; // Background warmth / relay counts are not focus.
            table.id.update(desired);
            reconcileIdle(ctx,ticket,'pixel',clock);
            eq(idle_fixture_row(ctx,ticket).nextDueMs,initial.nextDueMs, 'A027');
            idle_fixture_focus(ctx,ticket,'passive',true,clock);
            idle_fixture_focus(ctx,ticket,'passive',true,clock);
            eq(idle_fixture_row(ctx,ticket).nextDueMs,0n, 'A028');
            idle_fixture_focus(ctx,ticket,'second',true,addMillis(clock,1000n));
            idle_fixture_focus(ctx,ticket,'passive',false,addMillis(clock,2000n));
            eq(idle_fixture_row(ctx,ticket).idleSinceMs,0n, 'A029');
            idle_fixture_focus(ctx,ticket,'second',false,addMillis(clock,3000n));
            eq(idle_fixture_row(ctx,ticket).nextDueMs,ms+3000n+40n*60000n, 'A030');
            // An expired connection starts idleness at its expiry, not cleanup time.
            idle_fixture_focus(ctx,ticket,'abrupt',true,addMillis(clock,4000n));
            const expiry=idle_fixture_row(ctx,ticket).viewerExpiresMs;
            reconcileIdle(ctx,ticket,'pixel',addMillis(clock,expiry-ms+6000n));
            eq(idle_fixture_row(ctx,ticket).idleSinceMs,expiry, 'A031');
            eq(idle_fixture_row(ctx,ticket).nextDueMs,expiry+40n*60000n, 'A032');
            break;
        }
        case 'cancel':case 'cancel-purged':{
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            const action=idle_fixture_row(ctx,ticket).actionId,command=actionCommandId(ticket,'pixel',action);
            idle_fixture_focus(ctx,ticket,'returned',true,clock);
            ok(idle_fixture_row(ctx,ticket).actionId==='', 'A033');
            eq(must(ctx.db.ticketremote_stream_command.id.find(command)).status,'failed', 'A034');
            // A late delivery acknowledgement must not revive canceled work.
            updateCommandStatus(ctx,command,'dispatched','late_ack',clock);
            eq(must(ctx.db.ticketremote_stream_command.id.find(command)).status,'failed', 'A035');
            eq(idle_fixture_actions(ctx,ticket)[0].status,'failed', 'A036');
            ok(denied(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')), 'A037');
            if(which==='cancel-purged')ctx.db.ticketremote_stream_command.id.delete(command);
            ok(denied(()=>idle_fixture_result(ctx,ticket,action,'succeeded','activated_current','ticket_action_current_ticket_refreshed',clock)), 'A038');
            const settled_at=which==='cancel-purged'?addMillis(clock,HISTORY_TTL_MS-1n):clock;
            for(let i=0;i<2;i++)idle_fixture_result(ctx,ticket,action,'failed','unknown','ticket_action_idle_refresh_cancelled',settled_at);
            eq(idle_fixture_actions(ctx,ticket)[0].expiresAt,addMillis(settled_at,HISTORY_TTL_MS), 'A039');
            ok(ctx.db.ticketremote_stream_command.id.find(command)===null, 'A040');
            break;
        }
        case 'expired':{
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            const action=idle_fixture_row(ctx,ticket).actionId,command_id=actionCommandId(ticket,'pixel',action);
            const command=must(ctx.db.ticketremote_stream_command.id.find(command_id));
            ctx.db.ticketremote_stream_command.id.update({...command,expiresAt:clock});
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_command_expired', 'A041');
            updateCommandStatus(ctx,command_id,'expired','command_expired',clock);
            ctx.db.ticketremote_stream_command.id.delete(command_id);
            for(let i=0;i<2;i++)idle_fixture_result(ctx,ticket,action,'failed','unknown','command_expired',clock);
            break;
        }
        case 'late-success':case 'history-purged':{
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            const action=idle_fixture_row(ctx,ticket).actionId,action_row_id=actionId(ticket,'pixel',action),command_id=actionCommandId(ticket,'pixel',action);
            idle_fixture_claim(ctx,ticket,action,'pc-fixture');
            // The result arrives after real command cleanup has failed the row.
            const completed=addMillis(clock,1000n),expired=addMillis(clock,10n*60000n+1n);
            eq(purgeExpiredCommands(ctx,ticket,expired,100),1, 'A042');
            const retained=must(ctx.db.ticketremote_stream_command.id.find(command_id));
            eq(retained.status,'expired', 'A043');
            const failed=must(ctx.db.ticketremote_ticket_action_v3.id.find(action_row_id));
            eq([failed.status,failed.reason],['failed','command_expired'], 'A044');
            if(which==='late-success'){
                idle_fixture_switch(ctx,ticket,expired);
                const before=idle_fixture_current_snapshot(ctx,ticket);
                for(let i=0;i<2;i++)idle_fixture_delayed_result(ctx,ticket,action,'succeeded',completed,expired,[action,'','']);
                const after=must(ctx.db.ticketremote_ticket_action_v3.id.find(action_row_id));
                eq([after.status,after.reason,after.currentView,after.completedAt],[failed.status,failed.reason,failed.currentView,failed.completedAt], 'A045');
                ok(denied(()=>idle_fixture_delayed_result(ctx,ticket,action,'failed',completed,expired,[action,'',''])), 'A046');
                eq(idle_fixture_current_snapshot(ctx,ticket),before, 'A047');
            }else{
                // Keep the real history cleanup and extended command-failure expiry.
                const forgotten=addMillis(failed.expiresAt,1n);
                cleanupExpired(ctx,ticket,forgotten,CLEANUP_BATCH_SIZE);
                ok(ctx.db.ticketremote_ticket_action_v3.id.find(action_row_id)===null, 'A048');
                ok(ctx.db.ticketremote_stream_command.id.find(command_id)===null, 'A049');
                reconcileIdle(ctx,ticket,'pixel',forgotten);
                const next_due=idle_fixture_row(ctx,ticket).nextDueMs,received=addMillis(clock,next_due-ms);
                reconcileIdle(ctx,ticket,'pixel',received);
                const next_action=idle_fixture_row(ctx,ticket).actionId;
                ne(next_action,action, 'A050');
                idle_fixture_switch(ctx,ticket,received);
                const before=idle_fixture_current_snapshot(ctx,ticket),action_count=idle_fixture_actions(ctx,ticket).length;
                for(const status of ['failed','succeeded','failed','succeeded'])idle_fixture_delayed_result(ctx,ticket,action,status,completed,received,[action,'','']);
                for(const proof of [['wrong-correlation','',''],[action,'unexpected-attempt',''],[action,'','unexpected-activation']]){
                    ok(denied(()=>idle_fixture_delayed_result(ctx,ticket,action,'failed',completed,received,proof)), 'A051');
                }
                for(const invalid of ['idle-refresh-not-a-number',`idle-refresh-0-${ms}`,`idle-refresh-999-${next_due+1000n}`,`idle-refresh-999-${next_due-1000n}`]){
                    ok(denied(()=>idle_fixture_delayed_result(ctx,ticket,invalid,'failed',completed,received,[invalid,'',''])), 'A052');
                }
                // A retained command is not a forgotten result.
                insertStreamCommand(ctx,ticket,'pixel',command_id,'ticket_action_v3',action,'fixture','{}',60000n,received);
                ok(denied(()=>idle_fixture_delayed_result(ctx,ticket,action,'failed',completed,received,[action,'',''])), 'A053');
                ctx.db.ticketremote_stream_command.id.delete(command_id);
                ok(ctx.db.ticketremote_ticket_action_v3.id.find(action_row_id)===null, 'A054');
                eq(idle_fixture_actions(ctx,ticket).length,action_count, 'A055');
                eq(idle_fixture_row(ctx,ticket).actionId,next_action, 'A056');
                eq(idle_fixture_current_snapshot(ctx,ticket),before, 'A057');
                // The newer cycle keeps its command and settles normally.
                idle_fixture_finish(ctx,ticket,next_action,'latest_unactivated',received);
                ok(idle_fixture_row(ctx,ticket).nextDueMs>next_due, 'A058');
            }
            break;
        }
        case 'claim':{
            eq(failure(()=>requestAction(ctx,3,ticket,'pixel','public-refresh','refresh_current_ticket','browser_button','user_request','','pc-fixture:1','','user@example.invalid',clock)),'invalid_ticket_action_target', 'A059');
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            const action=idle_fixture_row(ctx,ticket).actionId;
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'old-session')),'phone_control_session_changed', 'A060');
            ticketremote_owner_set_maintenance(ctx,{ticketId:ticket,paused:true});
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_blocked', 'A061');
            ticketremote_owner_set_maintenance(ctx,{ticketId:ticket,paused:false});
            const desired=must(ctx.db.ticketremote_stream_desired_state.id.find(phoneId(ticket,'pixel')));
            for(const phase of ['stopping','asleep']){
                ctx.db.ticketremote_stream_desired_state.id.update({...desired,coldRestartPhase:phase});
                eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_blocked', 'A062');
            }
            ctx.db.ticketremote_stream_desired_state.id.update({...desired,coldRestartPhase:undefined});
            const other=pendingAction(ctx,ticket,'pixel','other','open_latest','fixture',clock);
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_phone_busy', 'A063');
            ctx.db.ticketremote_ticket_action_v3.id.delete(other.id);
            // Insert directly to prove the claim independently rechecks focus.
            ctx.db.ticketremote_stream_viewer_focus.insert({id:'claim-focus',ticketId:ticket,backendId:'pixel',publicId:'passive',
                active:true,lastSeenAt:clock,expiresAt:addMillis(clock,30000n),email:undefined});
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_viewer_returned', 'A064');
            ctx.db.ticketremote_stream_viewer_focus.id.delete('claim-focus');
            idle_fixture_claim(ctx,ticket,action,'pc-fixture');
            const command=must(ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,'pixel',action)));
            eq(parseMillis(command.expiresAt),ms+10n*60000n, 'A065');
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_already_started', 'A066');
            const started=idle_fixture_row(ctx,ticket).startedAt;
            idle_fixture_focus(ctx,ticket,'returned',true,clock);
            eq(idle_fixture_row(ctx,ticket).startedAt,started, 'A067');
            eq(idle_fixture_row(ctx,ticket).actionId,action, 'A068');
            eq(idle_fixture_actions(ctx,ticket)[0].status,'pending', 'A069');
            // A started action can settle after viewer return, but never activate.
            const anchor=idle_fixture_switch(ctx,ticket,clock),history=ctx.db.ticketremote_activation_history.count(),switches=ctx.db.ticketremote_ticket_switch_anchor.count();
            idle_fixture_finish(ctx,ticket,action,'activated_current',clock);
            idle_fixture_finish(ctx,ticket,action,'activated_current',clock);
            eq(ctx.db.ticketremote_activation_history.count(),history, 'A070');
            eq(ctx.db.ticketremote_ticket_switch_anchor.count(),switches, 'A071');
            const after=must(ctx.db.ticketremote_ticket_switch_anchor.id.find(anchor.id));
            eq([after.currentView,after.latestUnactivatedProofActionId,after.updatedAt],[anchor.currentView,anchor.latestUnactivatedProofActionId,anchor.updatedAt], 'A072');
            eq(idle_fixture_actions(ctx,ticket)[0].status,'succeeded', 'A073');
            ok(ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,'pixel',action))===null, 'A074');
            break;
        }
        case 'conflict-code':case 'conflict-reauth':{
            const code=which==='conflict-code';
            idle_fixture_conflict(ctx,ticket,code,true,clock);
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            ok(idle_fixture_row(ctx,ticket).actionId==='', 'A075');
            eq(idle_fixture_actions(ctx,ticket)[0].reason,'idle_refresh_phone_busy', 'A076');
            idle_fixture_conflict(ctx,ticket,code,false,clock);
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            const action=idle_fixture_row(ctx,ticket).actionId;
            ok(action!=='', 'A077');
            idle_fixture_conflict(ctx,ticket,code,true,clock);
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_phone_busy', 'A078');
            ok(idle_fixture_row(ctx,ticket).startedAt==='', 'A079');
            idle_fixture_conflict(ctx,ticket,code,false,clock);
            idle_fixture_claim(ctx,ticket,action,'pc-fixture');
            break;
        }
        case 'blocked':case 'blocked-asleep':case 'blocked-busy':case 'blocked-queued':{
            const busy=which==='blocked-busy'||which==='blocked-queued';
            if(which==='blocked')ticketremote_owner_set_maintenance(ctx,{ticketId:ticket,paused:true});
            else if(which==='blocked-asleep'){
                const row=must(ctx.db.ticketremote_stream_desired_state.id.find(phoneId(ticket,'pixel')));
                ctx.db.ticketremote_stream_desired_state.id.update({...row,coldRestartPhase:'asleep'});
            }else if(which==='blocked-busy')pendingAction(ctx,ticket,'pixel','other','open_latest_unactivated','fixture',clock);
            else queueIntent(ctx,ticket,'pixel','queued','user@example.invalid',clock,{kind:'ticket_action_v3',target:'open_latest_unactivated',source:'browser_button',reason:'user_request',attempt:'',expectedContext:'pc-fixture:1',schedule:''});
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            const actions=idle_fixture_actions(ctx,ticket),refresh=must(actions.find(row=>row.target==='refresh_current_ticket'));
            eq(refresh.reason,busy?'idle_refresh_phone_busy':'idle_refresh_blocked', 'A080');
            eq(refresh.status,'failed', 'A081');
            ok(idle_fixture_row(ctx,ticket).actionId==='', 'A082');
            eq(idle_fixture_row(ctx,ticket).nextDueMs,ms+30n*60000n, 'A083');
            ticketremote_owner_set_maintenance(ctx,{ticketId:ticket,paused:false});
            reconcileIdle(ctx,ticket,'pixel',addMillis(clock,1n));
            eq(idle_fixture_actions(ctx,ticket).length,actions.length, 'A084');
            break;
        }
        case 'callback':{
            eq(failure(()=>ticketremote_scheduled_idle_ticket_refresh(ctx,{arg:idle_fixture_row(ctx,ticket)})),'internal role required', 'A085');
            idle_fixture_due(ctx,ticket,ms+1500n,ms+1500n);
            break;
        }
        case 'callback-assert':{
            const row=idle_fixture_row(ctx,'idle-callback');
            if(row.actionId==='')throw new SenderError('fixture_waiting');
            eq(idle_fixture_actions(ctx,'idle-callback').length,1, 'A086');
            eq(row.nextDueMs,row.idleSinceMs+70n*60000n, 'A087');
            ok(row.nextDueMs>ms, 'A088');
            break;
        }
        case 'restart':{
            // It fires only after restart and skips missed deadlines to a future slot.
            idle_fixture_due(ctx,ticket,ms-65n*60000n,ms+10000n);
            break;
        }
        case 'restart-assert':{
            const actions=idle_fixture_actions(ctx,'idle-restart');
            const row=ctx.db.ticketremote_idle_ticket_refresh.phoneId.find(phoneId('idle-restart','pixel'));
            if(!row)throw new SenderError(`fixture_restart_timer_missing_backend_${!!ctx.db.ticketremote_phone_backend.id.find(phoneId('idle-restart','pixel'))}_actions_${actions.length}_all_timers_${ctx.db.ticketremote_idle_ticket_refresh.count()}`);
            if(actions.length===0)throw new SenderError('fixture_waiting');
            eq(actions.length,1, 'A089');
            eq(actions[0].reason,'idle_refresh_missed_cycle', 'A090');
            eq(actions[0].status,'failed', 'A091');
            ok(row.actionId==='', 'A092');
            eq(row.nextDueMs,row.idleSinceMs+130n*60000n, 'A093');
            ok(row.nextDueMs>ms, 'A094');
            break;
        }
        default:throw new SenderError('fixture_case_unknown');
    }
});
'''


def main():
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="ticket-idle-refresh-test-") as temporary:
        directory = Path(temporary)
        cli = ["spacetime", f"--config-path={directory / 'cli.toml'}"]
        module = stage_typescript_module(SOURCE, directory / "module")
        auth = module / "src/auth.ts"
        auth.write_text(replace_function(replace_function(auth.read_text(), "requireService", ""),
                                         "clientEmail", '\n return "user@example.invalid";\n'))
        service = module / "src/service.ts"
        service.write_text(replace_function(service.read_text(), "identity_connected", ""))
        # Expose only the real explicit-clock focus owner in this disposable copy.
        focus = module / "src/phone_reports.ts"
        focus.write_text(focus.read_text() + "\nexport {upsertViewerFocus};\n")
        # The original Rust fixture called its history-only cleanup macro. Reuse
        # the current history cleanup body, leaving retained commands untouched.
        cleanup = module / "src/cleanup.ts"
        source = cleanup.read_text()
        history_start = source.index("  for(const name of ['ticketremote_control_code_request'")
        history_end = source.index("  const receipts=", history_start)
        source += ("\nexport function fixturePurgeTicketHistory(ctx:Context,ticketId:string,clock:string,limit:number){\n"
                   " const ticket={id:cleanTicket(ticketId)},bound=canonicalTime(clock);let deleted=0;\n"
                   + source[history_start:history_end] + " return deleted;\n}\n")
        cleanup.write_text(source)
        index = module / "src/index.ts"
        index.write_text(index.read_text() + FIXTURE)
        run([*cli, "build", "--module-path", str(module)], cwd=directory)
        bundle = directory / "idle-fixture.js"
        shutil.copy2(module / "dist/bundle.js", bundle)
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        server_url = f"http://127.0.0.1:{port}"
        args = ["--server", server_url, "--no-config", "--yes"]
        server = None
        with (directory / "server.log").open("w") as log:
            def start():
                process = subprocess.Popen([*cli, "start", "--listen-addr", f"127.0.0.1:{port}",
                    "--data-dir", str(directory / "data"), "--jwt-pub-key-path", str(directory / "id_ecdsa.pub"),
                    "--jwt-priv-key-path", str(directory / "id_ecdsa"), "--non-interactive"], stdout=log, stderr=log)
                for _ in range(100):
                    try:
                        urllib.request.urlopen(server_url + "/v1/ping", timeout=1).close()
                        return process
                    except OSError:
                        if process.poll() is not None:
                            raise RuntimeError((directory / "server.log").read_text())
                        time.sleep(.1)
                process.terminate()
                process.wait(timeout=10)
                raise RuntimeError("Local fixture server did not become ready")

            def stop():
                if server is not None:
                    server.terminate()
                    try:
                        server.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        server.kill()
                        server.wait()

            def case(name, poll=False):
                command = [*cli, "call", *args, "idle-fixture", "fixture_idle_case", name]
                if poll:
                    deadline = time.monotonic() + 15
                    while True:
                        result = subprocess.run(command, cwd=directory, capture_output=True, text=True)
                        output = result.stdout + result.stderr
                        if not result.returncode:
                            break
                        if "fixture_waiting" not in output or time.monotonic() >= deadline:
                            raise RuntimeError(output)
                        time.sleep(.2)
                else:
                    run(command, cwd=directory)
                print(f"PASS {name}", flush=True)

            try:
                server = start()
                run([*cli, "publish", *args, "--js-path", str(bundle), "--delete-data=never", "idle-fixture"], cwd=directory)
                for name in ("pending-recovery", "ordinary-late", "registration-late", "open-registration-late", "scheduled-late",
                             "ordinary-purged", "ordinary-batch", "ordinary-action-purged", "ordinary-reused",
                             "cadence", "presence", "cancel", "cancel-purged", "expired", "late-success", "history-purged", "claim",
                             "conflict-code", "conflict-reauth", "blocked", "blocked-asleep", "blocked-busy", "blocked-queued", "callback"):
                    case(name)
                case("callback-assert", poll=True)
                case("restart")
                # Reducer acknowledgement precedes disk confirmation. Observe
                # the actual saved seed before deliberately killing the server.
                deadline = time.monotonic() + 5
                while True:
                    saved = run([*cli, "sql", *args, "--confirmed", "true", "idle-fixture",
                                 "SELECT * FROM ticketremote_idle_ticket_refresh WHERE ticketId = 'idle-restart'"], cwd=directory)
                    if "idle-restart" in saved:
                        break
                    assert time.monotonic() < deadline, "Fixture seed was not confirmed before restart"
                    time.sleep(.1)
                stop()
                time.sleep(10)
                server = start()
                case("restart-assert", poll=True)
                case("callback-assert")
            except Exception:
                logs = subprocess.run([*cli, "logs", "--server", server_url, "--no-config",
                                       "--num-lines", "12", "idle-fixture"], cwd=directory, capture_output=True, text=True)
                print(logs.stdout, flush=True)
                raise
            finally:
                stop()


if __name__ == "__main__":
    main()
