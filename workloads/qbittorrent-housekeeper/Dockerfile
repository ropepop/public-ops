# syntax=docker/dockerfile:1.7
FROM --platform=$TARGETPLATFORM rust:1.94-alpine@sha256:77237dd363a0b127bb5ef532c2d64c0deb380b738e43a9c4bdac73398d6d0a08 AS build

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN --mount=type=cache,id=housekeeper-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=housekeeper-target,target=/src/target \
    --mount=type=secret,id=proxy_ca \
    --mount=type=secret,id=proxy_ca_bundle \
    --mount=type=tmpfs,target=/build-trust \
    set -eu; \
    if [ -s /run/secrets/proxy_ca ]; then \
      { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
      export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
    fi; \
    cargo clean --release --package qbittorrent-housekeeper; \
    cargo build --release --locked -j1; \
    install -m 0755 target/release/qbittorrent-housekeeper /qbittorrent-housekeeper

FROM scratch AS artifact
COPY --from=build /qbittorrent-housekeeper /qbittorrent-housekeeper
COPY --from=build /etc/ssl/certs/ca-certificates.crt /ca-certificates.crt

FROM alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /qbittorrent-housekeeper /usr/local/bin/qbittorrent-housekeeper
USER 1000:1000
EXPOSE 9091
HEALTHCHECK --interval=30s --timeout=3s --start-period=15s --retries=3 \
  CMD wget -q -T 2 -O /dev/null http://127.0.0.1:9091/healthz || exit 1
ENTRYPOINT ["/usr/local/bin/qbittorrent-housekeeper"]
