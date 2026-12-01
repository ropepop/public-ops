.PHONY: build test module-check module-test reporter-build reporter-test

module-check:
	cd ./spacetimedb && npm run check

build: module-check
	spacetime --config-path /dev/null build --module-path ./spacetimedb

module-test:
	python3 ./scripts/module_contract_test.py

reporter-build:
	$(MAKE) -C ../../tools/example.invalid/go build-deployment-reporter

reporter-test: reporter-build
	bash ./scripts/report-deployment_test.sh

test: module-check module-test reporter-test
