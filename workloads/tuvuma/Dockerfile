FROM node:26-bookworm-slim AS web
WORKDIR /app/web-client
COPY web-client/package*.json ./
RUN npm ci
COPY web-client/ ./
RUN npm run build

FROM node:26-bookworm-slim AS native
WORKDIR /app/server
COPY server/package*.json ./
RUN npm ci --omit=dev && npm cache clean --force

FROM rust:1.94-bookworm AS server
WORKDIR /app/server
COPY --from=native /app/server/node_modules ./node_modules
COPY server/Cargo.toml server/Cargo.lock server/build.rs server/package-lock.json ./
COPY server/src ./src
ENV CARGO_BUILD_JOBS=1
RUN --mount=type=cache,id=tuvuma-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=tuvuma-cargo-target,target=/app/server/target \
    cargo clean --release -p tuvuma-server && cargo build --locked --release && \
    cp target/release/tuvuma-server /tuvuma-server && mkdir /native && \
    find node_modules/@img -type f -name 'libvips-cpp.so.*' -exec cp {} /native/ \;

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 libstdc++6 libgomp1 && rm -rf /var/lib/apt/lists/*
WORKDIR /app/server
COPY --from=server /tuvuma-server /usr/local/bin/tuvuma-server
COPY --from=server /native/ /usr/local/lib/
RUN ldconfig
COPY --from=web /app/web-client/dist /app/web-client/dist
ENV WEB_DIST_DIR=/app/web-client/dist
USER 1000:1000
EXPOSE 9340
CMD ["tuvuma-server"]
