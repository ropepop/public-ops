FROM ghcr.io/ylianst/meshcentral:1.3.1-slim-debian@sha256:8d232c23e10930474fa9fab211d5fdd171140f7120610a59f6e7202ff7555d15

# The vendor image already owns the signed NodeSource repository and entrypoint.
RUN apt-get update \
 && cd /tmp \
 && apt-get download nodejs=24.22.1-1nodesource1 \
 && echo '2f66fa3df76eb8c88de752e7f9f00fba5fa9e69707bda3345b4dac720a7639cb  nodejs_24.22.1-1nodesource1_amd64.deb' | sha256sum -c - \
 && apt-get install -y --no-install-recommends ./nodejs_24.22.1-1nodesource1_amd64.deb \
 && rm -f nodejs_24.22.1-1nodesource1_amd64.deb \
 && rm -rf /var/lib/apt/lists/* \
 && test "$(node --version)" = v24.22.1

# Vendor startup validation must match the patched dependency versions too.
RUN cd /opt/meshcentral/meshcentral \
 && npm install --save-exact --omit=dev --ignore-scripts --no-audit --no-fund compression@1.8.2 node-forge@1.4.3 express@4.22.3 \
 && node -e 'const fs = require("node:fs"); let source = fs.readFileSync("meshcentral.js", "utf8"); for (const [name, oldVersion, version] of [["compression", "1.8.1", "1.8.2"], ["node-forge", "1.4.0", "1.4.3"], ["express", "4.22.2", "4.22.3"]]) { const oldPin = name + "@" + oldVersion; if (source.split(oldPin).length !== 2 || require(name + "/package.json").version !== version || require("./package.json").dependencies[name] !== version) throw new Error(name + " version contract differs"); source = source.replace(oldPin, name + "@" + version); } fs.writeFileSync("meshcentral.js", source);'
