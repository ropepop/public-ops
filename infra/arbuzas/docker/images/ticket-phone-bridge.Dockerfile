# syntax=docker/dockerfile:1.7

FROM debian:bookworm-slim@sha256:7c7b2c966bc9ee8cedfeef67e0e279108992c77681fa595db4a9d65c06ccc587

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

COPY --chmod=0755 tools/example.invalid/go/bin/arbuzas-ticket-phone-bridge /usr/local/bin/ticket-phone-bridge-loop
RUN ln -s ticket-phone-bridge-loop /usr/local/bin/ticket-phone-bridge-health

ENV HOME=/home/ticketbridge

USER 1002:1002

CMD ["/usr/local/bin/ticket-phone-bridge-loop"]
