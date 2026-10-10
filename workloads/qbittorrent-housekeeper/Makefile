.PHONY: test vet build check

test: build
	cargo test --locked -j1
	python3 tests/e2e.py target/debug/qbittorrent-housekeeper

vet:
	cargo fmt --check
	cargo clippy --locked -j1 --all-targets -- -D warnings

build:
	cargo build --locked -j1

check: test vet build
