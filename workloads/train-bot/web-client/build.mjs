import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const generatedDir = path.join(__dirname, "src", "generated");
const outFile = path.join(__dirname, "..", "internal", "web", "static", "live-client.js");
const generatedBanner = "/* Generated from web-client/src/index.ts. Edit sources under web-client/, not internal/web/static/live-client.js. */";

// An explicit prepared module is admitted before bindings are replaced; no fallback build.
const args = process.argv.slice(2);
let bundle = null;
if (args.length) {
  if (args.length !== 2 || args[0] !== "--bundle") throw new Error("usage: node build.mjs [--bundle PATH]");
  bundle = path.resolve(args[1]);
  const info = lstatSync(bundle, { throwIfNoEntry: false });
  if (!info?.isFile() || info.size === 0) {
    throw new Error(`prepared module bundle must be a regular, non-linked, non-empty file: ${bundle}`);
  }
  console.log(`Generating bindings from prepared module ${bundle} sha256 ${createHash("sha256").update(readFileSync(bundle)).digest("hex")}`);
}

const generated = lstatSync(path.join(generatedDir, "index.ts"), { throwIfNoEntry: false });
const generationInputs = [bundle, path.join(__dirname, "package-lock.json"), fileURLToPath(import.meta.url)].filter(Boolean);
const bindingsCurrent = bundle && generated?.isFile() && generationInputs.every(file => lstatSync(file).mtimeMs <= generated.mtimeMs);
if (!bindingsCurrent) {
  rmSync(generatedDir, { recursive: true, force: true });
  mkdirSync(generatedDir, { recursive: true });
  execFileSync(
  "spacetime",
  [
    "generate",
    ...(bundle ? ["--js-path", bundle] : ["--module-path", path.join(__dirname, "..", "spacetimedb")]),
    "--lang",
    "typescript",
    "--out-dir",
    generatedDir,
    "--yes",
  ],
  {
    cwd: path.join(__dirname, ".."),
    stdio: "inherit",
  }
  );
}

const built = await build({
  entryPoints: [path.join(__dirname, "src", "index.ts")],
  bundle: true,
  banner: {
    js: generatedBanner,
  },
  format: "iife",
  target: "es2020",
  outfile: outFile,
  sourcemap: false,
  logLevel: "info",
  write: false,
});
const next = Buffer.from(built.outputFiles[0].contents);
if (!existsSync(outFile) || !readFileSync(outFile).equals(next)) writeFileSync(outFile, next);
