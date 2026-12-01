import { build } from "esbuild";
import { buildArrow } from "../../shared-web/build-arrow.mjs";

await buildArrow(build, import.meta.url);
