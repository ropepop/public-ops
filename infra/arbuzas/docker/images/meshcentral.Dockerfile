FROM ghcr.io/ylianst/meshcentral:1.3.0-slim-debian@sha256:d8f2e89ba039bee811af96c1b0cd628ae0492abc47747c92dec6fb03bafe6c31

# The vendor image already owns the signed NodeSource repository and entrypoint.
RUN apt-get update \
 && cd /tmp \
 && apt-get download nodejs=24.22.1-1nodesource1 \
 && echo '2f66fa3df76eb8c88de752e7f9f00fba5fa9e69707bda3345b4dac720a7639cb  nodejs_24.22.1-1nodesource1_amd64.deb' | sha256sum -c - \
 && apt-get install -y --no-install-recommends ./nodejs_24.22.1-1nodesource1_amd64.deb \
 && rm -f nodejs_24.22.1-1nodesource1_amd64.deb \
 && rm -rf /var/lib/apt/lists/* \
 && test "$(node --version)" = v24.22.1
