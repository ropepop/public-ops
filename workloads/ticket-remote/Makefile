.PHONY: test build spacetime-build spacetime-test activation-report spacetime-sidecar-bindings spacetime-sidecar-bindings-check spacetime-sidecar-build spacetime-sidecar-test web-client-install web-client-build client-hdr-real-gpu-serve clean-local
.PHONY: statistics-test
.PHONY: checkin-test
.PHONY: invitation-test
.PHONY: idle-refresh-test
.PHONY: native-build native-test native-test-fixtures web-client-test reports-test
.DELETE_ON_ERROR:

export PATH := $(PATH):$(HOME)/.local/share/ops-cloud/node/bin:$(HOME)/.local/bin
GO ?= go
export GOTOOLCHAIN := go1.26.10
export GOENV := off
export GOWORK := off
export GOFLAGS :=
export CGO_ENABLED := 0
export GOAMD64 := v1
export GOMAXPROCS := 2

native-build:
	mkdir -p ./bin
	GOOS= GOARCH= $(GO) build -mod=readonly -p=1 -trimpath -buildvcs=false -o ./bin/ticket-remote ./cmd/ticket-remote

native-test: native-build spacetime-sidecar-build
	$(MAKE) native-test-fixtures

native-test-fixtures:
	$(GO) test -mod=readonly -p=1 ./...
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./tests/auth_http_journeys.py ./bin/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./tests/monitoring_http_journeys.py ./bin/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./tests/activity_http_journeys.py ./bin/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./tests/admin_http_journeys.py ./bin/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./tests/database_journey.py ./bin/ticket-remote

invitation-test:
	python3 ./spacetimedb/tests/test_invitations.py
	cd ./web-client && node --test ./invitation.browser.test.mjs
	$(MAKE) native-build
	python3 ./tests/auth_http_journeys.py ./bin/ticket-remote

idle-refresh-test:
	python3 ./spacetimedb/tests/test_idle_refresh.py

checkin-test:
	python3 ./spacetimedb/tests/test_checkin.py
	cd ./web-client && node --test ./train-checkin.browser.test.mjs

statistics-test:
	python3 ./scripts/test-action-statistics.py
	cd ./web-client && npm run test:statistics-browser

SPACETIME ?= spacetime
MODULE_BUNDLE := $(CURDIR)/spacetimedb/dist/bundle.js
MODULE_SOURCES := $(wildcard spacetimedb/src/*.ts) spacetimedb/package.json spacetimedb/package-lock.json spacetimedb/tsconfig.json

test: spacetime-sidecar-bindings-check spacetime-test
	$(MAKE) -j1 web-client-build native-build spacetime-sidecar-build
	$(MAKE) -j2 native-test-fixtures web-client-test
	cd ./spacetime-sidecar && npm test

web-client-test:
	cd ./web-client && npm test

build: native-build

spacetime-sidecar-build:
	cd ./spacetime-sidecar && npm run check && npm run build

spacetime-sidecar-test: spacetime-sidecar-bindings-check spacetime-sidecar-build
	cd ./spacetime-sidecar && npm test

spacetime-build: $(MODULE_BUNDLE)

$(MODULE_BUNDLE): $(MODULE_SOURCES)
	cd ./spacetimedb && $(SPACETIME) --config-path /dev/null build

spacetime-test:
	cd ./spacetimedb && npm run check
	python3 ./spacetimedb/tests/test_monitoring.py

activation-report:
	./scripts/report-activation-ledger.sh

reports-test:
	python3 ./rust/tests/operator_reports_e2e.py

spacetime-sidecar-bindings: spacetime-build
	$(SPACETIME) --config-path /dev/null generate --lang typescript --out-dir ./spacetime-sidecar/src/module_bindings --js-path "$(MODULE_BUNDLE)" --yes

spacetime-sidecar-bindings-check: spacetime-build
	@bindings_tmp="$$(mktemp -d)"; \
	trap 'rm -rf "$$bindings_tmp"' EXIT; \
	$(SPACETIME) --config-path /dev/null generate --lang typescript --out-dir "$$bindings_tmp" --js-path "$(MODULE_BUNDLE)" --yes; \
	diff -ru ./spacetime-sidecar/src/module_bindings "$$bindings_tmp"

web-client-install:
	cd ./web-client && npm install

web-client-build:
	cd ./web-client && npm run build

client-hdr-real-gpu-serve:
	cd ./web-client && npm run test:client-hdr-real-gpu:serve

clean-local:
	rm -rf ./bin ./spacetimedb/node_modules ./spacetimedb/dist ./web-client/node_modules ./web-client/src/generated ./spacetime-sidecar/dist ./spacetime-sidecar/node_modules
