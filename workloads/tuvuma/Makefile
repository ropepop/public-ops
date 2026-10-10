.PHONY: check web-client-build server-check server-build integration-test deployment-check

check: web-client-build server-check deployment-check

web-client-build:
	cd web-client && npm ci && npm run build && npm test

server-check:
	cd server && npm ci && npm run check
	cd server && cargo check --locked

server-build:
	cd server && npm ci && cargo build --locked

integration-test: server-build
	cd server && npm run test:integration
	cd server && npm run test:auth
	cd server && node test/transport.mjs
	cd server && node --import tsx test/history-integration.ts

deployment-check:
	bash test-deployment.sh
