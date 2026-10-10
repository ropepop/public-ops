#!/usr/bin/env python3
"""Compare real process configuration loading with the retained Go implementation."""
import json
import tempfile
import os
from pathlib import Path
import random
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
from legacy_source import materialize_legacy
BASELINE = "9251f53f"


def snake(value):
    value = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", value)
    value = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", value).lower()
    return value.replace("source_gtfsurl", "source_gtfs_url")


def main():
    native = Path(sys.argv[1]).resolve()
    legacy=materialize_legacy(ROOT/'rust/target/config-oracle-source',BASELINE)
    target = legacy / "rust/target/configbaseline"
    target.mkdir(parents=True, exist_ok=True)
    (target/"config.go").write_bytes(subprocess.check_output(["git", "show", f"{BASELINE}:workloads/satiksme-bot/internal/config/config.go"], cwd=ROOT))
    probe = legacy / "rust/target/configprobe"
    probe.mkdir(parents=True, exist_ok=True)
    (probe/"main.go").write_text('''package main
import ("encoding/json";"os";"fmt";"math";"satiksmebot/rust/target/configbaseline")
func main() { var c config.Config; var e error; private:=len(os.Args)>1; if private {c,e=config.LoadAnalyzerOnly()} else {c,e=config.Load()}; var out any; if e!=nil {out=map[string]any{"error":e.Error()}} else {bits:=fmt.Sprintf("%016x",math.Float64bits(c.SatiksmeChatAnalyzerMinConfidence));c.SatiksmeChatAnalyzerMinConfidence=0;out=map[string]any{"config":c,"confidence":bits}};json.NewEncoder(os.Stdout).Encode(out) }
''')
    old = ROOT / "rust/target/config-go-baseline"
    subprocess.run(["go", "build", "-o", old, str(probe/"main.go")], cwd=legacy, check=True)
    base = {"BOT_TOKEN":"123:test", "SATIKSME_WEB_PUBLIC_BASE_URL":"https://map.example/base/", "SATIKSME_WEB_SESSION_SECRET_FILE":"/unused/session", "SATIKSME_WEB_TELEGRAM_BOT_USERNAME":"@test_bot"}
    count = 0
    def compare(changes, private=False):
        nonlocal count
        env = dict(base, **changes)
        outputs = []
        for executable in (old,native):
            process = subprocess.run([str(executable)] + (["--analyzer"] if private else []), env=env, capture_output=True, timeout=5, check=True)
            outputs.append(json.loads(process.stdout))
        if "config" in outputs[0]:
            config = outputs[0]["config"]
            if private:
                outputs[0]["analyzer"] = {snake(key.removeprefix("SatiksmeChatAnalyzer")).replace("apiid", "api_id"):value for key,value in config.items() if key.startswith("SatiksmeChatAnalyzer")}
                outputs[0]["analyzer"]["min_confidence"] = outputs[0]["confidence"]
            outputs[0].pop("confidence")
            outputs[0]["config"] = {snake(key): value for key,value in config.items() if not key.startswith("SatiksmeChatAnalyzer")}
        if private and "error" in outputs[0] and outputs[0]["error"].startswith("read SATIKSME_"):
            # OS-specific file error wording differs; require the exact setting and failure category.
            for out in outputs:
                assert out.get("error", "").startswith(outputs[0]["error"].split(":")[0]+":"), outputs
                out["error"] = out["error"].split(":")[0]
        if "config" in outputs[1]:
            # Cross-site sign-in was added to the native owner after the Go baseline.
            cfg = outputs[1]["config"]
            assert cfg.pop("satiksme_web_sso_enabled") is False
        assert outputs[0] == outputs[1], (changes, outputs)
        count += 1
    compare({})
    result = subprocess.run([str(native)], env=dict(base, SATIKSME_WEB_SSO_ENABLED="true"), capture_output=True, check=True, timeout=5)
    assert json.loads(result.stdout)["config"]["satiksme_web_sso_enabled"] is True
    result = subprocess.run([str(native)], env=dict(base, SATIKSME_WEB_SSO_ENABLED="invalid"), capture_output=True, check=True, timeout=5)
    assert "SATIKSME_WEB_SSO_ENABLED must be a boolean" in json.loads(result.stdout)["error"]
    for key in ("BOT_TOKEN", "SATIKSME_WEB_PUBLIC_BASE_URL", "SATIKSME_WEB_SESSION_SECRET_FILE", "SATIKSME_WEB_TELEGRAM_BOT_USERNAME"):
        for value in ("", " ", "\t", "  @name ", "@@name"):
            compare({key:value})
    for key in ("LONG_POLL_TIMEOUT", "HTTP_TIMEOUT_SEC", "SATIKSME_WEB_PORT", "SATIKSME_WEB_TELEGRAM_AUTH_MAX_AGE_SEC", "SATIKSME_WEB_TELEGRAM_AUTH_STATE_TTL_SEC", "SATIKSME_LIVE_VIEWER_WINDOW_SEC", "SATIKSME_LIVE_VIEWER_GRACE_SEC", "SATIKSME_LIVE_TRANSPORT_POLL_BASE_SEC", "SATIKSME_LIVE_TRANSPORT_POLL_MAX_UNCHANGED_SEC", "SATIKSME_CATALOG_REFRESH_HOURS", "SATIKSME_CLEANUP_INTERVAL_MINUTES"):
        for value in ("", "-1", "0", "1", "+31", " 31", "31.0", "invalid", "9223372036854775807"):
            compare({key:value})
    for key in ("SATIKSME_WEB_ENABLED", "SATIKSME_WEB_LIVE_VIEWER_HEARTBEAT_ENABLED", "SATIKSME_WEB_SPACETIME_DIRECT_ONLY"):
        for value in ("", " 1 ", "TRUE", "yes", "on", "0", "false", "NO", "off", " ", "t", "invalid"):
            compare({key:value})
    for value in ("Local", "UTC", "Europe/Riga", "Asia/Kathmandu", "Mars/Nowhere"):
        compare({"TZ":value})
    for value in ("@@report", "@report", "", " -123 "):
        compare({"REPORT_DUMP_CHAT":value})
    for value in ("", "a", "a/../file.json", "../x/../file", "/file", " /a/b/c.json ", "//a///b/../c", "../..", "."):
        compare({"SATIKSME_CATALOG_OUTPUT_PATH":value})
    rng = random.Random(2381)
    for _ in range(100):
        path = "/".join(rng.choices(["", ".", "..", "a", "b", "file.json"], k=6))
        compare({"SATIKSME_CATALOG_OUTPUT_PATH":path})
    enabled = {"SATIKSME_WEB_SPACETIME_ENABLED":"true", "SATIKSME_WEB_SPACETIME_HOST":"http://127.0.0.1:1///", "SATIKSME_WEB_SPACETIME_DATABASE":"map", "SATIKSME_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE":"/unused/key"}
    compare(enabled)
    for key in ("SATIKSME_WEB_SPACETIME_HOST", "SATIKSME_WEB_SPACETIME_DATABASE", "SATIKSME_WEB_SPACETIME_JWT_PRIVATE_KEY_FILE", "SATIKSME_WEB_SPACETIME_OIDC_AUDIENCE"):
        compare(dict(enabled, **{key:" "}))
    for key in ("SATIKSME_WEB_SPACETIME_TOKEN_TTL_SEC", "SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC"):
        for value in ("0", "1", "86400", "86401"):
            compare(dict(enabled, **{key:value}))
    for roles in ("", " ", ",,", " reader, writer, reader "):
        compare(dict(enabled, SATIKSME_RUNTIME_SPACETIME_SERVICE_ROLES=roles))
    private = {"BOT_TOKEN":"not-used-by-private-worker", "SATIKSME_WEB_ENABLED":"false", "SATIKSME_CHAT_ANALYZER_ENABLED":"true", "SATIKSME_CHAT_ANALYZER_API_ID":"123456", "SATIKSME_CHAT_ANALYZER_API_HASH":"synthetic-hash", "SATIKSME_CHAT_ANALYZER_CHAT_ID":"channel:55:999", "SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY":"synthetic-model-key", "SATIKSME_RUNTIME_SPACETIME_ENABLED":"true", "SATIKSME_RUNTIME_SPACETIME_HOST":"https://db.invalid", "SATIKSME_RUNTIME_SPACETIME_DATABASE":"synthetic", "SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE":"/unused/key"}
    def worker(changes):
        compare(dict(private, **changes), True)
    worker({})
    for key in ("SATIKSME_CHAT_ANALYZER_ENABLED", "SATIKSME_WEB_ENABLED", "SATIKSME_RUNTIME_SPACETIME_ENABLED"):
        for value in ("false", "true", "bad"):
            worker({key:value})
    prefix = "SATIKSME_CHAT_ANALYZER_"
    for suffix in ("API_ID", "API_HASH", "SESSION_FILE", "CHAT_ID", "MODEL_BASE_URL", "MODEL_NAME", "GOOGLE_API_KEY", "GOOGLE_MODELS_URL"):
        for value in ("", " ", " 42 ", "bad"):
            worker({prefix+suffix:value})
    for suffix in ("BATCH_LIMIT", "COLLECTION_PAGE_SIZE"):
        for value in ("0", "-1", "1", "10000", "+31", " 31", "1.1", "9223372036854775808"):
            worker({prefix+suffix:value})
    for suffix in ("POLL_INTERVAL", "MAX_MESSAGE_AGE", "PROCESS_INTERVAL", "MODEL_TIMEOUT", "MODEL_CALL_DELAY", "RETRY_BASE_DELAY", "RETRY_MAX_DELAY"):
        for value in ("", " ", "0", "-1s", "1ns", "+5m", "300", " 301 ", "1h2m3.456789012s", "1.000000001h", ".5s", "1.s", "1d", "1.2.3s", "9223372036854775807ns", "-9223372036854775808ns", "9223372036854775808ns", "9223372036854775807", "1e3", "1µs", "1μs", "999999999999999999999999999999999999999999999999ns"):
            worker({prefix+suffix:value})
    for suffix in ("PROCESS_START", "PROCESS_END"):
        for value in ("", " ", "08:00", "20:00", "23:59", "0:0", "+8:+1", "24:00", "00:60", "01: 2", "now", "0:0:0", "99999999999999999999:00"):
            worker({prefix+suffix:value})
    for value in ("", "0", "-0.1", "1", "1.1", " .82 ", "1e-5", "invalid", "0x1.ap-1", "0.8_2", "NaN", "Infinity", "-Inf", "1e9999", "1e-9999"):
        worker({prefix+"MIN_CONFIDENCE":value})
    for value in ("0x_1.ap-1", "0x0.0000000000001p-1022", "0x1.fffffffffffffp-1", "0x1.fffffffffffff8p-1", "0x1.00000000000008p-1", "0x1.000000000000080001p-1", "0x1p99999", "0x1p-99999", "0x0p99999", "-0x0p0", "0x.8p0", "0x1p", "0x1p+_1", "0x1__2p0", "0x1.p0", "0_x1p0", "0.8__2", "0._82", "+NaN", "1_0e-2", "1e_0", "1e-0_2"):
        worker({prefix+"MIN_CONFIDENCE":value})
    for _ in range(50):
        # Confidence bytes must survive long fractional durations and f64 boundaries exactly.
        worker({prefix+"MIN_CONFIDENCE":rng.random().hex()})
        worker({prefix+"MODEL_CALL_DELAY":"0."+"".join(rng.choices("0123456789",k=30))+"h"})
    for provider in ("google", "OPENROUTER", "openai", "ollama", " ", "invalid"):
        for model in ("auto", "gemma-4-31b", "qwen-custom"):
            worker({prefix+"MODEL_PROVIDER":provider, prefix+"MODEL_NAME":model, prefix+"MODEL_BASE_URL":"http://satiksme_qwen:11434/v1/"})
    for suffix in ("GOOGLE_MODEL_AUTO", "MODEL_NATIVE_OLLAMA", "DRY_RUN"):
        for value in ("true", "false", " YES ", "bad"):
            worker({prefix+suffix:value})
    with tempfile.TemporaryDirectory(prefix="analyzer-config-") as temporary:
        temporary=Path(temporary)
        for suffix in ("API_ID", "API_HASH", "GOOGLE_API_KEY", "MODEL_API_KEY"):
            path=temporary/suffix
            for mode,content in ((0o600," 12345 "),(0o400,"12345"),(0o640,"12345"),(0o644,"12345"),(0o600," "),(0o600,"invalid")):
                if path.exists(): path.chmod(0o600)
                path.write_text(content);path.chmod(mode)
                worker({prefix+suffix:"",prefix+suffix+"_FILE":str(path)})
            worker({prefix+suffix:"override",prefix+suffix+"_FILE":str(temporary/"missing")})
            worker({prefix+suffix:"",prefix+suffix+"_FILE":str(temporary/"missing")})
            worker({prefix+suffix:"",prefix+suffix+"_FILE":str(temporary)})
            link=temporary/(suffix+".link");link.symlink_to(path)
            worker({prefix+suffix:"",prefix+suffix+"_FILE":str(link)})
    print(f"{count} Go/Rust configuration process checks passed")

if __name__ == "__main__":
    main()
