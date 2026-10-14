# syntax=docker/dockerfile:1.7
# Optional active-machine development image; release deployment binds verified programs.
FROM --platform=$TARGETPLATFORM alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce
WORKDIR /srv/train-bot
COPY workloads/train-bot/bin/linux-amd64/train-bot /usr/local/bin/train-bot
COPY workloads/train-bot/bin/linux-amd64/train-scrape /usr/local/bin/train-scrape
COPY workloads/train-bot/bin/linux-amd64/train-bundle /usr/local/bin/train-bundle
USER 1001:1001
CMD ["/usr/local/bin/train-bot"]
