#!/usr/bin/env python3
"""Run the real daemon against disposable qBittorrent HTTP state.

This protects externally visible policy and HTTP/lifecycle contracts through
env parsing, cookies, HTTP, statfs, status,
restart and ambiguous acknowledgements without production-only injection seams.
"""
import argparse
import copy
import http.server
import http.client
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request


ADMITTED = "retention-admitted"
WAITING = "retention-waiting"
REJECTED = "retention-rejected"
KEEP = "retention-keep"
UNIT = 1024 * 1024
BALLAST = 1024 ** 4
NOW = int(time.time())
ENV_KEYS = ("QBITTORRENT_URL QBITTORRENT_USERNAME QBITTORRENT_PASSWORD_FILE DOWNLOAD_PATH "
            "SOFT_CAP_BYTES MIN_COMPLETED_AGE MIN_RATIO POLL_INTERVAL REQUEST_TIMEOUT HEALTH_ADDR HEALTH_MAX_AGE").split()


def torrent(name, size=40, completed=0, state="stoppedDL", tags=WAITING, **extra):
    result = dict(hash=name, size=size * UNIT, completed=completed * UNIT,
                  amount_left=(size - completed) * UNIT, progress=completed / size if size > 0 else 0,
                  ratio=0.1, state=state, tags=tags, save_path="@root", download_path="",
                  added_on=NOW - 86400, completion_on=0)
    result.update(extra)
    return result


def action(operation, name, tags=None):
    form = {"hashes": [name]}
    if tags:
        form["tags"] = [tags]
    if operation == "delete":
        form["deleteFiles"] = ["true"]
    return operation, form


def admission(name, untagged=False):
    return ([action("addTags", name, WAITING)] if untagged else []) + [
        action("addTags", name, ADMITTED), action("start", name), action("removeTags", name, WAITING)]


class QBit(http.server.ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, torrents, root, *, auth=False, failure=None, malformed=False, lost_ack=None, delay=0):
        super().__init__(("127.0.0.1", 0), Handler)
        self.torrents = copy.deepcopy(torrents)
        for item in self.torrents:
            for field in ("save_path", "download_path"):
                item[field] = item[field].replace("@root", root)
        self.auth, self.failure, self.malformed, self.lost_ack, self.delay = auth, failure, malformed, lost_ack, delay
        self.calls = []
        self.logins = 0
        self.requests = []


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, status, data=b"", cookie=False):
        self.send_response(status)
        self.send_header("Content-Length", str(len(data)))
        if cookie:
            self.send_header("Set-Cookie", "SID=session; Path=/")
        self.end_headers()
        try:
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_GET(self):
        self.process()

    def do_POST(self):
        self.process()

    def process(self):
        srv = self.server
        endpoint = urllib.parse.urlparse(self.path).path
        assert endpoint.startswith("/prefix/api/v2/"), endpoint
        operation = endpoint.rsplit("/", 1)[-1]
        form = urllib.parse.parse_qs(self.rfile.read(int(self.headers.get("Content-Length", 0))).decode())
        srv.requests.append(operation)
        assert self.headers["Referer"].startswith(f"http://127.0.0.1:{srv.server_port}/prefix")
        assert self.headers["Origin"] == f"http://127.0.0.1:{srv.server_port}"
        if operation == "login":
            assert form == {"username": ["operator"], "password": ["secret"]}, form
            srv.logins += 1
            if srv.failure == "login":
                return self.reply(200, b"Fails.")
            return self.reply(200, b"Ok.", cookie=True)
        if srv.auth and self.headers.get("Cookie") != "SID=session":
            return self.reply(403)
        if operation == "info":
            if srv.delay:
                time.sleep(srv.delay)
            if srv.failure == "info":
                return self.reply(503, b"unavailable")
            return self.reply(200, b"[{" if srv.malformed else json.dumps(srv.torrents).encode())
        srv.calls.append((operation, form))
        if srv.failure == operation:
            return self.reply(500, b"synthetic failure")
        item = next(t for t in srv.torrents if t["hash"] == form["hashes"][0])
        if operation == "delete":
            assert form["deleteFiles"] == ["true"]
            srv.torrents.remove(item)
        elif operation in ("start", "stop"):
            item["state"] = "downloading" if operation == "start" else "stoppedDL"
        elif operation in ("addTags", "removeTags"):
            tags = {t.strip() for t in item["tags"].split(",") if t.strip()}
            changed = set(form["tags"][0].split(","))
            item["tags"] = ",".join(sorted(tags | changed if operation == "addTags" else tags - changed))
        else:
            raise AssertionError(operation)
        if srv.lost_ack == operation:
            self.close_connection = True
            self.connection.shutdown(socket.SHUT_RDWR)
            self.connection.close()
            return
        self.reply(200)


