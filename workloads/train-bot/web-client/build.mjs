import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const generatedDir = path.join(__dirname, "src", "generated");
const outFile = path.join(__dirname, "..", "internal", "web", "static", "live-client.js");
const generatedBanner = "/* Generated from web-client/src/index.ts. Edit sources under web-client/, not internal/web/static/live-client.js. */";

rmSync(generatedDir, { recursive: true, force: true });
mkdirSync(generatedDir, { recursive: true });

execFileSync(
  "spacetime",
  [
    "generate",
    "--module-path",
    path.join(__dirname, "..", "spacetimedb"),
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
