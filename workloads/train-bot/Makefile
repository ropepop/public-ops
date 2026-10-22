.PHONY: run test vet build linux scraper-build scrape spacetime-install spacetime-build spacetime-publish-local web-client-install web-client-build web-static-test clean-local test-login-link docker-image-build runtime-test runtime-http-test runtime-owner-test operator-test bot-test http-probe bot-probe runtime-probe check
.NOTPARALLEL:

export GOTOOLCHAIN := go1.26.10
export GOENV := off
export CGO_ENABLED := 0
export GOFLAGS :=
export GOWORK := off
export GOAMD64 := v1
export GOMAXPROCS := 2
SPACETIME ?= spacetime
SPACETIME_SERVER ?= http://127.0.0.1:3100
SPACETIME_ENV ?= local
MODULE_BUNDLE := $(CURDIR)/spacetimedb/dist/bundle.js
MODULE_SOURCES := $(wildcard spacetimedb/src/*.ts) spacetimedb/package.json spacetimedb/package-lock.json spacetimedb/tsconfig.json

build:
	./scripts/build.sh native "$(CURDIR)/bin"
linux:
	./scripts/build.sh linux "$(CURDIR)/bin/linux-amd64"
scraper-build:
	./scripts/build.sh native "$(CURDIR)/bin" train-scrape train-bundle
run: build
	SCRAPER_EXECUTABLE="$(CURDIR)/bin/train-scrape" TRAIN_BUNDLE_EXECUTABLE="$(CURDIR)/bin/train-bundle" ./bin/train-bot
scrape: scraper-build
	./bin/train-scrape
test-login-link: build
	./bin/train-bot test-login-link

test: scraper-build
	go test -mod=readonly -p=1 ./...
	(cd ../shared-go && go test -mod=readonly -p=1 ./telegramweb)
vet:
	test -z "$$(gofmt -l cmd internal)"
	go vet -mod=readonly -p=1 ./...

http-probe:
	python3 rust/tests/build_probes.py http
bot-probe:
	python3 rust/tests/build_probes.py bot
runtime-probe:
	python3 rust/tests/build_probes.py runtime
runtime-http-test: http-probe
	python3 rust/tests/http_compat.py --probe "$(CURDIR)/bin/train-http-probe"
runtime-owner-test: build runtime-probe spacetime-build
	python3 rust/tests/runtime_journey.py --program "$(CURDIR)/bin/train-bot-fixture" --scraper "$(CURDIR)/bin/train-scrape" --publisher "$(CURDIR)/bin/train-bundle" --bundle "$(MODULE_BUNDLE)"
	python3 rust/tests/notification_journey.py --program "$(CURDIR)/bin/train-bot-fixture" --scraper "$(CURDIR)/bin/train-scrape" --publisher "$(CURDIR)/bin/train-bundle" --bundle "$(MODULE_BUNDLE)"
runtime-test: runtime-http-test runtime-owner-test
operator-test: build spacetime-build
	python3 rust/tests/operator_journey.py --program "$(CURDIR)/bin/train-bot" --bundle "$(MODULE_BUNDLE)"
bot-test: bot-probe
	python3 rust/tests/bot_http_journeys.py --probe "$(CURDIR)/bin/train-bot-probe"
check: test vet web-static-test runtime-test operator-test bot-test

spacetime-install:
	cd ./spacetimedb && npm ci
spacetime-build: $(MODULE_BUNDLE)
$(MODULE_BUNDLE): $(MODULE_SOURCES)
	cd ./spacetimedb && npm run check
	$(SPACETIME) --config-path /dev/null build --module-path ./spacetimedb
spacetime-publish-local:
	cd ./spacetimedb && npm run check
	$(SPACETIME) publish --module-path ./spacetimedb --server $(SPACETIME_SERVER) --yes --env $(SPACETIME_ENV)
web-client-install:
	cd ./web-client && npm ci
web-client-build: internal/web/static/live-client.js internal/web/static/arrow-core.js
internal/web/static/live-client.js: $(MODULE_BUNDLE) web-client/src/index.ts web-client/build.mjs web-client/package.json web-client/package-lock.json
	./scripts/build_web_client.sh --bundle "$(MODULE_BUNDLE)"
internal/web/static/arrow-core.js: web-client/src/arrow-core.js web-client/build-arrow.mjs web-client/package.json web-client/package-lock.json
	cd ./web-client && npm run build:arrow
web-static-test: web-client-build
	node --test ./internal/web/static/app.test.js ./internal/web/static/arrow-ui.test.js ./internal/web/static/external-feed.test.js ./internal/web/static/live-client.test.js

clean-local:
	rm -rf ./.artifacts ./output ./bin ./tmp ./node_modules ./web-client/node_modules ./spacetimedb/node_modules ./spacetimedb/dist
	find ./data/schedules -maxdepth 1 -type f -name '*.json' -delete

docker-image-build: linux
	docker buildx build --platform linux/amd64 --load -f ../../infra/example.invalid/docker/images/train-bot.Dockerfile -t example.invalid/train-bot:dev ../../
