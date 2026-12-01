#!/usr/bin/env python3
"""Petty Court: a local, fixed-question client for the decision API."""

import argparse
import email.utils
import http.client
import json
import math
import os
from pathlib import Path
import socket
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import urllib.error
import urllib.request
from urllib.parse import urlsplit
import webbrowser


ROOT = Path(__file__).resolve().parent
KEY_PATH = "~/.config/opencode/amd-radeon.key"
UPSTREAM = "https://example.invalid/radeon/api/v1/systemone"
MODELS = {"d3", "d3-flash"}
OPTIONS = ("plaintiff", "defendant", "both", "neither")
LEVELS = ("trivial", "mildly annoying", "genuinely rude", "friendship-ending")
MAX_BODY = 32 * 1024


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_args, **_kwargs):
        return None  # Keep the Authorization header at the fixed upstream address.


UPSTREAM_CLIENT = urllib.request.build_opener(NoRedirect())


class CourtError(Exception):
    def __init__(self, code, message, status, retry_after=None):
        super().__init__(message)
        self.code, self.message, self.status = code, message, status
        self.retry_after = retry_after


def read_key():
    try:
        return Path(os.environ.get("PETTY_COURT_KEY_FILE", KEY_PATH)).expanduser().read_text().strip()
    except (OSError, UnicodeError, ValueError):
        return ""


def bad_input(message):
    raise CourtError("bad_input", message, 400)


def validate(body):
    if not isinstance(body, dict):
        bad_input("Please send a case as a JSON object.")
    model = body.get("model", "d3")
    if not isinstance(model, str) or model not in MODELS:
        bad_input("Choose Full bench or Night court.")
    case = body.get("case")
    if not isinstance(case, dict):
        bad_input("A case file is required.")
    cleaned = {}
    for name, limit in (("plaintiff", 40), ("defendant", 40), ("complaint", 800)):
        value = case.get(name)
        if not isinstance(value, str) or not value.strip():
            bad_input(f"Please enter a {name}.")
        value = value.strip()
        if len(value) > limit:
            bad_input(f"The {name} must be {limit} characters or fewer.")
        cleaned[name] = value
    facts = case.get("facts", [])
    if not isinstance(facts, list) or len(facts) > 8:
        bad_input("A case may have up to 8 facts.")
    cleaned["facts"] = []
    for fact in facts:
        if not isinstance(fact, str) or not fact.strip() or len(fact.strip()) > 120:
            bad_input("Each fact must contain 1–120 characters.")
        cleaned["facts"].append(fact.strip())
    return model, cleaned


def make_request(model, case):
    state = (
        f"Plaintiff: {case['plaintiff']}\nDefendant: {case['defendant']}\n\n"
        f"Complaint:\n{case['complaint']}\n\nEnabled facts:\n"
        + ("\n".join(f"- {fact}" for fact in case["facts"]) or "(No facts admitted.)")
    )
    return {
        "model": model,
        "state": state,
        "questions": {
            "verdict": {
                "type": "choice",
                "instructions": "Who is in the wrong in this dispute?",
                "criteria": {
                    "plaintiff": f"{case['plaintiff']} is mostly in the wrong",
                    "defendant": f"{case['defendant']} is mostly in the wrong",
                    "both": "Blame is shared roughly equally",
                    "neither": "Honest misunderstanding; nobody is really at fault",
                },
            },
            "severity": {
                "type": "score",
                "instructions": "How bad is the offense?",
                "criteria": list(LEVELS),
            },
            "groupchat": {
                "type": "noul",
                "instructions": "Would a reasonable friend group side strongly enough to make this a group-chat topic?",
            },
        },
    }


def number(value, low, high):
    if isinstance(value, bool) or not isinstance(value, (float, int)):
        raise ValueError("Invalid number")
    if not math.isfinite(value) or not low <= value <= high:
        raise ValueError("Number out of range")
    return value


def probabilities(value, keys):
    if not isinstance(value, dict):
        raise ValueError("Missing probabilities")
    result = {key: number(value[key], 0, 1) for key in keys}
    total = sum(result.values())
    if not 0.98 <= total <= 1.02:
        raise ValueError("Invalid probability total")
    return {key: probability / total for key, probability in result.items()}


