# Satiksme verification reference

The public server and private analyzer are native. Go remains at the gotd
transport/session boundary. This index preserves repeatable checks from the
migration; it does not assert the currently deployed release or require every
historical fixture for unrelated changes. Use the workload
[README](../../README.md) for the normal check/deployment path.

## Public runtime checks

From `workloads/satiksme-bot`:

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
python3 rust/tests/runtime_database.py
cargo clippy --locked --manifest-path rust/Cargo.toml --features server --all-targets -j1 -- -D warnings
```

These cover configuration and secret admission, real HTTP/provider contracts,
catalog files/restart, auth/session/privacy, public bundle bytes/permissions,
single-owner lifecycle, shutdown drain, durable outbox behavior and populated
Go → Rust → Go database handoff. TLS peers use disposable verified certificates.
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

The Satiksme metadata wrapper requires `rustc` and a writable `rust/target`. Fixtures
recover frozen complete Go modules from Git; they do not keep another active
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
- The [database blocker](../../spacetimedb-rust/BLOCKER.md) is unresolved.
  A schema fixture does not prove live procedure, view or scheduled behavior.

Old release hashes, private receipt locations and completed migration narratives
are recoverable from Git. Recheck actual runtime/source identity for a new task.