def fetch(url):
    try:
        response = urllib.request.urlopen(url, timeout=0.5)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        return response.status, json.load(response)


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def env_for(root, port, api_port, updates=None):
    env = {k: v for k, v in os.environ.items() if k not in ENV_KEYS}
    env.update(QBITTORRENT_URL=f"http://127.0.0.1:{api_port}/prefix", DOWNLOAD_PATH=root,
               HEALTH_ADDR=f"127.0.0.1:{port}", SOFT_CAP_BYTES=str(BALLAST + 100 * UNIT),
               POLL_INTERVAL="1h", REQUEST_TIMEOUT="1s", HEALTH_MAX_AGE="2m")
    env.update(updates or {})
    return env


def poll_once(binary, srv, root, updates=None, stale=False):
    port = free_port()
    env = env_for(root, port, srv.server_port, updates)
    if srv.auth:
        password = Path(root) / "password"
        password.write_text("secret\r\n")
        password.chmod(0o600)
        env.update(QBITTORRENT_USERNAME="operator", QBITTORRENT_PASSWORD_FILE=str(password))
    started = time.monotonic()
    with tempfile.TemporaryFile() as output:
        process = subprocess.Popen([binary], env=env, stdout=output, stderr=output)
        try:
            deadline = started + 12
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    output.seek(0)
                    raise AssertionError(f"daemon exited {process.returncode}: {output.read().decode()}")
                try:
                    code, status = fetch(f"http://127.0.0.1:{port}/status")
                    if status["message"] != "waiting for first reconciliation":
                        break
                except (OSError, urllib.error.URLError):
                    pass
                time.sleep(0.01)
            else:
                raise AssertionError("reconciliation did not finish")
            assert code == 200
            cold_ms = (time.monotonic() - started) * 1000
            code, health = fetch(f"http://127.0.0.1:{port}/healthz")
            assert code == (200 if status["healthy"] else 503), (code, health, status)
            assert health["healthy"] == status["healthy"]
            if stale:
                time.sleep(0.15)
                assert fetch(f"http://127.0.0.1:{port}/healthz")[0] == 503
            return status, round(cold_ms, 1)
        finally:
            process.send_signal(signal.SIGTERM)
            process.wait(timeout=3)
            assert process.returncode == 0, process.returncode


