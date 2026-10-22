export GOTOOLCHAIN := go1.26.10
export GOENV := off
export GOWORK := off
export GOFLAGS :=
export CGO_ENABLED := 0
export GOAMD64 := v1
export GOMAXPROCS := 2

PROGRAMS := pixel-runtime-cleanup pixel-workspace-cleanup ticket-health-monitor
TARGETS := $(addprefix bin/,$(PROGRAMS))
LINUX_TARGETS := $(addsuffix -linux,$(TARGETS))
.PHONY: build build-linux test $(TARGETS) $(LINUX_TARGETS)

build: $(TARGETS)

$(TARGETS): bin/%:
	GOOS= GOARCH= go build -mod=readonly -p=1 -trimpath -buildvcs=false -ldflags='-s -w' -o $@ ./cmd/$*

build-linux: $(LINUX_TARGETS)

$(LINUX_TARGETS): bin/%-linux:
	GOOS=linux GOARCH=amd64 go build -mod=readonly -p=1 -trimpath -buildvcs=false -ldflags='-s -w' -o $@ ./cmd/$*

test:
	go vet ./cmd/...
	go test ./cmd/...

.PHONY: bin/ticket-root-keyboard-linux
bin/ticket-root-keyboard-linux:
	GOOS=linux GOARCH=amd64 go build -mod=readonly -p=1 -trimpath -buildvcs=false -ldflags='-s -w' -o $@ ./cmd/ticket-root-keyboard
