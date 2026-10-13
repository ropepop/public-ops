# syntax=docker/dockerfile:1.7

FROM --platform=$TARGETPLATFORM rust:1.94-bookworm AS scrape-build
WORKDIR /src/workloads/train-bot/rust
ENV CARGO_TARGET_DIR=/src/target
COPY workloads/train-bot /src/workloads/train-bot
COPY workloads/shared-rust/telegramweb /src/workloads/shared-rust/telegramweb
COPY workloads/shared-web /src/workloads/shared-web
# Release archives can predate cached artifacts; always rebuild this package.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
  --mount=type=cache,id=/src/target,target=/src/target,sharing=locked \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
  fi; \
  cargo clean --release --package train-scrape --package train-server --package telegramweb \
  && cargo build --locked --release -p train-scrape --bin train-scrape --bin train-bundle -j 1 \
  && cp /src/target/release/train-scrape /train-scrape \
  && cp /src/target/release/train-bundle /train-bundle \
  && cp -a /src/target /src/target-snapshot
RUN if [ -e /src/target ]; then rmdir /src/target; fi \
  && mv /src/target-snapshot /src/target
ARG ARBUZAS_RELEASE_ID=unknown
ARG ARBUZAS_RELEASE_SOURCE_COMMIT=nogit
ARG ARBUZAS_RELEASE_SOURCE_DIRTY=unknown
ARG ARBUZAS_RELEASE_SOURCE_SHA256=unknown
RUN --mount=type=cache,target=/usr/local/cargo/registry \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
  fi; \
  ../scripts/ldflags.sh --rust cargo build --locked --release -p train-server --bin train-bot -j 1 \
  && cp /src/target/release/train-bot /train-bot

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

WORKDIR /srv/train-bot

COPY --from=scrape-build /train-bot /usr/local/bin/train-bot
COPY --from=scrape-build /train-scrape /usr/local/bin/train-scrape
COPY --from=scrape-build /train-bundle /usr/local/bin/train-bundle

CMD ["/usr/local/bin/train-bot"]
