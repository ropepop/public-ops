#!/usr/bin/env python3
"""Exercise real reducers in a disposable loopback database; never connects to production.

Authentication is replaced only in the temporary copy, so synthetic service and
member calls can use the local CLI identity. Product admission, result handling,
transactions, and deduplication are unchanged. No phone or external service runs.
"""
import os
import hashlib
from pathlib import Path
import re
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request

WORKLOAD = Path(__file__).resolve().parents[1]
SOURCE = WORKLOAD / "spacetimedb"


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


def run(arguments, *, cwd, expected_error=None):
    result = subprocess.run(arguments, cwd=cwd, capture_output=True, text=True)
    output = result.stdout + result.stderr
    if expected_error:
        assert result.returncode != 0 and expected_error in output, output
    elif result.returncode:
        raise RuntimeError(output)
    return output


def main():
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="ticket-statistics-test-") as temporary:
        directory = Path(temporary)
        cli = ["spacetime", f"--config-path={directory / 'cli.toml'}"]
        module = stage_typescript_module(SOURCE, directory / "module")
        auth = module / "src/auth.ts"
        production_auth = auth.read_text()
        auth.write_text(replace_function(replace_function(production_auth, "requireService", ""),
                                         "clientEmail", '\n return "user@example.invalid";\n'))
        service = module / "src/service.ts"
        service.write_text(replace_function(service.read_text(), "identity_connected", ""))
        # Expose the existing row-return owner only in this disposable copy.
        reauth = module / "src/reauth.ts"
        reauth.write_text(reauth.read_text() + "\nexport {saveCredentialState as fixtureSaveCredentialState};\n")
        index = module / "src/index.ts"
        production_index = index.read_text()
        index.write_text(production_index + "\nexport {fixture_statistics_case,fixture_migration_seed} from './fixture_statistics';\n")
        shutil.copy2(SOURCE / "test-fixtures/action_statistics.ts", module / "src/fixture_statistics.ts")
        def build_to(destination):
            run([*cli, "build", "--module-path", str(module)], cwd=directory)
            shutil.copy2(module / "dist/bundle.js", destination)
        current_bundle = directory / "statistics-current.js"
        baseline_bundle = directory / "statistics-before.js"
        build_to(current_bundle)
        index.write_text((SOURCE / "test-fixtures/action_statistics_before.ts").read_text())
        build_to(baseline_bundle)
        with socket.socket() as port_probe:
            port_probe.bind(("127.0.0.1", 0))
            port = port_probe.getsockname()[1]
        server_url = f"http://127.0.0.1:{port}"
        with (directory / "server.log").open("w") as log:
            server = subprocess.Popen([*cli, "start", "--listen-addr", f"127.0.0.1:{port}", "--data-dir", str(directory / "data"), "--jwt-pub-key-path", str(directory / "id_ecdsa.pub"), "--jwt-priv-key-path", str(directory / "id_ecdsa"), "--in-memory", "--non-interactive"], stdout=log, stderr=log)
            try:
                for _ in range(100):
                    try:
                        urllib.request.urlopen(server_url + "/v1/ping", timeout=1).close()
                        break
                    except OSError:
                        if server.poll() is not None: raise RuntimeError((directory / "server.log").read_text())
                        time.sleep(.1)
                args = ["--server", server_url, "--no-config", "--yes"]
                run([*cli, "publish", *args, "--js-path", str(baseline_bundle), "--delete-data=never", "statistics-fixture"], cwd=directory)
                run([*cli, "call", *args, "statistics-fixture", "fixture_migration_seed"], cwd=directory)
                run([*cli, "publish", *args, "--js-path", str(current_bundle), "--delete-data=never", "statistics-fixture"], cwd=directory)
                for case in ["row-reuse", "migration", "activity", "registration", "queued", "queued-rejected", "queued-menu", "queued-latest", "rejected", "menu", "menu-latest", "code", "queued-code", "queued-expired-code", "queued-revoked-code", "owner-reauth-demotion", "spring-calendar", "original-hour", "expired", "rollback", "assert-rollback"]:
                    run([*cli, "call", *args, "statistics-fixture", "fixture_statistics_case", case], cwd=directory,
                        expected_error="fixture_expected_rollback" if case == "rollback" else None)
                    print(f"PASS {case}", flush=True)
                # The projection's actual service-identity gate is unchanged
                # in the fixture. An anonymous reader must see no usage rows.
                public = run([*cli, "sql", *args, "--anonymous", "statistics-fixture", "SELECT * FROM ticketremote_service_member_daily_actions"], cwd=directory)
                scope = hashlib.sha256(b"user@example.invalid").hexdigest()
                assert scope not in public, public
                for table in ["ticketremote_member_daily_actions", "ticketremote_member_daily_activity"]:
                    private = subprocess.run([*cli, "sql", *args, "--anonymous", "statistics-fixture", f"SELECT * FROM {table}"], cwd=directory, capture_output=True, text=True)
                    assert private.returncode != 0, f"anonymous reader could query private table {table}"
                print("PASS private storage and service-only projection", flush=True)
                # Restore the exact production reducer gate; bypass only connection
                # setup because this disposable database has no auth configuration.
                auth.write_text(production_auth)
                index.write_text(production_index)
                secured_bundle = directory / "statistics-secured.js"
                build_to(secured_bundle)
                run([*cli, "publish", *args, "--js-path", str(secured_bundle), "--delete-data=never", "statistics-fixture"], cwd=directory)
                run([*cli, "call", *args, "--anonymous", "statistics-fixture", "ticketremote_record_streaming_second", "fixture", str(int(time.time())), '[]'], cwd=directory,
                    expected_error="service role required")
                print("PASS production streaming reducer rejects non-service callers", flush=True)
            except Exception:
                logs = subprocess.run([*cli, "logs", "--server", server_url, "--no-config", "--num-lines", "12", "statistics-fixture"], cwd=directory, capture_output=True, text=True)
                print(logs.stdout, flush=True)
                raise
            finally:
                server.terminate()
                try: server.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait()


if __name__ == "__main__":
    main()
