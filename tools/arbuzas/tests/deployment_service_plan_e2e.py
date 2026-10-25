#!/usr/bin/env python3
"""Current service-plan CLI and generated deployment caller contracts."""
import argparse
import itertools
import os
from pathlib import Path
import re
import shlex
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
NAMES = ['array_contains', 'append_unique', 'validate_validation_profile',
         'resolve_requested_services', 'populate_current_diagnostic_services',
         'compose_target_service_args', 'compose_target_service_args_without_tunnels',
         'compose_target_tunnel_service_args', 'compose_all_service_args',
         'compose_all_tunnel_service_args', 'compose_build_service_args',
         'compose_pull_service_args', 'targeted_service_selected',
         'tiny_vless_deployment_selected', 'require_tuvuma_budget_verification',
         'fast_profile_requires_cloudflared_render']
EFFECTS = ['shell_quote', 'validate_and_prepare_remote_release_compose',
           'activate_remote_release_services']


def function(source, name):
    found = re.search(r'^' + name + r'\(\) \{\n.*?(?=^[A-Za-z_][A-Za-z0-9_]*\(\) \{|\Z)', source, re.M | re.S)
    assert found, name
    return found.group()


def driver(source, effects=False):
    names = NAMES + (EFFECTS + ['release_image_recipe', 'release_image_references', 'compose_image_admission_script'] if effects else [])
    names += ['compose_service_args']
    registry = re.search(r'^ALL_SERVICES=\(\n.*?^\)', source, re.M | re.S)
    assert registry
    initial = '''set -eu
VALIDATION_PROFILE=${1:-}; shift || true
REQUESTED_SERVICES=("$@")
TARGETED_MODE=0
VALIDATE_TRAIN=0; VALIDATE_SATIKSME=0; VALIDATE_TICKET_PHONE_BRIDGE=0; VALIDATE_TICKET_REMOTE=0
VALIDATE_QBITTORRENT=0; VALIDATE_JELLYFIN=0; VALIDATE_MESHCENTRAL=0; VALIDATE_TINY_VLESS=0; VALIDATE_TUVUMA=0
COMPOSE_TARGET_SERVICES=(); DIAGNOSTIC_SERVICES=()
require_cmd() { command -v "$1" >/dev/null; }
build_deployment_validator() { return 0; }
DEPLOYMENT_VALIDATE_LOCAL_TOOL="${SCRIPT_DIR:-}/go/bin/arbuzas-deployment-validate-native"
remote_root_shell() { printf '%s\n' "$1" >> "$EFFECT_OUTPUT"; }
remote_shell() { printf '%s\n' "$1" >> "$EFFECT_OUTPUT"; }
REMOTE_RELEASES_ROOT=/fixture/releases
REMOTE_CURRENT_LINK=/fixture/current
DEPLOYMENT_VALIDATE_REMOTE_TOOL=/fixture/libexec/arbuzas-deployment-validate
ARBUZAS_RELEASE_ID=fixture-release
ARBUZAS_CLOUDFLARED_IMAGE=fixture/cloudflare
ARBUZAS_TICKET_CLOUDFLARED_IMAGE=fixture/ticket-cloudflare
ARBUZAS_MESHCENTRAL_IMAGE=example.invalid/meshcentral-1.3.0-node24.22.1:fixture-release
action=${ACTION:-deploy}
'''
    body = initial + registry.group() + '\n' + '\n'.join(function(source, name) for name in names)
    body += '\nvalidate_validation_profile\nresolve_requested_services\n'
    if effects:
        return body + '''require_tuvuma_budget_verification
validate_and_prepare_remote_release_compose
''' + 'release_image_references > "$IMAGE_REFERENCES"\n' + '''
activate_remote_release_services
'''
    return body + '''populate_current_diagnostic_services current_diagnostics
row() { local value; value=$("$2"); printf '%s\t%s\n' "$1" "${value# }"; }
printf 'targeted\t%s\n' "$TARGETED_MODE"
row compose compose_target_service_args
printf 'diagnostic\t%s\n' "${current_diagnostics[*]-}"
printf 'validation\t%s %s %s %s %s %s %s %s %s\n' "$VALIDATE_TRAIN" "$VALIDATE_SATIKSME" "$VALIDATE_TICKET_PHONE_BRIDGE" "$VALIDATE_TICKET_REMOTE" "$VALIDATE_QBITTORRENT" "$VALIDATE_JELLYFIN" "$VALIDATE_MESHCENTRAL" "$VALIDATE_TINY_VLESS" "$VALIDATE_TUVUMA"
row build compose_build_service_args
row pull compose_pull_service_args
if (( TARGETED_MODE == 1 )); then row tunnels compose_target_tunnel_service_args
else row tunnels compose_all_tunnel_service_args; fi
row all compose_all_service_args
row all_tunnels compose_all_tunnel_service_args
'''


