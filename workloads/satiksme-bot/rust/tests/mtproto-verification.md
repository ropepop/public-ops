# Shared MTProto transport candidate

`cmd/mtproto-adapter` now imports only `internal/mtproto`. The extracted package
contains the existing gotd request/session behavior, peer resolution, bounded
history request, raw message/reply fields, private NDJSON lifecycle and bounded
error encoding. It has no application database, report, model or scheduler
caller. Legacy error labels remain wire-compatible even where their names
mention models; the helper does not make model requests.

The retained Go analyzer still owns its business operations and delegates shared
transport/session pieces to this package. The session setup utility delegates
its existing same-directory authorization staging/promotion operation too; its
validation-only path stays memory-backed and does not replace the saved session.
No framework, module dependency, credential, mount, database identity, message
claim, checkpoint or production-host action was added or changed. This candidate
is separate from the private entrypoint checkpoint `2e10387d` and retains Go
business code and the old executable for rollback until root accepts the native
worker in production.

Run from the workload directory:

```sh
python3 rust/tests/adapter_protocol.py
make test-go
python3 rust/tests/worker_compat.py
go vet ./internal/mtproto ./internal/chatanalyzer ./cmd/chat-analyzer-session ./cmd/mtproto-adapter
```

The comparison rebuilds the actual old helper from `78aaefa5` in a disposable
checkout and the extracted helper from current source. It uses synthetic
credentials/session bytes and independently verified OS network denial for
connection-start cases. Compiled disposable package probes compare the retained
transport/session functions without a test-only production API. The current
Go tests preserve the separate rollback business-owner contracts.

Verified on the extracted source:

- 23 actual old/new executable cases passed: configuration rejection, malformed
  and oversized input, saved/corrupt synthetic sessions, EOF, explicit shutdown,
  SIGINT/SIGTERM and cancellation while connection startup was blocked.
- Disposable compiled probes compared 15 peer descriptors, 24 bounded history
  requests, all supported history constructors, sender/reply identities, eight
  error encodings and real atomic session replacement/privacy/cleanup. They
  assert concrete expected values in addition to comparing old and new. A
  deliberately broken reply identity failed the comparison as intended.
- Full `make test-go` passed (28 catalog and 295 live fixture cases plus all Go
  packages); 845 Go/native worker comparisons and targeted `go vet` passed.
  Formatting, whitespace and user access checks passed.

## Measured helper footprint

Both versions used the same Go toolchain and `-trimpath -ldflags='-s -w'` flags.
The Linux build additionally used `CGO_ENABLED=0 GOOS=linux GOARCH=amd64`.

| Measure | Old helper (`78aaefa5`) | Extracted helper |
| --- | ---: | ---: |
| Linux amd64 executable bytes | 17,281,186 | 13,750,434 |
| Linux linked upstream modules (`go version -m`) | 30 | 23 |
| Mac arm64 executable bytes | 16,969,746 | 13,476,050 |
| Mac configured-idle RSS, KiB | 18,992 | 14,048 |
| Compile dependency closure, upstream modules | 32 | 23 |
| Compile dependency closure, nonstandard packages | 146 | 106 |
| Compile dependency closure, first-party packages | 7 | 2 |

The comparable Linux executable is 3,530,752 bytes (20.4%) smaller and no longer
links SQLite. Compile-time module counts and linked executable module counts
are separate measurements. These flags differ from canonical image build flags,
so the table does not describe an installed image. Linux binaries were built and
inspected; execution tests used native Mac arm64 binaries. RSS is one paired,
network-denied configured-idle comparison using five stable samples at 200 ms
intervals, with no collection started. It is not a live worker memory result.

The remaining compile closure consists of the existing gotd transport and its
existing transitive dependencies, with no new dependency:

```text
github.com/andybalholm/brotli       github.com/cenkalti/backoff/v4
github.com/cespare/xxhash/v2        github.com/coder/websocket
github.com/go-faster/errors        github.com/go-faster/jx
github.com/go-faster/xor           github.com/gotd/ige
github.com/gotd/log                github.com/gotd/neo
github.com/gotd/td                 github.com/klauspost/compress
github.com/refraction-networking/utls  github.com/segmentio/asm
go.opentelemetry.io/otel           go.opentelemetry.io/otel/trace
go.uber.org/atomic                 go.uber.org/multierr
golang.org/x/crypto                golang.org/x/net
golang.org/x/sync                  golang.org/x/sys
rsc.io/qr
```

The two first-party packages are `cmd/mtproto-adapter` and `internal/mtproto`.
The retained Go business owner remains available for rollback; deleting it is a
separate step after native private-worker acceptance. On September 30, restored
repository and SSH access allowed the 23 adapter comparisons, full Go suite,
845 worker comparisons, targeted vet and server-feature strict Clippy to be
rerun successfully before preparing the explicit private activation checkpoint.

No encrypted Telegram success, live session authorization, provider reliability
or production memory/latency improvement is claimed here. Timeout-code handling
and pipe cancellation are distinct from the unchanged native 180-second IPC
watchdog proof. Root owns saved-session handoff, real fresh ingestion, one
collector/one sender, public report and authorized Telegram acceptance.
