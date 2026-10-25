"""Current inventory CLI contracts; adapters supply schemas, never decisions."""
import argparse
import copy
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

IDENTITY = '1' * 64
CLASS = {'schemaVersion': 1, 'classifications': [dict(database='canonical-fixture', table='operationallog_event', kind='canonical_log', expectedAccess='private', note='canonical fixture')]}
LIST = 'Associated databases for user ' + 'a' * 64 + ':\n canonical-fixture | ' + IDENTITY + '\n'
SCHEMA = {'tables': [dict(name='operationallog_event', table_access={'Private': []}, columns=['PRIVATE_SCHEMA_SENTINEL'])]}


def process_exists(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


def cancellation(command, environment, pid_file, signum):
    pid_file.unlink(missing_ok=True)
    child = subprocess.Popen(command, env=environment, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    adapter_pid = None
    try:
        deadline = time.monotonic() + 3
        while not pid_file.exists() and time.monotonic() < deadline:
            time.sleep(.01)
        assert pid_file.exists(), 'real adapter did not start'
        adapter_pid = int(pid_file.read_text())
        child.send_signal(signum)
        child.wait(timeout=3)
        deadline = time.monotonic() + 2
        while process_exists(adapter_pid) and time.monotonic() < deadline:
            time.sleep(.01)
        assert not process_exists(adapter_pid), 'inventory adapter survived signal ' + str(signum)
        stdout, stderr = child.communicate(timeout=1)
        assert child.returncode == -signum and not stdout and not stderr
    finally:
        if child.poll() is None:
            child.kill(); child.wait()
        if adapter_pid is not None and process_exists(adapter_pid):
            os.kill(adapter_pid, signal.SIGKILL)
        child.communicate(timeout=3)


def adapter():
    scenario = json.loads(Path(os.environ['INVENTORY_SCENARIO']).read_text())
    arguments = sys.argv[1:]
    with Path(os.environ['INVENTORY_CALLS']).open('a') as output:
        output.write(json.dumps(arguments) + '\n')
    if arguments[:1] == ['--root-dir']:
        arguments = arguments[2:]
    assert arguments[0] in ('list', 'describe'), arguments
    if scenario.get('sleep'):
        Path(os.environ['INVENTORY_PID']).write_text(str(os.getpid()))
        time.sleep(60)
    reply = scenario['listing'] if arguments[0] == 'list' else scenario['descriptions'][arguments[-1]]
    sys.stdout.buffer.write(reply.get('stdout', '').encode())
    sys.stderr.buffer.write(reply.get('stderr', '').encode())
    raise SystemExit(reply.get('code', 0))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('native')
    parser.add_argument('--cancellation-only', action='store_true')
    args = parser.parse_args()
    native = str(Path(args.native).resolve())
    with tempfile.TemporaryDirectory(prefix='private-log-inventory-') as folder:
        root = Path(folder)
        classification = root / 'classification.json'
        program = root / 'spacetime'
        program.write_text('#!' + sys.executable + '\n' + Path(__file__).read_text())
        program.chmod(0o755)
        scenario_file, calls = root / 'scenario.json', root / 'calls.jsonl'
        pid = root / 'pid'
        environment = dict(os.environ, PYTHONDONTWRITEBYTECODE='1', INVENTORY_SCENARIO=str(scenario_file), INVENTORY_CALLS=str(calls), INVENTORY_PID=str(pid))
        base = dict(listing=dict(stdout=LIST), descriptions={IDENTITY: dict(stdout=json.dumps(SCHEMA))})
        count = 0

        def cancel_commands():
            nonlocal count
            scenario_file.write_text(json.dumps(dict(base, sleep=True)))
            classification.write_text(json.dumps(CLASS))
            calls.write_text('')
            command = [native, 'private-log-inventory', str(classification), '--spacetime', str(program), '--timeout-seconds', '5']
            for signum in (signal.SIGTERM, signal.SIGINT):
                cancellation(command, environment, pid, signum)
                count += 1

        if args.cancellation_only:
            cancel_commands()
            print('PASS private log inventory: SIGTERM/SIGINT child and pipe cleanup')
            return

        summary=dict(status='ok',associated_databases='1',described_databases='1',paused_databases='0',uninspectable_databases='0',candidate_surfaces='1',canonical_log_tables='1',private_canonical_log_tables='1',canonical_log_data_contract='ok',legacy_log_sources='0',application_state_candidates='0',unclassified_candidates='0')
        def compare(label, scenario=None, classes=CLASS, options=(), common=True, expected=0, calls_expected='describe', summary_changes=None):
            nonlocal count
            scenario_file.write_text(json.dumps(base if scenario is None else scenario))
            classification.write_text(classes if isinstance(classes,str) else json.dumps(classes))
            prefix=['--spacetime',str(program),'--server','https://fixture.test','--spacetime-root',str(root/'root'),'--classification-file',str(classification),'--timeout-seconds','5'] if common else []
            calls.write_text('')
            result=subprocess.run([native,'private-log-inventory',str(classification),*prefix,*options],env=environment,capture_output=True,timeout=15)
            assert result.returncode==expected,(label,result)
            assert b'PRIVATE_SCHEMA_SENTINEL' not in result.stdout+result.stderr and IDENTITY.encode() not in result.stdout+result.stderr,label
            trace=[json.loads(line) for line in calls.read_text().splitlines()]
            list_call=['--root-dir',str(root/'root'),'list','--server','https://fixture.test','--yes']
            describe_call=['--root-dir',str(root/'root'),'describe','--server','https://fixture.test','--json',IDENTITY]
            wanted=[] if calls_expected=='none' else [list_call]
            if calls_expected=='describe':wanted.append(describe_call)
            if calls_expected=='incomplete':wanted.extend([describe_call,describe_call[:-1]+['2'*64]])
            assert trace==wanted,(label,trace,wanted)
            if result.stdout.startswith(b'status='):
                values=dict(line.split('=',1) for line in result.stdout.decode().splitlines()[:12])
                assert values==summary|(summary_changes or {}),(label,values)
                assert not result.stderr,(label,result)
                if values['canonical_log_tables']=='1':
                    assert b'classification=canonical_log database=canonical-fixture table=operationallog_event access=' in result.stdout
            elif expected==0:
                assert b'Schema-only inventory' in result.stdout and not result.stderr
            else:assert not result.stdout and result.stderr,(label,result)
            count+=1

        compare('one canonical private table', expected=0)
        for separator in ('\r\n', '\r', '\v', '\f', '\x1c', '\x1d', '\x1e', '\x85', '\u2028', '\u2029'):
            scenario = copy.deepcopy(base); scenario['listing']['stdout'] = LIST.replace('\n', separator)
            compare('database list line boundary ' + repr(separator), scenario)
        for raw in ('not authenticated', LIST + ' other | ' + IDENTITY + '\n', LIST.replace('canonical-fixture', 'unsafe.name'), LIST.replace('canonical-fixture', 'bad.name, canonical-fixture')):
            scenario = copy.deepcopy(base); scenario['listing']['stdout'] = raw
            compare('list authentication/identity/alias', scenario,expected=0 if raw.endswith('bad.name, canonical-fixture | '+IDENTITY+'\n') else 4,calls_expected='describe' if raw.endswith('bad.name, canonical-fixture | '+IDENTITY+'\n') else 'list')
        for shape in ('not json', '[]', '{}', '{"tables":[null]}', '{"tables":[{"name":"bad.name"}]}'):
            scenario = copy.deepcopy(base); scenario['descriptions'][IDENTITY]['stdout'] = shape
            compare('schema malformed shape', scenario, expected=4)
        for table, access in [('runtime_telemetry', 'Private'), ('audit_history', 'Public'), ('trainbot_trip', 'Private'), ('operationallog_event', 'Public'), ('operationallog_event', 'Unknown')]:
            scenario = copy.deepcopy(base)
            scenario['descriptions'][IDENTITY]['stdout'] = json.dumps({'tables': [SCHEMA['tables'][0], dict(name=table, table_access={access: []})] if table != 'operationallog_event' else [dict(name=table, table_access={access: []})]})
            compare('candidate/access ' + table + access,scenario,expected=0 if table=='trainbot_trip' else 2,summary_changes=({'status':'attention','candidate_surfaces':'2','unclassified_candidates':'1'} if table in ('runtime_telemetry','audit_history') else {'status':'attention','private_canonical_log_tables':'0','unclassified_candidates':'1','canonical_log_data_contract':'violation'} if table=='operationallog_event' else {}))
        scenario = copy.deepcopy(base); scenario['descriptions'][IDENTITY]['stdout'] = json.dumps({'tables': []})
        compare('canonical missing',scenario,expected=2,summary_changes={'status':'attention','candidate_surfaces':'0','canonical_log_tables':'0','private_canonical_log_tables':'0','canonical_log_data_contract':'violation'})
        for failure in ('database is paused', 'DATABASE IS PAUSED', 'unavailable PRIVATE_SCHEMA_SENTINEL'):
            scenario = copy.deepcopy(base)
            scenario['listing']['stdout'] += ' paused-fixture | ' + '2' * 64 + '\n'
            scenario['descriptions']['2' * 64] = dict(code=1, stderr=failure)
            compare('incomplete default',scenario,expected=3,calls_expected='incomplete',summary_changes={'status':'attention','associated_databases':'2','paused_databases':'1' if 'paused' in failure.lower() else '0','uninspectable_databases':'0' if 'paused' in failure.lower() else '1'})
            compare('incomplete reviewed',scenario,options=['--allow-incomplete'],expected=0,calls_expected='incomplete',summary_changes={'status':'attention','associated_databases':'2','paused_databases':'1' if 'paused' in failure.lower() else '0','uninspectable_databases':'0' if 'paused' in failure.lower() else '1'})
        for data in ('not json', [], {}, dict(schemaVersion=2), dict(schemaVersion=1, classifications={}), dict(schemaVersion=1, classifications=[None])):
            compare('classification shape', classes=data, expected=4,calls_expected='none')
        for key, value in [('database', 'bad.name'), ('table', 'bad.name'), ('kind', 'unknown'), ('note', ''), ('note', 'x' * 201), ('note', 'newline\nnote'), ('expectedAccess', 'unknown')]:
            classes = copy.deepcopy(CLASS); classes['classifications'][0][key] = value
            compare('classification field ' + key, classes=classes, expected=4,calls_expected='none')
        classes = copy.deepcopy(CLASS); classes['classifications'] *= 2
        compare('duplicate classification', classes=classes, expected=4,calls_expected='none')
        for version in (True, 1.0):
            classes = copy.deepcopy(CLASS); classes['schemaVersion'] = version
            compare('numeric schema version', classes=classes, expected=0)
        scenario = copy.deepcopy(base); scenario['listing'] = dict(code=1, stderr='PRIVATE_SCHEMA_SENTINEL')
        compare('list failed safely',scenario,expected=4,calls_expected='list')
        for options,expected,calls_expected in [
          (['--help'],0,'none'),(['-h'],0,'none'),(['--serv'],2,'none'),(['--space'],2,'none'),
          (['--help=x'],2,'none'),(['-hfoo'],0,'none'),(['--allow-incomplete=x'],2,'none'),
          (['--timeout-seconds=x'],2,'none'),(['--timeout-seconds','-1'],4,'none'),
          (['--timeout-seconds','-1_0'],4 if sys.platform!='linux' else 2,'none'),
          (['--timeout-seconds',' 5 '],0,'describe'),(['--timeout-seconds','0_5'],0,'describe'),
          (['--timeout-seconds','\u0665'],0,'describe'),(['--server','bad name'],4,'none'),
          (['--server','bad\x1cname'],4,'none'),(['--spacetime','/definitely/missing'],4,'none'),
          (['--unknown','--help'],0,'none'),(['--','--help'],2,'none'),(['--help','--unknown'],0,'none')]:
            compare('CLI '+repr(options),options=options,common=True,expected=expected,calls_expected=calls_expected)
        compare('integer digit limit', options=['--timeout-seconds', '1' + '0' * 4999], expected=2,calls_expected='none')
        compare('bounded command timeout',dict(base,sleep=True),expected=4,calls_expected='list')
        cancel_commands()
        print('PASS private log inventory: ' + str(count) + ' current schema, CLI, privacy and process cases')


if __name__ == '__main__':
    if 'INVENTORY_SCENARIO' in os.environ and Path(sys.argv[0]).name == 'spacetime':
        adapter()
    else:
        main()
