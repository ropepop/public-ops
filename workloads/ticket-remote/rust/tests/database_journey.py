#!/usr/bin/env python3
"""Go -> native -> Go over one populated disposable Ticket database and sidecar.

Only the temporary module's pinned issuer URL changes to a loopback RSA issuer.
Actual JWT validation, role checks, production reducers/views, sidecar and service
executables run unchanged. No production endpoint, signing key or phone is used.
"""
import base64
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from auth_http_journeys import Browser, KEY, SIDECAR_KEY
from monitoring_http_journeys import cookie

ROOT = Path(__file__).resolve().parents[2]
OWNER = "owner@example.test"
MEMBER = "member@example.test"
TICKET = "native-fixture"
DATABASE = "ticket-native-fixture"

def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0)); return sock.getsockname()[1]

def command(args, **kwargs):
    result = subprocess.run(args, capture_output=True, **kwargs)
    if result.returncode:
        raise RuntimeError(f"fixture command failed: {args[0]} {args[1]}: {result.stderr.decode()[-1200:]}")
    return result.stdout

def wait(check, seconds=20):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            value = check()
            if value: return value
        except (OSError, ValueError): pass
        time.sleep(.05)
    raise AssertionError("disposable fixture did not become ready")

def main():
    assert len(sys.argv) == 3, "pass actual Go baseline and native executable"
    go, native = [str(Path(v).resolve()) for v in sys.argv[1:]]
    sidecar_binary = ROOT / "spacetime-sidecar/target/debug/ticket-remote-spacetime-sidecar"
    children, files = [], []
    with tempfile.TemporaryDirectory(prefix="ticket-native-database-") as temp:
        directory = Path(temp)
        key = directory / "rsa.pem"
        command(["openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", str(key)])
        key.chmod(0o600)
        der = command(["openssl", "rsa", "-in", str(key), "-RSAPublicKey_out", "-outform", "DER"])
        modulus = bytes.fromhex(command(["openssl", "rsa", "-in", str(key), "-noout", "-modulus"]).decode().strip().split("=", 1)[1])
        jwk = {"kty":"RSA", "alg":"RS256", "use":"sig", "kid":hashlib.sha256(der).hexdigest()[:16],
               "n":base64.urlsafe_b64encode(modulus).decode().rstrip("="), "e":"AQAB"}
        paths = []
        class Issuer(BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def do_GET(self):
                paths.append(self.path)
                value = {"keys":[jwk]} if self.path.endswith("/keys") else {"issuer":issuer, "jwks_uri":issuer+"/keys", "id_token_signing_alg_values_supported":["RS256"]}
                raw=json.dumps(value).encode(); self.send_response(200); self.send_header("Content-Length", str(len(raw))); self.send_header("Content-Type", "application/json"); self.end_headers(); self.wfile.write(raw)
        provider=ThreadingHTTPServer(("127.0.0.1",0),Issuer)
        issuer=f"http://127.0.0.1:{provider.server_port}/issuer"
        worker=threading.Thread(target=provider.serve_forever,daemon=True);worker.start()
        module=directory/"module"
        shutil.copytree(ROOT/"spacetimedb/src",module/"src")
        for name in ("Cargo.toml","Cargo.lock"):shutil.copy2(ROOT/"spacetimedb"/name,module/name)
        source=(module/"src/lib.rs").read_text()
        original='const SERVICE_OIDC_ISSUER: &str = "https://vilciens.kontrole.info/oidc";'
        assert source.count(original)==1
        (module/"src/lib.rs").write_text(source.replace(original,f'const SERVICE_OIDC_ISSUER: &str = "{issuer}";'))
        target=ROOT/"spacetimedb/target/native-service-fixture"
        command(["spacetime","build","--module-path",str(module)],cwd=directory,env={**os.environ,"CARGO_TARGET_DIR":str(target),"CARGO_BUILD_JOBS":"1"})
        wasm=target/"wasm32-unknown-unknown/release/ticket_remote_spacetimedb.wasm"
        db_port, side_port, web_port=port(),port(),port()
        database=f"http://127.0.0.1:{db_port}"
        side=f"http://127.0.0.1:{side_port}"
        origin=f"http://127.0.0.1:{web_port}"
        def launch(args, env=None, name="process"):
            log=(directory/(name+".log")).open("w+");files.append(log)
            process=subprocess.Popen(args,env=env,stdout=log,stderr=log);children.append(process);return process
        def get(url):
            with urllib.request.urlopen(url,timeout=2) as response:return json.load(response)
        try:
            database_process=launch(["spacetime","start","--listen-addr",f"127.0.0.1:{db_port}","--data-dir",str(directory/"data"),"--non-interactive"],name="database")
            wait(lambda: urllib.request.urlopen(database+"/v1/ping",timeout=1).close() or database_process.poll() is None)
            command(["spacetime","publish","--server",database,"--no-config","--yes","--bin-path",str(wasm),"--delete-data=never",DATABASE],cwd=directory)
            token=directory/"sidecar-token";token.write_text(SIDECAR_KEY);token.chmod(0o600)
            env={"PATH":os.environ["PATH"]}
            values={"TICKET_ID":TICKET,"SPACETIME_HOST":database,"SPACETIME_DATABASE":DATABASE,"SPACETIME_CLIENT_URL":side,
                    "SPACETIME_SIDECAR_BIND_ADDR":f"127.0.0.1:{side_port}","SPACETIME_SIDECAR_WRITE_TOKEN_FILE":str(token),
                    "SPACETIME_JWT_PRIVATE_KEY_FILE":str(key),"SPACETIME_OIDC_ISSUER":issuer,"SPACETIME_OIDC_AUDIENCE":"train-bot-web",
                    "OPERATIONAL_LOGGING_HOST":database,"OPERATIONAL_LOGGING_DATABASE":"missing-disposable-log",
                    "BIND_ADDR":"127.0.0.1","PORT":str(web_port),"PUBLIC_BASE_URL":origin,"BOOTSTRAP_ADMIN_EMAIL":OWNER,
                    "AUTH_MODE":"spacetime","SESSION_SIGNING_KEY":KEY,"SPACETIME_AUTH_CLIENT_ID":"fixture","SPACETIME_AUTH_ISSUER":issuer,
                    "STATE_BACKEND":"spacetime","PHONE_BASE_URL":"http://127.0.0.1:9","PHONE_BACKEND_ID":"fixture",
                    "ACTIVE_PHONE_BACKEND_FILE":str(directory/"active.json")}
            env.update({"TICKET_REMOTE_"+k:v for k,v in values.items()})
            side_process=launch([str(sidecar_binary)],env,name="sidecar")
            try:wait(lambda:get(side+"/healthz").get("subscribed"),30)
            except AssertionError:
                health=get(side+"/healthz");raise AssertionError({"sidecar_ready":health,"issuer_paths":paths})
            owner=Browser(origin);owner.cookies["ticket_remote_auth"]=cookie(OWNER)
            member=Browser(origin);member.cookies["ticket_remote_auth"]=cookie(MEMBER)
            guest=Browser(origin)
            checks=0
            measurements=[]
            def request(browser,path,method="GET",payload=None,status=200):
                nonlocal checks
                response=browser.request(path,method,json.dumps(payload) if payload is not None else None,{"Content-Type":"application/json","Origin":origin})
                assert response[0]==status,(path,response[0],status,response[2][:700]);checks+=1
                return json.loads(response[2]) if response[2].startswith((b"{",b"[")) else response[2]
            def web(binary):
                started=time.monotonic()
                process=launch([binary],env,name="service")
                wait(lambda: process.poll() is None and Browser(origin).request("/api/v1/livez")[0]==200)
                cold=request(owner,"/api/v1/auth/session")
                assert cold["authenticated"]
                elapsed=(time.monotonic()-started)*1000
                samples=[]
                cpu_before=command(["ps","-p",str(process.pid),"-o","cputime="]).decode().strip()
                for _ in range(20):
                    start=time.monotonic()
                    assert request(owner,"/api/v1/auth/session")["authenticated"]
                    request(owner,"/api/v1/admin/statistics")
                    samples.append((time.monotonic()-start)*1000)
                rss,cpu=command(["ps","-p",str(process.pid),"-o","rss=,cputime="]).decode().split()
                measurements.append({"binary":Path(binary).name,"coldStartupAndSessionMs":round(elapsed,3),"warmSessionAndStatistics20":{"medianMs":round(statistics.median(samples),3),"p95Ms":round(sorted(samples)[18],3),"maximumMs":round(max(samples),3),"success":20},"rssKiB":int(rss),"cpuBefore":cpu_before,"cpuAfter":cpu})
                return process
            service=web(go)
            request(owner,"/api/v1/admin/members","POST",{"email":MEMBER,"role":"member"})
            session=request(member,"/api/v1/auth/session")
            assert session["authenticated"] and session["email"]==MEMBER and session["spacetime"]["token"]
            slot=int(time.time()//5)
            payload={"accountScopeId":hashlib.sha256(MEMBER.encode()).hexdigest(),"slots":[slot]}
            request(member,"/api/v1/activity","POST",payload)
            invitation=request(owner,"/api/v1/admin/invitations","POST",{"label":"Disposable migration","durationMinutes":60,"streamMinutes":5},201)
            invitation_id=invitation["invitation"]["id"];code=invitation["inviteCode"]
            request(guest,"/?invite="+code,status=303)
            request(guest,"/api/v1/invite/start","POST",{})
            guest_session=request(guest,"/api/v1/auth/session");assert guest_session["guest"]
            before=request(owner,"/api/v1/admin/statistics")
            service.terminate();service.wait(7)
            # Same endpoint, persisted DB and browser cookies; native owns the
            # only writer after the old process has fully exited.
            service=web(native)
            assert request(member,"/api/v1/auth/session")["sessionId"]==session["sessionId"]
            assert request(guest,"/api/v1/auth/session")["sessionId"]==guest_session["sessionId"]
            share=request(owner,"/api/v1/admin/invitations/share","POST",{"id":invitation_id});assert share["inviteCode"]==code
            request(member,"/api/v1/activity","POST",payload)
            after=request(owner,"/api/v1/admin/statistics");assert before["pageActivityDaily"]==after["pageActivityDaily"],"retried acknowledgement counted twice"
            request(member,"/api/v1/admin/members","POST",{"email":"outsider@example.test","role":"admin"},403)
            request(owner,"/api/v1/admin/members","POST",{"email":"second@example.test","role":"member"})
            request(owner,"/api/v1/admin/members?email="+OWNER,"DELETE",status=409)
            request(owner,"/api/v1/admin/invitations/revoke","POST",{"id":invitation_id})
            request(guest,"/api/v1/auth/session",status=401)
            request(owner,"/api/v1/admin/members?email="+MEMBER,"DELETE")
            request(member,"/api/v1/auth/session",status=401)
            service.terminate();service.wait(7)
            service=web(go)
            members=request(owner,"/api/v1/admin/state")["state"]["members"]
            assert any(v["email"]=="second@example.test" and v["active"] for v in members)
            assert not any(v["email"]==MEMBER and v["active"] for v in members)
            request(guest,"/api/v1/auth/session",status=401)
            service.terminate();service.wait(7)
            print(f"PASS {checks} real-sidecar/database HTTP checks; Go -> Rust -> Go preserves members, activity, invitations and session cookies; isolated issuer URL only; no phone")
            print(json.dumps({"goSha256":hashlib.sha256(Path(go).read_bytes()).hexdigest(),"rustSha256":hashlib.sha256(Path(native).read_bytes()).hexdigest(),"sidecarSha256":hashlib.sha256(sidecar_binary.read_bytes()).hexdigest(),"moduleFixtureSha256":hashlib.sha256(wasm.read_bytes()).hexdigest(),"checks":checks}))
            print(json.dumps({"measurements":measurements,"note":"Same disposable database/sidecar and loopback issuer, sequential Go/native/Go; local debug Rust versus Go baseline, 20 warm two-request journeys; startup sampled every50ms, CPU ps precision10ms. Development-host contention is possible."}))
        finally:
            for process in reversed(children):
                if process.poll() is None:
                    process.terminate()
                    try:process.wait(8)
                    except subprocess.TimeoutExpired:process.kill();process.wait()
            for file in files:file.close()
            provider.shutdown();provider.server_close();worker.join(2)

if __name__=="__main__":main()
