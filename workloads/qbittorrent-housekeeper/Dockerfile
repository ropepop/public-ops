# syntax=docker/dockerfile:1.7
FROM --platform=$TARGETPLATFORM alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce AS runtime

FROM scratch AS artifact
COPY --from=runtime /etc/ssl/certs/ca-certificates.crt /ca-certificates.crt

FROM runtime
COPY bin/qbittorrent-housekeeper /usr/local/bin/qbittorrent-housekeeper
USER 1000:1000
EXPOSE 9091
HEALTHCHECK --interval=30s --timeout=3s --start-period=15s --retries=3 \
  CMD wget -q -T 2 -O /dev/null http://127.0.0.1:9091/healthz || exit 1
ENTRYPOINT ["/usr/local/bin/qbittorrent-housekeeper"]
