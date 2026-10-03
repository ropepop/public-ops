# Native peer policy, September 30, 2026

The existing Rust collector now admits chat descriptors, normalizes their IDs
and usernames, and forms the stored `chat:<id>` / `channel:<id>` checkpoint key.
Its existing `configure` request carries the prepared peer; the existing
`start` response returns the SDK's resolved peer kind and signed ID. No operation,
binary, subprocess, dependency, crate, database, mount or runtime setting was
added. The worker and its SDK helper remain one shared deployment image;
historical rollback restores the complete image pair and retains persistent data.

Go retains typed `tg.InputPeerChat` / `tg.InputPeerChannel` construction,
`ContactsResolveUsername`, response-constructor unpacking, SDK authentication,
encrypted transport and session serialization. An invalid prepared descriptor is
refused with its exact Rust policy error after the existing SDK authorization
check. The existing `configure.inputError` carries that bounded error; malformed
prepared DTOs without a policy error retain a separate SDK-boundary refusal.
The private response still carries sanitized `processing_failed`; provider
details remain private.

Descriptor parity preserves decimal signed64 parsing, optional signs and leading
zeros, zero rejection, wrapping absolute value at signed64 MIN, the numeric
supergroup cutoff, whitespace and case handling. Username routing remains case
insensitive while sequential URL-prefix stripping remains case sensitive. The
checkpoint uses the actual SDK-resolved identity, including username resolutions.

All active callers were traced: `Collector::start` is the sole configuration
caller; `Collector::collect_inner` reads the resolved identity and owns checkpoint
selection; `session-auth` and `session-status` bypass that peer path. Native
session policy already owns dialog-limit defaults, descriptor filtering and
formatting. The retained original Go session CLI remains shipped for its explicit
fresh-enrollment proof gap. Make and Docker build the same collector/helper pair.

History defaults25 / maximum100 already belong to Rust. Go's small repeat bound
guards typed SDK requests; its OffsetID/AddOffset/MinID mapping and service/empty
message constructor handling remain unchanged. Session operation payloads,
storage, authentication, history payloads and result-message fields are unchanged.

## Executable proof

Run from the repository root:

```sh
cargo build --locked --manifest-path workloads/satiksme-bot/rust/Cargo.toml \
  --features server --example worker_probe --bin satiksme-analyzer -j1
python3 workloads/satiksme-bot/rust/tests/adapter_protocol.py
python3 workloads/satiksme-bot/rust/tests/worker_compat.py
python3 workloads/satiksme-bot/rust/tests/worker_database.py
python3 workloads/satiksme-bot/rust/tests/session_operator_e2e.py \
  workloads/satiksme-bot/rust/target/debug/satiksme-analyzer
cargo clippy --locked --manifest-path workloads/satiksme-bot/rust/Cargo.toml \
  --features server --all-targets -j1 -- -D warnings
```

The actual macOS run passed:

- **27 actual adapter protocol cases**, frozen Go `78aaefa5` versus the candidate,
  with independently verified operating-system network denial. Added malformed
  descriptor controls retain SDK-connect/authentication priority, corrupt-session
  behavior, EOF cancellation and SIGTERM/SIGINT cleanup. Configuration and session
  material do not escape into responses, arguments or logs.
- **85 frozen Go/native descriptor + typed SDK comparisons**. The native worker
  test example executes the production Rust policy. Disposable Go package probes
  invoke the original resolver and the candidate's actual SDK request constructors;
  an owned SDK invoker supplies chat/channel/missing/user/error response variants
  through the SDK's real binary encoder/decoder. This is not live Telegram proof.
  **11 additional checkpoint controls** cover malformed replies, wrong types,
  signed64 limits and exact identity formatting.
- **60 actual configured policy/authentication controls** pass against frozen Go.
  A disposable copied-source overlay replaces only the SDK client constructor;
  actual gotd `Auth.Status` decodes typed SDK responses, and the actual adapter
  handles the private configure/start/error/shutdown pipe. Authorized invalid
  descriptors preserve every exact policy error; unauthorized and failed-auth
  responses retain priority. One separate malformed-DTO control retains the
  generic defensive error. **Three actual Rust collector-to-adapter controls**
  additionally prove the error crosses the real configure payload and preserves
  those three outcomes, with no database/model request or session publication.
  All these controls run under verified operating-system network denial.
