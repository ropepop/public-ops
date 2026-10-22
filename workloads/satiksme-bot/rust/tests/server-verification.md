# Satiksme verification reference

The public server, catalog/live helpers and private analyzer use Go. The gotd
transport/session boundary and original enrollment helper remain intact. This index preserves repeatable checks from the
migration; it does not assert the currently deployed release or require every
historical fixture for unrelated changes. Use the workload
[README](../../README.md) for the normal check/deployment path.

## Current Go producer

From `workloads/satiksme-bot`, use `make build linux vet` for the six existing
native program names and the exact Linux ready producer. It pins Go1.27.3,
CGO off, bounded compile concurrency, read-only module resolution and embedded
standard timezone data. The producer stages current shared transit assets without
checking duplicate copies into source. Only public release/source facts reach the
linker; live environment values cannot replace compiled identity.

`make catalog-test live-test` runs the original helper assertions against current
Go executables. Both primary drivers accept `--compare PATH` for a prepared
independent oracle. Go1.27.3 must retain the saved Garay identity
`vehicle:pub-22a649fe`; the previous Go1.26.7 candidate changed it.

`make test` uses current Go package, browser and catalog/live checks. Its Go
package check includes the original nine Riga clock assertions across both DST
transitions. `make test-rust` recovers the complete original Rust unit authority
from immutable Git source only when explicitly requested. The historical metadata
fixture recovers its original launcher too; current builds accept `--go` only.
The scoped source gate and dedicated durability, private worker, collection,
schedule and artifact checks exercise the current Go adapters. The retained
commands below preserve the original boundaries; source acceptance does not
replace live cutover and rollback verification. Keep the 180-second IPC watchdog.

The existing deployment artifact owner checks one schema1 manifest containing all
six Linux programs plus its CA file, paired read-only public/private bundle binds,
private credential separation, receiver retention and legacy rollback. Source-only
routing checks do not prove that an ELF loads, TLS works or Riga/DST conversion
runs in the pinned Alpine image. Perform that native-runtime acceptance before
activation and complete the existing deployment/mirror handover.

## Current database publication acceptance

From this workload, run `python3 rust/tests/runtime_database.py` before an
additive database publication. It builds the current Go server/catalog/live
helpers once, plus the independent older Go client and old/current TypeScript
modules in disposable storage. Original report, vote, comment, authorization,
privacy, coordinate, identity, notification, analyzer retention and restart
assertions remain; older-client continuity is checked against populated state.
This current publication journey requires no Rust compiler. Its test-only module
procedures are appended to temporary copies and must never reach production.

## Retained public runtime authorities

The Cargo commands in this section and the private analyzer section run from
the complete immutable Rust context recovered by `legacy_source.py`, not the
current source tree. The original comparison assertions remain available.

```sh
cargo build --locked --manifest-path rust/Cargo.toml --features server -j1 \
  --bin satiksme-server --example http_probe --example telegram_probe \
  --example config_probe --example database_probe --example catalog_probe
python3 rust/tests/config_e2e.py rust/target/debug/examples/config_probe
python3 rust/tests/database_e2e.py rust/target/debug/examples/database_probe
python3 rust/tests/catalog_runtime_e2e.py rust/target/debug/examples/catalog_probe
python3 rust/tests/http_compat.py rust/target/debug/examples/http_probe --runtime-only
python3 rust/tests/http_compat.py rust/target/debug/examples/http_probe --runtime-only --timezone Local
python3 rust/tests/telegram_compat.py rust/target/debug/examples/telegram_probe
cargo clippy --locked --manifest-path rust/Cargo.toml --features server --all-targets -j1 -- -D warnings
```

These cover configuration and secret admission, real HTTP/provider contracts,
catalog files/restart, auth/session/privacy, public bundle bytes/permissions,
single-owner lifecycle, shutdown drain and durable outbox behavior. The current
populated database handoff is documented above. TLS peers use disposable verified
certificates.
`make catalog-test live-test` covers catalog and live-feed executable cases.
The runtime-only option preserves the bundle/lifecycle checks without treating
the frozen Go page HTML as the current theme/SSO contract. The populated database
fixture owns atomic enqueue, additive upgrade, identity and same-transaction
scoped/full projection equivalence; its appended fixture procedures stay in
temporary module copies and must never be published to production.

