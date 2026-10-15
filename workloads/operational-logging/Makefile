.PHONY: build test module-check module-test module-upgrade-test reporter-build reporter-test deploy-integration-test migration-test inventory-test

module-check:
	cd ./spacetimedb && npm run check

build: module-check
	spacetime --config-path /dev/null build --module-path ./spacetimedb

module-test:
	python3 ./scripts/module_contract_test.py

module-upgrade-test:
	python3 ./scripts/module_contract_test.py --upgrade

reporter-build:
	$(MAKE) -C ../../tools/example.invalid/go build-deployment-reporter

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

test: module-check
	$(MAKE) module-test
	$(MAKE) reporter-test
	$(MAKE) deploy-integration-test
	$(MAKE) migration-test
	$(MAKE) inventory-test
