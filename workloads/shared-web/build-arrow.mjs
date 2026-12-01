import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

export async function buildArrow(build, clientUrl) {
  const clientDir = path.dirname(fileURLToPath(clientUrl));
  const outFile = path.join(clientDir, "..", "internal", "web", "static", "arrow-core.js");
  const built = await build({
    stdin: {
      contents: readFileSync(new URL("./arrow-core.js", import.meta.url), "utf8"),
      resolveDir: clientDir,
      sourcefile: "arrow-core.js",
    },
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
}