## Private analyzer checks

```sh
cargo build --locked --manifest-path rust/Cargo.toml --features server -j1 \
  --example analyzer_probe --example decision_probe --example effects_probe \
  --example worker_probe --bin satiksme-analyzer
python3 rust/tests/analyzer_compat.py rust/target/debug/examples/analyzer_probe
python3 rust/tests/analyzer_transport.py rust/target/debug/examples/analyzer_probe
python3 rust/tests/analyzer_store.py rust/target/debug/examples/analyzer_probe
python3 rust/tests/decisions_compat.py
python3 rust/tests/effects_compat.py
python3 rust/tests/effects_database.py
python3 rust/tests/worker_compat.py
python3 rust/tests/worker_database.py
python3 rust/tests/adapter_protocol.py
make session-native-test
```

The analyzer comparison optionally accepts a public catalog as its second
argument. Fixtures use synthetic messages and private disposable keys; never
supply source chat content or live credentials. They preserve prompt/request
bytes, numeric and Unicode behavior, model selection/pacing/cancellation,
checkpoint/claim recovery, effect-time freshness, message finalization,
session-file admission and actual process cleanup. The worker database fixture
exercises the real 180-second IPC watchdog; do not replace it with a test-only
short timeout. `SATIKSME_WORKER_PROBE` can select the optimized
`rust/target/release/examples/worker_probe`.

Run the Satiksme build metadata fixture from the repo root:

```sh
python3 workloads/satiksme-bot/rust/tests/build_metadata_e2e.py
```

Train’s five compiled release facts and actual three-program producer are
checked by the existing [deployment artifact check](../../../../tools/example.invalid/rust/tests/deployment_artifacts_e2e.py)
in the scoped `infra` gate. The metadata fixture above retains the Satiksme
wrapper, real Cargo cache/signal checks and unchanged Go enrollment contract.

The explicit historical Rust checks require `rustc` and a writable `rust/target`;
the ordinary Go producer and source profile do not. Fixtures recover frozen complete Go modules
from Git; they do not keep another active
business implementation in the checkout. Owned temporary servers, keys, sessions,
databases and processes must be removed after checks. A missing platform or
network-denial prerequisite is an omitted check, not a pass.

## Ownership and proof limits

- One public runtime owns bot polling and outbox sending; one private worker
  owns collection/model/effects. Stop the old private owner and reap its helper
  before replacement. Preserve the same persistent lock inode and configured
  path, saved session, checkpoints, claims and outbox.
- The helper's restricted environment is not a separate filesystem sandbox.
  Public credentials remain unset; only the private container mounts its
  restricted session and model/API secrets.
- IPC exchanges have a 180-second deadline; failed collection discards all
  partial pages before checkpoint publication. EOF/cancellation closes the pipe,
  allows five seconds to reap the child, then stops it if needed. Health has its
  own five-second drain after worker completion; ownership is not released early.
- Serial model work can delay collection through several bounded model attempts.
  Unchanged health timestamps do not establish freshness or processing progress.
  Preserve the final source-age check after model and claim latency.
- Lost database acknowledgement does not authorize a mutation replay. The
  populated database fixtures supplement wire comparisons; an abort response
  alone does not prove an already committed transaction rolled back.
- Source-only and laboratory measurements do not establish production cold/warm,
  tail latency, long-running memory or provider reliability. Historical samples
  recorded tradeoffs, not a blanket speed improvement.
- Existing-session reload is separate from fresh Telegram/OIDC sign-in.
  Native session enrollment remains unverified with a real phone/code/2FA flow;
  retain the working original command. Production-session validation requires a
  controlled stopped-worker interval and sole ownership.
- The earlier native worker completed a natural report/public/Telegram journey.
  The later September 30 peer-policy release proved fresh ingestion and a
  correctly ignored message, but no fresh eligible report and delivery.
  Preserve that acceptance gap; never replay uncertain rows or manufacture
  reports to close it.
- The existing TypeScript database stays canonical; the unused Rust schema
  experiment was removed. Native app rollback uses its retained release artifacts and matched persistent
  state; source history is kept for independent comparison.

Old release hashes, private receipt locations and completed migration narratives
are recoverable from Git. Recheck actual runtime/source identity for a new task.