def clean_response(data, model, latency):
    answers = data["answers"]
    verdict, severity = answers["verdict"], answers["severity"]
    odds = probabilities(verdict["probabilities"], OPTIONS)
    top = max(odds, key=odds.get)
    severity_odds = probabilities(severity["probabilities"], ("0", "1", "2", "3"))
    usage = data.get("usage", {})
    if not isinstance(usage, dict):
        raise ValueError("Invalid usage")
    return {
        "verdict": {"type": "choice", "choice": top, "probabilities": odds, "confidence": odds[top]},
        "severity": {
            "type": "score", "score": number(severity["score"], 0, 3),
            "probabilities": severity_odds,
            "legend": {str(i): label for i, label in enumerate(LEVELS)},
            "confidence": number(severity.get("confidence", max(severity_odds.values())), 0, 1),
        },
        "groupchat": {"p_yes": number(answers["groupchat"]["noul"], 0, 1)},
        "model": model,
        "latency_ms": latency,
        "usage": {
            name: int(number(usage[name], 0, 10**12))
            for name in ("input_tokens", "output_tokens") if name in usage
        },
    }


def retry_seconds(header):
    try:
        return max(1, math.ceil(float(header)))
    except (ValueError, TypeError, OverflowError):
        try:
            return max(1, math.ceil(email.utils.parsedate_to_datetime(header).timestamp() - time.time()))
        except (ValueError, TypeError, OverflowError, AttributeError):
            return 30


def deliberate(model, case):
    key = read_key()
    if not key:
        raise CourtError(
            "no_key",
            f"The court needs its API key. Save your key in {KEY_PATH}, then retry. You do not need to restart the server.",
            500,
        )
    request = urllib.request.Request(
        UPSTREAM, data=json.dumps(make_request(model, case)).encode(),
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {key}"},
        method="POST",
    )
    started = time.monotonic()
    try:
        with UPSTREAM_CLIENT.open(request, timeout=15) as response:
            raw = response.read(1_000_001)
        if len(raw) > 1_000_000:
            raise ValueError("Response too large")
        data = json.loads(raw)
        return clean_response(data, model, round((time.monotonic() - started) * 1000))
    except urllib.error.HTTPError as error:
        error.close()
        if error.code == 429:
            raise CourtError("rate_limited", "The bench is busy. Give the jury a moment, then retry.", 429,
                             retry_seconds(error.headers.get("Retry-After"))) from None
        message = "The decision service could not hear this case. Please try again."
        if error.code in (401, 403):
            message = f"The decision service rejected the API key. Check {KEY_PATH}, then retry."
        raise CourtError("upstream", message, 502) from None
    except (TimeoutError, socket.timeout):
        raise CourtError("timeout", "The jury took longer than 15 seconds. Please try again.", 504) from None
    except urllib.error.URLError as error:
        if isinstance(error.reason, (TimeoutError, socket.timeout)):
            raise CourtError("timeout", "The jury took longer than 15 seconds. Please try again.", 504) from None
        raise CourtError("upstream", "The decision service is unreachable. Check your connection and retry.", 502) from None
    except (ValueError, KeyError, TypeError, OSError, OverflowError, RecursionError, http.client.HTTPException):
        raise CourtError("upstream", "The decision service returned an unreadable ruling. Please try again.", 502) from None


class CourtServer(ThreadingHTTPServer):
    def __init__(self, address, handler):
        super().__init__(address, handler)
        self.clients = {}
        self.clients_lock = threading.Lock()

    def admit(self, ip):
        now = time.monotonic()
        with self.clients_lock:
            # Fully replenished, idle buckets need no stored state.
            for stale in [key for key, (_, stamp, active) in self.clients.items()
                          if not active and now - stamp >= 60]:
                del self.clients[stale]
            tokens, stamp, active = self.clients.get(ip, (20, now, 0))
            tokens = min(20, tokens + (now - stamp) / 3)
            if active >= 4 or tokens < 1:
                retry = max(1, math.ceil((1 - tokens) * 3))
                raise CourtError("rate_limited", "The bench is busy. Give the jury a moment, then retry.", 429, retry)
            self.clients[ip] = (tokens - 1, now, active + 1)

    def release(self, ip):
        with self.clients_lock:
            tokens, stamp, active = self.clients[ip]
            self.clients[ip] = (tokens, stamp, active - 1)