def execute(command, env=None):
    return subprocess.run(command, env=env, capture_output=True, timeout=15)


def outcome(result):
    return result.returncode, result.stdout, result.stderr


# Explicit deployment scope contracts: selecting a public component must not
# restart its companions, while diagnostics keep the whole owning service group.
CONTRACTS = {
    'train_bot': ('train_bot train_tunnel', 'train_bot', 'train_tunnel', 0, 'train_bot train_tunnel'),
    'train_tunnel': ('train_bot train_tunnel', 'train_bot', 'train_tunnel', 0, 'train_bot train_tunnel'),
    'satiksme_bot': ('satiksme_bot satiksme_analyzer satiksme_tunnel', 'satiksme_bot', 'satiksme_tunnel', 1, 'satiksme_bot satiksme_analyzer satiksme_tunnel'),
    'satiksme_analyzer': ('satiksme_bot satiksme_analyzer satiksme_tunnel', 'satiksme_bot', 'satiksme_tunnel', 1, 'satiksme_bot satiksme_analyzer satiksme_tunnel'),
    'satiksme_tunnel': ('satiksme_bot satiksme_analyzer satiksme_tunnel', 'satiksme_bot', 'satiksme_tunnel', 1, 'satiksme_bot satiksme_analyzer satiksme_tunnel'),
    'ticket_phone_bridge': ('ticket_phone_bridge', 'ticket_phone_bridge', '', 2, 'ticket_phone_bridge'),
    'ticket_remote': ('ticket_remote', 'ticket_remote', '', 3, 'ticket_phone_bridge ticket_remote_spacetime_sidecar ticket_remote ticket_remote_tunnel'),
    'ticket_remote_spacetime_sidecar': ('ticket_remote_spacetime_sidecar', 'ticket_remote_spacetime_sidecar', '', 3, 'ticket_phone_bridge ticket_remote_spacetime_sidecar ticket_remote ticket_remote_tunnel'),
    'ticket_remote_tunnel': ('ticket_remote_tunnel', '', 'ticket_remote_tunnel', 3, 'ticket_phone_bridge ticket_remote_spacetime_sidecar ticket_remote ticket_remote_tunnel'),
    'qbittorrent': ('qbittorrent qbittorrent_housekeeper', 'qbittorrent qbittorrent_housekeeper', '', 4, 'qbittorrent qbittorrent_housekeeper'),
    'qbittorrent_housekeeper': ('qbittorrent_housekeeper', 'qbittorrent_housekeeper', '', 4, 'qbittorrent qbittorrent_housekeeper'),
    'jellyfin': ('jellyfin', '', 'jellyfin', 5, 'jellyfin'),
    'meshcentral': ('meshcentral', 'meshcentral', '', 6, 'meshcentral'),
    'tiny_vless': ('', 'tiny_vless', '', 7, ''),
    'tuvuma': ('tuvuma', 'tuvuma', '', 8, 'tuvuma tuvuma_tunnel'),
    'tuvuma_tunnel': ('tuvuma tuvuma_tunnel', 'tuvuma', 'tuvuma_tunnel', 8, 'tuvuma tuvuma_tunnel'),
}


