"""Populated actual-layout proof; synthetic data and owned loopback server only."""
import json
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

PACKAGE = Path(__file__).resolve().parents[1]
TS = PACKAGE.parent / "spacetimedb"


def run(*args, cwd=PACKAGE):
    result = subprocess.run(args, cwd=cwd, capture_output=True, text=True, timeout=240)
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def stop(process):
    process.terminate()
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def main():
    model = json.loads(run("node", str(PACKAGE / "tests/schema_model.cjs"), str(TS)))
    objects = {d["key"]: d for d in model["objects"]}

    def value(typ, key):
        for suffix in (".primaryKey()", ".index()", ".autoInc()"):
            typ = typ.replace(suffix, "")
        typ = typ.split(".default(")[0]
        scalar = {"t.string()": json.dumps("fixture:" + key + " Rīga 😀"),
                  "t.bool()": "true", "t.number()": "56.950123456789",
                  "t.u32()": "4294967295", "t.u64()": "123456789012345n",
                  "t.scheduleAt()": "ScheduleAt.time(BigInt(Date.now() + 86400000) * 1000n)"}
        if typ in scalar:
            return scalar[typ]
        if typ.startswith("t.array("):
            return "[" + value(typ[8:-1], key) + "]"
        if typ.startswith("t.option("):
            return value(typ[9:-1], key)
        return "{" + ",".join(f["name"] + ":" + value(f["type"], key + f["name"])
                                for f in objects[typ]["fields"]) + "}"

    seed = "\n".join("ctx.db." + t["name"] + ".insert({" + ",".join(
        f["name"] + ":" + value(f["type"], t["name"] + f["name"]) for f in t["fields"])
        + "});" for t in model["tables"])
    with tempfile.TemporaryDirectory(prefix="train-schema-upgrade-") as temporary:
        root = Path(temporary)
        ts = root / "typescript"
        (ts / "src").mkdir(parents=True)
        text = (TS / "src/index.ts").read_text()
        # The original scheduled callback remains in the baseline. Future-dated
        # synthetic jobs cannot run during this storage-only proof.
        (ts / "src/index.ts").write_text(text + '\nexport const fixtureSchemaSeed = '
            'spacetimedb.reducer({name:"fixture_schema_seed"},ctx=>{\n' + seed + '\n});\n')
        for name in ("package.json", "tsconfig.json"):
            shutil.copy(TS / name, ts / name)
        (ts / "node_modules").symlink_to(TS / "node_modules", target_is_directory=True)
        run("cargo", "build", "--locked", "-j1", "--release", "--target", "wasm32-unknown-unknown")
        wasm = PACKAGE / "target/wasm32-unknown-unknown/release/trainbot_schema_proof.wasm"
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        url = f"http://127.0.0.1:{port}"
        args = ("--server", url, "--no-config", "--yes")
        name = "train-schema-fixture"
        def rows():
            return {t["name"]: run("spacetime", "sql", *args, name,
                    "SELECT * FROM " + t["name"]) for t in model["tables"]}
        with (root / "server.log").open("w+") as log:
            def start():
                process = subprocess.Popen(["spacetime", "start", "--listen-addr",
                    f"127.0.0.1:{port}", "--data-dir", str(root / "data"),
                    "--page_pool_max_size", "134217728", "--non-interactive"],
                    stdout=log, stderr=log)
                for _ in range(100):
                    try:
                        urllib.request.urlopen(url + "/v1/ping", timeout=1).close()
                        return process
                    except OSError:
                        if process.poll() is not None:
                            log.seek(0)
                            raise RuntimeError(log.read())
                        time.sleep(.1)
                stop(process)
                raise RuntimeError("isolated database startup timed out")
            process = start()
            try:
                run("spacetime", "publish", *args, "--delete-data=never", "--module-path", str(ts), name)
                run("spacetime", "call", *args, name, "fixture_schema_seed")
                before = rows()
                assert len(before) == 35 and all("fixture:" in row for row in before.values())
                run("spacetime", "publish", *args, "--delete-data=never", "--bin-path", str(wasm), name)
                assert before == rows(), "stored rows changed during language upgrade"
                print("PASS all 35 populated tables survive TypeScript -> Rust", flush=True)
                for table in model["tables"]:
                    result = subprocess.run(["spacetime", "sql", *args, "--anonymous", name,
                        "SELECT * FROM " + table["name"]], capture_output=True, text=True, timeout=20)
                    assert (result.returncode == 0) == table["public"], table["name"]
                print("PASS every table public/private boundary", flush=True)
                stop(process)
                process = start()
                assert before == rows(), "stored rows changed after restart"
                print("PASS restart retains every row including future scheduled job", flush=True)
                run("spacetime", "publish", *args, "--delete-data=never", "--module-path", str(ts), name)
                assert before == rows(), "stored rows changed during rollback"
                print("PASS Rust -> TypeScript rollback retains all 35 tables", flush=True)
            except Exception:
                log.flush()
                log.seek(0)
                print(log.read()[-18000:])
                raise
            finally:
                stop(process)
    print("PASS owned server stopped and disposable state removed", flush=True)

if __name__ == "__main__":
    main()
