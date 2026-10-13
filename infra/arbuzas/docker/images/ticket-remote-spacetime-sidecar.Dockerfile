# syntax=docker/dockerfile:1.7

FROM --platform=$TARGETPLATFORM rust:1.94-bookworm AS build

ARG TARGETARCH
ARG ARBUZAS_RELEASE_ID=unknown
ARG ARBUZAS_RELEASE_SOURCE_COMMIT=nogit
ARG ARBUZAS_RELEASE_SOURCE_DIRTY=unknown
ARG ARBUZAS_RELEASE_SOURCE_SHA256=unknown

RUN --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; set --; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    set -- -o Acquire::https::CAInfo=/build-trust/ca.pem; \
  fi; \
  apt-get "$@" update \
  && DEBIAN_FRONTEND=noninteractive apt-get "$@" install -y --no-install-recommends ca-certificates libssl-dev pkg-config \
  && rm -rf /var/lib/apt/lists/*

WORKDIR /src/workloads/ticket-remote/spacetime-sidecar

COPY workloads/ticket-remote/spacetime-sidecar/Cargo.toml workloads/ticket-remote/spacetime-sidecar/Cargo.lock ./
COPY workloads/ticket-remote/spacetime-sidecar/src ./src

# Archives may have older source timestamps than a cached build. Keep dependency
# caches, but always compile this release's application code.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
  --mount=type=cache,target=/usr/local/cargo/git \
  --mount=type=cache,target=/src/workloads/ticket-remote/spacetime-sidecar/target \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eux; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
  fi; \
  cargo clean --release --package ticket-remote-spacetime-sidecar; \
  cargo build --release; \
  bin="/src/workloads/ticket-remote/spacetime-sidecar/target/release/ticket-remote-spacetime-sidecar"; \
  cp "$bin" /tmp/ticket-remote-spacetime-sidecar

FROM --platform=$TARGETPLATFORM debian:bookworm-slim

RUN --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; set --; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    set -- -o Acquire::https::CAInfo=/build-trust/ca.pem; \
  fi; \
  apt-get "$@" update \
  && DEBIAN_FRONTEND=noninteractive apt-get "$@" install -y --no-install-recommends ca-certificates curl libssl3 \
  && rm -rf /var/lib/apt/lists/*

RUN groupadd --gid 1001 ticketremote \
  && useradd --uid 1001 --gid ticketremote --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin ticketremote

WORKDIR /srv/ticket-remote-spacetime-sidecar

COPY --from=build /tmp/ticket-remote-spacetime-sidecar /usr/local/bin/ticket-remote-spacetime-sidecar

USER 1001:1001

CMD ["/usr/local/bin/ticket-remote-spacetime-sidecar"]
