# syntax=docker/dockerfile:1.7
FROM --platform=$TARGETPLATFORM node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212 AS build
WORKDIR /src/workloads/ticket-remote/spacetime-sidecar
COPY workloads/ticket-remote/spacetime-sidecar/package.json workloads/ticket-remote/spacetime-sidecar/package-lock.json ./
RUN --mount=type=secret,id=proxy_ca \
    set -eu; \
    if [ -s /run/secrets/proxy_ca ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/proxy_ca; fi; \
    npm ci --ignore-scripts --no-audit --no-fund
COPY workloads/ticket-remote/spacetime-sidecar/build.mjs workloads/ticket-remote/spacetime-sidecar/tsconfig.json ./
COPY workloads/ticket-remote/spacetime-sidecar/src ./src
RUN npm run check && npm run build

FROM --platform=$TARGETPLATFORM node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212
RUN --mount=type=secret,id=proxy_ca \
    --mount=type=secret,id=proxy_ca_bundle \
    --mount=type=tmpfs,target=/build-trust \
    set -eu; set --; \
    if [ -s /run/secrets/proxy_ca ]; then \
      { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
      set -- -o Acquire::https::CAInfo=/build-trust/ca.pem; \
    fi; \
    apt-get "$@" update \
    && DEBIAN_FRONTEND=noninteractive apt-get "$@" install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
RUN groupadd --gid 1001 ticketremote \
    && useradd --uid 1001 --gid ticketremote --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin ticketremote
WORKDIR /srv/ticket-remote-spacetime-sidecar
COPY --from=build /src/workloads/ticket-remote/spacetime-sidecar/dist/ticket-remote-spacetime-sidecar /usr/local/bin/ticket-remote-spacetime-sidecar
USER 1001:1001
CMD ["/usr/local/bin/ticket-remote-spacetime-sidecar"]
