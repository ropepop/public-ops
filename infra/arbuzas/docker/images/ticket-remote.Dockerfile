# syntax=docker/dockerfile:1.7

FROM --platform=$TARGETPLATFORM rust:1.94-bookworm AS build

ARG ARBUZAS_RELEASE_ID=unknown
ARG ARBUZAS_RELEASE_SOURCE_COMMIT=nogit
ARG ARBUZAS_RELEASE_SOURCE_DIRTY=unknown
ARG ARBUZAS_RELEASE_SOURCE_SHA256=unknown

# GCC 12 crashes compiling AWS-LC in the local amd64 builder.
RUN --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; set --; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    set -- -o Acquire::https::CAInfo=/build-trust/ca.pem; \
  fi; \
  apt-get "$@" update \
  && DEBIAN_FRONTEND=noninteractive apt-get "$@" install -y --no-install-recommends clang \
  && rm -rf /var/lib/apt/lists/*

WORKDIR /src/workloads/ticket-remote/rust
COPY workloads/ticket-remote/rust/Cargo.toml workloads/ticket-remote/rust/Cargo.lock workloads/ticket-remote/rust/build.rs ./
COPY workloads/ticket-remote/rust/src ./src
COPY workloads/ticket-remote/internal/web ../internal/web
RUN --mount=type=cache,id=ticket-native-cargo-registry,target=/usr/local/cargo/registry \
  --mount=type=cache,id=ticket-native-cargo-target,target=/src/workloads/ticket-remote/rust/target \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
  fi; \
  cargo clean --release --package ticket-remote \
  && ARBUZAS_RELEASE_ID="${ARBUZAS_RELEASE_ID}" \
     ARBUZAS_RELEASE_SOURCE_COMMIT="${ARBUZAS_RELEASE_SOURCE_COMMIT}" \
     ARBUZAS_RELEASE_SOURCE_DIRTY="${ARBUZAS_RELEASE_SOURCE_DIRTY}" \
     ARBUZAS_RELEASE_SOURCE_SHA256="${ARBUZAS_RELEASE_SOURCE_SHA256}" \
     ARBUZAS_RELEASE_BUILD_TIME="$(date -u '+%Y-%m-%dT%H:%M:%SZ')" \
     AWS_LC_SYS_CC=clang \
     cargo build --locked --release -j 1 --bin ticket-remote \
  && cp target/release/ticket-remote /ticket-remote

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
  && rm -rf /var/lib/apt/lists/* \
  && mkdir -p /srv/ticket-remote/state \
  && chown -R 1001:1001 /srv/ticket-remote

WORKDIR /srv/ticket-remote

COPY --from=build /ticket-remote /usr/local/bin/ticket-remote

USER 1001:1001

CMD ["/usr/local/bin/ticket-remote"]
