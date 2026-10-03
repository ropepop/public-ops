#!/usr/bin/env python3
"""Run monitoring browser-to-state HTTP contracts against real Go/native servers."""
import base64
import hashlib
import hmac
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
from urllib.parse import urlsplit
from auth_config_compat import Process
from legacy_go import build_helper
from auth_http_journeys import Browser, KEY, SIDECAR_KEY, ROOT

OWNER, ADMIN, MEMBER = "user@example.invalid", "user@example.invalid", "user@example.invalid"
ENDPOINT = "https://web.push.apple.com/disposable-subscription"


def cookie(email):
    raw = base64.urlsafe_b64encode(json.dumps({"email":email,"ver":1,"iat":int(time.time())-1,"exp":int(time.time())+3600},separators=(",",":")).encode()).decode().rstrip("=")
    signature = base64.urlsafe_b64encode(hmac.new(KEY.encode(),raw.encode(),hashlib.sha256).digest()).decode().rstrip("=")
    return f"trsess1.{raw}.{signature}"


def run(binary, fixture, temp):
    snapshot = {"ticket":{"id":"monitor-fixture","displayName":"Disposable monitoring"},"members":[{"email":email,"role":role,"active":True} for email,role in [(OWNER,"owner"),(ADMIN,"admin"),(MEMBER,"member")]],"phone":{"id":"fixture"},"viewers":[]}
    health = {"enabled":False,"status":"ready","reason":"ticket_detail","lastCheckedAtMs":123,"problemStartedAtMs":0,"alertSent":False}
    state = {"calls":[],"sub":{},"fail":"","errors":[]}
    class Handler(BaseHTTPRequestHandler):
        def log_message(self,*_): pass
        def do_GET(self): self.handle_request()
        def do_POST(self): self.handle_request()
        def handle_request(self):
            path=urlsplit(self.path).path
            body=self.rfile.read(int(self.headers.get("Content-Length","0"))); value=json.loads(body) if body else {}
            if self.headers.get("Authorization") != "Bearer "+SIDECAR_KEY: state["errors"].append("bad sidecar credential")
            state["calls"].append((path,value)); status=200; result={}
            if path=="/snapshot": result=snapshot
            elif path=="/internal/v1/monitoring": result=health
            elif path=="/internal/v1/reducers/set-monitoring":
                assert value["actorEmail"]==OWNER
                health["enabled"]=value["enabled"]
            elif path=="/internal/v1/push-subscription": result={"subscribed":state["sub"].get(value["email"],{}).get("enabled",False)}
            elif path=="/internal/v1/reducers/set-push-subscription": state["sub"][value["email"]]=value
            elif path=="/internal/v1/push-deliveries": result={"deliveries":[]}
            elif path=="/internal/v1/monitoring/events": status=503
            if state["fail"] and path in ["/internal/v1/monitoring","/internal/v1/push-subscription"]:
                status=403 if state["fail"]=="forbidden" else 503
                result={"error":state["fail"]+" synthetic-private-endpoint-do-not-leak"}
            raw=json.dumps(result).encode();self.send_response(status);self.send_header("Content-Length",str(len(raw)));self.end_headers()
            try:self.wfile.write(raw)
            except (BrokenPipeError,ConnectionResetError):pass
    server=ThreadingHTTPServer(("127.0.0.1",0),Handler); side=f"http://127.0.0.1:{server.server_port}"
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
    origin=f"http://127.0.0.1:{port}"
    token=temp/"sidecar-token";token.write_text(SIDECAR_KEY);token.chmod(0o600)
    push=temp/"push.json";push.write_text(json.dumps({"publicKey":fixture["publicKey"],"privateKey":fixture["privateKey"]}));push.chmod(0o600)
    env={"PATH":os.environ["PATH"]}
    for k,v in {"BIND_ADDR":"127.0.0.1","PORT":str(port),"PUBLIC_BASE_URL":origin,"TICKET_ID":"monitor-fixture","BOOTSTRAP_ADMIN_EMAIL":OWNER,
        "AUTH_MODE":"spacetime","SESSION_SIGNING_KEY":KEY,"SPACETIME_AUTH_CLIENT_ID":"synthetic","SPACETIME_AUTH_ISSUER":side,
        "STATE_BACKEND":"spacetime","SPACETIME_DATABASE":"disposable-monitor","SPACETIME_CLIENT_URL":side,"SPACETIME_SIDECAR_WRITE_TOKEN_FILE":str(token),
        "PHONE_BASE_URL":side,"PHONE_BACKEND_ID":"fixture","ACTIVE_PHONE_BACKEND_FILE":str(temp/"backend.json"),"WEB_PUSH_KEY_FILE":str(push)}.items():env["TICKET_REMOTE_"+k]=v
    logs=(temp/"service.log").open("w+");process=None;count=0
    def launch(check=True):
        p=subprocess.Popen([str(binary)],env=env,stdout=logs,stderr=logs)
        if not check:return p
        for _ in range(150):
            assert p.poll() is None, ("process exited", (temp/"service.log").read_text())
            try:
                if Browser(origin).request("/api/v1/auth/config")[0]==200:return p
            except OSError:pass
            time.sleep(.02)
        raise AssertionError("monitor fixture never listened")
    def request(email,path="/api/v1/admin/monitoring",method="GET",payload=None,content="application/json"):
        browser=Browser(origin)
        if email:browser.cookies["ticket_remote_auth"]=cookie(email)
        return browser.request(path,method,json.dumps(payload) if isinstance(payload,(dict,list)) else payload,{"Content-Type":content})
    def expect(reply,code):
        nonlocal count
        assert reply[0]==code,(reply[0],code,reply[2]);assert "no-store" in reply[1].get("cache-control",""),reply[1];count+=1;return reply
    try:
        process=launch()
        for email,status in [("",401),(MEMBER,403),(ADMIN,200),(OWNER,200)]:
            reply=expect(request(email),status)
            if status==200:
                value=json.loads(reply[2]);assert value["canManageMonitoring"]==(email==OWNER) and value["vapidPublicKey"]==fixture["publicKey"] and value["pushAvailable"]
        expect(request(ADMIN,method="POST",payload={"enabled":True}),403)
        expect(request(OWNER,method="POST",payload={"enabled":True}),200);assert health["enabled"]
        for payload in [{},{"enabled":None},{"enabled":"true"},{"enabled":True,"email":"spoof"},'{', '{"enabled":true} {}', ' '*8193]:
            expect(request(OWNER,method="POST",payload=payload),400)
        expect(request(OWNER,method="PUT"),405)
        for content in ["text/plain","application/json;bad",""]:expect(request(OWNER,method="POST",payload={"enabled":False},content=content),400)
        expect(request(OWNER,method="POST",payload={"enabled":False},content="Application/JSON; charset=UTF-8"),200);assert not health["enabled"]
        expect(request(OWNER,method="POST",payload={"EnAbLeD":True}),200);assert health["enabled"]
        reply=expect(request(OWNER,method="POST",payload="null"),400);assert reply[2]==b"enabled_required\n"
        notify="/api/v1/admin/notifications"
        expect(request(ADMIN,notify,"POST",'{"AcTiOn":"status","EnDpOiNt":null}'),200)
        expect(request(ADMIN,notify,"POST",'{"action":"status","action":null}'),200)
        expect(request(ADMIN,notify,"POST",'{"action":4,"action":"status"}'),400)
        expect(request(ADMIN,notify),405)
        value=json.loads(expect(request(ADMIN,notify,"POST",{"action":"status"}),200)[2]);assert value=={"subscribed":False}
        for endpoint in ["https://localhost/x","http://web.push.apple.com/x","https://web.push.apple.com.evil.test/x","https://user@example.invalid/x","https://web.push.apple.com:8443/x","https://127.0.0.1/x","https://%77eb.push.apple.com/x","https://web.push.apple.com:0443/x","https://web.push.apple.com/x#fragment","https://web.push.apple.com/"+"x"*2048]:
            expect(request(ADMIN,notify,"POST",{"action":"status","endpoint":endpoint}),400)
        for endpoint in [ENDPOINT,"https://fcm.googleapis.com/x","https://push.services.mozilla.com/x","https://updates.push.services.mozilla.com/x","https://abc.notify.windows.com/x","https://abc.push.apple.com:443/x"]:
            expect(request(ADMIN,notify,"POST",{"action":"status","endpoint":endpoint}),200)
        for payload in [{"action":"unknown"},{"action":"subscribe"},{"action":"unsubscribe"},{"action":"status","extra":1},{"action":"subscribe","subscription":{"endpoint":ENDPOINT,"keys":{"p256dh":"bad","auth":fixture["auth"]}}}]:
            expect(request(ADMIN,notify,"POST",payload),400)
        subscription={"endpoint":ENDPOINT,"expirationTime":None,"keys":{"p256dh":fixture["p256dh"],"auth":fixture["auth"]}}
        value=json.loads(expect(request(ADMIN,notify,"POST",{"action":"subscribe","subscription":subscription}),200)[2]);assert value["subscribed"]
        assert state["sub"][ADMIN]=={"ticketId":"monitor-fixture","email":ADMIN,"endpoint":ENDPOINT,"p256dh":fixture["p256dh"],"auth":fixture["auth"],"enabled":True}
        mixed={"AcTiOn":"subscribe","SuBsCrIpTiOn":{"EnDpOiNt":ENDPOINT,"KeYs":{"P256DH":fixture["p256dh"],"AuTh":fixture["auth"]}}}
        expect(request(ADMIN,notify,"POST",mixed),200)
        merged=json.dumps({"action":"subscribe","subscription":subscription})[:-1]+',"subscription":{"keys":{"auth":null}}}'
        expect(request(ADMIN,notify,"POST",merged),200);assert state["sub"][ADMIN]["auth"]==fixture["auth"]
        assert json.loads(expect(request(ADMIN,notify,"POST",{"action":"status","endpoint":ENDPOINT}),200)[2])["subscribed"]
        expect(request(ADMIN,notify,"POST",{"action":"unsubscribe","endpoint":ENDPOINT}),200);assert not state["sub"][ADMIN]["enabled"]
        for reason,status in [("forbidden",403),("unavailable",503)]:
            state["fail"]=reason
            reply=expect(request(OWNER),status);assert reply[2]==b"notifications_unavailable\n"
            reply=expect(request(ADMIN,notify,"POST",{"action":"status","endpoint":ENDPOINT}),status);assert reply[2]==b"notifications_unavailable\n"
        state["fail"]=""
        snapshot["members"][1]["active"]=False
        expect(request(ADMIN),403)
        worker=expect(request("","/ticket-notifications-sw.js"),200)
        assert worker[1]["service-worker-allowed"]=="/" and b"push" in worker[2]
        head=expect(request("","/ticket-notifications-sw.js","HEAD"),200);assert not head[2]
        expect(request("","/ticket-notifications-sw.js","POST"),405)
        process.terminate();process.wait(timeout=5)
        for mode in ["public","mismatch","symlink","oversized"]:
            if push.is_symlink():push.unlink()
            push.write_text(json.dumps({"publicKey":fixture["publicKey"],"privateKey":fixture["privateKey"]}));push.chmod(0o600)
            if mode=="public":push.chmod(0o644)
            if mode=="mismatch":push.write_text(json.dumps({"publicKey":"bad","privateKey":fixture["privateKey"]}))
            if mode=="symlink":
                actual=temp/"key.actual";push.rename(actual);push.symlink_to(actual)
            if mode=="oversized":push.write_text(" "*1025)
            process=launch(False);process.wait(timeout=5);assert process.returncode!=0,mode;count+=1
        assert not state["errors"]
        assert not any("claim-push" in p or "finish-push" in p or "append-stream-command" in p for p,_ in state["calls"])
        print(f"PASS {count} monitoring HTTP/keyfile checks: {binary}; all state disposable; no notification sent")
    except BaseException:
        logs.flush();print((temp/"service.log").read_text()[-3000:],file=sys.stderr);raise
    finally:
        if process and process.poll() is None:process.kill();process.wait()
        logs.close();server.shutdown();thread.join();server.server_close()


def main():
    if len(sys.argv)<2:raise SystemExit("usage: monitoring_http_journeys.py <service> [...]")
    with tempfile.TemporaryDirectory(prefix="ticket-monitor-http-") as directory:
        temp=Path(directory);helper=temp/"keys"
        build_helper(helper)
        process=Process(helper)
        try:fixture=process.ask({"command":"push_fixture"})["value"]
        finally:process.close()
        for index,binary in enumerate(sys.argv[1:]):
            case=temp/str(index);case.mkdir();run(Path(binary).resolve(),fixture,case)
    print("Disposable listeners/processes/key files removed")
if __name__=="__main__":main()
