import {SenderError,ScheduleAt,t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {now,parseMicros,parseMillis,addMillis,phoneId,actionId} from './primitives';
import {ticketremote_service_bootstrap} from './service';
import {runActivationRefresh} from './activation_refresh';
import {requestAction} from './action_state';
import {ticketremote_finalize_ticket_action_v3,ticketremote_complete_activation_refresh} from './finalization';
import {actionCommandId} from './action_records';
import {cleanupExpired} from './cleanup';
import {reconcileIdle,ticketremote_begin_idle_ticket_refresh} from './idle_refresh';
function ok(value:boolean,label=''){if(!value)throw Error('idle_fixture_assert:'+label);}
function encoded(value:unknown){return JSON.stringify(value,(_key,value)=>typeof value==='bigint'?{fixtureBigInt:value.toString()}:value);}
function eq(left:unknown,right:unknown,label=''){if(encoded(left)!==encoded(right))throw new SenderError('idle_fixture_equal:'+label);}
function must<T>(value:T|undefined|null):T{if(value===undefined||value===null)throw Error('idle_fixture_missing');return value;}
function denied(action:()=>void){try{action();return false;}catch(error){if(!(error instanceof SenderError))throw error;return true;}}
function failure(action:()=>void){try{action();}catch(error){if(!(error instanceof SenderError))throw error;return error.message;}throw Error('idle_fixture_expected_error');}

function idle_fixture_seed(ctx:Context,ticket:string){
    ticketremote_service_bootstrap(ctx,{ticketId:ticket,displayName:'Idle fixture',adminEmail:'user@example.invalid',
        phoneBackendId:'pixel',phoneBaseUrl:'http://127.0.0.1:9',phoneAttachName:'fixture',authIssuer:'https://example.test',authAudience:'fixture'});
    const clock=now(ctx),table=ctx.db.ticketremote_phone_control_state;
    const row={id:phoneId(ticket,'pixel'),ticketId:ticket,backendId:'pixel',sessionId:'pc-fixture',sessionGeneration:1n,
        contextRevision:'pc-fixture:1',observationSequence:1n,view:'unactivated_detail',ready:true,busy:false,reason:'',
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
function idle_fixture_finish(ctx:Context,ticket:string,action:string,view:string,clock:string){
    ticketremote_finalize_ticket_action_v3(ctx,{ticketId:ticket,backendId:'pixel',commandId:actionCommandId(ticket,'pixel',action),
        actionId:action,target:'refresh_current_ticket',status:'succeeded',phase:'complete',currentView:view,
        streamEpoch:'1',frameSequence:'1',reason:'ticket_action_current_ticket_refreshed',completedAt:clock,attemptId:'',interactionRevision:action,activationRevision:'',
        hasSliderRegion:false,leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,nowArg:clock});
    eq(must(ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket,'pixel',action))).reason,'ticket_action_current_ticket_refreshed', 'A001');
}
function selection(ctx:Context,ticket:string){return must(ctx.db.ticketremote_activation_ticket_refresh.id.find(phoneId(ticket,'pixel')));}
function requested(ctx:Context,ticket:string,id:string,target:string,clock:string){
    const attempt=target==='open_latest_and_register'?id:'';
    requestAction(ctx,3,ticket,'pixel',id,target,'browser_button','user_request',attempt,'','','user@example.invalid',clock);
    const command=must(ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,'pixel',id)));
    return (status:string,at:string,received=at)=>ticketremote_finalize_ticket_action_v3(ctx,{
        ticketId:ticket,backendId:'pixel',commandId:command.id,actionId:id,target,status,
        phase:status==='succeeded'?(attempt?'activation_proven':'complete'):'failed',
        currentView:status==='succeeded'?(attempt?'activated_current':'latest_unactivated'):'unknown',
        streamEpoch:'7',frameSequence:'17',reason:attempt?'ticket_action_registered':'ticket_action_target_visible',
        completedAt:at,attemptId:attempt,interactionRevision:id,activationRevision:attempt&&status==='succeeded'?'proof-'+id:'',
        hasSliderRegion:false,leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,nowArg:received});
}
function register(ctx:Context,ticket:string,id:string,clock:string){
    const finish=requested(ctx,ticket,id,'open_latest_and_register',clock);
    finish('succeeded',clock);return finish;
}
function completePreparation(ctx:Context,ticket:string,id:string,attempt:string,completedAt:string,startedObservation:bigint,readyObservation:bigint,received=completedAt){
    // The real reducer obtains its receipt time from the database. Move only this disposable clock.
    const timed=new Proxy(ctx,{get(target,key){
        if(key==='timestamp')return {microsSinceUnixEpoch:parseMicros(received)};
        const value=Reflect.get(target,key,target);return typeof value==='function'?value.bind(target):value;
    }});
    ticketremote_complete_activation_refresh(timed,{ticketId:ticket,backendId:'pixel',commandId:actionCommandId(ticket,'pixel',id),
        actionId:id,attemptId:attempt,activationRevision:'proof-'+attempt,completedAt,startedObservation,readyObservation});
}
export const fixture_idle_case=db.reducer({case:t.string()},(ctx,{case:which})=>{
    const ticket=`idle-${which}`,clock=now(ctx),ms=parseMillis(clock);
    idle_fixture_seed(ctx,ticket);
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
                eq([action.status,action.reason],['failed','ticket_action_recovery_pending'],'pending_navigation_rejected');
            }
            for(let n=0;n<3;n++){
                const request='blocked-slider-'+n;
                requestAction(ctx,3,ticket,'pixel',request,'register_current','browser_slider','user_request',request,'pc-fixture:1','','user@example.invalid',clock);
                const action=must(ctx.db.ticketremote_ticket_action_v3.id.find(actionId(ticket,'pixel',request)));
                eq([action.status,action.reason],['failed','ticket_action_recovery_pending'],'blocked_slider_before_dispatch');
            }
            eq(commands(),beforeCommands,'uncertain prior input produced a second command');
            eq(limits(),beforeLimits,'uncertain prior input consumed quota');
            const refused=Array.from(ctx.db.ticketremote_activation_history.iter()).filter(row=>row.ticketId===ticket && row.flow==='manual_slider');
            eq(refused.map(row=>[row.outcome,row.occurrenceCount]),[['rejected',3]],'refused actions counted once');
            break;
        }
        case 'renew-ack-lost':{
            register(ctx,ticket,'ride',addMillis(clock,-40n*60000n));
            runActivationRefresh(ctx,ticket,'pixel',clock);const id=selection(ctx,ticket).actionId;
            idle_fixture_claim(ctx,ticket,id,'pc-fixture');
            completePreparation(ctx,ticket,id,'ride',clock,50000000000000001n,50000000000001003n);
            const late=addMillis(clock,7n*3600000n);
            cleanupExpired(ctx,ticket,late,500);
            const key=actionId(ticket,'pixel',id);
            ok(!ctx.db.ticketremote_activation_refresh_receipt.id.find(key)&&!ctx.db.ticketremote_ticket_action_v3.id.find(key),'retention cleanup');
            completePreparation(ctx,ticket,id,'ride',clock,50000000000000001n,50000000000001003n,late);
            ok(denied(()=>completePreparation(ctx,ticket,id,'ride',clock,50000000000000002n,50000000000001003n,late)),'aged conflict');
            ok(!ctx.db.ticketremote_activation_refresh_receipt.id.find(key)&&!ctx.db.ticketremote_ticket_action_v3.id.find(key),'lost ack does not recreate history');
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
        case 'claim':{
            eq(failure(()=>requestAction(ctx,3,ticket,'pixel','public-refresh','refresh_current_ticket','browser_button','user_request','','pc-fixture:1','','user@example.invalid',clock)),'invalid_ticket_action_target', 'A059');
            idle_fixture_due(ctx,ticket,ms,ms+60000n);
            reconcileIdle(ctx,ticket,'pixel',clock);
            const action=idle_fixture_row(ctx,ticket).actionId;
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'old-session')),'phone_control_session_changed', 'A060');
            idle_fixture_claim(ctx,ticket,action,'pc-fixture');
            const command=must(ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,'pixel',action)));
            eq(parseMillis(command.expiresAt),ms+10n*60000n, 'A065');
            eq(failure(()=>idle_fixture_claim(ctx,ticket,action,'pc-fixture')),'idle_refresh_already_started', 'A066');
            const previous = ctx.db.ticketremote_activation_history.count();
            idle_fixture_finish(ctx,ticket,action,'activated_current',clock);
            idle_fixture_finish(ctx,ticket,action,'activated_current',clock);
            eq(ctx.db.ticketremote_activation_history.count(),previous,'idle cannot activate');
            eq(idle_fixture_actions(ctx,ticket)[0].status,'succeeded', 'A073');
            ok(ctx.db.ticketremote_stream_command.id.find(actionCommandId(ticket,'pixel',action))===null, 'A074');
            break;
        }
        default:throw new SenderError('fixture_case_unknown');
    }
});
