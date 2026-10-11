import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const __dirname = path.dirname(fileURLToPath(import.meta.url));

const outFile = path.join(__dirname, "..", "internal", "web", "static", "arrow-core.js");
const built = await build({
  entryPoints: [path.join(__dirname, "src", "arrow-core.js")],
  bundle: true,
  format: "iife",
  globalName: "ArrowJS",
  footer: {
    js: "globalThis.ArrowJS = ArrowJS;"
  },
  target: "es2020",
  outfile: outFile,
  minify: true,
  sourcemap: false,
  logLevel: "info",
  write: false,
});
const next = Buffer.from(built.outputFiles[0].contents);
if (!existsSync(outFile) || !readFileSync(outFile).equals(next)) writeFileSync(outFile, next);
