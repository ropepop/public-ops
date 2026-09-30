#!/usr/bin/env python3
"""Compare real Go/Rust auth/config processes using only disposable state and keys."""
import base64
import contextlib
from datetime import datetime, timezone
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import time
from legacy_go import build_helper

ROOT = Path(__file__).resolve().parents[2]
KEY = "synthetic-auth-compat-key"
NOW = "2026-09-29T10:00:00.123456789Z"
BASE = {"mode":"spacetime", "session_signing_key":KEY, "auth_cookie_name":"fixture_auth"}

class Process:
    def __init__(self, binary, env=None, umask=-1):
        self.p = subprocess.Popen([str(binary)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env, umask=umask)
    def ask(self, value):
        self.p.stdin.write(json.dumps(value)+"\n"); self.p.stdin.flush()
        line = self.p.stdout.readline()
        assert line, ("probe exited", self.p.poll())
        return json.loads(line)
    def close(self):
        self.p.stdin.close(); self.p.wait(timeout=10)
        assert self.p.returncode == 0

def normalized(value):
    if isinstance(value, list): return [normalized(v) for v in value]
    if isinstance(value, dict):
        if set(value)=={"secs","nanos"}: return value["secs"]*1_000_000_000+value["nanos"]
        return {k.replace("_","").lower():normalized(v) for k,v in value.items()}
    if isinstance(value,str) and len(value)>19 and value[4:5]=="-" and "T" in value:
        try: return datetime.fromisoformat(value.replace("Z","+00:00")).isoformat()
        except ValueError: pass
    return value

def signed(claims, prefix="trsess1."):
    payload=base64.urlsafe_b64encode(json.dumps(claims,separators=(",",":"),ensure_ascii=False).encode()).decode().rstrip("=")
    message=(prefix if prefix=="trguest1." else "")+payload
    signature=base64.urlsafe_b64encode(hmac.new(KEY.encode(),message.encode(),hashlib.sha256).digest()).decode().rstrip("=")
    return prefix+payload+"."+signature

def main():
    subprocess.run(["cargo","build","--locked","--manifest-path",str(ROOT/"rust/Cargo.toml"),"--example","auth_config_probe","-j1"],check=True)
    rust=ROOT/"rust/target/debug/examples/auth_config_probe"
    with tempfile.TemporaryDirectory(prefix="ticket-auth-config-") as temp:
        temp=Path(temp); go=temp/"go-probe"
        # amd64 matches production numeric conversion semantics (Rosetta on ARM Macs).
        build_helper(go, amd64=True)
        processes=[Process(go),Process(rust)]
        count=0
        def compare(name, request, success=True):
            nonlocal count
            request={"access":BASE,"now":NOW,**request}
            outputs=[p.ask(request) for p in processes]
            assert all(("error" not in o)==success for o in outputs),(name,outputs)
            if success: assert normalized(outputs[0])==normalized(outputs[1]),(name,outputs)
            count+=1
            return outputs[0].get("value")
        try:
            for ttl in [-1,0,1,999999999,3600000000000]:
                for identity in [{"email":" Member@Example.TEST ","subject":" user ","emailVerified":True},{"email":"İ<&>@example.test","subject":"A\u2028&B","emailVerified":False}]:
                    issued=compare("issue-server",{"command":"issue_server","identity":identity,"ttl":ttl})
                    compare("issued-session-validation",{"command":"server","token":issued["token"]},success=ttl<=0 or ttl>=876543211)
            compare("invalid-email",{"command":"issue_server","identity":{"email":"none"},"ttl":1000},False)
            epoch=int(datetime.fromisoformat(NOW.replace("Z","+00:00")).timestamp())
            claims={"email":"member@example.test","subject":" user ","emailVerified":True,"ver":1,"iat":epoch-1,"exp":epoch+3600}
            token=signed(claims)
            compare("case-insensitive-session-fields",{"command":"server","token":signed({k.upper():v for k,v in claims.items()})})
            for label,change,success in [("legacy",{"ver":0,"exp":0},True),("future-version",{"ver":2},False),("expired",{"exp":epoch},False),("future-iat",{"iat":epoch+121},False),("boundary-iat",{"iat":epoch+120},True),("no-expiry",{"exp":0},True),("null-subject",{"subject":None},True)]:
                compare(label,{"command":"server","token":signed({**claims,**change})},success)
            for bad in [token+"x",token.replace("trsess1.","trguest1."),"trsess1.a.b","",token+"."]:
                compare("bad-member-token",{"command":"server","token":bad},False)
            guest=compare("issue-guest",{"command":"issue_guest","invitationId":"invite<&>","sessionId":" session "})
            compare("validate-guest",{"command":"guest","token":guest})
            compare("guest-is-not-member",{"command":"server","token":guest},False)
            compare("member-is-not-guest",{"command":"guest","token":token},False)
            compare("guest-expiry",{"command":"guest","token":guest,"now":"2026-10-29T10:00:00Z"},False)
            compare("guest-id-byte-limit",{"command":"issue_guest","invitationId":"ā"*65,"sessionId":"s"},False)
            live_token=signed({**claims,"exp":int(time.time())+3600,"iat":int(time.time())-1})
            for header in [{"Cookie":[f"fixture_auth={live_token}"]},{"Cookie":[f'flag; fixture_auth="{live_token}"; other=x']},{"Cookie":["other=x",f"fixture_auth={live_token}"]},{"Authorization":["Bearer "+live_token]}]:
                compare("header-member",{"command":"identity","headers":header})
            compare("header-precedence",{"command":"identity","headers":{"Authorization":["bad"],"Cookie":[f"fixture_auth={live_token}"]}},False)
            compare("case-sensitive-bearer",{"command":"identity","headers":{"Authorization":["bearer "+live_token]}},False)
            compare("dev-header",{"command":"identity","access":{"mode":"DeV","dev_email":"fallback@example.test"},"headers":{"X-Ticket-Remote-Email":[" Member@Example.test "]}})
            compare("dev-fallback",{"command":"identity","access":{"mode":"development","dev_email":"Fallback@Example.test"},"headers":{}})
            compare("missing-session",{"command":"identity","headers":{}},False)

            state={"keys":[],"discovery":True,"counts":{},"delay":"","status":200}
            class Handler(BaseHTTPRequestHandler):
                def do_GET(self):
                    state["counts"][self.path]=state["counts"].get(self.path,0)+1
                    if state["delay"] and state["delay"] in self.path: time.sleep(.15)
                    if self.path.endswith("/.well-known/openid-configuration"):
                        if not state["discovery"]: self.send_response(404);self.end_headers();return
                        value={"jwks_uri":origin+"/keys"}
                    else: value={"keys":state["keys"]}
                    body=json.dumps(value).encode();self.send_response(state["status"]);self.send_header("Content-Length",str(len(body)));self.end_headers()
                    try:self.wfile.write(body)
                    except (BrokenPipeError,ConnectionResetError):pass
                def log_message(self,*_): pass
            server=ThreadingHTTPServer(("127.0.0.1",0),Handler);origin=f"http://127.0.0.1:{server.server_port}"
            thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
            try:
                access={**BASE,"oidc_issuer":origin+"/issuer/","oidc_client_id":"fixture-client"}
                jwt_claims={"iss":origin+"/issuer/","aud":["other","fixture-client"],"email":"Member@Example.test","email_verified":True,"sub":" fixture-sub ","iat":int(time.time())-1,"exp":int(time.time())+3600,"role":"owner"}
                def fixture(changes=None,kid="key-a"):
                    return processes[0].ask({"command":"fixture","kid":kid,"claims":{**jwt_claims,**(changes or {})}})["value"]
                f=fixture();state["keys"]=[{k:v for k,v in f["key"].items() if k!="x5c"}]
                compare("jwt-components",{"command":"oidc","access":access,"token":f["token"]})
                counts=dict(state["counts"])
                compare("jwt-key-cache",{"command":"oidc","access":access,"token":f["token"]});assert counts==state["counts"]
                rotated=fixture(kid="key-b");state["keys"]=[rotated["key"]]
                compare("jwt-rotated-x509",{"command":"oidc","access":access,"token":rotated["token"]})
                for name,change,success in [("missing-exp",{"exp":None},False),("expired-jwt",{"exp":1},False),("future-jwt",{"nbf":int(time.time())+3600},False),("future-issued-jwt",{"iat":int(time.time())+3600},False),("wrong-aud",{"aud":"wrong"},False),("wrong-issuer",{"iss":"http://wrong"},False),("unverified",{"email_verified":False},False),("string-verification",{"email_verified":"true"},False),("string-expiry",{"exp":"9999999999"},False),("common-name",{"email":"","common_name":"Fallback@Example.test"},True),("sub-email",{"email":"","sub":"Sub@Example.test"},True),("bad-email",{"email":"not-an-email"},False),("fractional-expiry",{"exp":float(int(time.time())+3600)+.4232059},True),("overflow-expiry",{"exp":1e100},False)]:
                    f=fixture(change,kid="key-b");compare(name,{"command":"oidc","access":access,"token":f["token"]},success)
                state["discovery"]=False
                fallback_access={**access,"oidc_issuer":origin+"/fallback"}
                f=fixture({"iss":origin+"/fallback"},kid="key-b")
                compare("discovery-fallback",{"command":"oidc","access":fallback_access,"token":f["token"]})
                cf={**BASE,"mode":"cloudflare","team_domain":origin+"/","audience":"cf-audience"}
                f=fixture({"iss":origin,"aud":"cf-audience","email_verified":False},kid="key-b")
                compare("cloudflare-unverified-email",{"command":"identity","access":cf,"headers":{"Cf-Access-Jwt-Assertion":[f["token"]]}})
                compare("cloudflare-missing",{"command":"identity","access":cf,"headers":{}},False)
                short={**access,"http_timeout":{"secs":0,"nanos":50_000_000}}
                state["discovery"]=True;state["delay"]="/.well-known/"
                f=fixture(kid="key-b")
                compare("discovery-timeout-fallback",{"command":"oidc","access":short,"token":f["token"]})
                state["delay"]="/keys"
                f=fixture({"aud":"fresh-client"},kid="key-b")
                compare("jwks-timeout-closed",{"command":"oidc","access":{**short,"oidc_client_id":"fresh-client"},"token":f["token"]},False)
                state["delay"]="";state["status"]=503
                compare("jwks-unavailable-closed",{"command":"oidc","access":{**access,"oidc_client_id":"fresh-client"},"token":f["token"]},False)
            finally: server.shutdown();thread.join();server.server_close()
        finally:
            for p in processes:p.close()
        base_env={k:v for k,v in os.environ.items() if not k.startswith("TICKET_REMOTE_")}
        base_env.update({"TICKET_REMOTE_AUTH_MODE":"dev","TICKET_REMOTE_ACTIVE_PHONE_BACKEND_FILE":str(temp/"absent")})
        config_cases=[{}, {"PORT":"invalid"},{"PORT":"0"},{"AUTH_MODE":"spacetime"},{"AUTH_MODE":"spacetime","SPACETIME_AUTH_CLIENT_ID":"client","SESSION_SIGNING_KEY":" key "},{"AUTH_MODE":"cloudflare","CF_ACCESS_TEAM_DOMAIN":"example.test/","CF_ACCESS_AUDIENCE":"aud"},{"PHONE_TIME_ZONE":"Mars/Olympus"},{"PHONE_TIME_ZONE":"Local"},{"PHONE_BACKENDS":"bad; one||http://one///;two|Two|http://two/","DEFAULT_PHONE_BACKEND_ID":"missing"},{"PRODUCTION":"yes"},{"PRODUCTION":"true","AUTH_MODE":"cloudflare","CF_ACCESS_TEAM_DOMAIN":"cf","CF_ACCESS_AUDIENCE":"a","STATE_BACKEND":"spacetime","SPACETIME_DATABASE":"db","SPACETIME_CLIENT_URL":"http://sidecar/","SPACETIME_SIDECAR_WRITE_TOKEN_FILE":"/synthetic/token"}]
        config_cases += [{"COOKIE_TTL":v,"PHONE_REQUEST_TIMEOUT":v,"PHONE_NO_VIEWER_STOP_DELAY":v} for v in ["never","-1ns","0","1.5s",".5s","1h2m3.000000004s","24","bad","1us","1μs","9223372036854775808","-2562047h47m16.854775808s"]]
        (temp/"active.json").write_text('{"backendId":"two"}')
        config_cases.append({"PHONE_BACKENDS":"one|One|http://one;two|Two|http://two","ACTIVE_PHONE_BACKEND_FILE":str(temp/"active.json")})
        for changes in config_cases:
            env={**base_env,**{"TICKET_REMOTE_"+k:v for k,v in changes.items()}}
            values=[]
            for binary in [go,rust]:
                p=Process(binary,env)
                try:values.append(p.ask({"command":"config"}))
                finally:p.close()
            assert ("error" in values[0])==("error" in values[1]),(changes,values)
            if "error" not in values[0]:
                a,b=[normalized(v["value"]) for v in values]
                for section,key,fallback in [("access","httptimeout",10_000_000_000),("state","httptimeout",10_000_000_000),("phone","requesttimeout",10_000_000_000),("phone","reconnectmindelay",500_000_000),("phone","reconnectmaxdelay",5_000_000_000)]:
                    if a[section][key]<=0:a[section][key]=fallback
                if a["phone"]["noviewerstopdelay"]<0:a["phone"]["noviewerstopdelay"]=10_000_000_000
                assert a==b,(changes,a,b)
            count+=1
        for binary in [go,rust]:
            path=temp/"state"/binary.name/"active.json";p=Process(binary,umask=0o002)
            try:assert p.ask({"command":"write_backend","path":str(path),"backendId":" two "})=={"value":True}
            finally:p.close()
            assert json.loads(path.read_text())["backendId"]=="two"
            assert path.stat().st_mode&0o777==0o644
            assert path.parent.stat().st_mode&0o777==0o755
            assert not path.with_name(path.name+".tmp").exists()
            before=path.read_bytes(); path.with_name(path.name+".tmp").mkdir()
            p=Process(binary)
            try:assert "error" in p.ask({"command":"write_backend","path":str(path),"backendId":"one"})
            finally:p.close()
            assert path.read_bytes()==before, "failed publication replaced the previous active backend"
        print(f"PASS {count} Go/Rust auth and configuration comparisons; disposable keys, HTTP issuer, backend files cleaned")
if __name__=="__main__":main()
