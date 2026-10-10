.PHONY: test build spacetime-build spacetime-test activation-report spacetime-sidecar-bindings spacetime-sidecar-bindings-check spacetime-sidecar-build spacetime-sidecar-test web-client-install web-client-build client-hdr-real-gpu-serve docker-image-build clean-local
.PHONY: statistics-test
.PHONY: checkin-test
.PHONY: invitation-test
.PHONY: idle-refresh-test
.PHONY: native-build native-test legacy-test reports-test

native-build:
	cd ./rust && cargo build --locked --bin ticket-remote

native-test: native-build spacetime-sidecar-build
	cd ./rust && TICKET_REMOTE_TEST_BINARY="$$(pwd)/target/debug/ticket-remote" cargo test --locked
	python3 ./rust/tests/auth_config_compat.py
	python3 ./rust/tests/auth_http_journeys.py ./rust/target/debug/ticket-remote
	python3 ./rust/tests/monitoring_http_journeys.py ./rust/target/debug/ticket-remote
	python3 ./rust/tests/activity_http_journeys.py ./rust/target/debug/ticket-remote
	python3 ./rust/tests/admin_http_journeys.py ./rust/target/debug/ticket-remote
	python3 ./rust/tests/database_journey.py ./rust/target/debug/ticket-remote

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

test: spacetime-sidecar-bindings-check spacetime-test native-test
	cd ./web-client && npm test
	cd ./spacetime-sidecar && cargo test

build: native-build
	mkdir -p ./bin
	cp ./rust/target/debug/ticket-remote ./bin/ticket-remote

spacetime-sidecar-build:
	cd ./spacetime-sidecar && cargo build

spacetime-sidecar-test: spacetime-sidecar-bindings-check
	cd ./spacetime-sidecar && cargo test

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
	$(SPACETIME) generate --lang rust --out-dir ./spacetime-sidecar/src/module_bindings --module-path ./spacetimedb --yes

spacetime-sidecar-bindings-check:
	@bindings_tmp="$$(mktemp -d)"; \
	trap 'rm -rf "$$bindings_tmp"' EXIT; \
	$(SPACETIME) generate --lang rust --out-dir "$$bindings_tmp" --module-path ./spacetimedb --yes; \
	diff -ru ./spacetime-sidecar/src/module_bindings "$$bindings_tmp"

web-client-install:
	cd ./web-client && npm install

web-client-build:
	cd ./web-client && PATH="$(HOME)/.local/bin:$(PATH)" npm run build

client-hdr-real-gpu-serve:
	cd ./web-client && npm run test:client-hdr-real-gpu:serve

docker-image-build:
	docker build -f ../../infra/example.invalid/docker/images/ticket-remote.Dockerfile -t example.invalid/ticket-remote:dev ../../

clean-local:
	rm -rf ./bin ./spacetimedb/node_modules ./spacetimedb/dist ./web-client/node_modules ./web-client/src/generated ./spacetime-sidecar/target
