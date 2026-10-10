#!/usr/bin/env python3
"""The real access stop owners must fail when the kernel refuses termination."""
import os
from pathlib import Path
import subprocess
import tempfile

source = Path(__file__).resolve().parents[2] / 'app/src/main/assets/runtime/entrypoints'
for component, binary, pid_file in [('ssh', 'dropbear', 'dropbear.pid'), ('vpn', 'tailscaled', 'tailscaled.pid')]:
    with tempfile.TemporaryDirectory(prefix='pixel-stop-failure-') as temporary:
        root = Path(temporary); base = root / 'pixel-stack' / component
        (base / 'bin').mkdir(parents=True); (base / 'run').mkdir()
        (base / 'bin' / binary).symlink_to('/bin/sleep')
        process = subprocess.Popen([str(base / 'bin' / binary), '30'])
        try:
            (base / 'run' / pid_file).write_text(str(process.pid))
            text = (source / f'pixel-{component}-stop.sh').read_text()
            text = text.replace(f'/data/local/pixel-stack/{component}', str(base))
            text = text.replace('/data/adb/pixel-stack/ssh', str(root / 'legacy'))
            # Keep real process identity/liveness; deny only destructive kernel effects.
            denial = 'kill() { if [ "$1" = -0 ]; then command kill "$@"; else return 1; fi; }\npkill() { return 1; }\n'
            script = root / 'stop.sh'; script.write_text(text.replace('set +e\n', 'set +e\n' + denial, 1))
            result = subprocess.run(['/bin/sh', str(script)], capture_output=True, text=True, timeout=8)
            assert result.returncode != 0, (component, result.stdout, result.stderr)
            assert process.poll() is None, 'fixture did not preserve the denied live process'
            print('PASS denied stop remains a failure:', component)
        finally:
            if process.poll() is None: process.kill(); process.wait()
        for probe_status in [1, 2]:
            controls = f'pkill() {{ return 1; }}\npgrep() {{ return {probe_status}; }}\n'
            script.write_text(text.replace('set +e\n', 'set +e\n' + controls, 1))
            result = subprocess.run(['/bin/sh', str(script)], capture_output=True, text=True, timeout=8)
            assert (result.returncode == 0) == (probe_status == 1), (component, probe_status, result.stderr)
            print('PASS stop process observation:', component, 'no matches' if probe_status == 1 else 'inspection failed')
