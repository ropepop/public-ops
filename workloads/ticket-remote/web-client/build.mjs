import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { verifySpacetimeSDKCompatibility } from "./check-spacetime-sdk.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const generatedDir = path.join(__dirname, "src", "generated");
const moduleBundle = path.join(__dirname, "..", "spacetimedb", "dist", "bundle.js");
const generatedBanner = `/* Generated from web-client/src/index.ts. Built with SpacetimeDB browser SDK ${JSON.parse(readFileSync(path.join(__dirname, "package.json"), "utf8")).dependencies.spacetimedb}. Edit sources under web-client/, not internal/web/static/spacetime-client.js. */`;

execFileSync("make", ["--no-print-directory", "spacetime-build"], {
  cwd: path.join(__dirname, ".."),
  stdio: "inherit",
});

rmSync(generatedDir, { recursive: true, force: true });
mkdirSync(generatedDir, { recursive: true });

execFileSync(
  "spacetime",
  [
    "generate",
    "--js-path",
    moduleBundle,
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

await build({
  entryPoints: [path.join(__dirname, "src", "index.ts")],
  bundle: true,
  minify: true,
  keepNames: true,
  banner: {
    js: generatedBanner,
  },
  format: "iife",
  target: "es2020",
  outfile: path.join(__dirname, "..", "internal", "web", "static", "spacetime-client.js"),
  sourcemap: false,
  logLevel: "info",
});

verifySpacetimeSDKCompatibility();
// Bundling does not resolve undeclared schema symbols. Load the emitted IIFE
// without connecting so broken generated references fail before deployment.
execFileSync(process.execPath, ["--input-type=module", "-e", `
  globalThis.window = {};
  await import(${JSON.stringify(path.join(__dirname, "..", "internal", "web", "static", "spacetime-client.js"))});
  if (typeof window.TicketSpacetime?.create !== "function") throw new Error("Ticket client did not initialize");
`], { stdio: "inherit" });
