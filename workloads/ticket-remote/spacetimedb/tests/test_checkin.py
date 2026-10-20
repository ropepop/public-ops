#!/usr/bin/env python3
"""Real database transactions, views and timers; disposable loopback service only."""
import concurrent.futures
import json
from pathlib import Path
import runpy
import shutil
import socket
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request

SOURCE = Path(__file__).resolve().parents[1]
HELPERS = runpy.run_path(str(SOURCE.parent / 'scripts/test-action-statistics.py'))
PRIVATE = ('stream_desired_state', 'stream_viewer_focus', 'phone_current_report', 'relay_current_report')
FIXTURE = r'''
import {clientEmail,upsertMemberIdentity} from './auth';
import {memberId} from './primitives';
import {upsertDesiredState} from './stream';
import {expireCheckin,ticketremote_member_claim_checkin_notice,ticketremote_member_checkin_action_v2} from './checkin';
import {admitLimitEvent,refreshLimits} from './limits';

const fixtureAssert=(ok:boolean)=>{if(!ok)throw Error('fixture_assert');};
export const fixture_member=db.reducer({email:t.string(),role:t.string(),active:t.bool()},(ctx,{email,role,active})=>{
  const clock=now(ctx);ensureTicket(ctx,'fixture','Fixture',clock);
  const table=ctx.db.ticketremote_ticket_member,row={id:memberId('fixture',email),ticketId:'fixture',email,role,active,createdAt:clock,updatedAt:clock};
  if(table.id.find(row.id))table.id.update(row);else table.insert(row);
  upsertMemberIdentity(ctx,'fixture',email,clock);
});
export const fixture_seed=db.reducer(ctx=>{
  const clock=now(ctx);
  upsertViewerFocus(ctx,'fixture','pixel','private-session','user@example.invalid',true,clock);
  upsertDesiredState(ctx,'fixture','pixel',true,7,'fixture','rev','fixture',clock);
  upsertRelayReport(ctx,'fixture','pixel',7,'live','0','0','{}',clock);
});
export const fixture_age=db.reducer({email:t.string(),ageMs:t.i64()},(ctx,{email,ageMs})=>{
  const clock=ctx.timestamp.microsSinceUnixEpoch/1000n,table=ctx.db.ticketremote_train_checkin,row=table.id.find(memberId('fixture',email));
  if(!row)throw Error('fixture_checkin_missing');
  row.checkedInAtMs=clock-ageMs;row.activeUntilMs=row.checkedInAtMs+40n*60000n;row.historyUntilMs=row.checkedInAtMs+120n*60000n;
  table.id.update(row);
  // The actual expiry owner installs the next real scheduler boundary.
  expireCheckin(ctx,'fixture',email);
});
export const fixture_notice_due=db.reducer({email:t.string()},(ctx,{email})=>{
  const table=ctx.db.ticketremote_train_checkin_account,row=table.id.find(memberId('fixture',email));
  if(!row)throw Error('fixture_account_missing');
  row.noticeUntilMs=ctx.timestamp.microsSinceUnixEpoch/1000n;table.id.update(row);
});
export const fixture_age_assert=db.reducer({email:t.string(),ageMs:t.i64(),expectedStatus:t.string()},(ctx,{email,ageMs,expectedStatus})=>{
  fixture_age(ctx,{email,ageMs});
  // Assert in the same transaction; a one-ms boundary may pass before HTTP reads.
  fixtureAssert((ctx.db.ticketremote_train_checkin.id.find(memberId('fixture',email))?.status??'')===expectedStatus);
});
export const fixture_notice_boundary=db.reducer({email:t.string(),offsetMs:t.i64()},(ctx,{email,offsetMs})=>{
  const id=memberId('fixture',email),clock=ctx.timestamp.microsSinceUnixEpoch/1000n,table=ctx.db.ticketremote_train_checkin_account,row=table.id.find(id);
  if(!row)throw Error('fixture_account_missing');
  row.noticePageId='previous';row.noticeUntilMs=clock+offsetMs;table.id.update(row);
  ticketremote_member_claim_checkin_notice(ctx,{ticketId:'fixture',pageId:'boundary'});
  const saved=table.id.find(id);if(!saved)throw Error('fixture_account_missing');
  fixtureAssert(saved.noticePageId===(offsetMs>0n?'previous':'boundary'));
  fixtureAssert(saved.noticeUntilMs===clock+(offsetMs>0n?offsetMs:120n*60000n));
});
export const fixture_limit_policy=db.reducer({bypass:t.bool()},(ctx,{bypass})=>{
  const email=clientEmail(ctx,'fixture'),clock=now(ctx),config=refreshLimits(ctx,'fixture',email,clock);
  fixtureAssert(config.obeyLimits===!bypass&&config.canBypass===bypass&&config.effectiveLimited===!bypass);
  for(const kind of ['registration','control_code']){
    // The current five-code quota needs a sixth attempt to prove denial.
    for(let sequence=0;sequence<6;sequence++){
      const request=`limits-${bypass}-${kind}-${sequence}`,expected=bypass||sequence<(kind==='registration'?1:5);
      for(let replay=0;replay<2;replay++)fixtureAssert(admitLimitEvent(ctx,'fixture',email,kind,request,clock).allowed===expected);
    }
    const events=Array.from(ctx.db.ticketremote_member_limit_event.ticketEmailKindAt.filter(['fixture',email,kind])).filter(row=>row.counted===!bypass);
    fixtureAssert(events.length===(bypass?6:kind==='registration'?1:5));
  }
});
export const fixture_action_timing=db.reducer({operation:t.string(),requestId:t.string()},(ctx,{operation,requestId})=>{
  const id=memberId('fixture',clientEmail(ctx,'fixture')),before=ctx.db.ticketremote_train_checkin.id.find(id)!;
  ticketremote_member_checkin_action_v2(ctx,{ticketId:'fixture',requestId,expectedRevision:before.requestId,operation,direction:operation==='update'?'away_from_riga':'',carriage:0});
  const after=ctx.db.ticketremote_train_checkin.id.find(id)!;
  if(operation==='update')fixtureAssert(after.checkedInAtMs===before.checkedInAtMs&&after.activeUntilMs===before.activeUntilMs&&after.historyUntilMs===before.historyUntilMs);
  else if(operation==='renew'){
    const clock=ctx.timestamp.microsSinceUnixEpoch/1000n;
    fixtureAssert(after.direction===before.direction&&after.carriage===before.carriage&&after.checkedInAtMs===clock&&after.activeUntilMs===clock+2400000n&&after.historyUntilMs===clock+7200000n);
  }else fixtureAssert(after.historyUntilMs===before.historyUntilMs&&after.checkedInAtMs===before.checkedInAtMs&&after.activeUntilMs===before.activeUntilMs);
  fixtureAssert(after.requestId===requestId&&ctx.db.ticketremote_train_checkin_account.id.find(id)!.revision===requestId);
});
export const fixture_overdue_checkout=db.reducer(ctx=>{
  const id=memberId('fixture',clientEmail(ctx,'fixture')),table=ctx.db.ticketremote_train_checkin,row=table.id.find(id)!;
  row.activeUntilMs=ctx.timestamp.microsSinceUnixEpoch/1000n-4800001n;
  row.historyUntilMs=ctx.timestamp.microsSinceUnixEpoch/1000n-1n;table.id.update(row);
  ticketremote_member_checkin_action_v2(ctx,{ticketId:'fixture',requestId:'overdue-out',expectedRevision:row.requestId,operation:'check_out',direction:'',carriage:0});
  fixtureAssert(!table.id.find(id)&&ctx.db.ticketremote_train_checkin_account.id.find(id)!.revision==='overdue-out');
  fixtureAssert(Array.from(ctx.db.ticketremote_policy_boundary_timer.ticketSubject.filter(['fixture','checkin',clientEmail(ctx,'fixture')])).length===0);
});
export const fixture_no_phone_actions=db.reducer(ctx=>{
  fixtureAssert(Array.from(ctx.db.ticketremote_stream_command.iter()).length===0);
  fixtureAssert(Array.from(ctx.db.ticketremote_ticket_action_v3.iter()).length===0);
  fixtureAssert(Array.from(ctx.db.ticketremote_control_code_request.iter()).length===0);
  fixtureAssert(Array.from(ctx.db.ticketremote_ticket_action_v3_queued_intent.iter()).length===0);
});
'''


