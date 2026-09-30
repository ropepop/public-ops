"""Real populated TypeScript -> Rust -> TypeScript storage compatibility.

Uses actual table declarations, synthetic values only, and a disposable local
SpacetimeDB process. No production identity, publication, or state is touched.
"""
import json
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

PACKAGE = Path(__file__).resolve().parents[1]
TYPESCRIPT = PACKAGE.parent / "spacetimedb"

# Read the existing declarations instead of maintaining a second schema fixture.
SEED_SOURCE = r"""
const fs = require('fs');
const path = require('path');
const root = process.argv[1];
const ts = require(path.join(root, 'node_modules/typescript'));
const text = fs.readFileSync(path.join(root, 'src/index.ts'), 'utf8');
const source = ts.createSourceFile('index.ts', text, ts.ScriptTarget.Latest, true);
const objects = new Map(), tables = [];
for (const statement of source.statements) {
  if (!ts.isVariableStatement(statement)) continue;
  for (const decl of statement.declarationList.declarations) {
    const call = decl.initializer;
    if (!call || !ts.isCallExpression(call)) continue;
    const kind = call.expression.getText(source);
    if (kind !== 't.object' && kind !== 'table') continue;
    const fields = call.arguments[1].properties.map(p => ({
      name: p.name.getText(source), type: p.initializer.getText(source)
    }));
    const name = decl.name.getText(source);
    if (kind === 't.object') objects.set(name, fields);
    else tables.push({name, fields, public: /public:\s*true/.test(call.arguments[0].getText(source))});
  }
}
function value(type, key) {
  type = type.replace(/\.(primaryKey|index)\(\)/g, '').split('.default(')[0];
  if (type === 't.string()') return JSON.stringify('fixture:' + key + ' Rīga 😀');
  if (type === 't.bool()') return 'true';
  if (type === 't.number()') return '56.950123456789';
  if (type === 't.u32()') return '4294967295';
  if (type.startsWith('t.array(')) return '[' + value(type.slice(8, -1), key) + ']';
  if (type.startsWith('t.option(')) return value(type.slice(9, -1), key);
  return '{' + objects.get(type).map(f => f.name + ':' + value(f.type, key + f.name)).join(',') + '}';
}
const prefix = text.split('export default spacetimedb;')[0] + 'export default spacetimedb;\n';
const seed = tables.map(t => 'ctx.db.' + t.name + '.insert({' +
  t.fields.map(f => f.name + ':' + value(f.type, t.name + f.name)).join(',') + '});').join('\n');
process.stdout.write(JSON.stringify({tables, source: prefix +
  'export const fixtureSchemaSeed = spacetimedb.reducer({name:"fixture_schema_seed"}, ctx => {\n' + seed + '\n});\n'}));
"""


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
    model = json.loads(run("node", "-e", SEED_SOURCE, str(TYPESCRIPT)))
    run("cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown")
    wasm = PACKAGE / "target/wasm32-unknown-unknown/release/satiksmebot_spacetimedb.wasm"
    with tempfile.TemporaryDirectory(prefix="satiksme-schema-upgrade-") as temporary:
        root = Path(temporary)
        ts = root / "typescript"
        (ts / "src").mkdir(parents=True)
        (ts / "src/index.ts").write_text(model["source"])
        for file in ("package.json", "tsconfig.json"):
            shutil.copy(TYPESCRIPT / file, ts / file)
        (ts / "node_modules").symlink_to(TYPESCRIPT / "node_modules", target_is_directory=True)
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        url = f"http://127.0.0.1:{port}"
        args = ("--server", url, "--no-config", "--yes")
        name = "satiksme-schema-fixture"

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
                            raise RuntimeError("server exited: " + log.read())
                        time.sleep(.1)
                stop(process)
                raise RuntimeError("server startup timed out")

            process = start()
            try:
                run("spacetime", "publish", *args, "--delete-data=never", "--module-path", str(ts), name)
                run("spacetime", "call", *args, name, "fixture_schema_seed")
                before = rows()
                assert len(before) == 26 and all("fixture:" in row for row in before.values())
                run("spacetime", "publish", *args, "--delete-data=never", "--bin-path", str(wasm), name)
                assert before == rows(), "stored rows changed during language upgrade"
                print("PASS: all 26 populated tables survive TypeScript -> Rust", flush=True)
                for table in model["tables"]:
                    result = subprocess.run(["spacetime", "sql", *args, "--anonymous", name,
                        "SELECT * FROM " + table["name"]], capture_output=True, text=True, timeout=20)
                    assert (result.returncode == 0) == table["public"], table["name"]
                print("PASS: every public/private table boundary", flush=True)
                stop(process)
                process = start()
                assert before == rows(), "stored rows changed after restart"
                print("PASS: restart preserves every row", flush=True)
                run("spacetime", "publish", *args, "--delete-data=never", "--module-path", str(ts), name)
                assert before == rows(), "stored rows changed during rollback"
                print("PASS: Rust -> TypeScript rollback preserves every row", flush=True)
            finally:
                stop(process)
    print("PASS: owned local process stopped and disposable state removed")


if __name__ == "__main__":
    main()
