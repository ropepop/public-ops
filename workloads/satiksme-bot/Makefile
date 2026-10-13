.PHONY: run test test-go test-rust test-js web-static-test live-client-build build session-native session-native-test catalog-build catalog-test live-test spacetime-build spacetime-publish tidy docker-image-build

run: build
	./bin/satiksme-server

test: test-go test-rust test-js

# Go remains only at the upstream MTProto/session boundary.
test-go:
	go test ./...

test-rust: catalog-test live-test
	cargo test --locked --manifest-path ./rust/Cargo.toml --features server -p satiksme-catalog -p satiksme-server -j 1

test-js:
	node --test ./internal/web/static/*.test.js

web-static-test: test-js

live-client-build:
	cd ./web-client && npm run build

build: catalog-build
	CGO_ENABLED=0 go build -o ./bin/satiksme-mtproto ./cmd/mtproto-adapter
	CGO_ENABLED=0 go build -o ./bin/satiksme-chat-analyzer-session ./cmd/chat-analyzer-session
	cp ./rust/target/release/satiksme-catalog ./rust/target/release/satiksme-live ./rust/target/release/satiksme-server ./rust/target/release/satiksme-analyzer ./bin/

# The original enrollment command remains available until fresh-account proof.
session-native: build
	SATIKSME_MTPROTO_EXECUTABLE="$(CURDIR)/bin/satiksme-mtproto" ./bin/satiksme-analyzer session $(SESSION_ARGS)

session-native-test:
	cargo build --locked --manifest-path ./rust/Cargo.toml --features server -p satiksme-catalog --bin satiksme-analyzer -j1
	python3 ./rust/tests/session_operator_e2e.py ./rust/target/debug/satiksme-analyzer

catalog-build:
	bash ./scripts/ldflags.sh --rust cargo build --locked --release --manifest-path ./rust/Cargo.toml --target-dir ./rust/target --features server -p satiksme-catalog -p satiksme-server --bins -j 1

catalog-test: catalog-build
	cargo fmt --all --manifest-path ./rust/Cargo.toml -- --check
	cargo clippy --locked --manifest-path ./rust/Cargo.toml --features server -p satiksme-catalog -p satiksme-server --all-targets -j 1 -- -D warnings
	python3 ./rust/tests/catalog_e2e.py ./rust/target/release/satiksme-catalog

live-test: catalog-build
	python3 ./rust/tests/live_e2e.py ./rust/target/release/satiksme-live

spacetime-build:
	cd ./spacetimedb && npm run build

spacetime-publish:
	cd ./spacetimedb && npm run publish

tidy:
	go mod tidy

docker-image-build:
	@set --; \
	if [ -n "$${CODEX_PROXY_CERT:-}" ]; then \
	  [ -r "$$CODEX_PROXY_CERT" ] && [ -r /etc/ssl/certs/ca-certificates.crt ] || { echo 'The supplied build CA and combined system trust bundle must be readable' >&2; exit 1; }; \
	  set -- --secret "id=proxy_ca,src=$$CODEX_PROXY_CERT" --secret id=proxy_ca_bundle,src=/etc/ssl/certs/ca-certificates.crt; \
	fi; \
	docker build "$$@" -f ../../infra/example.invalid/docker/images/satiksme-bot.Dockerfile -t example.invalid/satiksme-bot:dev ../../
