#!/usr/bin/env python3
"""Exercise reporter permissions, private input, idempotence and expiry on loopback."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

SOURCE = Path(__file__).resolve().parents[1] / "spacetimedb"
HTTP = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def post(endpoint, body, token="", content_type="application/json"):
    headers = {"Content-Type": content_type}
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(endpoint, data=body.encode(), headers=headers)
    try:
        response = HTTP.open(request, timeout=8)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        return response.status, response.read().decode()


def verify(url, owner, reporter):
    database = url + "/v1/database/logging-contract"

    def call(name, args, token, status=200, contains=""):
        code, body = post(database + "/call/operationallog_" + name, json.dumps(args), token)
        assert (code, contains in body) == (status, True), (name, code, body)

    def read(token):
        return post(database + "/sql", "SELECT * FROM multimusic_test_event", token, "application/sql")

    event = {"eventId": "a" * 32, "buildId": "fixture", "runId": "b" * 24, "sequence": 1,
             "elapsedMillis": 12, "event": "diagnostics.lifecycle", "fieldsJson": '{"phase":"enabled"}'}
    append = "append_multimusic_test_events"
    grant = [reporter["identity"], "multimusic_test", "fixture", True]
    call(append, [[event]], reporter["token"], 530, "authorized domain reporter")
    call("set_reporter", grant, owner["token"])
    call(append, [[event]], reporter["token"])
    code, body = read(owner["token"])
    assert code == 200
    rows = json.loads(body)[0]["rows"]
    assert len(rows) == 1 and rows[0][10][0] - rows[0][9][0] == 432_000_000_000
    call(append, [[event]], reporter["token"])
    altered = dict(event, elapsedMillis=13)
    call(append, [[dict(event, eventId="c" * 32), altered]], reporter["token"], 530, "collision")
    private = dict(event, eventId="d" * 32, fieldsJson='{"phase":"enabled","email":"user@example.invalid"}')
    call(append, [[private]], reporter["token"], 530, "unsupported test field")
    code, unchanged = read(owner["token"])
    assert code == 200 and json.loads(unchanged)[0]["rows"] == rows, "Rejected input or retry changed storage"
    assert read(reporter["token"])[0] in (400, 401, 403), "Reporter could read a private table"
    grant[-1] = False
    call("set_reporter", grant, owner["token"])
    call(append, [[event]], reporter["token"], 530, "authorized domain reporter")

    expired = dict(id="expired-fixture", domain="ticket", recordType="event", source="fixture",
                   operation="delivery", event="retained-summary", level="info", status="none",
                   result="none", scopeId="none", correlationId="none", parentId="none",
                   component="fixture", detailJson="{}", durationMillis=0, totalDurationMillis=0,
                   count=0, byteCount=0, occurredAtMicros=0, expiresAtMicros=time.time_ns() // 1000 + 2_000_000, archive=False)
    call("import_legacy_events", [[expired]], owner["token"])

    def history():
        code, data = post(database + "/sql", "SELECT id FROM operationallog_event", owner["token"], "application/sql")
        assert code == 200
        return json.loads(data)[0]["rows"]

    assert ["ticket:expired-fixture"] in history()
    call("refresh_retention_schedule", [], owner["token"])
    deadline = time.monotonic() + 6
    while ["ticket:expired-fixture"] in history():
        assert time.monotonic() < deadline, "Expired event survived scheduled cleanup"
        time.sleep(.1)
    assert json.loads(read(owner["token"])[1])[0]["rows"] == rows, "Cleanup erased unexpired events"


def main():
    with tempfile.TemporaryDirectory(prefix="logging-contract-") as temporary:
        root = Path(temporary)
        env = {"PATH": os.environ["PATH"], "HOME": os.environ["HOME"], "npm_config_offline": "true",
               "RAYON_NUM_THREADS": "2", "TOKIO_WORKER_THREADS": "2"}
        fixture = root / "module"
        shutil.copytree(SOURCE / "src", fixture / "src")
        for filename in ("package.json", "package-lock.json", "tsconfig.json"):
            shutil.copy2(SOURCE / filename, fixture / filename)
        (fixture / "node_modules").symlink_to(SOURCE / "node_modules", target_is_directory=True)
        cli = ["spacetime", "--config-path", str(root / "cli.toml")]
        (root / "cli.toml").touch(mode=0o600)

        def run(args):
            result = subprocess.run(args, cwd=root, env=env, capture_output=True, text=True, timeout=45)
            assert result.returncode == 0, result.stderr[-1600:]

        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            address = f"127.0.0.1:{sock.getsockname()[1]}"
        url = "http://" + address
        with (root / "server.log").open("w") as log:
            daemon = subprocess.Popen(cli + ["start", "--listen-addr", address, "--data-dir", str(root / "data"),
                "--jwt-pub-key-path", str(root / "public"), "--jwt-priv-key-path", str(root / "private"),
                "--page_pool_max_size", "134217728", "--non-interactive"], env=env, stdout=log, stderr=log)
            try:
                for _ in range(160):
                    if daemon.poll() is not None:
                        raise RuntimeError("Loopback database exited during startup")
                    try:
                        with HTTP.open(url + "/v1/ping", timeout=.3):
                            break
                    except OSError:
                        time.sleep(.05)
                else:
                    raise RuntimeError("Loopback database failed to become ready")
                def identity():
                    code, data = post(url + "/v1/identity", "")
                    assert code == 200
                    return json.loads(data)

                owner, reporter = identity(), identity()
                policy = fixture / "src/policy.ts"
                policy.rename(policy.with_name("policy-defaults.ts"))
                policy.write_text("export * from './policy-defaults';\nexport const OPERATOR_IDENTITY = "
                                  + json.dumps(owner["identity"]) + ";\nexport const CLEANUP_INTERVAL_MICROS = 1_000_000n;\n")
                run(cli + ["login", "--token", owner["token"], "--no-browser"])
                run(cli + ["build", "--module-path", str(fixture)])
                run(cli + ["publish", "logging-contract", "--server", url, "--yes", "--delete-data=never",
                           "--no-config", "--js-path", str(fixture / "dist/bundle.js")])
                verify(url, owner, reporter)
            finally:
                daemon.terminate()
                try:
                    daemon.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    daemon.kill()
                    daemon.wait()


if __name__ == "__main__":
    main()
