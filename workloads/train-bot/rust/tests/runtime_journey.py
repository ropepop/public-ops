#!/usr/bin/env python3
"""Actual Train owners, Go -> Rust -> Go, over one disposable SpacetimeDB.

The sole test substitutions are a local Telegram HTTP endpoint and a local
OIDC key. Schedule import/bundles, database module, HTTP handlers, cookies,
polling, notifier and process shutdown execute their real implementations.
"""
import base64
import fcntl
import hashlib
import hmac
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import zipfile
from datetime import datetime, timedelta
from zoneinfo import ZoneInfo
from legacy_go import materialize

ROOT = Path(__file__).resolve().parents[1]
WORKLOAD = ROOT.parent
TOKEN = "123:disposable-test-token"


def command(args, **kwargs):
    result = subprocess.run(args, capture_output=True, **kwargs)
    if result.returncode:
        raise RuntimeError(f"{args[:2]}: {result.stderr.decode()[-1500:]}")
    return result.stdout


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def wait(check, seconds=25):
    deadline = time.monotonic() + seconds
    last = None
    while time.monotonic() < deadline:
        try:
            value = check()
            if value:
                return value
        except (OSError, ValueError, AssertionError) as error:
            last = error
        time.sleep(.05)
    raise AssertionError(f"fixture did not become ready: {last}")


class Browser:
    def __init__(self, port):
        self.port = port
        self.cookies = {}

    def request(self, path, method="GET", body=None, headers=None):
        raw = json.dumps(body) if body is not None else None
        headers = {"Content-Type": "application/json", **(headers or {})}
        headers["Cookie"] = "; ".join(f"{key}={value}" for key, value in self.cookies.items())
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        try:
            connection.request(method, path, raw, headers)
            response = connection.getresponse()
            for name, value in response.getheaders():
                if name.lower() == "set-cookie":
                    key, value = value.split(";", 1)[0].split("=", 1)
                    self.cookies[key] = value
            data = response.read()
            try:
                data = json.loads(data)
            except ValueError:
                pass
            return response.status, {key.lower(): value for key, value in response.getheaders()}, data
        finally:
            connection.close()


