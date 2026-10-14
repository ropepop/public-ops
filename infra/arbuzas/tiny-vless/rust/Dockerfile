# syntax=docker/dockerfile:1.7
FROM --platform=$TARGETPLATFORM rust:1.94.0-bookworm@sha256:365468470075493dc4583f47387001854321c5a8583ea9604b297e67f01c5a4f AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
ARG ARBUZAS_NATIVE_PACKAGE=tiny-vless-host-policy
ARG ARBUZAS_NATIVE_BINS=tiny-vless-manager tiny-vless-host-policy
RUN --mount=type=cache,id=arbuzas-tools-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=arbuzas-tools-target,target=/src/target \
    --mount=type=secret,id=proxy_ca \
    --mount=type=secret,id=proxy_ca_bundle \
    --mount=type=tmpfs,target=/build-trust \
    set -eu; \
    if [ -s /run/secrets/proxy_ca ]; then \
      { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
      export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
    fi; \
    set --; \
    for program in $ARBUZAS_NATIVE_BINS; do set -- "$@" --bin "$program"; done; \
    cargo clean --release --package "$ARBUZAS_NATIVE_PACKAGE"; \
    cargo build --locked --release -j 1 "$@"; \
    mkdir /native; \
    for program in $ARBUZAS_NATIVE_BINS; do install -m 0755 "target/release/$program" "/native/$program"; done; \
    if [ "$ARBUZAS_NATIVE_PACKAGE" = tiny-vless-host-policy ]; then \
      { printf '%s\n' rust:1.94-bookworm; sha256sum Cargo.toml Cargo.lock; find src -type f -print0 | sort -z | xargs -0 sha256sum; } | sha256sum | cut -d' ' -f1 > /native/tiny-vless-source.sha256; \
      cd /native; sha256sum tiny-vless-manager tiny-vless-host-policy > tiny-vless-binaries.sha256; \
    fi

FROM scratch
COPY --from=build /native/ /
