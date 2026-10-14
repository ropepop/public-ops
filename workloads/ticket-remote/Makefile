.PHONY: test build spacetime-build spacetime-test activation-report spacetime-sidecar-bindings spacetime-sidecar-bindings-check spacetime-sidecar-build spacetime-sidecar-test web-client-install web-client-build client-hdr-real-gpu-serve docker-image-build clean-local
.PHONY: statistics-test
.PHONY: checkin-test
.PHONY: invitation-test
.PHONY: idle-refresh-test
.PHONY: native-build native-test native-test-fixtures web-client-test legacy-test reports-test

native-build:
	cd ./rust && cargo build --locked --bin ticket-remote

native-test: native-build spacetime-sidecar-build
	$(MAKE) native-test-fixtures

native-test-fixtures:
	cd ./rust && env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS TICKET_REMOTE_TEST_BINARY="$$(pwd)/target/debug/ticket-remote" cargo test --locked -j1
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/auth_config_compat.py
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/auth_http_journeys.py ./rust/target/debug/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/monitoring_http_journeys.py ./rust/target/debug/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/activity_http_journeys.py ./rust/target/debug/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/admin_http_journeys.py ./rust/target/debug/ticket-remote
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS python3 ./rust/tests/database_journey.py ./rust/target/debug/ticket-remote

invitation-test:
	python3 ./spacetimedb/tests/test_invitations.py
	cd ./web-client && node --test ./invitation.browser.test.mjs
	$(MAKE) native-build
	python3 ./rust/tests/auth_http_journeys.py ./rust/target/debug/ticket-remote

idle-refresh-test:
	python3 ./spacetimedb/tests/test_idle_refresh.py

checkin-test:
	python3 ./spacetimedb/tests/test_checkin.py
	cd ./web-client && node --test ./train-checkin.browser.test.mjs

statistics-test:
	python3 ./scripts/test-action-statistics.py
	cd ./web-client && npm run test:statistics-browser

SPACETIME ?= $(HOME)/.local/bin/spacetime

test: spacetime-sidecar-bindings-check spacetime-test
	$(MAKE) -j1 web-client-build native-build spacetime-sidecar-build
	$(MAKE) -j2 native-test-fixtures web-client-test
	cd ./spacetime-sidecar && npm test

web-client-test:
	cd ./web-client && npm test

build: native-build
	mkdir -p ./bin
	cp ./rust/target/debug/ticket-remote ./bin/ticket-remote

spacetime-sidecar-build:
	cd ./spacetime-sidecar && npm run check && npm run build

spacetime-sidecar-test: spacetime-sidecar-bindings-check spacetime-sidecar-build
	cd ./spacetime-sidecar && npm test

legacy-test:
	python3 ./rust/tests/legacy_go.py --test

spacetime-build:
	cd ./spacetimedb && $(SPACETIME) build

spacetime-test:
	cd ./spacetimedb && cargo test

activation-report:
	./scripts/report-activation-ledger.sh

reports-test:
	python3 ./rust/tests/operator_reports_e2e.py

spacetime-sidecar-bindings:
	$(SPACETIME) generate --lang typescript --out-dir ./spacetime-sidecar/src/module_bindings --module-path ./spacetimedb --yes

spacetime-sidecar-bindings-check:
	@bindings_tmp="$$(mktemp -d)"; \
	trap 'rm -rf "$$bindings_tmp"' EXIT; \
	$(SPACETIME) generate --lang typescript --out-dir "$$bindings_tmp" --module-path ./spacetimedb --yes; \
	diff -ru ./spacetime-sidecar/src/module_bindings "$$bindings_tmp"

web-client-install:
	cd ./web-client && npm install

web-client-build:
	cd ./web-client && PATH="$(HOME)/.local/bin:$(PATH)" npm run build

client-hdr-real-gpu-serve:
	cd ./web-client && npm run test:client-hdr-real-gpu:serve

docker-image-build:
	@set --; \
	if [ -n "$${CODEX_PROXY_CERT:-}" ]; then \
	  [ -r "$$CODEX_PROXY_CERT" ] && [ -r /etc/ssl/certs/ca-certificates.crt ] || { echo 'The supplied build CA and combined system trust bundle must be readable' >&2; exit 1; }; \
	  set -- --secret "id=proxy_ca,src=$$CODEX_PROXY_CERT" --secret id=proxy_ca_bundle,src=/etc/ssl/certs/ca-certificates.crt; \
	fi; \
	docker build "$$@" -f ../../infra/example.invalid/docker/images/ticket-remote.Dockerfile -t example.invalid/ticket-remote:dev ../../

clean-local:
	rm -rf ./bin ./spacetimedb/node_modules ./spacetimedb/dist ./web-client/node_modules ./web-client/src/generated ./spacetime-sidecar/dist ./spacetime-sidecar/node_modules
