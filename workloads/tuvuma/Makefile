SPACETIME ?= spacetime
export PATH := $(PATH):$(HOME)/.local/share/ops-cloud/node/bin:$(HOME)/.local/bin

.PHONY: check web-client-build server-check server-build integration-test integration-owner-test integration-transport-test history-test spacetime-build sdk deployment-check

check: web-client-build server-check deployment-check

web-client-build:
	cd web-client && npm run build && npm test

server-check:
	cd server && npm run check

server-build:
	cd server && npm run build

integration-test: server-build spacetime-build
	$(MAKE) -j2 integration-owner-test integration-transport-test

integration-owner-test:
	cd server && npm run test:integration
	cd server && npm run test:auth
	cd server && node --import tsx test/provision-uploader.ts

integration-transport-test:
	cd server && node test/transport.mjs

deployment-check:
	bash test-deployment.sh

spacetime-build:
	cd spacetimedb && npm run check
	$(SPACETIME) --config-path /dev/null build --module-path spacetimedb

sdk: spacetime-build
	$(SPACETIME) --config-path /dev/null generate --js-path spacetimedb/dist/bundle.js --lang typescript --out-dir server/src/module_bindings --no-config --yes

# Explicit migration/scan proof retains its immutable pre-change Rust baseline.
history-test: server-build spacetime-build
	cd server && env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS node --import tsx test/history-integration.ts
