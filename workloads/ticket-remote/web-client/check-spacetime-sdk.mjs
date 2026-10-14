import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));

function read(relativePath, json = false) {
  const value = readFileSync(path.join(__dirname, relativePath), "utf8");
  return json ? JSON.parse(value) : value;
}

function releaseLine(version) {
  const [, major, minor] = /^(\d+)\.(\d+)\.(\d+)$/.exec(String(version || "")) || [];
  if (!major) {
    throw new Error(`expected an exact semantic version, got ${JSON.stringify(version)}`);
  }
  return `${major}.${minor}`;
}

function versionFrom(label, relativePath, pattern) {
  const [, version] = read(relativePath).match(pattern) || [];
  if (!version) {
    throw new Error(`could not determine ${label}`);
  }
  return version;
}

export function verifySpacetimeVersions(versions) {
  const { browserSDK, bundledSDK, moduleSDK, bindingsCLI } = versions;
  const expectedLine = releaseLine(browserSDK);
  for (const [label, key] of [
    ["package-lock root SpacetimeDB dependency", "rootLockSDK"],
    ["package-lock resolved SpacetimeDB version", "resolvedSDK"],
    ["installed SpacetimeDB version", "installedSDK"],
    ["browser bundle SpacetimeDB version", "bundledSDK"],
  ]) {
    const version = versions[key];
    if (version !== browserSDK) {
      throw new Error(`${label} is ${JSON.stringify(version)}; expected ${JSON.stringify(browserSDK)}`);
    }
  }
  for (const [label, key] of [
    ["module package-lock root SpacetimeDB dependency", "moduleRootLockSDK"],
    ["module package-lock resolved SpacetimeDB version", "moduleResolvedSDK"],
    ["installed module SpacetimeDB version", "moduleInstalledSDK"],
  ]) {
    if (versions[key] !== moduleSDK) {
      throw new Error(`${label} is ${JSON.stringify(versions[key])}; expected ${JSON.stringify(moduleSDK)}`);
    }
  }
  releaseLine(moduleSDK);
  // Producer and client SDK releases differ; generated wire types use the CLI line.
  if (releaseLine(bindingsCLI) !== expectedLine) {
    throw new Error(`generated bindings CLI ${bindingsCLI} is incompatible with the Ticket browser release line ${expectedLine}.x`);
  }

  return { browserSDK, bundledSDK, moduleSDK, bindingsCLI };
}

export function verifySpacetimeSDKCompatibility() {
  const packageJSON = read("package.json", true);
  const packageLock = read("package-lock.json", true);
  const modulePackage = read("../spacetimedb/package.json", true);
  const moduleLock = read("../spacetimedb/package-lock.json", true);
  return verifySpacetimeVersions({
    browserSDK: packageJSON.dependencies?.spacetimedb,
    rootLockSDK: packageLock.packages?.[""]?.dependencies?.spacetimedb,
    resolvedSDK: packageLock.packages?.["node_modules/spacetimedb"]?.version,
    installedSDK: read("node_modules/spacetimedb/package.json", true).version,
    moduleSDK: modulePackage.dependencies?.spacetimedb,
    moduleRootLockSDK: moduleLock.packages?.[""]?.dependencies?.spacetimedb,
    moduleResolvedSDK: moduleLock.packages?.["node_modules/spacetimedb"]?.version,
    moduleInstalledSDK: read("../spacetimedb/node_modules/spacetimedb/package.json", true).version,
    bindingsCLI: versionFrom("generated bindings CLI version", "src/generated/index.ts",
      /generated using spacetimedb cli version (\d+\.\d+\.\d+)/i),
    bundledSDK: versionFrom("browser bundle SpacetimeDB SDK version", "../internal/web/static/spacetime-client.js",
      /Built with SpacetimeDB browser SDK (\d+\.\d+\.\d+)/),
  });
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const versions = verifySpacetimeSDKCompatibility();
  console.log(`SpacetimeDB compatibility verified: browser SDK ${versions.browserSDK}, bundle ${versions.bundledSDK}, module SDK ${versions.moduleSDK}, generated bindings CLI ${versions.bindingsCLI}.`);
}
