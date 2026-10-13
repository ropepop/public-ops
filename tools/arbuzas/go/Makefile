.PHONY: test build build-linux

export GOTOOLCHAIN := go1.26.7
export GOENV := off
export CGO_ENABLED := 0
export GOFLAGS :=
export GOWORK := off

build:
	GOOS= GOARCH= go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-memory-report-native ./cmd/arbuzas-memory-report

build-linux:
	GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-memory-report ./cmd/arbuzas-memory-report

test: build
	python3 test_memory_report.py bin/arbuzas-memory-report-native
