.PHONY: build test reporter-build reporter-test deploy-integration-test migration-test inventory-test

build:
	spacetime build

reporter-build:
	cargo build --locked --release --manifest-path ./reporter/Cargo.toml -j1

reporter-test: reporter-build
	bash ./scripts/report-deployment_test.sh
	python3 ./reporter/tests/compatibility.py
	python3 ./reporter/tests/clock_e2e.py
	python3 ./reporter/tests/detached_e2e.py

deploy-integration-test:
	bash ./scripts/deploy_integration_test.sh

migration-test:
	bash ./scripts/migrate-retained-history_test.sh

inventory-test:
	bash ./scripts/inventory-private-log-sources_test.sh

test:
	cargo test --manifest-path ./spacetimedb/Cargo.toml
	$(MAKE) reporter-test
	$(MAKE) deploy-integration-test
	$(MAKE) migration-test
	$(MAKE) inventory-test
