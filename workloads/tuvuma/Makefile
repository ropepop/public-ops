SPACETIME ?= spacetime
export PATH := $(PATH):$(HOME)/.local/share/ops-cloud/node/bin:$(HOME)/.local/bin

.PHONY: check web-client-build server-check server-build integration-test spacetime-build sdk deployment-check

check: web-client-build server-check deployment-check

web-client-build:
	cd web-client && npm run build && npm test

server-check:
	cd server && npm run check && npm run test:json

server-build:
	cd server && npm run build

integration-test: server-build spacetime-build
	cd server && npm run test:integration

deployment-check:
	bash test-deployment.sh

spacetime-build:
	cd spacetimedb && npm run check
	$(SPACETIME) --config-path /dev/null build --module-path spacetimedb

sdk: spacetime-build
	$(SPACETIME) --config-path /dev/null generate --js-path spacetimedb/dist/bundle.js --lang typescript --out-dir server/src/module_bindings --no-config --yes
