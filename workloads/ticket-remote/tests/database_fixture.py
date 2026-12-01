"""Disposable loopback fixtures for Ticket's database, HTTP and report tests."""
from contextlib import contextmanager
import argparse
import re
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path


def replace_function(source, name, body):
    match = re.search(r"\b(?:fn|function)\s+" + re.escape(name) + r"\s*\(|\bconst\s+" + re.escape(name) + r"\s*=", source)
    if not match:
        raise ValueError(f"fixture function missing: {name}")
    start = match.start()
    opening = source.index("{", start)
    depth, end = 1, opening + 1
    while depth:
        depth += (source[end] == "{") - (source[end] == "}")
        end += 1
    return source[:opening + 1] + body + source[end - 1:]


def stage_typescript_module(source, module):
    module.mkdir(parents=True)
    for original in sorted((source / "src").rglob("*.ts")):
        destination = module / original.relative_to(source)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(original, destination)
    for name in ("package.json", "package-lock.json", "tsconfig.json"):
        shutil.copy2(source / name, module / name)
    dependencies = (source / "node_modules").resolve(strict=True)
    (module / "node_modules").symlink_to(dependencies, target_is_directory=True)
    return module


def command(args, **kwargs):
    result = subprocess.run(args, capture_output=True, timeout=120, **kwargs)
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace")[-2400:])
    return result.stdout


def port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def wait(check, seconds=25):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            value = check()
            if value:
                return value
        except (OSError, ValueError):
            pass
        time.sleep(.05)
    raise AssertionError("disposable fixture did not become ready")


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(8)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


@contextmanager
def local_database(directory, cli, *, in_memory=False):
    address = f"127.0.0.1:{port()}"
    url = f"http://{address}"
    args = [*cli, "start", "--listen-addr", address, "--data-dir", str(directory / "data"),
            "--jwt-pub-key-path", str(directory / "id_ecdsa.pub"),
            "--jwt-priv-key-path", str(directory / "id_ecdsa"), "--non-interactive"]
    if in_memory:
        args.append("--in-memory")
    with (directory / "database.log").open("w+") as log:
        process = subprocess.Popen(args, stdout=log, stderr=log)
        try:
            def ready():
                if process.poll() is not None:
                    log.seek(0)
                    raise RuntimeError(log.read()[-2400:])
                with urllib.request.urlopen(url + "/v1/ping", timeout=1) as response:
                    return response.status == 200
            wait(ready)
            yield url
        finally:
            stop(process)


CASES = {
    "monitoring": ("fixture_monitoring", (
        "unknown", "busy", "capture_unavailable", "overdue", "login", "blocked", "ticket_list", "final-claim-expired")),
    "idle_refresh": ("fixture_idle_case", ("cadence", "claim", "pending-recovery", "renew-ack-lost")),
}


def run_reducer_cases(groups):
    source = Path(__file__).resolve().parents[1] / "spacetimedb"
    with tempfile.TemporaryDirectory(prefix="ticket-reducer-test-") as temporary:
        directory = Path(temporary)
        cli = ["spacetime", f"--config-path={directory / 'cli.toml'}"]
        module = stage_typescript_module(source, directory / "module")
        auth = module / "src/auth.ts"
        rewritten = replace_function(auth.read_text(), "requireService", "")
        auth.write_text(replace_function(rewritten, "clientEmail", 'return "user@example.invalid";'))
        service = module / "src/service.ts"
        service.write_text(replace_function(service.read_text(), "identity_connected", ""))
        with (module / "src/index.ts").open("a") as index:
            for group in groups:
                shutil.copy2(source / "tests" / f"test_{group}.ts", module / "src" / f"fixture_{group}.ts")
                print(f"\nexport {{{CASES[group][0]}}} from './fixture_{group}';", file=index)
        command([*cli, "build", "--module-path", str(module)], cwd=directory)
        with local_database(directory, cli, in_memory=True) as url:
            args = ["--server", url, "--no-config", "--yes"]
            database = "ticket-fixture"
            command([*cli, "publish", *args, "--js-path", str(module / "dist/bundle.js"),
                     "--delete-data=never", database], cwd=directory)
            for group in groups:
                reducer, cases = CASES[group]
                for case in cases:
                    command([*cli, "call", *args, database, reducer, case], cwd=directory)
                    print(f"PASS {case}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("groups", nargs="+", choices=CASES)
    run_reducer_cases(parser.parse_args().groups)
