.PHONY: run test build scrape \
	spacetime-install spacetime-build spacetime-publish-local \
	web-client-install web-client-build web-static-test clean-local \
	test-login-link docker-image-build scraper-build runtime-test runtime-http-test runtime-owner-test legacy-test operator-test

SPACETIME ?= $(HOME)/.local/bin/spacetime
SPACETIME_SERVER ?= http://127.0.0.1:3100
SPACETIME_ENV ?= local
MODULE_BUNDLE := $(CURDIR)/spacetimedb/dist/bundle.js

run: scraper-build
	SCRAPER_EXECUTABLE="$(CURDIR)/rust/target/release/train-scrape" TRAIN_BUNDLE_EXECUTABLE="$(CURDIR)/rust/target/release/train-bundle" ./rust/target/release/train-bot

test: scraper-build web-static-test spacetime-build
	cargo test --locked --manifest-path ./rust/Cargo.toml --target-dir ./rust/target -j 1
	python3 ./rust/tests/operator_journey.py --bundle "$(MODULE_BUNDLE)"

legacy-test: scraper-build
	python3 ./rust/tests/legacy_go.py --test

operator-test: spacetime-build
	python3 ./rust/tests/operator_journey.py --bundle "$(MODULE_BUNDLE)"

build: scraper-build
	mkdir -p ./bin
	cp ./rust/target/release/train-bot ./rust/target/release/train-scrape ./rust/target/release/train-bundle ./bin/

scraper-build:
	./scripts/ldflags.sh --rust cargo build --locked --release --manifest-path ./rust/Cargo.toml --target-dir ./rust/target -j 1

# Keep Cargo's explicit job limit separate from Make's two test jobs.
runtime-test: spacetime-build
	$(MAKE) -j2 runtime-http-test runtime-owner-test

runtime-http-test:
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/http_compat.py

runtime-owner-test:
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/runtime_journey.py --bundle "$(MODULE_BUNDLE)"
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/notification_journey.py

scrape: scraper-build
	./rust/target/release/train-scrape

test-login-link:
	cargo run --locked --release --manifest-path ./rust/Cargo.toml --target-dir ./rust/target --bin train-bot -j 1 -- test-login-link

spacetime-install:
	cd ./spacetimedb && npm install

spacetime-build:
	cd ./spacetimedb && npm run check
	$(SPACETIME) build

spacetime-publish-local:
	cd ./spacetimedb && npm run check
	$(SPACETIME) publish --server $(SPACETIME_SERVER) --yes --env $(SPACETIME_ENV)

web-client-install:
	cd ./web-client && npm install

web-client-build: spacetime-build
	./scripts/build_web_client.sh --bundle "$(MODULE_BUNDLE)"

web-static-test: web-client-build
	node --test ./internal/web/static/app.test.js ./internal/web/static/arrow-ui.test.js ./internal/web/static/external-feed.test.js ./internal/web/static/live-client.test.js

clean-local:
	rm -rf ./.artifacts ./output ./bin ./tmp ./node_modules ./web-client/node_modules ./spacetimedb/node_modules ./spacetimedb/dist
	find ./data/schedules -maxdepth 1 -type f -name '*.json' -delete

docker-image-build:
	@set --; \
	if [ -n "$${CODEX_PROXY_CERT:-}" ]; then \
	  [ -r "$$CODEX_PROXY_CERT" ] && [ -r /etc/ssl/certs/ca-certificates.crt ] || { echo 'The supplied build CA and combined system trust bundle must be readable' >&2; exit 1; }; \
	  set -- --secret "id=proxy_ca,src=$$CODEX_PROXY_CERT" --secret id=proxy_ca_bundle,src=/etc/ssl/certs/ca-certificates.crt; \
	fi; \
	docker build "$$@" -f ../../infra/example.invalid/docker/images/train-bot.Dockerfile -t example.invalid/train-bot:dev ../../
