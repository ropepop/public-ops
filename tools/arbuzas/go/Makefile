.PHONY: test build build-linux build-validator build-validator-linux build-release-source build-compose-rollback build-host-mirror build-local-release-gc

export GOTOOLCHAIN := go1.26.7
export GOENV := off
export CGO_ENABLED := 0
export GOFLAGS :=
export GOWORK := off
export GOAMD64 := v1

OPS_PROGRAMS := arbuzas-qbittorrent-config arbuzas-cloudflared-config arbuzas-release-env arbuzas-tailscale-route arbuzas-jellyfin-bootstrap arbuzas-qbittorrent-storage arbuzas-public-validate arbuzas-docker-gc arbuzas-netdata-dashboard arbuzas-meshcentral-renew-cert arbuzas-ticket-phone-bridge arbuzas-qbittorrent-runtime tiny-vless-manager tiny-vless-host-policy
OPS_NATIVE_TARGETS := $(addprefix build-,$(OPS_PROGRAMS))
OPS_LINUX_TARGETS := $(addsuffix -linux,$(OPS_NATIVE_TARGETS))
.PHONY: $(OPS_NATIVE_TARGETS) $(OPS_LINUX_TARGETS)

$(OPS_NATIVE_TARGETS): build-%:
	GOOS= GOARCH= go build -mod=readonly -buildvcs=false -trimpath -ldflags='-s -w' -o bin/$*-native ./cmd/$*

ifeq ($(shell GOTOOLCHAIN=go1.26.7 GOENV=off CGO_ENABLED=0 GOFLAGS= GOWORK=off GOOS= GOARCH= GOAMD64=v1 go env GOHOSTOS GOHOSTARCH),linux amd64)
$(OPS_LINUX_TARGETS): build-%-linux: build-%
	tmp=$$(mktemp bin/$*.XXXXXX) || exit $$?; \
	trap 'rm -f "$$tmp"' EXIT; \
	cp -p bin/$*-native "$$tmp" && mv -f "$$tmp" bin/$*
else
$(OPS_LINUX_TARGETS): build-%-linux:
	GOOS=linux GOARCH=amd64 go build -mod=readonly -buildvcs=false -trimpath -ldflags='-s -w' -o bin/$* ./cmd/$*
endif

build: build-validator build-release-source build-compose-rollback build-host-mirror build-local-release-gc $(OPS_NATIVE_TARGETS)
	GOOS= GOARCH= go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-memory-report-native ./cmd/arbuzas-memory-report

build-linux: build-validator-linux $(OPS_LINUX_TARGETS)
	GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-memory-report ./cmd/arbuzas-memory-report
	GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-release-source ./cmd/arbuzas-release-source
	GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-compose-rollback ./cmd/arbuzas-compose-rollback
	GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-host-mirror ./cmd/arbuzas-host-mirror
	GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-local-release-gc ./cmd/arbuzas-local-release-gc

build-validator:
	GOOS= GOARCH= go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-deployment-validate-native ./cmd/arbuzas-deployment-validate

build-validator-linux:
	GOOS=linux GOARCH=amd64 go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-deployment-validate ./cmd/arbuzas-deployment-validate

test: build
	go vet ./cmd/...
	go test ./cmd/arbuzas-public-validate ./cmd/arbuzas-jellyfin-bootstrap ./cmd/arbuzas-docker-gc ./cmd/tiny-vless-manager
	python3 test_memory_report.py bin/arbuzas-memory-report-native

build-release-source:
	GOOS= GOARCH= go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-release-source-native ./cmd/arbuzas-release-source

build-compose-rollback:
	GOOS= GOARCH= go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-compose-rollback-native ./cmd/arbuzas-compose-rollback

build-host-mirror:
	GOOS= GOARCH= go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-host-mirror-native ./cmd/arbuzas-host-mirror

build-local-release-gc:
	GOOS= GOARCH= go build -buildvcs=false -trimpath -ldflags='-s -w' -o bin/arbuzas-local-release-gc-native ./cmd/arbuzas-local-release-gc

# Standalone image callers prepare their native Linux payload before Docker.
.PHONY: image-qbittorrent image-phone-bridge
image-qbittorrent: build-arbuzas-qbittorrent-runtime-linux
	cd ../../.. && docker build --platform linux/amd64 -f infra/example.invalid/docker/images/qbittorrent.Dockerfile -t example.invalid/qbittorrent:dev .

image-phone-bridge: build-arbuzas-ticket-phone-bridge-linux
	cd ../../.. && docker build --platform linux/amd64 -f infra/example.invalid/docker/images/ticket-phone-bridge.Dockerfile -t example.invalid/ticket-phone-bridge:dev .

.PHONY: build-deployment-reporter
build-deployment-reporter:
	GOOS= GOARCH= go build -mod=readonly -buildvcs=false -trimpath -ldflags='-s -w -X "main.envSh=$(abspath ../../../tools/cloud/env.sh)"' -o ../../../workloads/operational-logging/reporter/target/release/operational-deployment-report ./cmd/operational-deployment-report