class Handler(BaseHTTPRequestHandler):
    def setup(self):
        super().setup()
        self.connection.settimeout(15)

    def log_message(self, *_args):
        pass  # Request paths and upstream details must never enter logs.

    def respond(self, status, body, content_type="application/json; charset=utf-8", retry_after=None):
        payload = body if isinstance(body, bytes) else json.dumps(body, allow_nan=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(payload)))
        self.send_header("Cache-Control", "no-store, no-cache, must-revalidate")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Security-Policy", "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'")
        if retry_after is not None:
            self.send_header("Retry-After", str(retry_after))
        self.end_headers()
        try:
            self.wfile.write(payload)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_GET(self):
        if self.path == "/":
            self.respond(200, (ROOT / "index.html").read_bytes(), "text/html; charset=utf-8")
        elif self.path == "/api/health":
            self.respond(200, {"ok": True, "key_present": bool(read_key())})
        else:
            self.respond(404, {"error": {"code": "not_found", "message": "This courtroom has no such door."}})

    def do_POST(self):
        if self.path != "/api/deliberate":
            self.respond(404, {"error": {"code": "not_found", "message": "This courtroom has no such door."}})
            return
        admitted = False
        ip = self.client_address[0]
        if os.environ.get("PETTY_COURT_TRUST_PROXY") == "1":
            ip = self.headers.get("CF-Connecting-IP", "").split(",", 1)[0].strip() or ip
        try:
            self.server.admit(ip)
            admitted = True
            # JSON-only requests without CORS keep other websites out of this API.
            if self.headers.get("Content-Type", "").split(";")[0].strip() != "application/json":
                bad_input("Send the case as application/json.")
            origin = self.headers.get("Origin")
            local_origins = {f"http://{host}:{self.server.server_port}" for host in ("127.0.0.1", "localhost")}
            if origin:
                try:
                    parsed = urlsplit(origin)
                except ValueError:
                    bad_input("Please file this case from the Petty Court page.")
                same_host = (parsed.scheme in ("http", "https") and parsed.netloc.lower() == self.headers.get("Host", "").lower()
                             and not parsed.path and not parsed.query and not parsed.fragment and not parsed.username)
                if not same_host and not (self.client_address[0] == "127.0.0.1" and origin in local_origins):
                    bad_input("Please file this case from the Petty Court page.")
            length = self.headers.get("Content-Length", "")
            if self.headers.get("Transfer-Encoding") or not length.isdecimal() or len(length) > 10 or int(length) <= 0:
                bad_input("Send a case file with a valid Content-Length.")
            if int(length) > MAX_BODY:
                raise CourtError("bad_input", "The case file must be 32 KB or smaller.", 413)
            try:
                body = json.loads(self.rfile.read(int(length)))
            except (ValueError, RecursionError):
                bad_input("The case file is not valid JSON.")
            model, case = validate(body)
            self.respond(200, deliberate(model, case))
        except (TimeoutError, ConnectionError):
            self.respond(408, {"error": {"code": "bad_input", "message": "The case file took too long to arrive. Please retry."}})
        except CourtError as error:
            payload = {"code": error.code, "message": error.message}
            if error.retry_after is not None:
                payload["retry_after"] = error.retry_after
            self.respond(error.status, {"error": payload}, retry_after=error.retry_after)
        finally:
            if admitted:
                self.server.release(ip)


def main():
    parser = argparse.ArgumentParser(description="Open Petty Court on your own computer.")
    parser.add_argument("--no-browser", action="store_true", help="do not open a browser")
    parser.add_argument("--host", default="127.0.0.1", help="listen address (default: 127.0.0.1)")
    parser.add_argument("--port", type=int, default=8765, help="local port (default: 8765; 0 chooses a free port)")
    args = parser.parse_args()
    try:
        server = CourtServer((args.host, args.port), Handler)
    except OSError:
        parser.exit(1, "Petty Court could not open that port. Try --port 8766.\n")
    browser_host = "127.0.0.1" if args.host == "0.0.0.0" else args.host
    url = f"http://{browser_host}:{server.server_port}"
    print(f"Petty Court is in session: {url}", flush=True)
    if not args.no_browser:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
