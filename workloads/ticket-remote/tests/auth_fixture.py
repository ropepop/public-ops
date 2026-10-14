"""Current synthetic stdio helper for the retained HTTP journeys."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def build_helper(output):
    subprocess.run(["go", "build", "-mod=readonly", "-p=1", "-buildvcs=false",
                    "-trimpath", "-o", str(Path(output).resolve()), "./proof/auth-compat"],
                   cwd=ROOT, check=True)


class Process:
    def __init__(self, binary, env=None, umask=-1):
        self.p = subprocess.Popen([str(binary)], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, text=True, env=env, umask=umask)

    def ask(self, value):
        self.p.stdin.write(json.dumps(value)+"\n")
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        assert line, ("probe exited", self.p.poll())
        return json.loads(line)

    def close(self):
        self.p.stdin.close()
        self.p.wait(timeout=10)
        assert self.p.returncode == 0
