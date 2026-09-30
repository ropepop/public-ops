#!/usr/bin/env python3
"""Exercise real auth HTTP handlers with disposable issuer and sidecar boundaries.

Pass the retained Go executable or native candidate. No live identity, database,
phone, browser profile, external issuer, or public interface is used.
"""
import base64
import hashlib
import hmac
import http.client
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import threading
import time
from urllib.parse import parse_qs, urlencode, urlsplit

from auth_config_compat import Process
from legacy_go import build_helper

ROOT = Path(__file__).resolve().parents[2]
KEY = "synthetic-http-session-key-not-a-real-secret"
SIDECAR_KEY = "synthetic-http-sidecar-key-not-a-real-secret"
MEMBER = "member@example.test"
OUTSIDER = "outsider@example.test"
INVITE = "12345678"
HASH = hashlib.sha256(INVITE.encode()).hexdigest()
FLOW = ["ticket_remote_auth_" + v for v in ["verifier", "state", "return_to", "invite_hash"]]


class Browser:
    def __init__(self, origin):
        self.origin = origin
        self.cookies = {}
    def request(self, path, method="GET", body=None, headers=None):
        conn = http.client.HTTPConnection(urlsplit(self.origin).netloc, timeout=5)
        headers = dict(headers or {})
        if self.cookies:
            headers["Cookie"] = "; ".join(f"{k}={v}" for k, v in self.cookies.items())
        conn.request(method, path, body=body, headers=headers)
        reply = conn.getresponse()
        status, fields, data = reply.status, reply.getheaders(), reply.read()
        conn.close()
        response_cookies = {}
        for key, value in fields:
            if key.lower() == "set-cookie":
                parsed = SimpleCookie(); parsed.load(value)
                for name, cookie in parsed.items():
                    response_cookies[name] = cookie
                    if cookie["max-age"] == "0": self.cookies.pop(name, None)
                    else: self.cookies[name] = cookie.coded_value
        return status, dict((k.lower(), v) for k, v in fields), data, response_cookies


