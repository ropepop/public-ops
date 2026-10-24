#!/usr/bin/env python3
"""Exercise monitoring reducers in a disposable loopback database; never a phone or push provider."""
import os
from pathlib import Path
import runpy
import socket
import subprocess
import tempfile
import time
import urllib.request

SOURCE = Path(__file__).resolve().parents[1]
HELPERS = runpy.run_path(str(SOURCE.parent / "scripts/test-action-statistics.py"))
run = HELPERS["run"]

FIXTURE = r'''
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
  ticketremote_set_push_subscription(ctx,{ticketId:ticket,email:'user@example.invalid',endpoint:'https://web.push.apple.com/synthetic',p256dh:'a'.repeat(87),auth:'b'.repeat(22),enabled:true});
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
  }else if(name==='late-ready'){
    report(0n,'not_ready','login');report(300000n,'not_ready','login');const delivery=deliveries()[0];claim(300000n,delivery.id);
    report(300001n,'ready','ticket_detail_unused');finish(300002n,delivery.id);
    ok(deliveries().length===0,'late_receipt_no_recovery');
  }else if(name==='legacy'){
    const subscription=Array.from(ctx.db.ticketremote_push_subscription.ticketEmail.filter(ticket))[0];
    for(const reason of ['ticket_ready','unknown','busy','capture_unavailable','observation_overdue']){
      const ready=reason==='ticket_ready';
      ctx.db.ticketremote_monitoring_health.id.update({...health(),status:ready?'ready':reason==='unknown'||reason==='busy'?'not_ready':'unavailable',reason:ready?'ticket_detail_unused':reason,incidentId:'legacy',alertSent:false});
      for(const status of ['pending','sending']){
        const delivery={id:`legacy-${reason}-${status}`,ticketId:ticket,subscriptionId:subscription.id,incidentId:'legacy',kind:ready?'recovery':'problem',reason,status,attempts:status==='sending'?1:0,nextAttemptAtMs:0n,claimId:'fixture-claim',claimUntilMs:start+60000n,expiresAtMs:start+600000n};
        ctx.db.ticketremote_push_delivery.insert(delivery);
        if(status==='pending')claim(0n,delivery.id);else finish(0n,delivery.id);
        ok(!ctx.db.ticketremote_push_delivery.id.find(delivery.id),'legacy_delivery_cancelled');
        ctx.db.ticketremote_push_delivery.insert({...delivery,id:`tick-${reason}-${status}`});
      }
      checkMonitoringDue(ctx,ticket,start);
      ok(deliveries().length===0,'maintenance_cancels_legacy_delivery');
    }
    report(0n,'not_ready','login');report(300000n,'not_ready','login');
    ok(deliveries().length===1&&deliveries()[0].reason==='login','confirmed_problem_after_legacy_cleanup');
  }else throw Error('unknown_fixture');
});
'''


def main():
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="ticket-monitoring-test-") as temporary:
        directory = Path(temporary)
        cli = ["spacetime", f"--config-path={directory / 'cli.toml'}"]
        module = HELPERS["stage_typescript_module"](SOURCE, directory / "module")
        auth = module / "src/auth.ts"
        auth.write_text(HELPERS["replace_function"](auth.read_text(), "requireService", ""))
        service = module / "src/service.ts"
        service.write_text(HELPERS["replace_function"](service.read_text(), "identity_connected", ""))
        index = module / "src/index.ts"
        index.write_text(index.read_text() + "\nexport {fixture_monitoring} from './fixture_monitoring';\n")
        (module / "src/fixture_monitoring.ts").write_text(FIXTURE)
        # Optional baseline proof changes only this disposable module copy.
        if os.environ.get("TICKET_MONITORING_BASELINE") == "1":
            original = subprocess.check_output(["git", "show", "HEAD:workloads/ticket-remote/spacetimedb/src/monitoring.ts"], cwd=SOURCE, text=True)
            (module / "src/monitoring.ts").write_text(original)
        run([*cli, "build", "--module-path", str(module)], cwd=directory)
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        url = f"http://127.0.0.1:{port}"
        with (directory / "server.log").open("w") as log:
            server = subprocess.Popen([*cli, "start", "--listen-addr", f"127.0.0.1:{port}", "--data-dir", str(directory / "data"), "--jwt-pub-key-path", str(directory / "id_ecdsa.pub"), "--jwt-priv-key-path", str(directory / "id_ecdsa"), "--in-memory", "--non-interactive"], stdout=log, stderr=log)
            try:
                for _ in range(100):
                    try:
                        urllib.request.urlopen(url + "/v1/ping", timeout=1).close()
                        break
                    except OSError:
                        if server.poll() is not None:
                            raise RuntimeError((directory / "server.log").read_text())
                        time.sleep(.1)
                else:
                    raise RuntimeError("Disposable database did not start")
                args = ["--server", url, "--no-config", "--yes"]
                run([*cli, "publish", *args, "--js-path", str(module / "dist/bundle.js"), "--delete-data=never", "monitor-fixture"], cwd=directory)
                for name in ("unknown", "busy", "capture_unavailable", "overdue", "login", "blocked", "ticket_list", "late-ready", "legacy"):
                    run([*cli, "call", *args, "monitor-fixture", "fixture_monitoring", name], cwd=directory)
                    print(f"PASS monitoring {name}", flush=True)
            except Exception:
                print(run([*cli, "logs", "--server", url, "--no-config", "--num-lines", "12", "monitor-fixture"], cwd=directory), flush=True)
                raise
            finally:
                server.terminate()
                try:
                    server.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait()


if __name__ == "__main__":
    main()
