#!/usr/bin/env python3
"""Compare actual Go/native activity receipts over disposable HTTP/state peers."""
import base64
import hashlib
import hmac
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import threading
import time
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit
from auth_http_journeys import Browser, KEY, SIDECAR_KEY
from monitoring_http_journeys import cookie

EMAIL = "user@example.invalid"
SCOPE = hashlib.sha256(EMAIL.encode()).hexdigest()
PATH = "/api/v1/activity"


def run(binary, temp):
    state = {"calls": [], "error": "", "stored": set(), "snapshot_fail": False, "blocked": False, "lost": False, "errors": []}
    entered, released = threading.Event(), threading.Event()
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def do_GET(self): self.handle_request()
        def do_POST(self): self.handle_request()
        def handle_request(self):
            path = urlsplit(self.path).path
            data = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            value = json.loads(data) if data else {}
            if self.headers.get("Authorization") != "Bearer " + SIDECAR_KEY: state["errors"].append("sidecar authorization")
            state["calls"].append((path, value)); status, result = 200, {}
            if path == "/snapshot":
                result = {"ticket": {"id": "activity-fixture"}, "members": [{"email": EMAIL, "role": "member", "active": True}], "phone": {"id": "fixture"}, "viewers": []}
                if state["snapshot_fail"]: status, result = 503, {"error": "unavailable"}
            elif path == "/internal/v1/reducers/record-member-activity-slots":
                assert value["ticketId"] == "activity-fixture" and value["email"] == EMAIL
                if state["blocked"]: entered.set(); released.wait(12)
                if state["error"]: status, result = 403 if state["error"] in ["not_member", "forbidden"] else 503, {"error": state["error"] + " synthetic-private-do-not-leak"}
                else:
                    state["stored"].update(value["slots"])
                    if state["lost"]: status, result = 503, {"error": "synthetic uncertain receipt"}
            elif path == "/internal/v1/invitations/status": result = {"id": "invite", "ticketId": "activity-fixture", "activeSessionId": "trial", "status": "trial_active"}
            raw = json.dumps(result).encode(); self.send_response(status); self.send_header("Content-Length", str(len(raw))); self.end_headers()
            try: self.wfile.write(raw)
            except (BrokenPipeError, ConnectionResetError): pass
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True); thread.start()
    side = f"http://127.0.0.1:{server.server_port}"
    with socket.socket() as sock: sock.bind(("127.0.0.1", 0)); port = sock.getsockname()[1]
    origin = f"http://127.0.0.1:{port}"
    token = temp / "sidecar-token"; token.write_text(SIDECAR_KEY); token.chmod(0o600)
    env = {"PATH": os.environ["PATH"]}
    for key, value in {"BIND_ADDR": "127.0.0.1", "PORT": str(port), "PUBLIC_BASE_URL": origin, "TICKET_ID": "activity-fixture", "BOOTSTRAP_ADMIN_EMAIL": EMAIL,
                       "AUTH_MODE": "spacetime", "SESSION_SIGNING_KEY": KEY, "SPACETIME_AUTH_CLIENT_ID": "synthetic", "SPACETIME_AUTH_ISSUER": side,
                       "STATE_BACKEND": "spacetime", "SPACETIME_DATABASE": "disposable-activity", "SPACETIME_CLIENT_URL": side, "SPACETIME_SIDECAR_WRITE_TOKEN_FILE": str(token),
                       "PHONE_BASE_URL": side, "PHONE_BACKEND_ID": "fixture", "ACTIVE_PHONE_BACKEND_FILE": str(temp / "backend.json")}.items(): env["TICKET_REMOTE_" + key] = value
    logs = (temp / "service.log").open("w+"); process = None; count = 0
    def launch():
        p = subprocess.Popen([str(binary)], env=env, stdout=logs, stderr=logs)
        for _ in range(200):
            assert p.poll() is None, ("process exited", (temp / "service.log").read_text())
            try:
                if Browser(origin).request("/api/v1/auth/config")[0] == 200: return p
            except OSError: pass
            time.sleep(.02)
        raise AssertionError("activity listener did not start")
    def request(payload, method="POST", content="application/json", source=None, email=EMAIL):
        browser = Browser(origin)
        if email: browser.cookies["ticket_remote_auth"] = cookie(email)
        headers = {"Content-Type": content}
        if source != "": headers["Origin"] = origin if source is None else source
        return browser.request(PATH, method, json.dumps(payload) if isinstance(payload, (dict, list)) else payload, headers)
    def expect(reply, status):
        nonlocal count
        assert reply[0] == status, (reply[0], status, reply[2]); assert "no-store" in reply[1].get("cache-control", ""), reply[1]
        assert b"synthetic-private" not in reply[2]; count += 1; return reply
    def writes(): return [v for path, v in state["calls"] if path.endswith("/record-member-activity-slots")]
    try:
        process = launch(); state["calls"].clear()
        # Neither current nor old browser payloads can write viewing history.
        for payload in [None, {}, {"accountScopeId": SCOPE, "slots": [int(time.time()) // 5]},
                        {"email": "user@example.invalid", "seconds": [int(time.time())]}, "invalid"]:
            result = json.loads(expect(request(payload), 200)[2])
            assert result["accountScopeId"] == SCOPE
            assert result["serverVersion"].startswith("ticket-remote-")
            assert abs(datetime.fromisoformat(result["serverTime"].replace("Z", "+00:00")).timestamp() - time.time()) < 5
            assert "acknowledgedSlots" not in result
        assert not writes()
        expect(request({}, email=""), 401)
        for method in ["GET", "PUT", "DELETE"]:
            assert expect(request(None, method=method), 405)[1]["allow"] == "POST"
        for source in ["", "null", "https://wrong.example.test", origin+"/path", origin+"/", origin.replace("http:", "https:")]:
            expect(request({}, source=source), 403)
        assert not writes()
        assert not state["errors"]
        print(f"Activity version-only HTTP checks passed ({count}); browser reports perform no usage writes")
    finally:
        released.set()
        if process is not None: process.terminate(); process.wait(5)
        logs.close(); server.shutdown(); server.server_close(); thread.join(2)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="ticket-activity-http-") as directory: run(Path(sys.argv[1]).resolve(), Path(directory))
