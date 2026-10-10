#!/usr/bin/env python3
"""Invitation authority against a disposable database; no live phone/auth/provider.

Only the temporary module's JWT payload reader/connection hook is replaced with
synthetic identities. Actual claim validation, reducers, views and transactions
remain production code. No production module or bindings are overwritten.
"""
import concurrent.futures
import datetime
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

SOURCE = Path(__file__).resolve().parents[1]
HELPERS = runpy.run_path(str(SOURCE.parent / 'scripts/test-action-statistics.py'))
TICKET = 'vivi-default'

def main():
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix='ticket-invitation-test-') as temporary:
        directory = Path(temporary)
        cli = ['spacetime', '--config-path', str(directory / 'cli.toml')]
        def build_fixture(input_source, module):
            shutil.copytree(input_source / 'src', module / 'src')
            for name in ('Cargo.toml', 'Cargo.lock'):
                shutil.copy2(input_source / name, module / name)
            source = (module / 'src/lib.rs').read_text()
            source = HELPERS['replace_function'](source, 'jwt_payload', '''
                let row = ctx.db.fixture_auth().identity().find(ctx.sender()).ok_or("auth required")?;
                serde_json::from_str(&row.payload).map_err(|_| "invalid fixture payload".into())
            ''')
            # Opaque local identities have no external JWT, but claim content still
            # passes the production issuer/audience/subject/role/email checks.
            source = source.replace('if !ctx.sender_auth().has_jwt() {', 'if ctx.db.fixture_auth().identity().find(ctx.sender()).is_none() {')
            source = HELPERS['replace_function'](source, 'identity_connected', '\n let _ = ctx; Ok(())\n')
            source += (SOURCE / 'test-fixtures/invitations.rs').read_text()
            (module / 'src/lib.rs').write_text(source)
            env = {**os.environ, 'CARGO_TARGET_DIR': str(SOURCE / 'target/invitation-fixture')}
            result = subprocess.run(['spacetime', 'build', '--module-path', str(module)], cwd=directory, env=env, capture_output=True, text=True)
            if result.returncode: raise RuntimeError(result.stdout + result.stderr)
            wasm = Path(env['CARGO_TARGET_DIR']) / 'wasm32-unknown-unknown/release/ticket_remote_spacetimedb.wasm'
            return wasm
        upgrade_from = os.environ.get('TICKET_ADMISSION_UPGRADE_FROM')
        wasm = build_fixture(Path(upgrade_from) if upgrade_from else SOURCE, directory / 'module')
        with socket.socket() as probe:
            probe.bind(('127.0.0.1', 0)); port = probe.getsockname()[1]
        url = f'http://127.0.0.1:{port}'
        with (directory / 'server.log').open('w') as log:
            server = subprocess.Popen(['spacetime', 'start', '--listen-addr', f'127.0.0.1:{port}', '--data-dir', str(directory / 'data'), '--non-interactive'], stdout=log, stderr=log)
            try:
                for _ in range(100):
                    try: urllib.request.urlopen(url + '/v1/ping', timeout=1).close(); break
                    except OSError: time.sleep(.1)
                HELPERS['run']([*cli, 'publish', '--server', url, '--no-config', '--yes', '--bin-path', str(wasm), '--delete-data=never', 'invitation-fixture'], cwd=directory)
                def http(path, data=b'', token=None):
                    headers = {'Content-Type':'application/json'}
                    if token: headers['Authorization'] = 'Bearer ' + token
                    with urllib.request.urlopen(urllib.request.Request(url + path, data=data, headers=headers), timeout=15) as response:
                        body = response.read(); return json.loads(body) if body else None
                def identity(): return http('/v1/identity')['token']
                def call(token, name, *args): return http('/v1/database/invitation-fixture/call/' + name, json.dumps(args).encode(), token)
                def sql(token, table):
                    result = http('/v1/database/invitation-fixture/sql', ('SELECT * FROM ' + table).encode(), token)[0]
                    # JSON column schema carries its name under algebraic product elements.
                    names = [field['name']['some'] if isinstance(field['name'], dict) else field['name'] for field in result['schema']['elements']]
                    return [dict(zip(names, row)) for row in result['rows']]
                def rejects(action, reason=None):
                    try: action()
                    except urllib.error.HTTPError as error:
                        body = error.read().decode()
                        if reason: assert reason in body, body
                        return False
                    raise AssertionError('unexpected authorized operation')
                service, owner, guest, other, outsider = [identity() for _ in range(5)]
                call(service, 'fixture_bind', 'service', '', '')
                call(service, 'ticketremote_service_bootstrap', TICKET, 'Fixture', 'user@example.invalid', 'pixel', 'http://127.0.0.1:9', 'fixture', 'https://example.test', 'fixture')
                report = sql(service, 'ticketremote_service_phone_current_report')[0]
                assert report['statusJson'] == '{}' and report['streamState'] == 'idle' and report['desiredActive'] is False
                call(owner, 'fixture_bind', 'member', 'user@example.invalid', '')
                collision_emails = ['user@example.invalid', 'user@example.invalid']
                collision_tokens = [identity(), identity()]
                for index, (email, token) in enumerate(zip(collision_emails, collision_tokens)):
                    call(service, 'fixture_manual_member', email)
                    call(token, 'fixture_bind', 'member', email, '')
                    for event in range(index + 1):
                        call(service, 'fixture_limit_event', email, f'collision-{index}-{event}', 31_000 if event == 0 else 0)
                def check_private_limits():
                    for token in [*collision_tokens, owner, guest, outsider, service]:
                        rejects(lambda: sql(token, 'ticketremote_member_limit_state'))
                    for index, (email, token) in enumerate(zip(collision_emails, collision_tokens)):
                        call(token, 'ticketremote_member_refresh_limit_state', TICKET)
                        limits = sql(token, 'ticketremote_member_limits')
                        assert len(limits) == 1, limits
                        assert limits[0]['id'] == f'{TICKET}:{hashlib.sha256(email.encode()).hexdigest()}:member-limits'
                        assert limits[0]['registrationCount'] == index + 1, limits
                    assert sql(outsider, 'ticketremote_member_limits') == []
                    first = sql(collision_tokens[0], 'ticketremote_member_limits')
                    call(collision_tokens[1], 'ticketremote_member_refresh_limit_state', TICKET)
                    assert sql(collision_tokens[0], 'ticketremote_member_limits') == first
                    call(service, 'fixture_deactivate', collision_emails[1])
                    assert sql(collision_tokens[1], 'ticketremote_member_limits') == []
                    assert sql(collision_tokens[0], 'ticketremote_member_limits') == first
                    print('PASS private per-account quota projection and colliding-account isolation', flush=True)
                if not upgrade_from:
                    check_private_limits()
                def create(name, days=3, minutes=15):
                    digest = hashlib.sha256(name.encode()).hexdigest()
                    call(service, 'ticketremote_create_invitation', TICKET, name, digest, name, 'user@example.invalid', days * 1440, minutes)
                    return digest
                def row(name): return next(v for v in sql(service, 'ticketremote_service_invitation') if v['id'] == name)
                def code_status(identifier, status, epoch='1', sequence='2', clock=''):
                    call(service, 'ticketremote_update_control_code_request', TICKET, identifier, status, 'fixture', '',
                         epoch, sequence, sequence, epoch if status == 'succeeded' else '0', sequence if status == 'succeeded' else '0',
                         'phone_visual_generated_with_close' if status == 'succeeded' else '', clock, False, clock)
                def stamp(offset=0):
                    return (datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(seconds=offset)).isoformat().replace('+00:00', 'Z')
                def code_row(identifier):
                    return next(v for v in sql(owner, 'ticketremote_control_code_request') if v['id'] == identifier)
                def acknowledge(token, identifier, session, epoch, sequence):
                    call(token, 'ticketremote_member_confirm_control_code_browser_capture', TICKET, 'pixel', session,
                         identifier, str(epoch), str(sequence), f'{epoch}:{sequence}', 'browser_capture_confirmed')
                # Reopening legacy invitations adds one stable alias without
                # changing their original capability, deadlines or usage.
                original = create('share-old')
                call(service, 'ticketremote_start_invitation', TICKET, original, 'share-session', False)
                call(service, 'ticketremote_reserve_invitation_stream', TICKET, 'share-old', 'share-session', 1, False)
                before_share = row('share-old')
                call(service, 'ticketremote_share_invitation', TICKET, 'share-old', 'user@example.invalid', '01234567')
                shared = row('share-old')
                alias = hashlib.sha256(b'01234567').hexdigest()
                assert shared['shareCode'] == [0, '01234567'] and shared['shareTokenHash'] == [0, alias]
                assert {k:v for k,v in shared.items() if k not in ('shareCode','shareTokenHash')} == {k:v for k,v in before_share.items() if k not in ('shareCode','shareTokenHash')}
                call(service, 'ticketremote_share_invitation', TICKET, 'share-old', 'user@example.invalid', '87654321')
                assert row('share-old') == shared
                for fingerprint in (original, alias):
                    call(service, 'ticketremote_start_invitation', TICKET, fingerprint, 'share-session', False)
                    assert row('share-old') == shared
                for token in (owner, guest, outsider):
                    rejects(lambda: call(token, 'ticketremote_share_invitation', TICKET, 'share-old', 'user@example.invalid', '87654321'), 'service role required')
                rejects(lambda: call(service, 'ticketremote_share_invitation', TICKET, 'share-old', 'user@example.invalid', '87654321'), 'forbidden')
                rejects(lambda: call(service, 'ticketremote_create_invitation', TICKET, 'alias-collision', alias, '', 'user@example.invalid', 1440, 5), 'invitation_token_reused')
                create('share-race')
                rejects(lambda: call(service, 'ticketremote_share_invitation', TICKET, 'share-race', 'user@example.invalid', '01234567'), 'invitation_token_reused')
                rejects(lambda: call(service, 'ticketremote_share_invitation', 'another-ticket', 'share-old', 'user@example.invalid', '87654321'))
                with concurrent.futures.ThreadPoolExecutor(2) as pool:
                    list(pool.map(lambda code: call(service, 'ticketremote_share_invitation', TICKET, 'share-race', 'user@example.invalid', code), ['23456789', '34567890']))
                assert row('share-race')['shareCode'] in ([0, '23456789'], [0, '34567890'])
                call(service, 'ticketremote_create_shareable_invitation', TICKET, 'share-new', '45678901', '', 'user@example.invalid', 1440, 5)
                assert row('share-new')['shareCode'] == [0, '45678901']
                rejects(lambda: call(service, 'ticketremote_create_shareable_invitation', TICKET, 'bad-code', 'bad', '', 'user@example.invalid', 1440, 5), 'invitation_invalid_code')
                assert not any(v['id'] == 'bad-code' for v in sql(service, 'ticketremote_service_invitation'))
                new_hash = hashlib.sha256(b'45678901').hexdigest()
                call(service, 'ticketremote_revoke_invitation', TICKET, 'share-new', 'user@example.invalid')
                rejects(lambda: call(service, 'ticketremote_share_invitation', TICKET, 'share-new', 'user@example.invalid', '56789012'), 'invitation_invalid')
                rejects(lambda: call(service, 'ticketremote_redeem_invitation', TICKET, new_hash, 'user@example.invalid'), 'invitation_invalid')
                print('PASS saved sharing, original-link compatibility, private permissions, collisions, concurrent reopen and atomic creation', flush=True)
                digest = create('trial')
                create('trial')
                rejects(lambda: create('trial', 1, 5), 'invitation_id_reused')
                for days in (1,3,5):
                    for minutes in (5,15,30):
                        name = f'presets-{days}-{minutes}'; create(name, days, minutes)
                        assert row(name)['streamAllowanceMs'] == minutes * 60_000
                for bad in (0, 525601):
                    rejects(lambda: call(service, 'ticketremote_create_invitation', TICKET, 'bad', 'b'*64, '', 'user@example.invalid', bad, 15))
                rejects(lambda: call(owner, 'ticketremote_create_invitation', TICKET, 'denied', 'c'*64, '', 'user@example.invalid', 3, 15), 'service role required')
                rejects(lambda: call(service, 'ticketremote_create_invitation', TICKET, 'denied', 'c'*64, '', 'user@example.invalid', 3, 15), 'forbidden')
                assert row('trial')['startedAt'] == '' and row('trial')['streamUsedMs'] == 0
                call(service, 'ticketremote_start_invitation', TICKET, digest, 'first', False)
                call(guest, 'fixture_bind', 'guest', 'trial', 'first')
                # Production envelope on a populated DB: retirement precedes
                # quota/reservation and freshness; historical receipt dedup survives.
                issued = '2026-01-01T00:00:00Z'
                def retired(token, identifier, operation, reason='user_request'):
                    return call(token, 'ticketremote_member_command', 2, TICKET, 'pixel', identifier,
                        operation, 'pc-fixture:1', issued, json.dumps({'source':'browser_button','reason':reason}))
                actors = ((owner, 'member'), (guest, 'guest'))
                targets = ('show_recent_activated', 'return_to_latest_unactivated')
                for token, actor in actors:
                    for operation in targets:
                        call(token, 'fixture_retired_receipt', actor + '-' + operation, operation, issued)
                def check_retirement():
                    for token, actor in actors:
                        for operation in targets:
                            identifier = actor + '-' + operation
                            before = row('trial')
                            rejects(lambda: retired(token, 'new-' + identifier, operation), 'invalid_ticket_action_target')
                            call(service, 'fixture_no_retired_effect', 'new-' + identifier)
                            retired(token, identifier, operation)
                            rejects(lambda: retired(token, identifier, operation, 'changed'), 'ticket_command_id_reused')
                            rejects(lambda: retired(guest if token == owner else owner, identifier, operation), 'ticket_command_id_reused')
                            rejects(lambda: retired(outsider, identifier, operation))
                            assert row('trial') == before
                if upgrade_from:
                    call(owner, 'fixture_code_request', 'migration-code', 'migration-browser')
                    code_status('migration-code', 'succeeded', '9', '8', stamp())
                    request_before = next(v for v in sql(owner, 'ticketremote_control_code_request') if v['id'] == 'migration-code')
                    history = sql(owner, 'ticketremote_ticket_action_v3')
                    invitation_before = row('trial')
                    via = os.environ.get('TICKET_ADMISSION_UPGRADE_VIA')
                    stages = ([Path(via)] if via else []) + [SOURCE]
                    for index, stage in enumerate(stages):
                        wasm = build_fixture(stage, directory / f'upgraded-module-{index}')
                        HELPERS['run']([*cli, 'publish', '--server', url, '--no-config', '--yes', '--bin-path', str(wasm), '--delete-data=never', 'invitation-fixture'], cwd=directory)
                        assert sql(owner, 'ticketremote_ticket_action_v3') == history
                        assert next(v for v in sql(owner, 'ticketremote_control_code_request') if v['id'] == 'migration-code') == request_before
                        assert row('trial') == invitation_before
                        check_retirement()
                    check_private_limits()
                    migration_delivery = next(v for v in sql(service, 'ticketremote_service_control_code_delivery') if v['requestId'] == 'migration-code')
                    assert migration_delivery['actorId'] == 'user@example.invalid' and migration_delivery['sessionId'] == 'migration-browser'
                    rejects(lambda: call(owner, 'fixture_ack_rollback', 'migration-code', 'migration-browser', '9', '8'), 'fixture_ack_rollback')
                    assert code_row('migration-code') == request_before, 'legacy exact-current ACK probe rolled back'
                    code_status('migration-code', 'succeeded', '9', '9', stamp(3))
                    acknowledge(owner, 'migration-code', 'migration-browser', 9, 8)
                    assert code_row('migration-code')['resultExpiresAt'] == request_before['resultExpiresAt']
                    assert code_row('migration-code')['resultMarkerRevision'] == [0, '9:8']
                    code_status('migration-code', 'closed')
                    print('PASS populated data-preserving upgrade stages:', len(stages), flush=True)
                else:
                    check_retirement()
                print('PASS retired new member/guest commands without effects, historical matching/mismatched/authenticated receipts', flush=True)
                for operation in ('show_recent_activated', 'return_to_latest_unactivated'):
                    rejects(lambda: call(owner, 'fixture_execution', 'new-' + operation, operation), 'invalid_ticket_action_target')
                    call(service, 'fixture_no_retired_effect', 'new-' + operation)
                    call(owner, 'fixture_execution', 'member-' + operation, operation)
                    retired(owner, 'member-' + operation, operation)
                    rejects(lambda: call(owner, 'fixture_execution', 'member-' + operation, 'redetect_latest'), 'ticket_action_id_reused')
                print('PASS retired execution rejects after historical action dedup; populated data-preserving upgrade' if upgrade_from else 'PASS retired execution rejects after historical action dedup', flush=True)
                for token in (owner, guest, outsider):
                    assert sql(token, 'ticketremote_service_invitation') == []
                    assert sql(token, 'ticketremote_service_member_source') == []
                    for table in ('invitation','guest_identity','invitation_action','member_source','control_code_owner'):
                        rejects(lambda: sql(token, 'ticketremote_' + table))
                print('PASS presets, creator permissions, zero-cost welcome and private projections', flush=True)
                call(service, 'ticketremote_reserve_invitation_stream', TICKET, 'trial', 'first', 1, False)
                before = row('trial'); assert before['streamUsedMs'] == 5000
                call(service, 'ticketremote_reserve_invitation_stream', TICKET, 'trial', 'first', 1, False)
                assert row('trial')['leaseUntilMs'] == before['leaseUntilMs']
                rejects(lambda: call(service, 'ticketremote_start_invitation', TICKET, digest, 'second', False), 'invitation_continue_here_required')
                call(service, 'ticketremote_start_invitation', TICKET, digest, 'second', True)
                assert row('trial')['streamUsedMs'] < 5000
                rejects(lambda: call(guest, 'fixture_reserve_action', 'stale', 'register_current', False), 'invitation_session_changed')
                call(other, 'fixture_bind', 'guest', 'trial', 'second')
                assert sql(guest, 'ticketremote_member_checkin') == []
                assert sql(guest, 'ticketremote_member_checkin_groups') == []
                rejects(lambda: call(other, 'ticketremote_member_upsert_member', TICKET, 'user@example.invalid', 'admin'), 'verified email required')
                rejects(lambda: call(other, 'ticketremote_revoke_invitation', TICKET, 'trial', 'user@example.invalid'), 'service role required')
                call(other, 'ticketremote_member_check_in', TICKET, 'check1', '', 'towards_riga', 2)
                assert sql(other, 'ticketremote_member_checkin')[0]['carriage'] == 2
                assert sql(other, 'ticketremote_owner_vivi_credentials') == []
                assert sql(other, 'ticketremote_privileged_viewers') == []
                print('PASS durable idempotent metering, explicit transfer, stale-session and privileged-operation rejection', flush=True)
                rejects(lambda: call(other, 'fixture_reserve_action', 'rollback', 'register_current', True), 'fixture_rollback')
                assert row('trial')['activationsReserved'] == 0
                call(other, 'fixture_reserve_action', 'failure', 'register_current', False)
                call(other, 'fixture_reserve_action', 'failure', 'register_current', False)
                assert row('trial')['activationsReserved'] == 1
                call(service, 'fixture_settle_action', 'failure', False, False)
                assert row('trial')['activationsReserved'] == 1
                call(service, 'fixture_settle_action', 'failure', False, True)
                call(service, 'fixture_settle_action', 'failure', False, True)
                assert row('trial')['activationsReserved'] == 0
                for index in range(5):
                    call(other, 'fixture_reserve_action', f'success-{index}', 'register_current', False)
                    call(service, 'fixture_settle_action', f'success-{index}', True, False)
                    call(service, 'fixture_settle_action', f'success-{index}', True, False)
                    assert row('trial')['activationsUsed'] == index+1
                rejects(lambda: call(other, 'fixture_reserve_action', 'sixth', 'control_code', False), 'invitation_registration_required')
                call(service, 'ticketremote_reserve_invitation_stream', TICKET, 'trial', 'second', 2, True)
                call(service, 'ticketremote_release_invitation_stream', TICKET, 'trial', 'second', 2)
                call(service, 'fixture_no_guest_members')
                print('PASS rollback, duplicate reservation/success, ambiguous retention, failure refund, fifth action and bounded result lease', flush=True)
                codes = create('code-trial'); call(service, 'ticketremote_start_invitation', TICKET, codes, 'code-session', False)
                call(guest, 'fixture_bind', 'guest', 'code-trial', 'code-session')
                # Real command admission sees missing phone proof and refunds its
                # reservation in the same committed rejection transaction.
                call(guest, 'fixture_command', 'rejected-slider', 'register_current')
                assert row('code-trial')['activationsReserved'] == 0
                rejects(lambda: call(guest, 'ticketremote_member_command', 2, TICKET, 'pixel', 'forbidden-owner', 'vivi_full_reset', 'pc-fixture:1', '2026-01-01T00:00:00Z', '{"credentialRevision":"revision"}'), 'invitation_operation_forbidden')
                for index in range(5):
                    call(guest, 'fixture_reserve_action', f'code-{index}', 'control_code', False)
                    call(service, 'fixture_settle_action', f'code-{index}', True, False)
                assert row('code-trial')['controlCodesUsed'] == 5
                rejects(lambda: call(guest, 'fixture_command', 'after-codes', 'open_latest_unactivated'), 'invitation_registration_required')
                print('PASS production command admission, owner-action rejection and five-code exhaustion', flush=True)
                expired = create('expired'); call(service, 'fixture_age_invitation', 'expired')
                rejects(lambda: call(service, 'ticketremote_start_invitation', TICKET, expired, 'old', False), 'invitation_registration_required')
                call(service, 'ticketremote_redeem_invitation', TICKET, expired, 'user@example.invalid')
                call(service, 'ticketremote_redeem_invitation', TICKET, expired, 'user@example.invalid')
                sources = sql(service, 'ticketremote_service_member_source')
                assert next(v for v in sources if v['email'] == 'user@example.invalid')['invitationId'] == 'expired'
                rejects(lambda: call(service, 'ticketremote_redeem_invitation', TICKET, expired, 'user@example.invalid'), 'invitation_invalid')
                call(service, 'fixture_deactivate', 'user@example.invalid')
                fresh = create('no-resurrection')
                rejects(lambda: call(service, 'ticketremote_redeem_invitation', TICKET, fresh, 'user@example.invalid'), 'invitation_member_removed')
                call(service, 'ticketremote_redeem_invitation', TICKET, fresh, 'user@example.invalid')
                assert row('no-resurrection')['redeemedAt'] == ''
                call(service, 'fixture_manual_member', 'user@example.invalid')
                assert next(v for v in sql(service, 'ticketremote_service_member_source') if v['email'] == 'user@example.invalid')['source'] == 'manual'
                print('PASS expired registration, one member, stable provenance, existing-member no-op and removed-member rejection', flush=True)
                race = create('race')
                def redeem(email):
                    try: call(service, 'ticketremote_redeem_invitation', TICKET, race, email); return True
                    except urllib.error.HTTPError as error:
                        assert 'invitation_invalid' in error.read().decode(); return False
                with concurrent.futures.ThreadPoolExecutor(2) as pool:
                    assert sorted(pool.map(redeem, ['user@example.invalid','user@example.invalid'])) == [False,True]
                call(service, 'ticketremote_redeem_invitation', TICKET, digest, 'user@example.invalid')
                rejects(lambda: call(other, 'ticketremote_member_check_in', TICKET, 'check2', 'check1', 'towards_riga', 3), 'invitation_session_changed')
                call(service, 'ticketremote_revoke_invitation', TICKET, 'trial', 'user@example.invalid')
                assert next(v for v in sql(service, 'ticketremote_service_member_account') if v['email'] == 'user@example.invalid')['active']
                revoked = create('revoked'); call(service, 'ticketremote_revoke_invitation', TICKET, 'revoked', 'user@example.invalid')
                rejects(lambda: call(service, 'ticketremote_redeem_invitation', TICKET, revoked, 'user@example.invalid'), 'invitation_invalid')
                print('PASS concurrent redemption, guest invalidation, revocation and retained registered membership', flush=True)
                before_restart = row('trial')
                shared_before_restart = row('share-old')
                server.terminate(); server.wait(timeout=10)
                server = subprocess.Popen(['spacetime', 'start', '--listen-addr', f'127.0.0.1:{port}', '--data-dir', str(directory / 'data'), '--non-interactive'], stdout=log, stderr=log)
                for _ in range(100):
                    try: urllib.request.urlopen(url + '/v1/ping', timeout=1).close(); break
                    except OSError: time.sleep(.1)
                assert row('trial') == before_restart
                assert row('share-old') == shared_before_restart
                call(service, 'ticketremote_share_invitation', TICKET, 'share-old', 'user@example.invalid', '67890123')
                assert row('share-old') == shared_before_restart
                call(service, 'fixture_age_invitation', 'share-old')
                rejects(lambda: call(service, 'ticketremote_start_invitation', TICKET, alias, 'share-session', False), 'invitation_registration_required')
                call(service, 'ticketremote_redeem_invitation', TICKET, alias, 'user@example.invalid')
                rejects(lambda: call(service, 'ticketremote_redeem_invitation', TICKET, original, 'user@example.invalid'), 'invitation_invalid')
                rejects(lambda: call(service, 'ticketremote_share_invitation', TICKET, 'share-old', 'user@example.invalid', '67890123'), 'invitation_invalid')
                assert row('code-trial')['controlCodesUsed'] == 5
                rejects(lambda: call(guest, 'fixture_command', 'after-restart', 'open_latest_unactivated'), 'invitation_registration_required')
                print('PASS durable usage, redemption, revocation and guest fencing survive database restart', flush=True)
                for active in (True, False):
                    compact = json.dumps({'streamActive': active, 'videoClients': int(active),
                                          'hardwareH264Active': active, 'fixtureMarker': 'phone-owned'})
                    call(service, 'ticketremote_update_phone_current_report', TICKET, 'pixel',
                         'live' if active else 'stopped', active, 'phone-command', f'phone-revision-{active}',
                         compact, '2026-01-01T00:00:00Z')
                    owned = sql(service, 'ticketremote_service_phone_current_report')[0]
                    assert owned != report and owned['statusJson'] == compact and owned['updatedAt'] == '2026-01-01T00:00:00Z'
                    call(service, 'ticketremote_set_stream_desired_state', TICKET, 'pixel', True, 3,
                         'fixture', 'desired-revision', 'fixture', '2026-01-01T00:00:00Z')
                    call(service, 'ticketremote_service_bootstrap', TICKET, 'Fixture', 'user@example.invalid',
                         'pixel', 'http://127.0.0.1:9', 'fixture', 'https://example.test', 'fixture')
                    assert sql(service, 'ticketremote_service_phone_current_report') == [owned], 'bootstrap replaced the phone-owned report'
                    desired = sql(service, 'ticketremote_service_stream_desired_state')[0]
                    assert desired['desiredActive'] is False and desired['viewerCount'] == 0
                    report = owned
                print('PASS bootstrap initializes a missing phone report, preserves owned reports and resets server demand', flush=True)
                def delivery(identifier):
                    return [v for v in sql(service, 'ticketremote_service_control_code_delivery') if v['requestId'] == identifier]
                call(owner, 'ticketremote_member_set_limit_preference', TICKET, False)
                call(owner, 'fixture_code_request', 'delayed-ack', 'requesting-browser')
                owner_expiry = delivery('delayed-ack')[0]['expiresAt']
                first_proof = stamp()
                code_status('delayed-ack', 'succeeded', '7', '42', first_proof)
                offered = code_row('delayed-ack')
                code_status('delayed-ack', 'succeeded', '7', '43', stamp(3))
                acknowledge(owner, 'delayed-ack', 'requesting-browser', 7, 42)
                selected = code_row('delayed-ack')
                assert selected['resultMarkerRevision'] == [0, '7:42'] and selected['captureFrameSequence'] == '42', selected
                assert selected['resultExpiresAt'] == offered['resultExpiresAt']
                assert selected['resultProofAt'] == offered['resultProofAt']
                assert (selected['streamEpoch'], selected['frameSequence'], selected['minFrameSequence']) == ('7', '43', '43')
                acknowledge(owner, 'delayed-ack', 'requesting-browser', 7, 42)
                assert code_row('delayed-ack') == selected
                for sequence in (43, 99):
                    rejects(lambda: acknowledge(owner, 'delayed-ack', 'requesting-browser', 7, sequence), 'result_marker_mismatch')
                rejects(lambda: acknowledge(owner, 'delayed-ack', 'other-browser', 7, 42), 'result_session_mismatch')
                code_status('delayed-ack', 'succeeded', '7', '44', stamp(6))
                assert code_row('delayed-ack') == selected
                call(service, 'fixture_assert_capture', 'delayed-ack', owner_expiry, 7, 42)
                code_status('delayed-ack', 'closed')
                print('PASS earlier offered ACK wins once without changing stream progress or extending deadlines', flush=True)
                for scenario in ('offer-limit', 'duplicate-offer', 'expired-offer', 'expired-owner', 'closed-offer'):
                    identifier = 'ack-' + scenario
                    call(owner, 'fixture_code_request', identifier, 'requesting-browser')
                    original_owner_expiry = delivery(identifier)[0]['expiresAt']
                    code_status(identifier, 'succeeded', '11', '1', stamp(-61 if scenario == 'expired-offer' else 0))
                    first = code_row(identifier)
                    if scenario == 'offer-limit':
                        for sequence in range(2, 7): code_status(identifier, 'succeeded', '11', str(sequence), stamp(sequence * 3))
                        sixth = code_row(identifier)
                        code_status(identifier, 'succeeded', '11', '7', stamp(21))
                        assert code_row(identifier) == sixth, 'a seventh offer cannot evict an earlier picture'
                        acknowledge(owner, identifier, 'requesting-browser', 11, 1)
                    elif scenario == 'duplicate-offer':
                        code_status(identifier, 'succeeded', '11', '1', stamp(35))
                        assert code_row(identifier)['resultExpiresAt'] == first['resultExpiresAt']
                        assert code_row(identifier)['resultProofAt'] == first['resultProofAt']
                        acknowledge(owner, identifier, 'requesting-browser', 11, 1)
                    elif scenario == 'expired-offer':
                        code_status(identifier, 'succeeded', '11', '2', stamp(3))
                        rejects(lambda: acknowledge(owner, identifier, 'requesting-browser', 11, 1), 'result_expired')
                        rejects(lambda: acknowledge(owner, identifier, 'requesting-browser', 11, 99), 'result_marker_mismatch')
                    elif scenario == 'expired-owner':
                        call(service, 'fixture_expire_code_owner', identifier)
                        rejects(lambda: acknowledge(owner, identifier, 'requesting-browser', 11, 1), 'result_expired')
                    else:
                        code_status(identifier, 'closed')
                        rejects(lambda: acknowledge(owner, identifier, 'requesting-browser', 11, 1), 'request_not_ready')
                    if scenario in ('offer-limit', 'duplicate-offer'):
                        assert code_row(identifier)['resultExpiresAt'] == first['resultExpiresAt']
                        call(service, 'fixture_assert_capture', identifier, original_owner_expiry, 11, 1)
                    code_status(identifier, 'closed')
                guest_token = create('ack-takeover')
                call(service, 'ticketremote_start_invitation', TICKET, guest_token, 'first-browser', False)
                first_guest, next_guest = identity(), identity()
                call(first_guest, 'fixture_bind', 'guest', 'ack-takeover', 'first-browser')
                call(first_guest, 'fixture_code_request', 'ack-takeover', 'first-browser')
                code_status('ack-takeover', 'succeeded', '12', '1', stamp())
                call(service, 'ticketremote_start_invitation', TICKET, guest_token, 'next-browser', True)
                call(next_guest, 'fixture_bind', 'guest', 'ack-takeover', 'next-browser')
                rejects(lambda: acknowledge(first_guest, 'ack-takeover', 'first-browser', 12, 1), 'invitation_session_changed')
                rejects(lambda: acknowledge(next_guest, 'ack-takeover', 'first-browser', 12, 1), 'result_session_mismatch')
                code_status('ack-takeover', 'closed')
                print('PASS six-offer bound, immutable deadlines, unoffered/expired/closed rejection and guest takeover fencing', flush=True)
                member = identity()
                call(service, 'fixture_manual_member', 'user@example.invalid')
                call(member, 'fixture_bind', 'member', 'user@example.invalid', '')
                for identifier, remove in [('delivery-member-close', False), ('delivery-member-revoke', True)]:
                    call(member, 'fixture_code_request', identifier, 'member-browser')
                    projected = delivery(identifier)
                    assert len(projected) == 1 and projected[0]['actorId'] == 'user@example.invalid', projected
                    assert projected[0]['sessionId'] == 'member-browser'
                    assert set(projected[0]) == {'requestId', 'ticketId', 'actorId', 'sessionId', 'status', 'expiresAt'}
                    for token in (member, owner, guest, outsider):
                        assert sql(token, 'ticketremote_service_control_code_delivery') == []
                    if remove:
                        call(service, 'fixture_deactivate', 'user@example.invalid')
                    else:
                        call(member, 'ticketremote_member_close_control_code', TICKET, 'pixel', 'member-browser', identifier, 'browser_closed')
                    assert delivery(identifier) == []
                    code_status(identifier, 'closed')
                for mode in ('takeover', 'revoke', 'redeem', 'spent', 'ack', 'expired', 'wrong-session', 'queued'):
                    identifier = f'delivery-{mode}'
                    digest = create(identifier)
                    call(service, 'ticketremote_start_invitation', TICKET, digest, 'requesting-browser', False)
                    trial = identity()
                    call(trial, 'fixture_bind', 'guest', identifier, 'requesting-browser')
                    if mode == 'queued':
                        call(owner, 'fixture_command', 'delivery-busy', 'open_latest_unactivated')
                    request_session = 'wrong-browser' if mode == 'wrong-session' else 'requesting-browser'
                    call(trial, 'fixture_code_request', identifier, request_session)
                    projected = delivery(identifier)
                    if mode in ('wrong-session', 'queued'):
                        assert projected == []
                        if mode == 'wrong-session': code_status(identifier, 'closed')
                        continue
                    assert len(projected) == 1 and projected[0]['actorId'] == 'guest:' + identifier
                    assert projected[0]['sessionId'] == 'requesting-browser'
                    deadline = datetime.datetime.fromisoformat(projected[0]['expiresAt'].replace('Z', '+00:00')).timestamp() * 1000
                    assert abs(deadline - row(identifier)['resultDeliveryUntilMs']) < 1
                    if mode == 'takeover':
                        call(service, 'ticketremote_start_invitation', TICKET, digest, 'replacement-browser', True)
                    elif mode == 'revoke':
                        call(service, 'ticketremote_revoke_invitation', TICKET, identifier, 'user@example.invalid')
                    elif mode == 'redeem':
                        call(service, 'ticketremote_redeem_invitation', TICKET, digest, 'user@example.invalid')
                    elif mode in ('spent', 'expired'):
                        call(service, 'fixture_spend_trial', identifier, mode == 'expired')
                        assert len(delivery(identifier)) == 1, 'an admitted result survives trial quota exhaustion'
                        if mode == 'expired':
                            assert datetime.datetime.fromisoformat(delivery(identifier)[0]['expiresAt'].replace('Z', '+00:00')).timestamp() <= time.time()
                    elif mode == 'ack':
                        code_status(identifier, 'succeeded')
                        call(trial, 'ticketremote_member_confirm_control_code_browser_capture', TICKET, 'pixel',
                             'requesting-browser', identifier, '1', '2', '1:2', 'browser_capture_confirmed')
                    if mode not in ('spent', 'expired'):
                        assert delivery(identifier) == []
                    code_status(identifier, 'closed')
                print('PASS service-only code delivery, exact actors/sessions, revocation, deadlines and queued ownership', flush=True)
            finally:
                server.terminate()
                try: server.wait(timeout=10)
                except subprocess.TimeoutExpired: server.kill(); server.wait()

if __name__ == '__main__': main()
