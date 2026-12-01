# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e

FROM node:22.23.4-bookworm-slim@sha256:de170b39439eb0e5a3444ad7d60b015614a381e10fecae2e30ec9e735122f38d AS vuetorrent-builder

ADD --checksum=sha256:af29d17312bcf0c1d8b496f96ae74e511cbf3d31a25071d38e7eb5b61c7dcfb4 \
    https://github.com/VueTorrent/VueTorrent/archive/refs/tags/v2.34.1.tar.gz \
    /tmp/vuetorrent-source.tar.gz

RUN set -eux; \
    printf '%s  %s\n' \
        'af29d17312bcf0c1d8b496f96ae74e511cbf3d31a25071d38e7eb5b61c7dcfb4' \
        '/tmp/vuetorrent-source.tar.gz' \
        | sha256sum -c -; \
    mkdir -p /work/vuetorrent; \
    tar -xzf /tmp/vuetorrent-source.tar.gz --strip-components=1 -C /work/vuetorrent; \
    printf '%s  %s\n' \
        '1bd06f97b868cbea3d2d2bd7277e05163efd7ff326a357ca39e075e94ed4ee61' \
        '/work/vuetorrent/src/components/DnDZone.vue' \
        | sha256sum -c -

COPY infra/example.invalid/docker/images/vuetorrent-2.34.1-overlay/ \
    /tmp/vuetorrent-overlay/

RUN set -eux; \
    cp -a /tmp/vuetorrent-overlay/. /work/vuetorrent/

WORKDIR /work/vuetorrent

# Patch vulnerable dependencies while retaining the upstream app and overlay.
RUN --mount=type=secret,id=proxy_ca \
    set -eux; \
    if [ -s /run/secrets/proxy_ca ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/proxy_ca; fi; \
    npm ci; \
    npm install --save-exact --ignore-scripts --no-audit --no-fund dompurify@3.4.17 vue-i18n@11.4.14 axios@1.20.0; \
    node -e 'for (const [name, version] of [["dompurify", "3.4.17"], ["vue-i18n", "11.4.14"], ["axios", "1.20.0"]]) { if (require("./node_modules/" + name + "/package.json").version !== version) throw new Error(name + " version differs"); }'; \
    npm test; \
    npm run build; \
    test "$(cat vuetorrent/version.txt)" = "2.34.1"; \
    test -f vuetorrent/public/index.html; \
    node -e 'const fs = require("node:fs"); const html = fs.readFileSync("vuetorrent/public/index.html", "utf8"); const worker = fs.readFileSync("vuetorrent/public/sw.js", "utf8"); const assets = Array.from(html.matchAll(/(?:src|href)="\.\/(assets\/[^\"]+\.(?:js|css))"/g), match => match[1]); if (assets.length < 2) throw new Error("built index has no hashed JavaScript and CSS assets"); for (const asset of assets) if (!worker.includes(`url:"${asset}"`)) throw new Error(`PWA worker is missing current asset: ${asset}`);'; \
    chmod -R a=rX vuetorrent

# Export only owned files; the deployment server pulls the pinned upstream runtime.
FROM scratch AS artifact

# Writable host directories permit ordinary release cleanup; mounts are read only.
COPY --chmod=0755 --from=vuetorrent-builder /work/vuetorrent/vuetorrent /vuetorrent
COPY --chmod=0755 tools/example.invalid/go/bin/arbuzas-qbittorrent-runtime /arbuzas-qbittorrent-runtime
COPY --chmod=0755 infra/example.invalid/docker/images/qbittorrent-entrypoint.sh /qbittorrent-entrypoint
COPY --chmod=0755 infra/example.invalid/docker/images/qbittorrent-memory-health.sh /qbittorrent-memory-health