def main():
    children, logs = [], []
    directory = Path(tempfile.mkdtemp(prefix="train-runtime-journey-"))
    # Keep failed artifacts to diagnose the actual boundary; remove successful
    # disposable state only after every process has stopped.
    success = False
    try:
        key = directory / "key.pem"
        command(["openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", str(key)])
        key.chmod(0o600)
        der = command(["openssl", "rsa", "-in", str(key), "-RSAPublicKey_out", "-outform", "DER"])
        modulus = bytes.fromhex(command(["openssl", "rsa", "-in", str(key), "-noout", "-modulus"]).decode().strip().split("=", 1)[1])
        encode = lambda data: base64.urlsafe_b64encode(data).decode().rstrip("=")
        jwk = {"kty": "RSA", "alg": "RS256", "use": "sig", "kid": hashlib.sha256(der).hexdigest()[:16], "n": encode(modulus), "e": "AQAB"}
        now = datetime.now(ZoneInfo("Europe/Riga"))
        date = now.strftime("%Y-%m-%d")
        departure = now + timedelta(minutes=20)
        arrival = departure + timedelta(hours=1)
        def gtfs_time(at):
            day = (at.date() - now.date()).days
            return f"{at.hour + day * 24:02d}:{at.minute:02d}:{at.second:02d}"
        content = {
            "calendar.txt": "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\nsvc,1,1,1,1,1,1,1,20200101,20991231\n",
            "calendar_dates.txt": "service_id,date,exception_type\n",
            "trips.txt": "route_id,service_id,trip_id,trip_headsign\nr1,svc,6501,Jelgava\n",
            "stops.txt": "stop_id,stop_name,stop_lat,stop_lon\ns1,Rīga,56.943,24.118\ns2,Jelgava,56.639,23.749\n",
            "stop_times.txt": f"trip_id,arrival_time,departure_time,stop_id,stop_sequence\n6501,{gtfs_time(departure)},{gtfs_time(departure)},s1,1\n6501,{gtfs_time(arrival)},{gtfs_time(arrival)},s2,2\n",
        }
        archive = io.BytesIO()
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zipfile_out:
            for name, body in content.items():
                zipfile_out.writestr(name, body)
        events, updates, gtfs_requests = [], [], []
        blocked = threading.Event()
        release = threading.Event()
        feed_mode = ["normal"]
        class Provider(BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def respond(self, value, status=200):
                data = value if isinstance(value, bytes) else json.dumps(value).encode()
                self.send_response(status)
                self.send_header("Content-Length", str(len(data)))
                self.send_header("Content-Type", "application/json")
                self.end_headers()
                try: self.wfile.write(data)
                except (BrokenPipeError, ConnectionResetError): pass
            def do_GET(self):
                if self.path == "/gtfs.zip":
                    gtfs_requests.append(time.monotonic())
                    if feed_mode[0] == "blocked":
                        blocked.set(); release.wait(15)
                    return self.respond(archive.getvalue() if feed_mode[0] != "malformed" else b"invalid zip")
                if "/getUpdates" in self.path:
                    offset = int(urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query).get("offset", ["0"])[0])
                    events.append(("poll", offset))
                    values = [value for value in updates if value["update_id"] >= offset]
                    if not values: time.sleep(.15)
                    return self.respond({"ok": True, "result": values})
                if self.path.endswith("/keys"):
                    return self.respond({"keys": [jwk]})
                return self.respond({"issuer": issuer, "jwks_uri": issuer + "/keys", "id_token_signing_alg_values_supported": ["RS256"]})
            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
                events.append((self.path.rsplit("/", 1)[-1], body))
                self.respond({"ok": True, "result": {"message_id": 900}})
        provider = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
        provider.daemon_threads = True
        origin_provider = f"http://127.0.0.1:{provider.server_port}"
        issuer = origin_provider + "/issuer"
        thread = threading.Thread(target=provider.serve_forever, daemon=True)
        thread.start()
        bot_url = origin_provider + "/botfixture"
        # Go overlay changes just the upstream URL of the original client. No
        # copied scheduler, handler or database implementation is used.
        legacy = materialize(directory / "legacy")
        original = legacy / "internal/bot/client.go"
        source = original.read_text()
        literal = 'fmt.Sprintf("https://api.telegram.org/bot%s", token)'
        assert source.count(literal) == 1
        overlay_source = directory / "client.go"
        overlay_source.write_text(source.replace(literal, json.dumps(bot_url)))
        overlay = directory / "overlay.json"
        overlay.write_text(json.dumps({"Replace": {str(original): str(overlay_source)}}))
        go = directory / "train-go"
        command(["go", "build", "-overlay", str(overlay), "-o", str(go), "./cmd/bot"], cwd=legacy)
        command(["cargo", "build", "--locked", "--manifest-path", str(ROOT / "Cargo.toml"), "--bins", "-j1"])
        result = command(["cargo", "test", "--locked", "--manifest-path", str(ROOT / "Cargo.toml"), "--lib", "--no-run", "--message-format=json", "-j1"])
        native = next(json.loads(line)["executable"] for line in result.splitlines() if json.loads(line).get("executable"))
        command(["spacetime", "build", "--module-path", str(WORKLOAD / "spacetimedb")])
        db_port, web_port = port(), port()
        database = f"http://127.0.0.1:{db_port}"
        def launch(args, env=None, name="process"):
            log = (directory / f"{name}-{len(logs)}.log").open("w+")
            logs.append(log)
            process = subprocess.Popen(args, env=env, stdout=log, stderr=log)
            children.append(process)
            return process
        db = launch(["spacetime", "start", "--listen-addr", f"127.0.0.1:{db_port}", "--data-dir", str(directory / "database"), "--non-interactive"], name="database")
        wait(lambda: Browser(db_port).request("/v1/ping")[0] == 200 and db.poll() is None)
        command(["spacetime", "publish", "--server", database, "--no-config", "--anonymous", "--yes", "--js-path", str(WORKLOAD / "spacetimedb/dist/bundle.js"), "--delete-data=never", "train-runtime-fixture"], cwd=directory)
        committed, acknowledge = threading.Event(), threading.Event()
        delay_write, lose_write = [False], [False]
        fail_import = [False]
        import_aborted = threading.Event()
        stored_chunks = []
        import_responses = []
        calls = []
        committed_riders = []
        class DatabaseProxy(BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def do_POST(self):
                raw = self.rfile.read(int(self.headers.get("Content-Length", 0)))
                calls.append(self.path.rsplit("/", 1)[-1])
                if fail_import[0] and self.path.endswith("trainbot_append_service_day_chunk") and json.loads(raw)[1] == "trips":
                    fail_import[0] = False
                    self.send_response(503)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                upstream = http.client.HTTPConnection("127.0.0.1", db_port, timeout=5)
                try:
                    upstream.request("POST", self.path, raw, {"Authorization": self.headers.get("Authorization", ""), "Content-Type": "application/json"})
                    response = upstream.getresponse()
                    body = response.read()
                    if "service_day_" in self.path or self.path.endswith("trainbot_service_set_active_bundle"):
                        import_responses.append((self.path.rsplit("/", 1)[-1], response.status))
                    if 200 <= response.status < 300 and self.path.endswith("trainbot_append_service_day_chunk"):
                        stored_chunks.append(json.loads(raw)[1])
                    if 200 <= response.status < 300 and self.path.endswith("trainbot_abort_service_day_import"):
                        import_aborted.set()
                    if self.path.endswith("trainbot_service_put_rider") and response.status == 200:
                        committed_riders.append(json.loads(json.loads(raw)[0]))
                        if lose_write[0]:
                            lose_write[0] = False
                            self.close_connection = True
                            return
                    if delay_write[0] and self.path.endswith("trainbot_service_put_rider") and response.status == 200:
                        delay_write[0] = False
                        committed.set()
                        acknowledge.wait(4)
                    self.send_response(response.status)
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    try: self.wfile.write(body)
                    except (BrokenPipeError, ConnectionResetError): pass
                finally:
                    upstream.close()
        proxy = ThreadingHTTPServer(("127.0.0.1", 0), DatabaseProxy)
        proxy.daemon_threads = True
        proxy_thread = threading.Thread(target=proxy.serve_forever, daemon=True)
        proxy_thread.start()
        service_database = f"http://127.0.0.1:{proxy.server_port}"
        secret = directory / "session-secret"
        secret.write_text("disposable-session-secret-longer-than-32")
        secret.chmod(0o600)
        env = {"PATH": os.environ["PATH"], "TZ": "Europe/Riga", "BOT_TOKEN": TOKEN,
               "SINGLE_INSTANCE_LOCK_PATH": str(directory / "runtime.lock"),
               "HTTP_PROXY": "http://127.0.0.1:1", "HTTPS_PROXY": "http://127.0.0.1:1", "NO_PROXY": "127.0.0.1,localhost",
               "SCHEDULE_DIR": str(directory / "schedules"), "TRAIN_RUNTIME_CACHE_PATH": str(directory / "cache.db"),
               "LONG_POLL_TIMEOUT": "1", "HTTP_TIMEOUT_SEC": "3", "SCRAPER_MIN_TRAINS": "1",
               "SCRAPER_VIVI_GTFS_URL": origin_provider + "/gtfs.zip", "SCRAPER_EXECUTABLE": str(ROOT / "target/debug/train-scrape"),
               "TRAIN_BUNDLE_EXECUTABLE": str(ROOT / "target/debug/train-bundle"),
               "TRAIN_WEB_ENABLED": "true", "TRAIN_WEB_BIND_ADDR": "127.0.0.1", "TRAIN_WEB_PORT": str(web_port),
               "TRAIN_WEB_PUBLIC_BASE_URL": f"http://127.0.0.1:{web_port}", "TRAIN_WEB_SESSION_SECRET_FILE": str(secret),
               "TRAIN_WEB_BUNDLE_DIR": str(directory / "bundles"), "TRAIN_WEB_PUBLIC_EDGE_CACHE_ENABLED": "true",
               "TRAIN_WEB_PUBLIC_EDGE_CACHE_STATE_FILE": str(directory / "edge.json"), "TRAIN_RUNTIME_TEST_TELEGRAM": bot_url}
        for prefix in ("TRAIN_WEB_", "TRAIN_RUNTIME_"):
            env.update({prefix + "SPACETIME_HOST": service_database, prefix + "SPACETIME_DATABASE": "train-runtime-fixture",
                        prefix + "SPACETIME_OIDC_ISSUER": issuer, prefix + "SPACETIME_OIDC_AUDIENCE": "train-bot-web",
                        prefix + "SPACETIME_JWT_PRIVATE_KEY_FILE": str(key)})
        browser = Browser(web_port)
        anonymous = Browser(web_port)
        checks = 0
        def request(client, path, method="GET", body=None, status=200):
            nonlocal checks
            response = client.request(path, method, body)
            if response[0] == 307:
                response = client.request(response[1]["location"], method, body)
            assert response[0] == status, (path, response)
            checks += 1
            return response[2]
        def args(binary):
            return [str(go)] if binary == "go" else [native, "--exact", "runtime::tests::probe", "--ignored", "--nocapture"]
        measurements = []
        def start(binary, expect_import=True):
            started = time.monotonic()
            count = len(gtfs_requests)
            committed_before = import_responses.count(("trainbot_commit_service_day_import", 200))
            process = launch(args(binary), env, binary)
            wait(lambda: process.poll() is None and anonymous.request("/api/v1/ready")[0] == 200)
            wait(lambda: (directory / "bundles/active.json").exists() and len(gtfs_requests) > count)
            if expect_import:
                wait(lambda: import_responses.count(("trainbot_commit_service_day_import", 200)) > committed_before)
            samples = []
            for _ in range(10):
                t = time.monotonic()
                request(anonymous, "/api/v1/public/stations?q=R%C4%ABga")
                samples.append((time.monotonic() - t) * 1000)
            usage = command(["ps", "-p", str(process.pid), "-o", "rss=,cputime="]).decode().split()
            measurements.append({"owner": binary, "startupMs": round((time.monotonic() - started) * 1000, 2), "warmMedianMs": round(statistics.median(samples), 3), "warmMaxMs": round(max(samples), 3), "rssKiB": int(usage[0]), "cpu": usage[1]})
            return process
        def stop(process):
            process.terminate()
            assert process.wait(7) == 0
        def drain_write(process, language):
            nonlocal checks
            committed.clear(); acknowledge.clear(); delay_write[0] = True
            responses = []
            writer = threading.Thread(target=lambda: responses.append(browser.request("/api/v1/settings", "PATCH", {"language": language})))
            writer.start()
            assert committed.wait(5), "write did not commit before shutdown"
            process.terminate()
            time.sleep(.15)
            acknowledge.set()
            writer.join(6)
            assert responses and responses[0][0] == 200, ("committed write lost during graceful shutdown", responses)
            assert responses[0][2]["language"] == language
            assert process.wait(7) == 0
            checks += 1
        def wire_checks():
            nonlocal checks
            status, headers, data = anonymous.request("/assets/app.css")
            assert status == 200 and data
            status, head, body = anonymous.request("/assets/app.css", "HEAD")
            assert status == 200 and not body and int(head["content-length"]) == len(data)
            asset = "/assets/app.css?v=" + hashlib.sha256(data).hexdigest()
            status, headers, body = anonymous.request(asset, headers={"Range": "bytes=4-15"})
            assert status == 206 and body == data[4:16]
            connection = http.client.HTTPConnection("127.0.0.1", web_port, timeout=3)
            try:
                for _ in range(2):
                    connection.request("GET", "/api/v1/health")
                    response = connection.getresponse()
                    assert response.status == 200 and json.loads(response.read())["ok"]
            finally:
                connection.close()
            # Header receipt has its own 10s deadline; an incomplete client must
            # not hold a connection indefinitely or cut off ordinary bodies.
            with socket.create_connection(("127.0.0.1", web_port), timeout=12) as sock:
                started = time.monotonic()
                sock.sendall(b"GET / HTTP/1.1\r\nHost: localhost\r\n")
                response = sock.recv(4096)
                elapsed = time.monotonic() - started
                assert 9 <= elapsed < 12 and (not response or b"408" in response), (elapsed, response)
            checks += 6
        def login(client=browser, user=77):
            params = {"auth_date": str(int(time.time())), "query_id": "disposable", "user": json.dumps({"id": user, "first_name": "Fixture", "language_code": "en"}, separators=(",", ":"))}
            data = "\n".join(f"{key}={params[key]}" for key in sorted(params))
            secret_key = hmac.new(b"WebAppData", TOKEN.encode(), hashlib.sha256).digest()
            params["hash"] = hmac.new(secret_key, data.encode(), hashlib.sha256).hexdigest()
            return request(client, "/api/v1/auth/telegram/complete", "POST", {"initData": urllib.parse.urlencode(params)})
        service = start("go")
        stations = request(anonymous, "/api/v1/public/stations?q=R%C4%ABga")
        assert stations["stations"][0]["id"] == "riga", stations
        departures = request(anonymous, "/api/v1/public/stations/riga/departures")
        assert departures["upcoming"], departures
        train = departures["upcoming"][0]["trainCard"]["train"]["id"]
        stops = request(anonymous, "/api/v1/public/trains/" + train + "/stops")
        assert len(stops["stops"]) == 2, stops
        login()
        wire_checks()
        request(browser, "/api/v1/settings", "PATCH", {"alertsEnabled": False, "language": "LV"})
        routes = request(anonymous, "/api/v1/public/route-checkin-routes")["routes"]
        request(browser, "/api/v1/route-checkins/current", "POST", {"routeId": routes[0]["id"], "durationMinutes": 120})
        route = request(browser, "/api/v1/route-checkins/current")["routeCheckIn"]
        report = request(browser, "/api/v1/location-reports", "POST", {"description": "Disposable private detail", "latitude": 56.945678, "longitude": 24.123456, "radiusMeters": 90})
        assert report["accepted"], report
        incident = report["incidentId"]
        cookie = browser.cookies["train_app_session"]
        before = request(browser, "/api/v1/me")
        # Two different executables must share the same OS ownership lock.
        blocked_owner = launch(args("rust"), env, "blocked-rust")
        assert blocked_owner.wait(5) != 0
        drain_write(service, "LV")
        service = start("rust")
        wire_checks()
        assert browser.cookies["train_app_session"] == cookie
        after = request(browser, "/api/v1/me")
        assert after["userId"] == before["userId"]
        settings = request(browser, "/api/v1/settings")
        assert not settings["alertsEnabled"] and settings["language"] == "LV", settings
        restored_route = request(browser, "/api/v1/route-checkins/current")["routeCheckIn"]
        assert restored_route["routeId"] == route["routeId"] and restored_route["expiresAt"] == route["expiresAt"], (restored_route, route)
        assert request(anonymous, "/api/v1/public/trains/" + train + "/stops") == stops
        request(anonymous, "/api/v1/settings", "PATCH", {"language": "EN"}, 401)
        request(browser, "/api/v1/settings", "PATCH", {"language": "EN"})
        public_incidents = request(anonymous, "/api/v1/public/incidents")
        assert "Disposable private detail" not in json.dumps(public_incidents)
        assert public_incidents["incidents"], public_incidents
        second = Browser(web_port)
        login(second, 78)
        assert request(second, "/api/v1/route-checkins/current")["routeCheckIn"] is None
        request(second, "/api/v1/settings", "PATCH", {"language": "LV"})
        assert request(browser, "/api/v1/settings")["language"] == "EN"
        voted = request(second, "/api/v1/incidents/" + incident + "/votes", "POST", {"value": "ONGOING"})
        commented = request(second, "/api/v1/incidents/" + incident + "/comments", "POST", {"body": "Disposable comment"})
        assert voted["ongoing"] == 1 and commented["body"] == "Disposable comment", (voted, commented)
        detail = request(second, "/api/v1/public/incidents/" + incident)
        assert "Disposable comment" in json.dumps(detail)
        request(browser, "/api/v1/route-checkins/current", "DELETE")
        # A lost HTTP acknowledgement may leave a committed write. The client
        # reports that failure once and never repeats the mutation itself.
        old_count = calls.count("trainbot_service_put_rider")
        lose_write[0] = True
        request(browser, "/api/v1/settings", "PATCH", {"language": "LV"}, 500)
        assert calls.count("trainbot_service_put_rider") == old_count + 1
        assert request(browser, "/api/v1/settings")["language"] == "LV"
        # Exercise the real poll owner -> Bot -> durable rider -> Telegram reply.
        updates.append({"update_id": 71, "message": {"message_id": 1, "date": int(time.time()), "from": {"id": 88, "first_name": "Bot Fixture", "language_code": "lv"}, "chat": {"id": 88, "type": "private"}, "text": "/start"}})
        wait(lambda: any(kind == "sendMessage" and payload.get("chat_id") == 88 for kind, payload in events if isinstance(payload, dict)))
        wait(lambda: ("poll", 72) in events)
        assert any(row["stableId"] == "telegram:88" for row in committed_riders)
        blocked_owner = launch(args("go"), env, "blocked-go")
        assert blocked_owner.wait(5) != 0
        drain_write(service, "EN")
        service = start("go")
        assert request(browser, "/api/v1/settings")["language"] == "EN"
        assert request(browser, "/api/v1/route-checkins/current")["routeCheckIn"] is None
        assert "Disposable comment" in json.dumps(request(second, "/api/v1/public/incidents/" + incident))
        stop(service)
        # Malformed source keeps the committed previous schedule and bundle.
        before_files = {path.relative_to(directory / "bundles").as_posix(): path.read_bytes() for path in (directory / "bundles").rglob("*.json")}
        # A stations chunk has really committed when the trips request fails.
        # Both owners abort that staged import and continue serving the old day.
        for binary in ("go", "rust"):
            old_commits = calls.count("trainbot_commit_service_day_import")
            stored_chunks.clear(); import_aborted.clear(); fail_import[0] = True
            service = start(binary, expect_import=False)
            assert import_aborted.wait(5), ("partial import was not aborted", calls[-20:], import_responses[-10:])
            assert stored_chunks == ["stations"] and not fail_import[0], stored_chunks
            assert request(anonymous, "/api/v1/public/trains/" + train + "/stops") == stops
            stop(service)
            assert calls.count("trainbot_commit_service_day_import") == old_commits
            assert before_files == {path.relative_to(directory / "bundles").as_posix(): path.read_bytes() for path in (directory / "bundles").rglob("*.json")}
            checks += 3
        # Hold the actual publisher at its ordinary OS guard. The runtime must
        # reap that child on SIGTERM, preserving the served bundle, then restart.
        publication_lock = directory / "bundles/.bundle-publication.lock"
        publication_lock.touch(exist_ok=True)
        publication_lock.chmod(0o644)
        original_publisher = env["TRAIN_BUNDLE_EXECUTABLE"]
        published_before = import_responses.count(("trainbot_service_set_active_bundle", 200))
        with publication_lock.open("rb") as guard:
            fcntl.flock(guard, fcntl.LOCK_EX)
            fail_import[0] = True
            service = start("rust", expect_import=False)
            def held_publisher():
                try:
                    pids = subprocess.run(["pgrep", "-P", str(service.pid)], capture_output=True, timeout=1).stdout.decode().split()
                except subprocess.TimeoutExpired:
                    return None
                for pid in pids:
                    if Path('/proc/self/fd').is_dir():
                        try:
                            opened = [os.readlink(p) for p in Path(f'/proc/{pid}/fd').iterdir()]
                        except FileNotFoundError:
                            continue
                        if str(publication_lock.resolve()) in opened:
                            return int(pid)
                    else:
                        try:
                            opened = subprocess.run(["lsof", "-p", pid, "-Fn"], capture_output=True, timeout=1).stdout.decode().splitlines()
                        except subprocess.TimeoutExpired:
                            continue
                        if any(name in opened for name in ("n" + str(publication_lock), "n" + str(publication_lock.resolve()))):
                            return int(pid)
            helper_pid = wait(held_publisher)
            os.kill(helper_pid, 0)
            stop(service)
        try:
            os.kill(helper_pid, 0)
        except ProcessLookupError:
            pass
        else:
            raise AssertionError("interrupted publisher survived its owner")
        assert import_responses.count(("trainbot_service_set_active_bundle", 200)) == published_before
        assert before_files == {path.relative_to(directory / "bundles").as_posix(): path.read_bytes() for path in (directory / "bundles").rglob("*.json")}
        service = start("rust")
        wait(lambda: import_responses.count(("trainbot_service_set_active_bundle", 200)) > published_before)
        assert request(anonymous, "/api/v1/public/trains/" + train + "/stops") == stops
        stop(service)
        assert before_files == {path.relative_to(directory / "bundles").as_posix(): path.read_bytes() for path in (directory / "bundles").rglob("*.json")}
        checks += 2
        # A real publisher failure still fails the runtime, even though its
        # peer tasks are cancelled as part of the resulting shutdown.
        denied_publisher = directory / "denied-publisher"
        denied_started = directory / "denied-publisher-started"
        denied_publisher.write_text("#!" + sys.executable + "\nfrom pathlib import Path\nPath(" + repr(str(denied_started)) + ").touch()\nraise SystemExit(42)\n")
        denied_publisher.chmod(0o755)
        env["TRAIN_BUNDLE_EXECUTABLE"] = str(denied_publisher)
        fail_import[0] = True
        service = launch(args("rust"), env, "publisher-denied")
        wait(lambda: denied_started.exists())
        wait(lambda: service.poll() is not None)
        assert service.returncode != 0, "publisher failure was classified as normal cancellation"
        logs[-1].seek(0)
        assert "publish static bundle: exit status: 42" in logs[-1].read(), "failure came from a different boundary"
        assert before_files == {path.relative_to(directory / "bundles").as_posix(): path.read_bytes() for path in (directory / "bundles").rglob("*.json")}
        env["TRAIN_BUNDLE_EXECUTABLE"] = original_publisher
        checks += 1
        feed_mode[0] = "malformed"
        service = start("rust", expect_import=False)
        assert request(anonymous, "/api/v1/public/trains/" + train + "/stops") == stops
        stop(service)
        assert before_files == {path.relative_to(directory / "bundles").as_posix(): path.read_bytes() for path in (directory / "bundles").rglob("*.json")}
        # SIGTERM during an actual scraper HTTP read reaps the child and never
        # publishes an incomplete replacement. The prior release remains usable.
        feed_mode[0] = "blocked"
        service = launch(args("rust"), env, "interrupted-rust")
        assert blocked.wait(10)
        pid_rows = command(["pgrep", "-P", str(service.pid)]).decode().split()
        assert pid_rows, "scraper process was not owned by the runtime"
        stop(service)
        for pid in pid_rows:
            try: os.kill(int(pid), 0)
            except ProcessLookupError: continue
            raise AssertionError("scraper survived its owner")
        release.set()
        assert before_files == {path.relative_to(directory / "bundles").as_posix(): path.read_bytes() for path in (directory / "bundles").rglob("*.json")}
        count = len(events)
        time.sleep(.35)
        assert len(events) == count, "polling continued after shutdown"
        print(json.dumps({"passed": checks, "journeys": ["GTFS -> database -> search -> departures -> stops", "Go cookie -> Rust read/write -> Go rollback", "separate users, private reports, votes and comments", "single owner Go/Rust lock", "Telegram poll -> durable rider -> reply -> acknowledged offset", "lost acknowledgement does not repeat a committed write", "committed HTTP write drains across SIGTERM", "TCP HEAD/range/reuse and incomplete-header timeout", "partial database import aborts without replacing the served schedule", "malformed feed preserves release", "interrupted scraper reaped and final quiet"], "measurements": measurements, "moduleSha256": hashlib.sha256((WORKLOAD / "spacetimedb/dist/bundle.js").read_bytes()).hexdigest(), "goSha256": hashlib.sha256(go.read_bytes()).hexdigest(), "nativeTestSha256": hashlib.sha256(Path(native).read_bytes()).hexdigest()}))
        success = True
    finally:
        release.set() if "release" in locals() else None
        for process in reversed(children):
            if process.poll() is None:
                process.terminate()
                try: process.wait(8)
                except subprocess.TimeoutExpired: process.kill(); process.wait()
        if "proxy" in locals():
            proxy.shutdown(); proxy.server_close(); proxy_thread.join(2)
        if "provider" in locals():
            provider.shutdown(); provider.server_close(); thread.join(2)
        for log in logs: log.close()
        if success:
            import shutil
            shutil.rmtree(directory)
        else:
            print("failed fixture retained:", directory)


if __name__ == "__main__":
    main()
