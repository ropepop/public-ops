#!/usr/bin/env python3
"""Exercise the firewall command against a disposable ruleset."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
NATIVE = ROOT.parents[2] / "tools/example.invalid/go/bin/tiny-vless-host-policy-native"
if len(sys.argv) > 1:
    NATIVE = Path(sys.argv[1]).resolve()


FAKE_IPTABLES = r'''#!/usr/bin/env python3
import json, os, signal, sys
from pathlib import Path
p=Path(os.environ['IPTABLES_STATE'])
s=json.loads(p.read_text())
a=sys.argv[1:]
with Path(os.environ['IPTABLES_LOG']).open('a') as f:f.write(json.dumps(a)+'\n')
if s.get('fail_at') == s['calls']:
    raise SystemExit(1)
s['calls'] += 1
code=0
if a[1]=='-N':code=1
elif a[1]=='-F':s['rules']=[]
elif a[1]=='-C':code=0 if s['jumps'] else 1
elif a[1]=='-D':s['jumps']-=1
elif a[1]=='-I':s['jumps']+=1
elif a[1]=='-A':s['rules'].append(a)
else:raise SystemExit(90)
p.write_text(json.dumps(s))
if s.get('interrupt_at') == s['calls']:
    os.kill(os.getppid(),signal.SIGTERM)
raise SystemExit(code)
'''


def firewall(argv, jumps, fail_at=None, interrupt_at=None):
    with tempfile.TemporaryDirectory(prefix="tiny-vless-policy-") as raw:
        root = Path(raw)
        binary = root / "iptables"
        binary.write_text(FAKE_IPTABLES)
        binary.chmod(0o700)
        state = root / "state.json"
        state.write_text(json.dumps(dict(calls=0, jumps=jumps, rules=[], fail_at=fail_at, interrupt_at=interrupt_at)))
        log = root / "commands.jsonl"
        log.touch()
        env = dict(os.environ, PATH=f"{root}:{Path(sys.executable).parent}:/usr/bin:/bin", IPTABLES_STATE=str(state), IPTABLES_LOG=str(log))
        result = subprocess.run(argv, env=env, capture_output=True, timeout=10)
        partial = json.loads(state.read_text())
        commands = [json.loads(line) for line in log.read_text().splitlines()]
        # After a proved interruption/failure, a fresh invocation must repair the same disposable state.
        retry = dict(partial, calls=0, fail_at=None, interrupt_at=None)
        state.write_text(json.dumps(retry))
        recovered = subprocess.run(argv, env=env, capture_output=True, timeout=10)
        final = json.loads(state.read_text())
        assert recovered.returncode == 0 and final['jumps'] == 1 and len(final['rules']) == 16, final
        return result.returncode, partial, commands, final


new = [str(NATIVE), "abuse-blocks"]
for jumps in [0, 1, 3]:
    result, partial, commands, final = firewall(new, jumps)
    assert result == 0 and partial['jumps'] == 1 and len(partial['rules']) == 16
    assert commands and all(command[0] == '-w' for command in commands)
for fail in [1, 4, 8, 15]:
    result, partial, commands, final = firewall(new, 2, fail_at=fail)
    assert result != 0 and partial['calls'] == fail, (fail, result, partial)
for interrupted in [2, 5, 10]:
    result, partial, commands, final = firewall(new, 2, interrupt_at=interrupted)
    assert result != 0 and partial['calls'] == interrupted, (interrupted, result, partial)

print("PASS: firewall reconciles duplicate rules and recovers from failed or interrupted changes")
