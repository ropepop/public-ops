.PHONY: test vet build linux image check

export GOTOOLCHAIN := go1.26.10
export GOENV := off
export CGO_ENABLED := 0
export GOFLAGS :=
export GOWORK := off
export GOAMD64 := v1
IMAGE ?= example.invalid/qbittorrent-housekeeper:local

test: build
	go test ./...
	python3 tests/e2e.py bin/qbittorrent-housekeeper-native

vet:
	test -z "$$(gofmt -l *.go)"
	go vet ./...

build:
	go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/qbittorrent-housekeeper-native .

linux:
	CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/qbittorrent-housekeeper .

image: linux
	docker buildx build --platform linux/amd64 --load -t $(IMAGE) .

check: test vet build