def run_case(binary, name, torrents, expected, *, healthy=True, ballast=True, updates=None,
             auth=False, failure=None, malformed=False, lost_ack=None, delay=0, restart=None, stale=False):
    with tempfile.TemporaryDirectory(prefix="housekeeper-e2e-") as root:
        sentinel = Path(root) / "payload-must-not-be-edited"
        sentinel.write_bytes(b"payload sentinel")
        items = list(torrents)
        if ballast:
            items.insert(0, torrent("ballast", BALLAST // UNIT, BALLAST // UNIT, "stoppedUP", ADMITTED + "," + KEEP))
        srv = QBit(items, root, auth=auth, failure=failure, malformed=malformed, lost_ack=lost_ack, delay=delay)
        thread = threading.Thread(target=srv.serve_forever, daemon=True)
        thread.start()
        try:
            actual_root = root if name != "missing-filesystem" else str(Path(root) / "absent")
            status, cold_ms = poll_once(binary, srv, actual_root, updates, stale)
            assert status["healthy"] == healthy, (name, status)
            assert "secret" not in json.dumps(status), "password leaked in status"
            assert srv.calls == expected, (name, srv.calls, expected, status)
            assert sentinel.read_bytes() == b"payload sentinel", name
            if auth:
                assert srv.logins == 1, srv.logins
            if restart is not None:
                srv.calls.clear()
                srv.failure = srv.lost_ack = None
                status, _ = poll_once(binary, srv, root, updates)
                assert status["healthy"] and srv.calls == restart, (name, srv.calls, restart, status)
            return cold_ms
        finally:
            srv.shutdown()
            srv.server_close()
            thread.join()


def cases():
    yield "admit-once-across-restart", [torrent("new", tags="")], admission("new", True), dict(restart=[])
    yield "optional-cookie-auth", [torrent("new")], admission("new"), dict(auth=True)
    yield "failed-authentication", [torrent("new")], [], dict(auth=True, failure="login", healthy=False)
    yield "manual-stop-respected", [torrent("manual", tags=ADMITTED)], [], {}
    yield "waiting-restopped", [torrent("waiting", state="downloading")], [action("stop", "waiting")], dict(restart=admission("waiting"))
    yield "unmanaged-restopped", [torrent("new", state="downloading", tags="")], [action("stop", "new"), action("addTags", "new", WAITING)], dict(restart=admission("new"))
    yield "metadata-in-progress", [torrent("magnet", 0, state="metaDL", tags="")], [], {}
    yield "oversized", [torrent("huge", tags="", size=(BALLAST // UNIT) + 101, state="downloading")], [action("stop", "huge"), action("addTags", "huge", REJECTED)], {}
    yield "full-reservations", [torrent("active", 60, 5, "downloading", ADMITTED, added_on=0), torrent("older", 30, added_on=1, tags=WAITING+","+KEEP), torrent("newer", 20, added_on=2)], admission("older"), {}
    yield "oldest-waiting-blocks-newer", [torrent("active", 80, 5, "downloading", ADMITTED + "," + KEEP), torrent("older", 30, added_on=1), torrent("newer", 10, added_on=2)], [], {}
    yield "interrupted-reservation", [torrent("transition", 80, tags=ADMITTED + "," + WAITING)], [action("start", "transition"), action("removeTags", "transition", WAITING)], {}
    yield "overbooked-interruption", [torrent("active", 40, tags=ADMITTED + "," + KEEP), torrent("transition", 80, tags=ADMITTED + "," + WAITING, state="downloading")], [action("stop", "transition")], {}
    yield "retention-oldest-completion", [torrent("newer", 20, 20, "uploading", ADMITTED, completion_on=NOW-8*86400, ratio=1), torrent("oldest", 40, 40, "uploading", ADMITTED, completion_on=NOW-10*86400, ratio=1), torrent("waiting", 30)], [action("delete", "oldest"), action("delete", "newer")], dict(restart=admission("waiting"))
    for field, value in (("completion_on", 0), ("completion_on", NOW+86400), ("completion_on", NOW-6*86400), ("ratio", 0.999), ("completed", 39*UNIT), ("amount_left", 1), ("progress", 0.99), ("state", "checkingUP"), ("hash", " unsafe"), ("tags", ADMITTED+","+KEEP)):
        item = torrent("retained", 40, 40, "uploading", ADMITTED, completion_on=NOW-8*86400, ratio=1)
        item[field] = value
        yield f"retention-guard-{field}-{value}", [item], [], {}
    yield "pressure-minimum-oldest-set", [torrent("newest", 20, 20, "uploading", ADMITTED, added_on=NOW-86400), torrent("second", 30, 30, "uploading", ADMITTED, added_on=NOW-2*86400), torrent("oldest", 30, 20, "downloading", ADMITTED, added_on=NOW-3*86400), torrent("waiting", 60)], [action("delete", "oldest"), action("delete", "second")], dict(restart=admission("waiting"))
    for field, value in (("added_on", 0), ("added_on", NOW+86400), ("progress", 0.75), ("completed", -1), ("amount_left", -1), ("state", "checkingDL"), ("state", "missingFiles"), ("state", "unknown"), ("hash", " unsafe"), ("tags", ADMITTED+","+KEEP)):
        item = torrent("unsafe", 80, 20, "downloading", ADMITTED)
        item[field] = value
        yield f"pressure-guard-{field}-{value}", [item, torrent("waiting", 30)], [], {}
    for path in ("@root2", "@root/../outside", "", "relative"):
        yield f"off-volume-{path}", [torrent("unsafe", save_path=path, state="downloading", tags=ADMITTED)], [action("stop", "unsafe"), action("addTags", "unsafe", REJECTED), action("removeTags", "unsafe", ADMITTED)], {}
    yield "off-volume-temp", [torrent("unsafe", download_path="/outside")], [action("addTags", "unsafe", REJECTED), action("removeTags", "unsafe", WAITING)], {}
    yield "safe-normalized-path", [torrent("safe", save_path="@root/a/../b", download_path="@root/.incomplete")], admission("safe"), {}
    yield "filesystem-usage-blocks", [torrent("waiting", 20)], [], dict(ballast=False, updates={"SOFT_CAP_BYTES":"1"})
    # Oversize causes rejection; a larger cap below actual disk usage isolates the storage guard.
    yield "untracked-storage-blocks", [dict(torrent("waiting"), size=1, amount_left=1)], [], dict(ballast=False, updates={"SOFT_CAP_BYTES":"100"})
    yield "missing-filesystem", [torrent("waiting")], [], dict(healthy=False)
    yield "api-unavailable", [torrent("waiting")], [], dict(healthy=False, failure="info")
    yield "malformed-json", [torrent("waiting")], [], dict(healthy=False, malformed=True)
    yield "request-timeout", [torrent("waiting")], [], dict(healthy=False, delay=0.2, updates={"REQUEST_TIMEOUT":"20ms"})
    yield "failed-reservation", [torrent("waiting")], [action("addTags", "waiting", ADMITTED)], dict(healthy=False, failure="addTags")
    yield "failed-start-recovery", [torrent("waiting")], admission("waiting")[:2], dict(healthy=False, failure="start", restart=[action("start", "waiting"), action("removeTags", "waiting", WAITING)])
    yield "lost-start-ack", [torrent("waiting")], admission("waiting")[:2], dict(healthy=False, lost_ack="start", restart=[action("removeTags", "waiting", WAITING)])
    yield "lost-delete-ack", [torrent("oldest", 20, 20, "uploading", ADMITTED, completion_on=NOW-10*86400, ratio=1), torrent("newer", 20, 20, "uploading", ADMITTED, completion_on=NOW-8*86400, ratio=1)], [action("delete", "oldest")], dict(healthy=False, lost_ack="delete", restart=[action("delete", "newer")])
    yield "go-duration-grammar", [], [], dict(updates={"MIN_COMPLETED_AGE":"+1h2m3.5s", "POLL_INTERVAL":"1h.5m", "REQUEST_TIMEOUT":"1000000µs"})
    yield "stale-health", [], [], dict(stale=True, updates={"HEALTH_MAX_AGE":"100ms"})


def invalid_configs(binary):
    for key, values in {
        "MIN_RATIO": ["NaN", "+Inf", "-Inf", "-1"], "DOWNLOAD_PATH": ["/", "/a/..", "relative"],
        "SOFT_CAP_BYTES": ["0", "-1", "9223372036854775808"],
        "POLL_INTERVAL": ["0", "-1s", "1d", "1.2.3s"], "MIN_COMPLETED_AGE": ["-1s"],
        "REQUEST_TIMEOUT": ["0s"], "QBITTORRENT_USERNAME": ["unpaired"], "QBITTORRENT_URL": ["ftp://localhost"],
    }.items():
        for value in values:
            env = env_for("/unused", free_port(), 1, {key:value})
            completed = subprocess.run([binary], env=env, capture_output=True, timeout=3)
            assert completed.returncode != 0, (key, value)


def polling_recovery(binary):
    """An unhealthy process recovers on a later poll without a restart."""
    with tempfile.TemporaryDirectory(prefix="housekeeper-poll-") as root:
        srv = QBit([], root, failure="info")
        thread = threading.Thread(target=srv.serve_forever, daemon=True)
        thread.start()
        port = free_port()
        env = env_for(root, port, srv.server_port, {"POLL_INTERVAL":"50ms"})
        with tempfile.TemporaryFile() as output:
            process = subprocess.Popen([binary], env=env, stdout=output, stderr=output)
            try:
                for wanted in (False, True):
                    deadline = time.monotonic() + 3
                    while time.monotonic() < deadline:
                        try:
                            _, status = fetch(f"http://127.0.0.1:{port}/status")
                            if status["message"] != "waiting for first reconciliation" and status["healthy"] == wanted:
                                break
                        except (OSError, urllib.error.URLError):
                            pass
                        time.sleep(0.005)
                    else:
                        raise AssertionError("poll loop failed to change health")
                    srv.failure = None
                assert len([r for r in srv.requests if r == "info"]) >= 2
                samples = []
                for _ in range(10):
                    started = time.monotonic()
                    assert fetch(f"http://127.0.0.1:{port}/healthz")[0] == 200
                    samples.append((time.monotonic() - started)*1000)
                # The listener must retain HTTP keepalive and bound slow headers.
                conn = http.client.HTTPConnection("127.0.0.1", port, timeout=1)
                for _ in range(2):
                    conn.request("GET", "/status")
                    response = conn.getresponse()
                    assert response.status == 200
                    response.read()
                    assert conn.sock is not None
                conn.close()
                with socket.create_connection(("127.0.0.1", port), timeout=7) as slow:
                    slow.sendall(b"GET /status HTTP/1.1\r\nHost: localhost\r\n")
                    started = time.monotonic()
                    response = slow.recv(1024)
                    assert not response or b"408" in response or b"400" in response
                    assert time.monotonic() - started < 6.5, "slow header deadline lost"
                return round(max(samples), 2)
            finally:
                process.send_signal(signal.SIGTERM)
                process.wait(timeout=3)
                assert process.returncode == 0
                srv.shutdown()
                srv.server_close()
                thread.join()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    args = parser.parse_args()
    binary = str(Path(args.binary).resolve())
    times = []
    count = 0
    for name, torrents, expected, options in cases():
        # Explicit rejection contract for a torrent larger than a one-byte cap.
        if name == "filesystem-usage-blocks":
            expected = [action("addTags", "waiting", REJECTED), action("removeTags", "waiting", WAITING)]
        cold_ms = run_case(binary, name, torrents, expected, **options)
        times.append(cold_ms)
        count += 1
        print(f"PASS {name} cold_ms={cold_ms}", flush=True)
    invalid_configs(binary)
    warm_max = polling_recovery(binary)
    times.sort()
    print(json.dumps({"binary":binary,"scenarios":count,"cold_poll_median_ms":times[len(times)//2],
                      "cold_poll_p95_ms":times[int(len(times)*.95)],"cold_poll_max_ms":max(times),
                      "warm_health_max_ms":warm_max}))


if __name__ == "__main__":
    main()