def run(binary, signer, temp):
    snapshot = {"ticket": {"id":"auth-fixture", "displayName":"Disposable auth fixture", "updatedAt":"2026-01-01T00:00:00Z"},
                "members":[{"email":MEMBER,"role":"member","active":True,"publicId":"MEMB"}],
                "viewers":[], "phone":{"id":"fixture","attachName":"Disposable phone","desiredState":"idle"},
                "stateBackend":"spacetime","serverTime":"2026-01-01T00:00:00Z","coldRestart":{}}
    invitation = {"id":"invitation-fixture","ticketId":"auth-fixture","status":"trial_active","activeSessionId":"trial-session",
                  "expiresAt":"2099-01-01T00:00:00Z","streamAllowanceMs":60000,"streamUsedMs":0,
                  "revokedAt":"","redeemedAt":"","leaseSequence":0}
    state = {"calls":[], "token_calls":[], "tokens":{}, "key":{}, "snapshot_fail":False, "redeem_fail":False, "errors":[]}
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def respond(self, code, value):
            data = value if isinstance(value, bytes) else json.dumps(value).encode()
            self.send_response(code); self.send_header("Content-Length", str(len(data))); self.send_header("Content-Type", "application/json"); self.end_headers()
            try: self.wfile.write(data)
            except (BrokenPipeError, ConnectionResetError): pass
        def do_GET(self): self.handle_request()
        def do_POST(self): self.handle_request()
        def handle_request(self):
            path = urlsplit(self.path).path
            body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            if path == "/issuer/.well-known/openid-configuration": return self.respond(200, {"jwks_uri":side_origin+"/keys"})
            if path == "/keys": return self.respond(200, {"keys":[state["key"]]})
            if path == "/issuer/token":
                form = parse_qs(body.decode()); state["token_calls"].append(form)
                code = form.get("code", [""])[0]
                if code == "provider-error": return self.respond(400, {"error":"access_denied","error_description":"Synthetic provider denied sign-in"})
                if code == "malformed": return self.respond(200, b'{')
                if code == "oversized": return self.respond(200, b'{"id_token":"'+b'x'*65536+b'"}')
                if code == "stream-tail":
                    data = json.dumps({"id_token":state["tokens"]["member"]}).encode()
                    self.send_response(200); self.send_header("Content-Length", str(len(data)+1000)); self.end_headers()
                    self.wfile.write(data); self.wfile.flush(); time.sleep(.8)
                    try: self.wfile.write(b' '*1000)
                    except (BrokenPipeError, ConnectionResetError): pass
                    return
                return self.respond(200, {"id_token":state["tokens"].get(code, "invalid")})
            if path == "/snapshot" or path.startswith("/internal/"):
                if self.headers.get("Authorization") != "Bearer "+SIDECAR_KEY:
                    state["errors"].append("sidecar authorization mismatch")
                    return self.respond(403, {})
                value = json.loads(body) if body else {}
                state["calls"].append((path, value))
                if path == "/snapshot": return self.respond(503 if state["snapshot_fail"] else 200, {} if state["snapshot_fail"] else snapshot)
                if path == "/internal/v1/member-token": return self.respond(200, {"token":"synthetic-member-token","expiresAt":"2099-01-01T00:00:00Z"})
                if path == "/internal/v1/guest-token": return self.respond(200, {"token":"synthetic-guest-token","expiresAt":"2099-01-01T00:00:00Z"})
                if path == "/internal/v1/invitations/lookup" and value.get("tokenHash") != HASH:
                    return self.respond(409, {"error":"invitation_unavailable"})
                if path in ["/internal/v1/invitations/lookup", "/internal/v1/invitations/status"]: return self.respond(200, invitation)
                if path == "/internal/v1/invitations/redeem":
                    if state["redeem_fail"] or value.get("tokenHash") != HASH: return self.respond(409, {"error":"invitation_unavailable"})
                    if value["email"] == OUTSIDER and not any(m["email"]==OUTSIDER for m in snapshot["members"]):
                        snapshot["members"].append({"email":OUTSIDER,"role":"member","active":True})
                    invitation["redeemedAt"] = "2026-09-29T00:00:00Z"
                    return self.respond(200, invitation)
                if path.startswith("/internal/v1/reducers/"): return self.respond(200, {"ok":True})
            return self.respond(404, {})
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    side_origin = f"http://127.0.0.1:{server.server_port}"
    worker = threading.Thread(target=server.serve_forever, daemon=True); worker.start()
    for code, email in [("member", MEMBER), ("outsider", OUTSIDER)]:
        fixture = signer.ask({"command":"fixture", "kid":"http-fixture", "claims":{"iss":side_origin+"/issuer", "aud":"synthetic-client", "email":email,
                         "email_verified":True,"sub":"synthetic-subject","iat":int(time.time())-5,"exp":int(time.time())+3600}})["value"]
        state["key"] = fixture["key"]; state["tokens"][code] = fixture["token"]
    with socket.socket() as reserved:
        reserved.bind(("127.0.0.1", 0)); port = reserved.getsockname()[1]
    origin = f"http://127.0.0.1:{port}"
    token_file = temp/"sidecar-token"; token_file.write_text(SIDECAR_KEY); token_file.chmod(0o600)
    env = {"PATH":os.environ["PATH"]}
    for key, value in {"BIND_ADDR":"127.0.0.1","PORT":str(port),"PUBLIC_BASE_URL":origin,"TICKET_ID":"auth-fixture",
        "TICKET_DISPLAY_NAME":"Disposable auth fixture","BOOTSTRAP_ADMIN_EMAIL":MEMBER,"AUTH_MODE":"spacetime",
        "SESSION_SIGNING_KEY":KEY,"SPACETIME_AUTH_CLIENT_ID":"synthetic-client","SPACETIME_AUTH_ISSUER":side_origin+"/issuer",
        "STATE_BACKEND":"spacetime","SPACETIME_DATABASE":"disposable-auth","SPACETIME_CLIENT_URL":side_origin,
        "SPACETIME_SIDECAR_WRITE_TOKEN_FILE":str(token_file),"PHONE_BASE_URL":side_origin,"PHONE_BACKEND_ID":"fixture",
        "ACTIVE_PHONE_BACKEND_FILE":str(temp/"active-phone.json")}.items(): env["TICKET_REMOTE_"+key] = value
    logs = (temp/"service.log").open("w+")
    process = None
    count = 0
    def launch():
        p = subprocess.Popen([str(binary)], env=env, stdout=logs, stderr=logs)
        for _ in range(100):
            assert p.poll() is None, ("process exited", logs.name)
            try:
                if Browser(origin).request("/api/v1/auth/config")[0] == 200: return p
            except (ConnectionError, OSError): pass
            time.sleep(.03)
        p.kill(); p.wait(); raise AssertionError("auth service did not listen")
    def expect(reply, code):
        nonlocal count
        assert reply[0] == code, (reply[0], code, reply[2][:500])
        count += 1
        return reply
    def start(browser, return_to="/", invite=False):
        reply = expect(browser.request("/api/v1/auth/start?"+urlencode({"returnTo":return_to, **({"invite":"1"} if invite else {})})), 302)
        query = parse_qs(urlsplit(reply[1]["location"]).query)
        assert query["state"] == [browser.cookies[FLOW[1]]]
        challenge = base64.urlsafe_b64encode(hashlib.sha256(browser.cookies[FLOW[0]].encode()).digest()).decode().rstrip("=")
        assert query["code_challenge"] == [challenge] and query["code_challenge_method"] == ["S256"]
        assert query["client_id"] == ["synthetic-client"] and query["redirect_uri"] == [origin+"/auth/callback"]
        for key in FLOW[:3]:
            cookie = reply[3][key]
            assert cookie["httponly"] and cookie["samesite"] == "Lax" and cookie["path"] == "/" and cookie["max-age"] == "600"
        return browser.cookies[FLOW[1]]
    def callback(browser, state_value, code="member"):
        return browser.request("/auth/callback?"+urlencode({"state":state_value,"code":code}))
    try:
        process = launch()
        browser = Browser(origin)
        config = expect(browser.request("/api/v1/auth/config"), 200)
        assert "no-store" in config[1]["cache-control"]
        assert json.loads(config[2])["auth"]["mode"] == "spacetime"
        for route in ["/api/v1/auth/start","/api/v1/auth/config","/auth/callback"]:
            expect(browser.request(route, "POST"), 405)
        expect(browser.request("/api/v1/auth/logout"), 405)
        expect(browser.request("/api/v1/auth/session", "PUT"), 405)
        expect(browser.request("/api/v1/auth/session"), 401)
        for source, expected in [("/admin?z=2&invite=secret&a=1", "/admin?a=1&z=2"), ("https://elsewhere.test/", "/"), ("//elsewhere.test/", "/"),
              ("/auth/callback?code=x", "/"), ("/%61uth/callback", "/"), ("/a/../admin", "/a/../admin"), ("relative?invite=x&tab=y", "relative?tab=y"),
              ("/bad%zz", "/"), ("/admin?x=bad;query&good=1", "/admin?good=1"), ("/admin?", "/admin?"), ("/admin#fragment", "/admin#fragment"), ("/a b", "/a%20b"),
              ("/ā?x=~*", "/%C4%81?x=~%2A"), ("/admin%2Ftab", "/admin%2Ftab"),
              ("/admin?bad=%zz&good=2", "/admin?good=2"), ("/admin#ā", "/admin#%C4%81"), ("/\\outside", "/%5Coutside")]:
            start(browser, source)
            assert browser.cookies[FLOW[2]] == expected, ("returnTo", source, browser.cookies[FLOW[2]], expected)
        state_value = start(browser, "/admin?tab=statistics&invite=hidden")
        token_count = len(state["token_calls"])
        reply = expect(callback(browser, state_value+"bad"), 401)
        assert not any(key in browser.cookies for key in FLOW) and len(state["token_calls"]) == token_count
        state_value = start(browser)
        expect(browser.request("/auth/callback?error=access_denied&error_description=synthetic"), 401)
        assert browser.cookies[FLOW[1]] == state_value
        for code in ["provider-error", "malformed", "oversized", "missing"]:
            expect(callback(browser, start(browser), code), 401)
            assert "ticket_remote_auth" not in browser.cookies
        expect(callback(browser, start(browser), "outsider"), 403)
        state["snapshot_fail"] = True
        expect(callback(browser, start(browser)), 503)
        state["snapshot_fail"] = False
        stream_browser = Browser(origin)
        stream_state = start(stream_browser)
        began = time.monotonic()
        expect(callback(stream_browser, stream_state, "stream-tail"), 302)
        assert time.monotonic()-began < .65, "decoder waited for trailing provider body"
        state_value = start(browser, "/admin?tab=statistics&invite=hidden")
        verifier = browser.cookies[FLOW[0]]
        reply = expect(callback(browser, state_value), 302)
        assert reply[1]["location"] == "/admin?tab=statistics"
        assert state["token_calls"][-1]["code_verifier"] == [verifier]
        assert state["token_calls"][-1]["grant_type"] == ["authorization_code"]
        cookie = reply[3]["ticket_remote_auth"]
        assert cookie["httponly"] and cookie["samesite"] == "Lax" and int(cookie["max-age"]) > 0
        session = json.loads(expect(browser.request("/api/v1/auth/session"), 200)[2])
        assert session["email"] == MEMBER and session["authenticated"] and session["spacetime"]["token"] == "synthetic-member-token"
        assert not session.get("guest") and "viewerPresence" not in session["state"]
        session_id = browser.cookies["ticket_remote_session"]
        process.terminate(); process.wait(timeout=5); process = launch()
        restarted = json.loads(expect(browser.request("/api/v1/auth/session"), 200)[2])
        assert restarted["email"] == MEMBER and restarted["sessionId"] == session_id
        expect(browser.request("/api/v1/auth/logout", "POST"), 200)
        assert "ticket_remote_auth" not in browser.cookies and browser.cookies["ticket_remote_session"] == session_id
        expect(browser.request("/api/v1/auth/session"), 401)
        for payload, code in [(b'{',400), (b'x'*32769,400), (b'{"idToken":5}',400), (b'{}',401), (b'{"idToken":null}',401), (b'null',401),
                               (b'{"IDTOKEN":"invalid"}',401), (b'{"idToken":"invalid"} {}',400)]:
            expect(browser.request("/api/v1/auth/session", "POST", payload), code)
        body = json.dumps({"idToken":state["tokens"]["member"]})
        posted = json.loads(expect(browser.request("/api/v1/auth/session", "POST", body), 200)[2])
        assert posted["email"] == MEMBER and posted["session"]["expires"] and posted["session"]["expiresAt"]
        for payload in [json.dumps({"IDTOKEN":state["tokens"]["member"]}), body[:-1]+',"idToken":null}']:
            expect(browser.request("/api/v1/auth/session", "POST", payload), 200)
        expect(browser.request("/api/v1/auth/session", "POST", '{"idToken":4,'+body[1:]), 400)
        # Invalid invitation never creates an auth cookie or grants membership.
        invite_browser = Browser(origin); invite_browser.cookies["ticket_remote_invitation"] = INVITE
        state["redeem_fail"] = True
        expect(callback(invite_browser, start(invite_browser, invite=True)), 403)
        assert "ticket_remote_auth" not in invite_browser.cookies
        state["redeem_fail"] = False
        # Guest scope survives session lookup and cannot become a member cookie.
        guest_payload = base64.urlsafe_b64encode(json.dumps({"invitationId":"invitation-fixture","sessionId":"trial-session","iat":int(time.time())-1,"exp":int(time.time())+3600},separators=(",",":")).encode()).decode().rstrip("=")
        message = "trguest1."+guest_payload
        invite_browser.cookies["ticket_remote_trial"] = message+"."+base64.urlsafe_b64encode(hmac.new(KEY.encode(), message.encode(), hashlib.sha256).digest()).decode().rstrip("=")
        guest = json.loads(expect(invite_browser.request("/api/v1/auth/session"), 200)[2])
        assert guest["guest"] and guest["email"] == "" and guest["spacetime"]["token"] == "synthetic-guest-token"
        assert "ticket_remote_auth" not in invite_browser.cookies
        reply = expect(callback(invite_browser, start(invite_browser, invite=True), "outsider"), 302)
        assert reply[1]["location"] == "/?registered=1"
        assert "ticket_remote_trial" not in invite_browser.cookies and "ticket_remote_invitation" not in invite_browser.cookies
        registered = json.loads(expect(invite_browser.request("/api/v1/auth/session"), 200)[2])
        assert registered["email"] == OUTSIDER and not registered.get("guest")
        # A forwarded IP from a direct peer must not bypass the visitor limit.
        process.terminate(); process.wait(timeout=5); process = launch()
        invitation["redeemedAt"] = ""
        known = Browser(origin); known.cookies["ticket_remote_invitation"] = INVITE
        start(known, invite=True)
        attempts = Browser(origin)
        for index in range(10):
            attempts.cookies["ticket_remote_invitation"] = f"{99000000+index:08d}"
            reply = expect(attempts.request("/api/v1/auth/start?invite=1", headers={"CF-Connecting-IP":f"192.0.2.{index+1}"}), 302 if index < 9 else 429)
            if index == 9:
                assert not reply[3] and 1 <= int(reply[1]["retry-after"]) <= 60
                assert json.loads(reply[2])["error"] == "invitation_rate_limited"
        start(known, invite=True)
        assert not state["errors"], state["errors"]
        forbidden_effects = [p for p, _ in state["calls"] if any(part in p for part in ["append-stream-command","begin-cold-restart","reserve-stream"])]
        assert not forbidden_effects, forbidden_effects
        print(f"PASS {count} HTTP auth checks: {binary}; restart/session/PKCE/invitation/guest/logout; no phone effects")
    except BaseException:
        logs.flush(); print("Service log:", (temp/"service.log").read_text()[-4000:], file=sys.stderr)
        raise
    finally:
        if process is not None:
            process.terminate()
            try: process.wait(timeout=5)
            except subprocess.TimeoutExpired: process.kill(); process.wait()
        logs.close(); server.shutdown(); worker.join(); server.server_close()


def main():
    if len(sys.argv) < 2: raise SystemExit("usage: auth_http_journeys.py <Go-or-Rust-service-binary> [...]")
    with tempfile.TemporaryDirectory(prefix="ticket-auth-http-") as directory:
        temp = Path(directory); helper = temp/"signer"
        build_helper(helper)
        signer = Process(helper)
        try:
            for index, binary in enumerate(sys.argv[1:]):
                case = temp/str(index); case.mkdir(); run(Path(binary).resolve(), signer, case)
        finally: signer.close()
    print("Disposable processes, keys, sidecar state, and listeners cleaned")

if __name__ == "__main__": main()