- **845 frozen Go/native collector, scheduler and health comparisons**.
- **45 actual disposable database worker journeys**, including the existing real
  180-second pipe deadline/recovery, same-lock restart, duplicate-owner denial,
  checkpoint/model quiet state, lost acknowledgements, child cleanup and bounded
  health drain. The actual worker supplies the prepared peer through its private
  pipe and derives the same stored identity from the returned SDK identity.
  A malformed descriptor still reaches SDK authorization, preserves its
  `session_unauthorized` classification and leaves pending/model state unchanged.
- **250 unchanged session-operator checks**, including actual gotd failure paths
  directed only at the fixture's closed loopback endpoint. Fresh account enrollment
  remains unverified and its original Go path is retained.
- `go test ./...`, strict all-target Clippy, owned-file formatting and
  `git diff --check` passed. Cached native build8.24s; Clippy6.23s.

Root review found that the first candidate discarded the exact descriptor
diagnostic. The new configured controls reproduced that failure before the
narrow `inputError` correction and then passed after it. The 27 protocol,
85 descriptor/SDK, 11 checkpoint, 60 configured, one malformed DTO and three
actual collector controls, Go tests and strict Clippy were rerun after repair.
The earlier 845 worker, 250 session and 45 database receipts remain separate
prior evidence; the unchanged real 180-second watchdog was not repeated for
this bounded configure/error correction. The database fixture now also requires
the exact valid/invalid `inputError` payload on its next ordinary full run.

The primary fixture extends the existing transport owner rather than creating a
second parser oracle: frozen Go produces independent expected results. The
database sibling protects the distinct pipe-to-persistent-state and process
lifecycle boundary; the pure845 comparisons cannot establish that boundary.
Only the existing test example exposes policy results; no production test flag,
provider mode or injection seam was introduced.

Private source/binary/log hash receipts are under
`output/rust-migration/satiksme-peer-*`; generated files are workspace-user-owned.
Actual disposable processes, database, issuer, model, proxy, key and directories
were cleaned up. No production/session credentials were read, no live writer or
provider request was started, and no replay, enrollment, phone or VPN operation
was performed. Root owns the subsequent canonical Satiksme deployment and its
separate real storage/public/report/Telegram acceptance gates.

## Canonical rollout and remaining live-input proof

Root deployed clean source `aeed2a9c` as `rust-satiksme-peer-20260930-r3`, image
`81026e96a393a5167a4026b0ccfeb8c019ace0ad4b99376fa744c2bd56e652a1`.
The SDK adapter and native collector were cut over together through the existing
single-owner deployment. Saved-session authorization, real chat resolution and
collection polls, maintenance and existing checkpoint164022 resumed with no
collection errors. Six terminal uncertain rows remained unchanged at attempts1,
with empty applied-action/target values; pending and delivery-outbox reads were
empty.12 unselected main-project containers, routes and session-secret metadata
were unchanged. The saved Brave map, stored stop0610 incident, feed reload and
fresh catalog/bundle equality passed. Exact working old-image rollback remains.

These observations prove the actual peer-resolution/read/checkpoint and restart
paths. One fresh natural input after r3, message164023, was received at
2026-09-30T17:18:44Z and processed at17:19:21Z after one attempt. Root's scoped
read confirmed that both the input and its stored model analysis indicated no
inspectors. The correct stored outcome was `ignored`, with no applied action or
target. This proves fresh ingestion → model analysis → correct stored ignore.
The two scoped receipts are private0600 files
`output/rust-migration/satiksme-peer-closure-{fresh,ignored-input}.txt`.

**Fresh eligible report → public incident → Telegram delivery remains
UNVERIFIED** because no eligible new input has arrived. We did not manufacture
a public incident, duplicate a live writer, replay the six uncertain messages or
claim an ignored input or empty queues as delivery proof. The full natural
message16400207:19/07:20 journey is earlier native-worker proof, not a fresh
report-delivery pass for this final peer change. That acceptance gap remains
explicit; the complete working rollback image is kept.

A final bounded metadata-only read at2026-09-30T21:10:47Z found no newer natural
input after164023, no pending processing and no queued delivery. Its completed
non-dry-run batch recorded ignored1, report0, vote0, applied0 and error0. This
does not close the fresh eligible-report delivery gap or establish a new failure.
The private0600 normal-user receipt is
`output/rust-migration/satiksme-final-current-receipt.json`; no database, service,
browser, Telegram or device state was changed.
