FROM node:26.12.1-alpine3.24@sha256:40cd011b55415bc894e45b02fdd5a5dfde056921b7d23a64c74f80497af48797 AS node
FROM golang:1.27.3-alpine3.24@sha256:d530cf60723abf1ffae0cd16bb546b379ec0550d2f3815e5b16ed69dbc00fba4 AS builder
COPY --from=node /usr/local/ /usr/local/
ENV GOTOOLCHAIN=local CGO_ENABLED=1 CGO_CFLAGS=-D_LARGEFILE64_SOURCE
RUN apk add --no-cache build-base unzip
ADD --checksum=sha256:893c7a377636694cc23f19b7b296d1f43aeddb77d229c4f313ff4c9140b9896d https://codeload.github.com/MHSanaei/3x-ui/tar.gz/refs/tags/v3.8.5 /tmp/source.tar.gz
WORKDIR /src
RUN tar -xzf /tmp/source.tar.gz --strip-components=1 \
 && rm /tmp/source.tar.gz
RUN cd frontend && npm ci --no-audit --no-fund && npm run build
RUN go build -mod=readonly -trimpath -ldflags='-w -s' -o /tmp/x-ui main.go \
 && go version /tmp/x-ui | grep -F 'go1.27.3'
ADD --checksum=sha256:0eec3ed4163c273d8c8bf821f7d219e257921cf584aa3fb970715e458e631978 https://github.com/XTLS/Xray-core/releases/download/v26.10.21/Xray-linux-64.zip /tmp/xray.zip
RUN unzip -p /tmp/xray.zip xray > /tmp/xray \
 && echo 'a27e3f95ab6ce270956d0cecd32eda4686a811afc71c64a6a734a3dede14883e  /tmp/xray' | sha256sum -c - \
 && chmod 0755 /tmp/xray \
 && go version /tmp/xray | grep -F 'go1.27.3' \
 && /tmp/xray version | grep -F '26.10.21'

# Preserve the deployed panel version, sidecars, data layout and startup owner.
FROM ghcr.io/mhsanaei/3x-ui@sha256:e0f90c10902e0e74f947d5a9efe017b273804477430233bbfc4918542ffe366c
COPY --from=builder --chmod=0755 /tmp/x-ui /app/x-ui
COPY --from=builder --chmod=0755 /tmp/xray /app/bin/xray-linux-amd64
