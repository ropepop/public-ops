FROM --platform=$BUILDPLATFORM golang:1.26.7-bookworm@sha256:e8c859f5632dcfde7b32d2012b4351728f6437930887c2f6a91ea242459e5514 AS build

ARG ARBUZAS_RELEASE_ID=unknown
ARG ARBUZAS_RELEASE_SOURCE_COMMIT=nogit
ARG ARBUZAS_RELEASE_SOURCE_DIRTY=unknown
ARG ARBUZAS_RELEASE_SOURCE_SHA256=unknown

WORKDIR /src/workloads/satiksme-bot
COPY workloads/shared-go /src/workloads/shared-go
COPY workloads/shared-web/transit.js workloads/shared-web/transit.css /src/workloads/shared-web/
COPY workloads/satiksme-bot/go.mod workloads/satiksme-bot/go.sum ./
COPY workloads/satiksme-bot/cmd ./cmd
COPY workloads/satiksme-bot/internal ./internal
COPY workloads/satiksme-bot/scripts ./scripts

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
  bash scripts/build.sh linux /out

FROM --platform=$TARGETPLATFORM alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce
WORKDIR /srv/satiksme-bot
COPY --from=build /out/ /usr/local/bin/
CMD ["/usr/local/bin/satiksme-server"]
