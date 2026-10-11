# syntax=docker/dockerfile:1.7

FROM --platform=$TARGETPLATFORM rust:1.94-bookworm AS scrape-build
ARG ARBUZAS_RELEASE_ID=unknown
ARG ARBUZAS_RELEASE_SOURCE_COMMIT=nogit
ARG ARBUZAS_RELEASE_SOURCE_DIRTY=unknown
ARG ARBUZAS_RELEASE_SOURCE_SHA256=unknown
WORKDIR /src/workloads/train-bot/rust
ENV CARGO_TARGET_DIR=/src/target
COPY workloads/train-bot /src/workloads/train-bot
COPY workloads/shared-rust/telegramweb /src/workloads/shared-rust/telegramweb
COPY workloads/shared-web /src/workloads/shared-web
# Release archives can predate cached artifacts; always rebuild this package.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
  --mount=type=cache,target=/src/target \
  cargo clean --release --package train-scrape --package train-server --package telegramweb \
  && ../scripts/ldflags.sh --rust cargo build --locked --release -j 1 \
  && cp /src/target/release/train-bot /train-bot \
  && cp /src/target/release/train-scrape /train-scrape \
  && cp /src/target/release/train-bundle /train-bundle

FROM --platform=$TARGETPLATFORM debian:bookworm-slim

RUN apt-get update \
  && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ca-certificates curl \
  && rm -rf /var/lib/apt/lists/*

WORKDIR /srv/train-bot

COPY --from=scrape-build /train-bot /usr/local/bin/train-bot
COPY --from=scrape-build /train-scrape /usr/local/bin/train-scrape
COPY --from=scrape-build /train-bundle /usr/local/bin/train-bundle

CMD ["/usr/local/bin/train-bot"]