def assert_plan(result, case):
    assert result.returncode == 0 and not result.stderr, (case, result)
    rows = dict(line.split('\t', 1) for line in result.stdout.decode().splitlines())
    assert len(rows) == 9 and len(result.stdout) < 2048, (case, rows)
    requests = case[1:]
    assert rows['targeted'] == ('1' if requests else '0'), (case, rows)
    if requests:
        for field, column in [('compose', 0), ('build', 1), ('pull', 2), ('diagnostic', 4)]:
            expected = {v for name in requests for v in CONTRACTS[name][column].split()}
            actual = rows[field].split()
            assert set(actual) == expected and len(actual) == len(expected), (case, field, actual, expected)
        assert rows['tunnels'].split() == [v for v in rows['compose'].split() if v.endswith('_tunnel')]
        active = {CONTRACTS[name][3] for name in requests}
        assert rows['validation'].split() == ['1' if i in active else '0' for i in range(9)]
    else:
        assert rows['compose'] == '' and rows['validation'] == '0 0 0 0 0 0 0 0 0'
        assert set(rows['build'].split()) == {'train_bot','satiksme_bot','ticket_phone_bridge','ticket_remote_spacetime_sidecar','ticket_remote','qbittorrent','qbittorrent_housekeeper','meshcentral'}
        assert set(rows['pull'].split()) == {'jellyfin','train_tunnel','satiksme_tunnel','ticket_remote_tunnel'}
        assert not set(rows['diagnostic'].split()) & {'tiny_vless','tuvuma','tuvuma_tunnel'}
    assert set(rows['all_tunnels'].split()) == {'train_tunnel','satiksme_tunnel','ticket_remote_tunnel'}
    assert not any(v.endswith('_tunnel') or v in ('tiny_vless','tuvuma') for v in rows['all'].split())
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--native', type=Path, default=ROOT / 'tools/example.invalid/go/bin/arbuzas-deployment-validate-native')
    parser.add_argument('--candidate-deploy', type=Path, default=ROOT / 'tools/example.invalid/deploy.sh')
    args = parser.parse_args()
    native = args.native.resolve()
    assert native.is_file(), 'build existing validator with service-plan dispatch first'
    candidate = args.candidate_deploy.read_text()
    selectors = list(CONTRACTS)
    comparisons = 0
    with tempfile.TemporaryDirectory(prefix='arbuzas-service-plan-') as owned:
        directory = Path(owned)
        risky = ['ticket_remote', 'ticket_remote_spacetime_sidecar', 'ticket_phone_bridge', 'tiny_vless', 'tuvuma_tunnel']
        requests = [()] + [(s,) for s in selectors] + list(itertools.product(selectors, repeat=2))
        requests += list(itertools.permutations(risky, 3))
        requests += [tuple(selectors), tuple(reversed(selectors)), tuple(selectors + selectors)]
        cases = [(profile, *request) for profile in ['fast', 'standard', 'full'] for request in requests]
        cases += [(profile, *request) for profile in ['', 'quick', 'FAST', ' standard', 'standard ', 'full\nfast'] for request in [(), ('train_bot',)]]
        cases += [(profile, *request) for profile in ['fast', 'standard', 'full'] for bad in ['', 'bogus', 'ticket_remote,tiny_vless', 'Train_Bot', 'ticket-remote', 'x\ntrain_bot', '$(touch marker)'] for request in [(bad,), ('train_bot', bad)]]
        cases += [()]
        for index, case in enumerate(cases):
            got = execute([str(native), 'service-plan', *case])
            valid = bool(case) and case[0] in ('fast','standard','full') and all(v in CONTRACTS for v in case[1:])
            if valid:
                assert_plan(got, case)
            else:
                assert got.stdout == b'' and got.returncode == 2 and got.stderr, (case, got)
            comparisons += 1
            if index % 200 == 0:
                print(f'PASS {comparisons} current selector contracts', flush=True)

        # Run the actual resolver and each deployment owner. The new owner must
        # retain the selected scope while moving builds off the receiving host.
        # Transport capture records generated commands without executing their effects.
        tool = directory / 'local/go/bin/arbuzas-deployment-validate-native'
        tool.parent.mkdir(parents=True)
        calls = directory / 'native-calls'
        tool.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$PLAN_CALLS"\nexec ' + shlex.quote(str(native)) + ' "$@"\n')
        tool.chmod(0o755)
        environment = dict(os.environ, SCRIPT_DIR=str(directory / 'local'), PLAN_CALLS=str(calls), TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED='40000')
        new_calls = directory / 'native-caller.sh'; new_calls.write_text(driver(candidate, effects=True))
        generated = 0
        journeys = [(profile, s) for profile in ['fast', 'standard', 'full'] for s in selectors]
        journeys += [(profile, *request) for profile in ['fast', 'standard', 'full'] for request in [('tiny_vless', 'ticket_remote'), ('tuvuma_tunnel', 'qbittorrent'), ('satiksme_analyzer', 'train_tunnel', 'ticket_remote_spacetime_sidecar')]]
        journeys += [('full',)]
        for case in journeys:
            outputs = []
            calls.write_text('')
            for label, owner in [('native', new_calls)]:
                effect_file = directory / (label + '-effects'); effect_file.write_text('')
                references = directory / 'references'; references.write_text('')
                result = execute(['bash', str(owner), *case], dict(environment, EFFECT_OUTPUT=str(effect_file), IMAGE_REFERENCES=str(references)))
                outputs.append((outcome(result), effect_file.read_bytes()))
            assert outputs[0][0][0] == 0
            plan = assert_plan(execute([str(native), 'service-plan', *case]), case)
            built = plan['build'].split()
            assert len(references.read_text().splitlines()) == len([service for service in built if service not in {'qbittorrent', 'qbittorrent_housekeeper', 'train_bot', 'satiksme_bot', 'ticket_remote_spacetime_sidecar', 'ticket_remote', 'tuvuma'}]), (case, built, references.read_text())
            assert b' build ' not in outputs[0][1]
            activated = []
            for line in outputs[0][1].splitlines():
                if b' up -d ' not in line: continue
                arguments = shlex.split(line.decode())
                marker='--no-deps' if '--no-deps' in arguments else '--remove-orphans'
                assert marker in arguments,(case,arguments)
                activated.extend(arguments[arguments.index(marker) + 1:])
            expected_activation=plan['compose'].split() if len(case)>1 else plan['all'].split()+plan['all_tunnels'].split()
            assert sorted(activated) == sorted(expected_activation), (case, activated, expected_activation)
            for line in outputs[0][1].splitlines():
                if b' up -d ' in line:
                    assert b'--no-build --pull never' in line
            assert len(calls.read_text().splitlines()) == 1, (case, calls.read_text())
            if case[0] in ('standard', 'full') and len(case) == 2 and case[1] in ('ticket_remote', 'ticket_remote_spacetime_sidecar'):
                assert plan['compose'] == plan['build'] == case[1]
                assert plan['pull'] == plan['tunnels'] == ''
                assert plan['validation'] == '0 0 0 1 0 0 0 0 0'
                assert plan['diagnostic'] == 'ticket_phone_bridge ticket_remote_spacetime_sidecar ticket_remote ticket_remote_tunnel'
                activated = []
                for line in outputs[0][1].splitlines():
                    if b' up -d ' not in line: continue
                    arguments = shlex.split(line.decode())
                    activated.extend(arguments[arguments.index('--no-deps') + 1:])
                assert activated == [case[1]], activated
                print(f'PASS intentional {case[0]} {case[1]}-only image/activation with full Ticket diagnostics and validation', flush=True)
            generated += 1
        print(f'PASS {generated} selected artifact/activation journeys; no server builds and exactly one native plan each', flush=True)

        denied = 0
        for body in ['exit 127\n', 'printf "targeted\\t1\\n"; exit 2\n', 'exit 0\n', 'printf "targeted\\t1\\n"\n', 'printf "bogus\\t1\\n"\n']:
            tool.write_text('#!/bin/sh\n' + body)
            for case in [('full',), ('fast', 'ticket_remote'), ('standard', 'tiny_vless')]:
                effect_file = directory / 'denied-effects'; effect_file.write_text('')
                result = execute(['bash', str(new_calls), *case], dict(environment, EFFECT_OUTPUT=str(effect_file)))
                assert result.returncode != 0 and not effect_file.read_bytes(), (body, case, result)
                denied += 1
        tool.unlink()
        effect_file = directory / 'denied-effects'; effect_file.write_text('')
        result = execute(['bash', str(new_calls), 'standard', 'train_bot'], dict(environment, EFFECT_OUTPUT=str(effect_file)))
        assert result.returncode != 0 and not effect_file.read_bytes()
        denied += 1
        print(f'PASS {denied} missing/failed/partial/malformed native plan denials before generated effects', flush=True)

        # Budget authority stays in its existing shell gate and cannot be bypassed by a plan.
        tool.write_text('#!/bin/sh\nexec ' + shlex.quote(str(native)) + ' "$@"\n')
        tool.chmod(0o755)
        for action in ['deploy', 'rollback']:
            for selector in ['tuvuma', 'tuvuma_tunnel']:
                results = []
                for owner in [new_calls]:
                    effect_file.write_text('')
                    result = execute(['bash', str(owner), 'standard', selector], dict(environment, ACTION=action, TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED='', EFFECT_OUTPUT=str(effect_file)))
                    assert result.returncode == 1 and not effect_file.read_bytes()
                    results.append(outcome(result))
        help_result = execute([str(native), '--help'])
        assert help_result.returncode == 0 and b'bundle-cleanup train|satiksme ABSOLUTE_ROOT ...' in help_result.stdout and b'service-plan PROFILE REQUEST...' in help_result.stdout
    print(f'PASS {comparisons} current plan contracts, {generated} generated caller journeys, {denied} no-effect denials', flush=True)


if __name__ == '__main__':
    main()
