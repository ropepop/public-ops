FROM rust:1.94-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN --mount=type=cache,id=arbuzas-tools-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=arbuzas-tools-target,target=/src/target \
    cargo clean --release --package arbuzas-tools && \
    cargo build --locked --release --bin arbuzas-docker-gc -j 1 && \
    cp target/release/arbuzas-docker-gc /arbuzas-docker-gc

FROM scratch
COPY --from=build /arbuzas-docker-gc /arbuzas-docker-gc
