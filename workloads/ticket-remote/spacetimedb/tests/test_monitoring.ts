import {t} from 'spacetimedb/server';
import {db,type Context} from './schema';
import {phoneId} from './primitives';
import {ticketremote_service_bootstrap} from './service';
import {ticketremote_set_monitoring,ticketremote_report_monitoring,ticketremote_set_push_subscription,ticketremote_claim_push_delivery,ticketremote_finish_push_delivery,checkMonitoringDue} from './monitoring';

function ok(value:boolean,label:string){if(!value)throw Error('monitor_fixture:'+label);}
export const fixture_monitoring=db.reducer({name:t.string()},(ctx,{name})=>{
  const ticket=`monitor-${name}`,id=phoneId(ticket,'pixel'),start=ctx.timestamp.microsSinceUnixEpoch/1000n;
  // Change only the reducer clock; writes still use the real transactional DB.
  const at=(clock:bigint):Context=>new Proxy(ctx,{get:(target,key)=>key==='timestamp'?{microsSinceUnixEpoch:clock*1000n}:Reflect.get(target,key,target)});
  ticketremote_service_bootstrap(ctx,{ticketId:ticket,displayName:'Fixture',adminEmail:'user@example.invalid',phoneBackendId:'pixel',phoneBaseUrl:'http://127.0.0.1:9',phoneAttachName:'fixture',authIssuer:'https://example.test',authAudience:'fixture'});
  ctx.db.ticketremote_phone_control_state.insert({id,ticketId:ticket,backendId:'pixel',sessionId:'monitor-session',sessionGeneration:1n,contextRevision:'monitor-session:1',observationSequence:1n,view:'unknown',ready:false,busy:false,reason:'fixture',leftBasisPoints:0,topBasisPoints:0,rightBasisPoints:0,bottomBasisPoints:0,observedAt:'',expiresAt:'',updatedAt:'',clockAt:''});
  ticketremote_set_monitoring(ctx,{ticketId:ticket,actorEmail:'user@example.invalid',enabled:true});
  ticketremote_set_push_subscription(ctx,{ticketId:ticket,email:'user@example.invalid',endpoint:'https://example.invalid/synthetic',p256dh:'a'.repeat(87),auth:'b'.repeat(22),enabled:true});
  const health=()=>ctx.db.ticketremote_monitoring_health.id.find(id)!;
  const deliveries=()=>Array.from(ctx.db.ticketremote_push_delivery.ticketId.filter(ticket));
  let sequence=0n;
  const report=(offset:bigint,status:string,reason:string)=>ticketremote_report_monitoring(at(start+offset),{ticketId:ticket,backendId:'pixel',epoch:health().epoch,sessionId:'monitor-session',sequence:++sequence,status,reason,observedAtMs:start+offset});
  const claim=(offset:bigint,deliveryId:string)=>ticketremote_claim_push_delivery(at(start+offset),{ticketId:ticket,deliveryId,claimId:'fixture-claim'});
  const finish=(offset:bigint,deliveryId:string)=>ticketremote_finish_push_delivery(at(start+offset),{ticketId:ticket,deliveryId,claimId:'fixture-claim',outcome:'sent'});
  if(['unknown','busy','capture_unavailable'].includes(name)){
    const status=name==='capture_unavailable'?'unavailable':'not_ready';
    report(0n,status,name);report(300000n,status,name);
    ok(health().status==='unavailable','uncertain_status');ok(!health().incidentId,'uncertain_has_no_incident');ok(deliveries().length===0,'uncertain_no_push');
    report(301000n,'ready','ticket_detail_unused');ok(deliveries().length===0,'uncertain_no_recovery');
  }else if(name==='overdue'){
    checkMonitoringDue(ctx,ticket,start+600000n);
    ok(health().status==='unavailable'&&health().reason==='observation_overdue','overdue_status');
    ok(!health().incidentId&&deliveries().length===0,'overdue_no_push');
  }else if(['login','blocked','ticket_list'].includes(name)){
    report(0n,'not_ready',name);ok(deliveries().length===0,'first_check_quiet');
    report(300000n,'not_ready',name);ok(deliveries().length===1,'confirmed_one_push');
    const first=deliveries()[0];claim(300000n,first.id);finish(300001n,first.id);
    report(315000n,'not_ready',name);ok(deliveries().length===1,'repeat_deduplicated');
    report(330000n,'not_ready','busy');ok(health().status==='unavailable','busy_not_ready');
    report(345000n,'not_ready',name==='login'?'blocked':'login');report(645000n,'not_ready',name==='login'?'blocked':'login');
    ok(deliveries().length===1&&deliveries()[0].id===first.id,'ongoing_incident_no_second_warning');
    report(646000n,'ready','ticket_detail_activated');ok(deliveries().length===0,'ready_no_recovery');
    report(647000n,'not_ready',name);report(947000n,'not_ready',name);
    ok(deliveries().length===1&&deliveries()[0].id!==first.id,'new_confirmed_incident_can_warn');
  }else if(name==='final-claim-expired'){
    report(0n,'not_ready','login');report(300000n,'not_ready','login');
    const delivery=deliveries()[0],read=()=>ctx.db.ticketremote_push_delivery.id.find(delivery.id)!;
    claim(300000n,delivery.id);
    checkMonitoringDue(ctx,ticket,start+360000n);
    ok(read().status==='sending'&&read().attempts===1,'lost_first_attempt_still_retryable');
    claim(360000n,delivery.id);claim(420000n,delivery.id);
    checkMonitoringDue(ctx,ticket,start+479999n);
    ok(read().status==='sending'&&read().attempts===3,'final_lease_is_still_valid');
    checkMonitoringDue(ctx,ticket,start+480000n);
    ok(read().status==='failed'&&!read().claimId&&read().claimUntilMs===0n,'expired_final_claim_closed');
    finish(480001n,delivery.id);
    report(480002n,'not_ready','login');checkMonitoringDue(ctx,ticket,start+480003n);
    ok(deliveries().length===1&&read().status==='failed'&&read().attempts===3&&!health().alertSent,'no_late_success_or_duplicate_alert');
    report(480004n,'ready','ticket_detail_unused');
    ok(deliveries().length===0,'recovered_incident_cleans_terminal_record');
  }else throw Error('unknown_fixture');
});
