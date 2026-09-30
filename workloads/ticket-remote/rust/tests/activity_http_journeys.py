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
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit
from auth_http_journeys import Browser, KEY, SIDECAR_KEY
from monitoring_http_journeys import cookie

EMAIL = "activity@example.test"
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
        process = launch(); state["calls"].clear(); slot = int(time.time()) // 5 - 1
        payload = {"accountScopeId": SCOPE, "slots": [slot, slot, 0, 0, 2**63-1, -2**63, slot+100]}
        result = json.loads(expect(request(payload), 200)[2])
        assert result["acknowledgedSlots"] == [slot] and result["discardedSlots"] == [0, 2**63-1, -2**63, slot+100]
        assert result["accountScopeId"] == SCOPE and result["serverTime"].endswith("Z") and result["serverVersion"].startswith("ticket-remote-")
        assert writes()[-1] == {"ticketId": "activity-fixture", "email": EMAIL, "slots": [slot]}
        # No snapshot/viewer/phone dependency; membership belongs to the reducer.
        state["snapshot_fail"] = True; state["calls"].clear()
        expect(request({"accountScopeId": SCOPE, "slots": []}), 200)
        assert [p for p, _ in state["calls"]] == ["/internal/v1/reducers/record-member-activity-slots"]
        state["snapshot_fail"] = False
        baseline = len(writes())
        for payload in [{}, None, "null", {"accountScopeId": SCOPE}, {"accountScopeId": SCOPE, "slots": None}, {"accountScopeId": SCOPE, "slots": [1.5]},
                        {"accountScopeId": SCOPE, "slots": ["1"]}, {"accountScopeId": SCOPE, "slots": [True]}, {"accountScopeId": SCOPE, "slots": [2**63]},
                        {"accountScopeId": SCOPE, "slots": list(range(721))}, {"accountScopeId": SCOPE, "slots": [], "email": "spoof"}, [], "{", "{} {}", " "*16385]:
            expect(request(payload), 400)
        expect(request({"accountScopeId": "wrong", "slots": []}), 403)
        expect(request({"accountScopeId": SCOPE, "slots": []}, email=""), 401)
        for method in ["GET", "PUT", "DELETE"]:
            reply = expect(request(None, method=method), 405); assert reply[1]["allow"] == "POST"
        for source in ["", "null", "https://wrong.example.test", origin+"/path", origin+"/", origin.replace("http:", "https:")]: expect(request({"accountScopeId": SCOPE, "slots": []}, source=source), 403)
        for content in ["", "text/plain", "application/json;bad"]: expect(request({"accountScopeId": SCOPE, "slots": []}, content=content), 400)
        assert len(writes()) == baseline
        for payload in [{"ACCOUNTSCOPEID": SCOPE, "SLOTS": [None, slot]}, '{"accountScopeId":"'+SCOPE+'","accountScopeId":null,"slots":['+str(slot)+']}', {"accountScopeId": SCOPE, "slots": [slot]*720}]:
            expect(request(payload, content="Application/JSON; charset=UTF-8"), 200); assert writes()[-1]["slots"] == [slot]
        payload='{"accountScopeId":"'+SCOPE+'","slots":['+str(slot)+'],"slots":[null]}'
        expect(request(payload),200);assert writes()[-1]["slots"]==[slot]
        for error, status in [("not_member", 403), ("forbidden", 403), ("unavailable", 503)]:
            state["error"] = error; reply = expect(request({"accountScopeId": SCOPE, "slots": [slot]}), status); assert reply[2] == b"activity_unavailable\n"
        state["error"] = ""
        # The acknowledgement must wait until the same write actually completes.
        state["blocked"] = True; entered.clear(); released.clear(); replies = []
        pending = threading.Thread(target=lambda: replies.append(request({"accountScopeId": SCOPE, "slots": [slot-2]}))); pending.start()
        assert entered.wait(2); assert not replies and slot-2 not in state["stored"]
        released.set(); pending.join(5); expect(replies[0], 200); assert slot-2 in state["stored"]; state["blocked"] = False
        # Lost acknowledgement may retry the idempotent write, never report success.
        state["lost"] = True
        expect(request({"accountScopeId": SCOPE, "slots": [slot-3]}), 503); assert slot-3 in state["stored"]
        state["lost"] = False
        expect(request({"accountScopeId": SCOPE, "slots": [slot-3]}), 200)
        before = state["stored"].copy(); process.terminate(); process.wait(5); process = launch()
        expect(request({"accountScopeId": SCOPE, "slots": [slot-3]}), 200); assert state["stored"] == before
        # Trial viewers are charged solely by their lease, including empty GETs.
        guest = Browser(origin)
        raw = base64.urlsafe_b64encode(json.dumps({"invitationId": "invite", "sessionId": "trial", "iat": int(time.time())-1, "exp": int(time.time())+3600}, separators=(",", ":")).encode()).decode().rstrip("=")
        message = "trguest1."+raw; guest.cookies["ticket_remote_trial"] = message+"."+base64.urlsafe_b64encode(hmac.new(KEY.encode(), message.encode(), hashlib.sha256).digest()).decode().rstrip("=")
        baseline = len(writes()); reply = expect(guest.request(PATH), 200); assert json.loads(reply[2]) == {"ok": True}; assert len(writes()) == baseline
        assert not state["errors"], state["errors"]
        print(f"activity HTTP journeys passed: {count} checks; confirmed receipt, lost acknowledgement, restart and guest ownership")
    finally:
        released.set()
        if process is not None: process.terminate(); process.wait(5)
        logs.close(); server.shutdown(); server.server_close(); thread.join(2)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="ticket-activity-http-") as directory: run(Path(sys.argv[1]).resolve(), Path(directory))
