# syntax=docker/dockerfile:1.7

FROM --platform=$BUILDPLATFORM golang:1.26.7-bookworm@sha256:e8c859f5632dcfde7b32d2012b4351728f6437930887c2f6a91ea242459e5514 AS build

ARG TARGETOS
ARG TARGETARCH
ARG ARBUZAS_RELEASE_ID=unknown
ARG ARBUZAS_RELEASE_SOURCE_COMMIT=nogit
ARG ARBUZAS_RELEASE_SOURCE_DIRTY=unknown
ARG ARBUZAS_RELEASE_SOURCE_SHA256=unknown

WORKDIR /src/workloads/satiksme-bot

COPY workloads/satiksme-bot/go.mod workloads/satiksme-bot/go.sum ./
RUN --mount=type=cache,target=/go/pkg/mod \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export SSL_CERT_FILE=/build-trust/ca.pem GIT_SSL_CAINFO=/build-trust/ca.pem; \
  fi; \
  go mod download

COPY workloads/satiksme-bot ./

RUN --mount=type=cache,target=/go/pkg/mod \
  --mount=type=cache,target=/root/.cache/go-build \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export SSL_CERT_FILE=/build-trust/ca.pem GIT_SSL_CAINFO=/build-trust/ca.pem; \
  fi; \
  CGO_ENABLED=0 GOOS="${TARGETOS:-linux}" GOARCH="${TARGETARCH:-amd64}" \
  go build -o /out/satiksme-mtproto ./cmd/mtproto-adapter && \
  CGO_ENABLED=0 GOOS="${TARGETOS:-linux}" GOARCH="${TARGETARCH:-amd64}" \
  go build -o /out/satiksme-chat-analyzer-session ./cmd/chat-analyzer-session

FROM --platform=$TARGETPLATFORM rust:1.94-bookworm AS catalog-build
ARG ARBUZAS_RELEASE_ID=unknown
ARG ARBUZAS_RELEASE_SOURCE_COMMIT=nogit
ARG ARBUZAS_RELEASE_SOURCE_DIRTY=unknown
ARG ARBUZAS_RELEASE_SOURCE_SHA256=unknown
WORKDIR /src/workloads/satiksme-bot/rust
COPY workloads/satiksme-bot/rust/Cargo.toml workloads/satiksme-bot/rust/Cargo.lock ./
COPY workloads/satiksme-bot/rust/build.rs ./build.rs
COPY workloads/satiksme-bot/rust/src ./src
COPY workloads/satiksme-bot/rust/examples ./examples
COPY workloads/satiksme-bot/rust/server ./server
COPY workloads/satiksme-bot/internal/web/static ../internal/web/static
COPY workloads/satiksme-bot/scripts/ldflags.sh ../scripts/ldflags.sh
COPY workloads/shared-rust/telegramweb /src/workloads/shared-rust/telegramweb
COPY workloads/shared-web /src/workloads/shared-web
RUN --mount=type=cache,target=/usr/local/cargo/registry \
  --mount=type=cache,target=/src/workloads/satiksme-bot/rust/target \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
  fi; \
  cargo clean --release --package satiksme-catalog --package satiksme-server --package telegramweb && \
  bash ../scripts/ldflags.sh --rust cargo build --locked --release --features server --bins -j 1 && \
  cp target/release/satiksme-catalog /satiksme-catalog && \
  cp target/release/satiksme-live /satiksme-live && \
  cp target/release/satiksme-server /satiksme-server && \
  cp target/release/satiksme-analyzer /satiksme-analyzer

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
  && DEBIAN_FRONTEND=noninteractive apt-get "$@" install -y --no-install-recommends ca-certificates curl \
  && rm -rf /var/lib/apt/lists/*

WORKDIR /srv/satiksme-bot

COPY --from=catalog-build /satiksme-catalog /usr/local/bin/satiksme-catalog
COPY --from=catalog-build /satiksme-live /usr/local/bin/satiksme-live
COPY --from=catalog-build /satiksme-server /usr/local/bin/satiksme-server
COPY --from=catalog-build /satiksme-analyzer /usr/local/bin/satiksme-analyzer
COPY --from=build /out/satiksme-mtproto /usr/local/bin/satiksme-mtproto
COPY --from=build /out/satiksme-chat-analyzer-session /usr/local/bin/satiksme-chat-analyzer-session

CMD ["/usr/local/bin/satiksme-server"]
