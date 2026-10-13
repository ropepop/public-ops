# syntax=docker/dockerfile:1.7

FROM --platform=$TARGETPLATFORM rust:1.94-bookworm AS native-build
WORKDIR /src/tools/example.invalid/rust
COPY tools/example.invalid/rust/Cargo.toml tools/example.invalid/rust/Cargo.lock ./
COPY tools/example.invalid/rust/src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
  --mount=type=cache,target=/usr/local/cargo/git \
  --mount=type=cache,target=/src/tools/example.invalid/rust/target \
  --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    export CARGO_HTTP_CAINFO=/build-trust/ca.pem; \
  fi; \
  cargo build --locked --release -j 1 --bin arbuzas-ticket-phone-bridge \
  && install -D -m 0755 target/release/arbuzas-ticket-phone-bridge /out/ticket-phone-bridge-loop

FROM debian:bookworm-slim

RUN --mount=type=secret,id=proxy_ca \
  --mount=type=secret,id=proxy_ca_bundle \
  --mount=type=tmpfs,target=/build-trust \
  set -eu; set --; \
  if [ -s /run/secrets/proxy_ca ]; then \
    { if [ -s /run/secrets/proxy_ca_bundle ]; then cat /run/secrets/proxy_ca_bundle; else cat /etc/ssl/certs/ca-certificates.crt; fi; cat /run/secrets/proxy_ca; } > /build-trust/ca.pem; \
    set -- -o Acquire::https::CAInfo=/build-trust/ca.pem; \
  fi; \
  apt-get "$@" update \
  && DEBIAN_FRONTEND=noninteractive apt-get "$@" install -y --no-install-recommends android-tools-adb ca-certificates curl socat \
  && groupadd --gid 1002 ticketbridge \
  && useradd --uid 1002 --gid ticketbridge --create-home --home-dir /home/ticketbridge --shell /usr/sbin/nologin ticketbridge \
  && install -d -o 1002 -g 1002 -m 0700 /home/example/.android \
  && rm -rf /var/lib/apt/lists/*

COPY --from=native-build /out/ticket-phone-bridge-loop /usr/local/bin/ticket-phone-bridge-loop
RUN ln -s ticket-phone-bridge-loop /usr/local/bin/ticket-phone-bridge-health

ENV HOME=/home/ticketbridge

USER 1002:1002

CMD ["/usr/local/bin/ticket-phone-bridge-loop"]