def main():
    with tempfile.TemporaryDirectory(prefix='ticket-checkin-test-') as temp:
        directory = Path(temp)
        cli = ['spacetime', f"--config-path={directory / 'cli.toml'}"]
        module = HELPERS['stage_typescript_module'](SOURCE, directory / 'module')
        auth = module / 'src/auth.ts'
        auth.write_text(HELPERS['replace_function'](auth.read_text(), 'clientEmail', '''
            const binding=Array.from(ctx.db.ticketremote_member_identity.byIdentity.filter(ctx.sender))[0];
            if(!binding)throw new SenderError('auth required');
            if(binding.ticketId!==ticket||!isMember(ctx,ticket,binding.email))throw new SenderError('membership_required');
            return binding.email;
        '''))
        service = module / 'src/service.ts'
        service.write_text(HELPERS['replace_function'](service.read_text(), 'identity_connected', ''))
        reports = module / 'src/phone_reports.ts'
        reports.write_text(reports.read_text() + FIXTURE)
        index = module / 'src/index.ts'
        index.write_text(index.read_text() + "\nexport {fixture_member,fixture_seed,fixture_age,fixture_notice_due,fixture_age_assert,fixture_notice_boundary,fixture_limit_policy,fixture_action_timing,fixture_overdue_checkout,fixture_no_phone_actions} from './phone_reports';\n")
        def build(source, name):
            HELPERS['run']([*cli, 'build', '--module-path', str(source)], cwd=directory)
            output = directory / name
            shutil.copy2(source / 'dist/bundle.js', output)
            return output
        current = build(module, 'private.js')
        # The same current TS owner supplies the previous public focus shape.
        # Upgrade must preserve its rows and add the real optional email default.
        compatibility = HELPERS['stage_typescript_module'](module, directory / 'compatibility')
        types = compatibility / 'src/types.ts'
        old_email = '  email:t.option(t.string()).default(undefined),\n'
        body = types.read_text()
        if body.count(old_email) != 1: raise RuntimeError('fixture focus email shape changed')
        types.write_text(body.replace(old_email, ''))
        reports = compatibility / 'src/phone_reports.ts'
        old_email = ',email:cleanEmail(email)'
        body = reports.read_text()
        if body.count(old_email) != 1: raise RuntimeError('fixture focus writer changed')
        reports.write_text(body.replace(old_email, ''))
        schema = compatibility / 'src/schema.ts'
        body = schema.read_text()
        for table in PRIVATE:
            old = f'"name":"ticketremote_{table}"'
            if body.count(old) != 1: raise RuntimeError('fixture private table shape changed: ' + table)
            body = body.replace(old, old + ',"public":true')
        schema.write_text(body)
        before = build(compatibility, 'compatibility.js')
        with socket.socket() as probe:
            probe.bind(('127.0.0.1', 0))
            port = probe.getsockname()[1]
        url = f'http://127.0.0.1:{port}'
        with (directory / 'server.log').open('w') as log:
            server = subprocess.Popen([*cli, 'start', '--listen-addr', f'127.0.0.1:{port}', '--data-dir', str(directory / 'data'), '--jwt-pub-key-path', str(directory / 'id_ecdsa.pub'), '--jwt-priv-key-path', str(directory / 'id_ecdsa'), '--non-interactive'], stdout=log, stderr=log)
            try:
                for _ in range(100):
                    try:
                        urllib.request.urlopen(url + '/v1/ping', timeout=1).close(); break
                    except OSError: time.sleep(.1)
                args = ['--server', url, '--no-config', '--yes']
                def publish(bundle):
                    HELPERS['run']([*cli, 'publish', *args, '--js-path', str(bundle), '--delete-data=never', 'checkin-fixture'], cwd=directory)
                def http(path, data=b'', token=None):
                    headers = {'Content-Type': 'application/json'}
                    if token: headers['Authorization'] = 'Bearer ' + token
                    with urllib.request.urlopen(urllib.request.Request(url + path, data=data, headers=headers), timeout=15) as response:
                        body = response.read()
                        return json.loads(body) if body else None
                def identity(): return http('/v1/identity')['token']
                def call(token, name, *values):
                    if callable(name): return name(token, *values)
                    return http('/v1/database/checkin-fixture/call/' + name, json.dumps(values).encode(), token)
                def sql(token, table):
                    return http('/v1/database/checkin-fixture/sql', ('SELECT * FROM ' + table).encode(), token)[0]['rows']
                def rejects(action, reason=None):
                    try: action()
                    except urllib.error.HTTPError as error:
                        if reason: assert reason in error.read().decode()
                        return
                    raise AssertionError('unexpected authorized operation')
                def own(token): return sql(token, 'ticketremote_member_checkin_v2')[0]
                def action(token, request, revision, operation, direction='', carriage=0):
                    return call(token, 'ticketremote_member_checkin_action_v2', 'fixture', request, revision, operation, direction, carriage)
                def save(token, ticket, request, revision, direction, carriage):
                    current = own(token) if sql(token, 'ticketremote_member_checkin_v2') else None
                    operation = 'update' if current and current[6] == 'active' else 'check_in'
                    return action(token, request, revision, operation, direction, carriage)
                def checkout(token, ticket, revision):
                    return action(token, revision + '-out', revision, 'check_out')
                def wave(*actions):
                    start = threading.Barrier(len(actions))
                    def run(action):
                        start.wait(timeout=5)
                        return action()
                    with concurrent.futures.ThreadPoolExecutor(len(actions)) as pool:
                        return list(pool.map(run, actions))
                publish(before)
                alice, bob, admin, outsider = [identity() for _ in range(4)]
                for token, email, role in [(alice, 'user@example.invalid', 'member'), (bob, 'user@example.invalid', 'member'), (admin, 'user@example.invalid', 'admin')]:
                    call(token, 'fixture_member', email, role, True)
                call(admin, 'fixture_seed')
                publish(current)
                for token in [alice, bob, outsider]:
                    for table in PRIVATE + ('train_checkin', 'train_checkin_account'):
                        rejects(lambda: sql(token, 'ticketremote_' + table))
                    assert sql(token, 'ticketremote_privileged_viewers') == []
                    assert sql(token, 'ticketremote_service_stream_desired_state') == []
                    assert sql(token, 'ticketremote_privileged_relay_report') == []
                    assert sql(token, 'ticketremote_service_phone_current_report') == []
                viewer = sql(admin, 'ticketremote_privileged_viewers')
                assert len(viewer) == 1 and viewer[0][7] == [1, []], viewer
                call(admin, 'fixture_seed')
                viewer = sql(admin, 'ticketremote_privileged_viewers')
                assert len(viewer) == 1 and viewer[0][7] == [0, 'user@example.invalid'], viewer
                assert sql(admin, 'ticketremote_service_stream_desired_state')[0][4] == 7
                for table in ('train_checkin', 'train_checkin_account'):
                    rejects(lambda: sql(admin, 'ticketremote_' + table))
                assert len(sql(alice, 'ticketremote_member_stream_state')[0]) == 5
                assert sql(outsider, 'ticketremote_member_checkin_groups') == []
                print('PASS data-preserving privacy cutover and role-filtered views', flush=True)
                checkin = save
                claim = 'ticketremote_member_claim_checkin_notice'
                call(alice, checkin, 'fixture', 'a1', '', 'towards_riga', 2)
                first = own(alice)
                call(alice, checkin, 'fixture', 'a1', '', 'towards_riga', 2)
                assert own(alice) == first
                call(alice, claim, 'fixture', 'own-only')
                assert own(alice)[7] == ''
                call(bob, claim, 'fixture', 'bob-page')
                assert own(bob)[7] == 'bob-page'
                call(bob, claim, 'fixture', 'bob-device-two')
                assert own(bob)[7] == 'bob-page'
                rejects(lambda: call(outsider, checkin, 'fixture', 'bad', '', 'towards_riga', 1))
                for direction, carriage in [('', 1), ('towards_riga', 5), ('invalid', 1)]:
                    rejects(lambda: call(alice, checkin, 'fixture', 'bad', 'a1', direction, carriage), 'checkin_invalid_selection')
                for request in ('', 'x' * 81, 'contains space', 'contains@sign'):
                    rejects(lambda: call(alice, checkin, 'fixture', request, 'a1', 'towards_riga', 1), 'checkin_invalid_request')
                    rejects(lambda: call(alice, claim, 'fixture', request), 'checkin_invalid_request')
                assert own(alice) == first
                print('PASS validation, safe retry, own-only notice exclusion and account cooldown', flush=True)
                call(alice, checkin, 'fixture', 'a2', 'a1', 'away_from_riga', 4)
                rejects(lambda: call(alice, checkin, 'fixture', 'a1', '', 'towards_riga', 2))
                assert len(sql(bob, 'ticketremote_member_checkin_groups')) == 1
                call(alice, checkout, 'fixture', 'a2')
                call(alice, checkout, 'fixture', 'a2')
                assert own(alice)[6] == 'checked_out'
                call(admin, claim, 'fixture', 'no-active')
                assert own(admin)[7] == ''
                print('PASS replacement, stale delivery rejection and early check-out history', flush=True)
                call(alice, checkin, 'fixture', 'a3', 'a2-out', 'towards_riga', 1)
                call(admin, 'fixture_age', 'user@example.invalid', 40 * 60000 - 1500)
                deadline = time.monotonic() + 8
                while own(alice)[6] != 'expired':
                    assert time.monotonic() < deadline, '40-minute timer failed'
                    time.sleep(.15)
                assert len(sql(bob, 'ticketremote_member_checkin_groups')) == 1
                call(admin, 'fixture_age', 'user@example.invalid', 120 * 60000 - 1500)
                deadline = time.monotonic() + 8
                while sql(bob, 'ticketremote_member_checkin_groups'):
                    assert time.monotonic() < deadline, '120-minute timer failed'
                    time.sleep(.15)
                assert own(alice)[1] == 'a3' and own(alice)[6] == ''
                call(alice, checkin, 'fixture', 'a3', 'a2-out', 'towards_riga', 1)
                assert sql(bob, 'ticketremote_member_checkin_groups') == []
                print('PASS scheduled expiry and purge without page activity; expired retries stay inert', flush=True)
                call(alice, checkin, 'fixture', 'a4', 'a3', 'towards_riga', 3)
                call(admin, 'fixture_notice_due', 'user@example.invalid')
                with concurrent.futures.ThreadPoolExecutor(2) as pool:
                    list(pool.map(lambda page: call(bob, claim, 'fixture', page), ['concurrent-one', 'concurrent-two']))
                assert own(bob)[7] in ('concurrent-one', 'concurrent-two')
                winner = own(bob)[7]
                call(bob, claim, 'fixture', 'late')
                assert own(bob)[7] == winner
                print('PASS concurrent notice claim and account-wide cooldown', flush=True)
                wave(
                    lambda: call(alice, checkin, 'fixture', 'a5', 'a4', 'away_from_riga', 4),
                    lambda: call(bob, checkin, 'fixture', 'b1', '', 'towards_riga', 2),
                    lambda: call(admin, checkin, 'fixture', 'c1', '', 'towards_riga', 2))
                groups = sql(alice, 'ticketremote_member_checkin_groups')
                assert {(row[1], row[2], row[3], row[4]) for row in groups} == {
                    ('away_from_riga', 4, 'active', 1), ('towards_riga', 2, 'active', 2)}
                for token, revision in [(alice, 'a5'), (bob, 'b1'), (admin, 'c1')]:
                    assert own(token)[0:2] == ['self', revision]
                    assert sorted(sql(token, 'ticketremote_member_checkin_groups')) == sorted(groups)
                    assert '@' not in json.dumps(sql(token, 'ticketremote_member_checkin') + groups)
                wave(
                    lambda: call(alice, checkin, 'fixture', 'a5', 'a4', 'away_from_riga', 4),
                    lambda: call(bob, checkin, 'fixture', 'b2', 'b1', 'away_from_riga', 3),
                    lambda: call(admin, checkout, 'fixture', 'c1'))
                assert {(row[1], row[2], row[3], row[4]) for row in sql(bob, 'ticketremote_member_checkin_groups')} == {
                    ('away_from_riga', 4, 'active', 1), ('away_from_riga', 3, 'active', 1),
                    ('towards_riga', 2, 'checked_out', 1)}
                print('PASS three synchronized identities: submit, replace, replay, checkout and identical anonymous totals', flush=True)
                def competing_replace(request):
                    try:
                        call(alice, checkin, 'fixture', request, 'a5', 'towards_riga', 1)
                        return True
                    except urllib.error.HTTPError as error:
                        assert 'checkin_changed' in error.read().decode()
                        return False
                assert sorted(wave(lambda: competing_replace('a6-one'), lambda: competing_replace('a6-two'))) == [False, True]
                revision = own(alice)[1]
                rejects(lambda: call(alice, checkout, 'fixture', 'a5'))
                for direction in ('towards_riga', 'away_from_riga'):
                    for carriage in range(1, 5):
                        request = f'choice-{direction}-{carriage}'
                        call(alice, checkin, 'fixture', request, revision, direction, carriage)
                        assert own(alice)[1:4] == [request, direction, carriage]
                        revision = request
                print('PASS all eight direction/carriage choices and malformed input rejection', flush=True)
                for age, expected in [(40 * 60000 - 1, 'active'), (40 * 60000, 'expired'),
                        (40 * 60000 + 1, 'expired'), (120 * 60000 - 1, 'expired'),
                        (120 * 60000, ''), (120 * 60000 + 1, '')]:
                    request = f'boundary-{age}'
                    call(alice, checkin, 'fixture', request, revision, 'towards_riga', 1)
                    call(admin, 'fixture_age_assert', 'user@example.invalid', age, expected)
                    revision = request
                for offset in (1, 0, -1):
                    call(admin, 'fixture_notice_boundary', 'user@example.invalid', offset)
                print('PASS competing revisions and exact before/at/after 40-minute expiry and 120-minute history/notice boundaries', flush=True)
                for token, email, role in [(alice, 'user@example.invalid', 'owner'), (bob, 'user@example.invalid', 'admin'), (admin, 'user@example.invalid', 'admin')]:
                    call(token, 'fixture_member', email, role, True)
                    call(token, 'ticketremote_member_set_limit_preference', 'fixture', False)
                    call(token, 'fixture_limit_policy', True)
                for token, email in [(bob, 'user@example.invalid'), (admin, 'user@example.invalid')]:
                    call(token, 'fixture_member', email, 'member', True)
                    rejects(lambda: call(token, 'ticketremote_member_set_limit_preference', 'fixture', False))
                    call(token, 'fixture_limit_policy', False)
                print('PASS three-account quota bypass, duplicate admission and enforced quotas after demotion', flush=True)
                for role in ('owner', 'admin'):
                    call(admin, 'fixture_member', 'user@example.invalid', role, True)
                    assert len(sql(admin, 'ticketremote_privileged_viewers')) == 1
                    assert sql(admin, 'ticketremote_service_stream_desired_state')[0][4] == 7
                call(admin, 'fixture_member', 'user@example.invalid', 'member', True)
                for table in ('privileged_viewers', 'service_stream_desired_state', 'privileged_relay_report', 'service_phone_current_report'):
                    assert sql(admin, 'ticketremote_' + table) == []
                call(admin, checkin, 'fixture', 'c2', 'c1-out', 'towards_riga', 4)
                assert own(admin)[1] == 'c2'
                call(alice, 'fixture_member', 'user@example.invalid', 'member', False)
                assert sql(alice, 'ticketremote_member_checkin') == []
                assert sql(alice, 'ticketremote_member_checkin_groups') == []
                rejects(lambda: call(alice, checkin, 'fixture', 'revoked', revision, 'towards_riga', 1))
                call(bob, 'fixture_member', 'user@example.invalid', 'member', False)
                assert {(row[1], row[2], row[3], row[4]) for row in sql(admin, 'ticketremote_member_checkin_groups')} == {
                    ('towards_riga', 4, 'active', 1)}
                rejects(lambda: call(admin, 'ticketremote_member_check_in', 'fixture', 'legacy', 'c2', 'towards_riga', 1), 'checkin_refresh_required')
                rejects(lambda: call(admin, 'ticketremote_member_check_out', 'fixture', 'c2'), 'checkin_refresh_required')
                rejects(lambda: action(admin, 'active-again', 'c2', 'check_in'), 'checkin_already_active')
                for operation in ('renew', 'check_out'):
                    rejects(lambda: action(admin, 'noncanonical', 'c2', operation, 'towards_riga', 1), 'checkin_invalid_selection')
                rejects(lambda: action(admin, 'bad-operation', 'c2', 'invalid'), 'checkin_invalid_operation')
                action(admin, 'partial-both', 'c2', 'update')
                assert own(admin)[1:4] == ['partial-both', '', 0]
                assert sql(admin, 'ticketremote_member_checkin')[0][6] == 'refresh_required'
                assert sql(admin, 'ticketremote_member_checkin_groups') == []
                assert sql(admin, 'ticketremote_member_checkin_groups_v2')[0][1:5] == ['', 0, 'active', 1]
                call(admin, 'fixture_action_timing', 'update', 'partial-direction')
                assert own(admin)[2:4] == ['away_from_riga', 0]
                call(admin, 'fixture_age', 'user@example.invalid', 60000)
                call(admin, 'fixture_action_timing', 'renew', 'partial-renew')
                renewed = own(admin)
                action(admin, 'partial-renew', 'partial-direction', 'renew')
                assert own(admin) == renewed
                rejects(lambda: action(admin, 'stale-update', 'partial-direction', 'update'), 'checkin_changed')
                call(admin, 'fixture_action_timing', 'check_out', 'partial-out')
                assert own(admin)[1:4] == ['partial-out', 'away_from_riga', 0] and own(admin)[6] == 'checked_out'
                rejects(lambda: action(admin, 'stale-renew', 'partial-renew', 'renew'), 'checkin_changed')
                for operation in ('update', 'renew'):
                    rejects(lambda: action(admin, 'inactive-' + operation, 'partial-out', operation), 'checkin_inactive')
                action(admin, 'inactive-out', 'partial-out', 'check_out')
                assert own(admin)[1] == 'inactive-out'
                call(admin, 'fixture_age', 'user@example.invalid', 7200000)
                action(admin, 'absent-out', 'inactive-out', 'check_out')
                assert own(admin)[1] == 'absent-out' and own(admin)[6] == ''
                action(admin, 'new-partial', 'absent-out', 'check_in')
                assert own(admin)[2:4] == ['', 0]
                def checkout_race(operation):
                    try:
                        action(admin, 'race-' + operation, 'new-partial', operation)
                        return True
                    except urllib.error.HTTPError as error:
                        assert 'checkin_changed' in error.read().decode()
                        return False
                assert sorted(wave(lambda: checkout_race('check_out'), lambda: checkout_race('renew'))) == [False, True]
                assert '@' not in json.dumps(sql(admin, 'ticketremote_member_checkin_v2') + sql(admin, 'ticketremote_member_checkin_groups_v2'))
                for legacy in ('ticketremote_member_check_in', 'ticketremote_member_check_out'):
                    values = ('fixture','legacy','', 'towards_riga',1) if legacy.endswith('check_in') else ('fixture','')
                    rejects(lambda: call(alice, legacy, *values), 'membership_required')
                print('PASS v2 partial states, canonical payloads, update/renew clocks, inactive checkout fencing, races and safe legacy rejection', flush=True)
                call(admin, 'fixture_overdue_checkout')
                call(admin, 'fixture_no_phone_actions')
                print('PASS owner/admin access, immediate demotion, ordinary check-in access and membership revocation', flush=True)
                print('PASS no check-in, notice, replacement or checkout created a phone command', flush=True)
            finally:
                server.terminate()
                try: server.wait(timeout=10)
                except subprocess.TimeoutExpired: server.kill(); server.wait()

if __name__ == '__main__': main()
