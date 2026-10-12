.PHONY: test vet build check

test: build
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS cargo test --locked -j1
	python3 tests/e2e.py target/debug/qbittorrent-housekeeper

vet:
	cargo fmt --check
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS cargo clippy --locked -j1 --all-targets -- -D warnings

build:
	env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS cargo build --locked -j1

check: test vet build
