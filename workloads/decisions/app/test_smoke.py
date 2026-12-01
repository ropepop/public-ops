#!/usr/bin/env python3
"""Check the model contract locally. Pass --live for four real model calls."""
import argparse
from contextlib import contextmanager
import io
import json
from pathlib import Path
import re
from threading import Thread
import urllib.error
import urllib.request
from unittest.mock import patch

import server

ROOT = Path(__file__).resolve().parent
html = (ROOT / "index.html").read_text()
presets = json.loads(re.search(r"const PRESETS = (\[.*?\n\]);", html, re.S).group(1))
PRESETS = [(p["title"], {key: p[key] for key in ("plaintiff", "defendant", "complaint", "facts")}) for p in presets]


def design_cases():
    design = (ROOT / "DESIGN.md").read_text()
    rows = re.findall(r'^\d+\. \*\*(.*?)\*\* — (.*?) v\. (.*?)\. (.*?) Facts: (.*?)\.$', design, re.M)
    assert rows
    return [(title, dict(plaintiff=a, defendant=b, complaint=c, facts=f.split("; "))) for title, a, b, c, f in rows]


@contextmanager
def running_server():
    with server.CourtServer(("127.0.0.1", 0), server.Handler) as http:
        thread = Thread(target=http.serve_forever)
        thread.start()
        try:
            yield f"http://127.0.0.1:{http.server_port}"
        finally:
            http.shutdown()
            thread.join()


def request(url, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(url + path, data=data, headers={"Content-Type": "application/json"})
    try:
        response = urllib.request.urlopen(req, timeout=22)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        return response.status, json.load(response)


def check_contract():
    for _, case in PRESETS:
        for model in server.MODELS:
            assert server.validate({"model": model, "case": case}) == (model, case)
    case = PRESETS[0][1]
    sample = {"answers": {
        "verdict": {"probabilities": dict(zip(server.OPTIONS, [.1, .2, .4, .3]))},
        "severity": {"score": 1.6, "probabilities": {"0": .1, "1": .4, "2": .3, "3": .2}},
        "groupchat": {"noul": .77}}, "usage": {"input_tokens": 3, "private": "discard"}}
    with running_server() as url, patch.object(server, "read_key", return_value="fixture-only"):
        with patch.object(server.UPSTREAM_CLIENT, "open", return_value=io.BytesIO(json.dumps(sample).encode())) as call:
            status, result = request(url, "/api/deliberate", {"model": "d3-flash", "case": dict(case, facts=["Only this fact"])})
            assert status == 200 and result["verdict"]["choice"] == "both"
            assert result["usage"] == {"input_tokens": 3} and "fixture-only" not in json.dumps(result)
            assert json.loads(call.call_args.args[0].data)["state"].endswith("- Only this fact")
            assert request(url, "/api/deliberate", {"model": "other", "case": case})[0] == 400
            assert call.call_count == 1


def live_requested(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--live", action="store_true", help="send fictional cases to the configured model provider")
    return parser.parse_args().live


def smoke():
    with running_server() as url:
        assert request(url, "/api/health") == (200, {"ok": True, "key_present": True})
        for (title, case), model in zip(PRESETS[:4], ["d3", "d3", "d3", "d3-flash"], strict=True):
            status, result = request(url, "/api/deliberate", {"model": model, "case": case})
            assert status == 200 and result["model"] == model, f"{title}: HTTP {status}"
            odds = result["verdict"]["probabilities"]
            assert abs(sum(odds.values()) - 1) < .01 and result["verdict"]["choice"] == max(odds, key=odds.get)
            print(f"PASS {title} ({model}, {result['latency_ms']} ms)")


if __name__ == "__main__":
    live = live_requested(__doc__)
    check_contract()
    print("PASS offline model contract")
    if live:
        smoke()
