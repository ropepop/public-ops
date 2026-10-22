.PHONY: run test test-go test-rust test-js web-static-test live-client-build vet build linux runtime-owner-test session-native session-native-test catalog-build catalog-test live-test spacetime-build spacetime-publish tidy docker-image-build
.NOTPARALLEL:

export GOTOOLCHAIN := go1.27.3
export GOENV := off
export CGO_ENABLED := 0
export GOFLAGS :=
export GOWORK := off
export GOAMD64 := v1
export GOMAXPROCS := 2

run: build
	./bin/satiksme-server

test: test-go test-js catalog-test live-test

test-go:
	go test -mod=readonly -p=1 -tags=timetzdata ./...
	(cd ../shared-go && go test -mod=readonly -p=1 ./telegramweb)

vet:
	test -z "$$(gofmt -l cmd internal)"
	go vet -mod=readonly -p=1 -tags=timetzdata ./...

# Optional original assertions recovered from immutable Git source.
test-rust:
	python3 ./rust/tests/legacy_source.py

test-js:
	node --test ./internal/web/static/*.test.js

web-static-test: test-js

live-client-build:
	cd ./web-client && npm run build

build:
	./scripts/build.sh native "$(CURDIR)/bin"

ifeq ($(shell GOTOOLCHAIN=go1.27.3 GOENV=off CGO_ENABLED=0 GOFLAGS= GOWORK=off GOOS= GOARCH= GOAMD64=v1 go env GOHOSTOS GOHOSTARCH),linux amd64)
linux: build
	mkdir -p "$(CURDIR)/bin/linux-amd64"
	@set -e; for program in satiksme-server satiksme-catalog satiksme-live satiksme-analyzer satiksme-mtproto satiksme-chat-analyzer-session; do \
	  tmp=$$(mktemp "$(CURDIR)/bin/linux-amd64/$$program.XXXXXX") || exit $$?; \
	  trap 'rm -f "$$tmp"' EXIT; \
	  cp -p "$(CURDIR)/bin/$$program" "$$tmp" && mv -f "$$tmp" "$(CURDIR)/bin/linux-amd64/$$program" || exit $$?; \
	done
else
linux:
	./scripts/build.sh linux "$(CURDIR)/bin/linux-amd64"
endif

runtime-owner-test: build
	python3 ./rust/tests/http_compat.py --program "$(CURDIR)/bin/satiksme-server"

# Retain the original SDK enrollment helper until fresh-account proof.
session-native: build
	SATIKSME_MTPROTO_EXECUTABLE="$(CURDIR)/bin/satiksme-mtproto" ./bin/satiksme-analyzer session $(SESSION_ARGS)

session-native-test: build
	python3 ./rust/tests/session_operator_e2e.py ./bin/satiksme-analyzer

catalog-build:
	./scripts/build.sh native "$(CURDIR)/bin" satiksme-catalog satiksme-live

catalog-test: catalog-build
	python3 ./rust/tests/catalog_e2e.py ./bin/satiksme-catalog

live-test: catalog-build
	python3 ./rust/tests/live_e2e.py ./bin/satiksme-live

spacetime-build:
	cd ./spacetimedb && npm run build

spacetime-publish:
	cd ./spacetimedb && npm run publish

tidy:
	go mod tidy

docker-image-build:
	@set --; \
	if [ -n "$${CODEX_PROXY_CERT:-}" ]; then \
	  [ -r "$$CODEX_PROXY_CERT" ] && [ -r /etc/ssl/certs/ca-certificates.crt ] || { echo 'The supplied build CA and combined system trust bundle must be readable' >&2; exit 1; }; \
	  set -- --secret "id=proxy_ca,src=$$CODEX_PROXY_CERT" --secret id=proxy_ca_bundle,src=/etc/ssl/certs/ca-certificates.crt; \
	fi; \
	docker build "$$@" --platform linux/amd64 -f ../../infra/example.invalid/docker/images/satiksme-bot.Dockerfile -t example.invalid/satiksme-bot:dev ../../
