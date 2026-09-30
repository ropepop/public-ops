# Retired Go business owner verification

The native public server and private worker passed the real production report
journey on September 30: fresh source message 164002 → stored analysis/action →
stop 0610 report → saved-profile map/detail/reload → Telegram report delivery at
07:20 Riga. [worker-verification.md](worker-verification.md) records the actual
release, times and durable rows. No manufactured report or source input was used.

Current Go production source now contains only `internal/mtproto`,
`cmd/mtproto-adapter` and `cmd/chat-analyzer-session`. The actual `go list ./...`
returns those three packages; the dependency graph contains no shared-Go or
retired business packages. The gotd transport and interactive session helper
remain unchanged, including their saved-session format and authorization flow.
Only gotd remains as a direct Go module dependency. The public server remains the
sole bot poller/report sender, and the independent native analyzer remains the
sole private collection/model/effect owner.

The current Dockerfile builds and packages only these two Go SDK executables,
alongside the accepted native catalog, live, public-server and analyzer binaries.
`make run` and `make build` now select native owners; `make test-go` covers the
SDK boundary and `make test-rust` covers the native owners. The retired Go bot,
one-off dry-run/batch, catalog-download, SQLite import and Android build commands
have no current production caller and were removed. Static browser files remain
in their existing path. Runtime behavior is already native; packaging changes
apply on the next immutable selected Satiksme image build. This source retirement
does not claim that obsolete executables were removed from retained live images.

## Ownership and evidence map

| Replaced source | Native owner and meaningful proof |
| --- | --- |
| bot / Telegram client / report dump | `telegram.rs`, `dump.rs`, `jobs.rs`; 62 real verified-TLS/provider/durable queue comparisons, actual natural Telegram delivery |
| HTTP/auth/session/bundles | `web`, `bundle.rs`; 266 HTTP and 10 bundle comparisons, populated Go/native/Go database handoff, saved-profile map/detail/reload |
| catalog / live | `catalog.rs`, catalog importer and live owner; 12 HTTP/file/restart journeys, 28 importer cases and 295 live process/lifecycle cases |
| config | `config.rs`; 736 public/private process comparisons, actual image/native startup |
| model / reports / store / Spacetime | native model/report/database owners; 116 real HTTP/procedure/signature/privacy comparisons and 18 populated durable DB journeys |
| analyzer candidates/model/decisions/effects/worker | native analyzer modules; 498 core comparisons, previously accepted decision/effect suites, 845 worker comparisons, 43 populated worker DB/recovery journeys and the natural source report |
| runtime/version | native lock/state/provenance owners; duplicate rejection, bounded stop/restart and real exec-boundary release metadata |

## Repeatable historical comparisons

Every Go oracle reconstructs frozen business source. Existing analyzer, decisions,
effects and worker comparisons preserve their original accepted commits. The
public runtime/database and TLS/queue comparisons now freeze `1f97a3ec`, including
the accepted 30-second outbox recheck. `legacy_source.py` materializes the complete
workload and shared-Go archive with their original module files before compiling
partial probes. This also freezes the live fixture's former current-model import
and prevents current SDK dependency cleanup from changing the old oracle.

The generated archives and binaries remain ignored, regular-user-accessible
outputs under `rust/target`. A previously generated target-level `go.mod` keeps
old local probe directories outside the current SDK package scan; clean checkouts
need no generated directory. No runtime database, live session, credential or
private host mirror enters the frozen fixture archive.

On September 30, with current business files removed, all changed comparisons
passed: 736 configuration, 116 database HTTP, 12 catalog runtime, 266 HTTP plus
10 bundle and complete runtime lifecycle, 62 TLS/queue, 295 live, 23 actual
network-denied SDK protocol/session cases, 498 analyzer and 18 populated DB
journeys. The original complete Go business test suite was independently rebuilt
from `1f97a3ec` and passed with real native catalog/live helpers supplied at its
existing expected paths. The current SDK suite, native optimized build, strict
server-feature Clippy and all 163 browser tests passed.

The catalog fixture originally normalized only a hardcoded September 29 date,
so running it on September 30 exposed unequal clock values. It now normalizes
only actual clock fields after independently checking they are within 30 seconds
of the fixture, and preserves prior-snapshot and zero-time sentinels. All 12
unchanged scenarios passed after that fixture repair.

Actual logs and the dependency graph are
`output/rust-migration/satiksme-retirement-*`. Historical immutable working image
`sha256:f657fd65f9b70f7c15521c04ca4317524dd2cf7a5cc97fda587baa8ae382513e`
and its `tuvuma-auto-location-20260930` source remain available for explicit
rollback. Deleting current Go business source does not alter those retained
images, old release metadata, database identity, locks or saved session.
