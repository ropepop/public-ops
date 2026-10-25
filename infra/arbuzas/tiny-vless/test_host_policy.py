#!/usr/bin/env python3
"""Compare complete native host-policy commands with the retained shell owners."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import test_rate_limit as limiter

ROOT = Path(__file__).resolve().parent
NATIVE = ROOT.parents[2] / "tools/example.invalid/go/bin/tiny-vless-host-policy-native"
if len(sys.argv) > 1:
    NATIVE = Path(sys.argv[1]).resolve()

def check_limiter(state, allowed=True, no_effects=False, **env):
    result = limiter.run_case(copy.deepcopy(state), argv=[str(NATIVE), "rate-limit"], **env)
    assert (result[0] == 0) == allowed, result
    if no_effects: assert not result[1], result


state = limiter.base_state()
check_limiter(state, no_effects=True)
for geometry in ["old", "missing"]:
    candidate = copy.deepcopy(state)
    candidate["geometry"] = {"veth-test": geometry, "ifb-tinyvless": geometry}
    check_limiter(candidate)
candidate = copy.deepcopy(state)
candidate.update(ingress=False, filter="missing")
check_limiter(candidate)
candidate["filter"] = "extra"
check_limiter(candidate)
candidate = copy.deepcopy(state)
candidate.update(change_fails=True)
candidate["geometry"] = {"veth-test": "old", "ifb-tinyvless": "old"}
check_limiter(candidate)
candidate["ignore_repairs"] = True
check_limiter(candidate, allowed=False)
for name, values in {
    "RATE": ["", "0mbit", "100.mbit", "100Mbit", "-1mbit", "100mbit\n", "100mbit;true"],
    "BURST": ["0mb", "2Mb", "2m", "2 mb"],
    "LATENCY": ["0ms", "50MS", "1.5ms", "-1s"],
    "CONTAINER": ["", "bad/container", "container;true"],
    "IFB_IF": ["", "ifb;true"],
    "SYS_CLASS_NET_ROOT": ["relative"],
}.items():
    for value in values:
        check_limiter(state, allowed=value == "", no_effects=True, **{name: value})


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
        limiter.executable(binary, FAKE_IPTABLES)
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

print("PASS: current limiter repair, healthy no-op and invalid settings; firewall idempotence, failure/interruption and recovery")
