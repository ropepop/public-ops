# Satiksme verification reference

The public server, catalog/live helpers and private analyzer use current Go.
Use the workload [README](../README.md) for the normal check and deployment path.
All fixtures below use synthetic inputs, disposable keys and current source.
They do not execute retired implementations or establish deployed behavior.

## Build and ordinary checks

From `workloads/satiksme-bot`, run `make test build linux vet`. The six existing
native program names use pinned Go1.27.3, CGO off, bounded concurrency, read-only
module resolution and embedded timezone data. The producer stages current shared
transit assets; only public release facts reach the linker. The package checks
include Riga clock assertions across both daylight saving transitions.

`make catalog-test live-test` checks actual catalog and live helpers.
`make runtime-owner-test session-native-test` checks public process ownership
and the existing session command. Session fixtures use synthetic adapters.

## Focused public contracts

```sh
python3 tests/config_e2e.py
python3 tests/database_e2e.py
python3 tests/catalog_runtime_e2e.py
python3 tests/http_compat.py --program bin/satiksme-server
python3 tests/http_compat.py --program bin/satiksme-server --timezone Local
python3 tests/telegram_compat.py
```

These fixtures cover private-file admission, signed database identities,
report/privacy repair, publication ordering, real loopback HTTP and verified
TLS provider requests, bot offsets, cancellation and durable outbox receipts.
Probe builders copy current owner packages into disposable directories; package
local test adapters do not introduce production exports or configuration seams.

## Populated database acceptance

Before an additive database publication, run `python3 tests/runtime_database.py`.
It builds the current Go server/catalog/live helpers and canonical TypeScript
module in disposable storage. Reports, votes, comments, authorization, privacy,
saved positions, notifications and analyzer state are populated before the same
current module is republished and the database restarts. Assertions check retained
state and same-transaction scoped/full projections. Test-only procedures are
appended only to temporary module copies and must never reach production.
This is current-source persistence proof. Upgrade and rollback from an accepted
release require its retained independent release artifacts and populated state.

## Private analyzer contracts

```sh
python3 tests/analyzer_compat.py
python3 tests/analyzer_transport.py
python3 tests/analyzer_store.py
python3 tests/decisions_compat.py
python3 tests/effects_compat.py
python3 tests/effects_database.py
python3 tests/worker_compat.py
python3 tests/worker_database.py
python3 tests/adapter_protocol.py
make session-native-test
```

Assertions cover candidate grounding, prompt privacy, typed responses, model
selection and cache ownership, request pacing, retries, cancellation, signed
checkpoint requests, claims, source ownership, effect-time freshness and message
finalization. The adapter fixture verifies operating-system network denial,
current SDK serialization, session bytes and permissions, authentication before
policy rejection and actual collector checkpoint keys. It makes no Telegram
network requests. Never supply source chat content or live credentials.
The worker database fixture exercises the real 180-second IPC watchdog; retain
that deadline. `SATIKSME_WORKER_PROBE` may select a prepared current Go probe.

From the repository root, run:

```sh
python3 workloads/satiksme-bot/tests/build_metadata_e2e.py
```

This checks current Satiksme and Train launcher admission, compiler arguments,
Git fallback, failures and five real linked release values. Train's producer
and six-program Satiksme ready bundle also use the existing
[deployment artifact check](../../../tools/example.invalid/tests/deployment_artifacts_e2e.py).
Artifact acceptance must include manifest contents, paired public/private binds,
credential separation, receiver retention and actual ELF/TLS/Riga behavior in
the pinned image before activation. Source checks do not establish that layer.

Owned temporary servers, keys, sessions, databases and processes are removed
after checks. A missing platform or network-denial prerequisite is an omitted
check, never a pass.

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
  state; source history remains available for investigation.

Old release hashes, private receipt locations and completed migration narratives
are recoverable from Git. Recheck actual runtime/source identity for a new task.
