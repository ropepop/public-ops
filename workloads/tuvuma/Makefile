.PHONY: check web-client-build server-check server-build integration-test integration-owner-test integration-transport-test deployment-check

check: web-client-build server-check deployment-check

web-client-build:
	cd web-client && npm ci && npm run build && npm test

server-check:
	cd server && npm ci && npm run check
	cd server && cargo check --locked

server-build:
	cd server && npm ci && cargo build --locked

integration-test: server-build
	$(MAKE) -j2 integration-owner-test integration-transport-test

integration-owner-test:
	cd server && npm run test:integration
	cd server && npm run test:auth
	# Keep the history build's one-job limit separate from Make's test jobs.
	cd server && env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS node --import tsx test/history-integration.ts

integration-transport-test:
	cd server && node test/transport.mjs

deployment-check:
	bash test-deployment.sh
