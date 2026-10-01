# Native public server verification

`satiksme-server` now owns the public HTTP service, authentication, catalog
publication, live feed polling, report writes, Telegram bot and durable
report-dump dispatcher. It calls the accepted Rust catalog/live owners directly.
Docker CMD and the public Compose final exec now select `satiksme-server`
together. The public switch was deployed on 2026-09-29; its partial live
acceptance is recorded below. The private native analyzer was subsequently
deployed on September 30; its separate ownership, session and recovery evidence
is recorded in [worker-verification.md](worker-verification.md).
The canonical runtime requires SpacetimeDB; the replaced SQLite importer and Go
business owners now remain only in immutable historical source/rollback images.

These checks performed no live writes, provider messages, database publication
or deployment. Passing them prepares deployed acceptance; it does not complete
the migration.

## Local boundaries verified

| Check | Observed result |
|---|---|
| `config_e2e.py` | 736 old-Go/native process comparisons, including the original 291 public cases and the separately implemented private configuration reader. |
| `database_e2e.py` | 116 actual HTTP/storage/report/privacy comparisons against retained Go `9251f53f`: independently verified RSA signatures, roles, malformed replies, cancellation, no uncertain-write replay, ordered repair/restart behavior and catalog chunks/transactions. |
| `catalog_runtime_e2e.py` | 12 HTTP/filesystem/restart journeys: fresh/retained sources, forced refresh, fallback, corrupt/missing state, interrupted download, cancellation, GTFS/output failure, empty collections and optional GTFS. |
| `http_compat.py` | 266 actual handler/database-call comparisons: signed cookies, login validation/issuance, authorization, active reads/writes, malformed/duplicate/null/oversized input, privacy, static bytes, ranges/caching, health visibility and methods. |
| Same fixture, bundle checks | 10 exact file/version/permission/publication journeys: empty/null collections, escaping/floats/UTC hash, old-directory cleanup, retained files/symlinks, truncated active file, failing manifest/active paths, failed chunk and lost commit response. |
| `telegram_compat.py` | 62 journeys through verified TLS and real HTTP queue calls: positive send/poll, provider validation, duplicate/case/null semantics, partial/invalid replies, first JSON before stalled tail, bounded errors, deadline/cancellation, bot configuration/welcome/offset and acknowledgement failures. Also positive live-feed HTTP, no-cache/origin/close headers, 1 MiB limit and upstream/partial-body failures. |
| `http_compat.py --runtime` | Complete native process: exclusive OS lock/PID, initial publication, live source → snapshot → served pointer/database call, authenticated report → enqueue → immediate sender wake, separate producer found after 29.97 seconds, redacted failure, delayed committed write acknowledgement during SIGTERM, clean exit and closed port. |
| `http_compat.py --runtime --timezone Local` | The same 266 handler, 10 bundle and whole-process checks pass with the accepted `TZ=Local` setting. The original native startup rejected this setting before the shared location fix. |
| `runtime_database.py` | 18 actual HTTP journeys over a populated disposable SpacetimeDB: frozen Go writes, native retained reads and new writes, unchanged signed cookies, authorization failures, malformed input, deduplication, public privacy, database restart and Go rollback. All fixture processes and state were removed. |
| `make test-go` | Passed: 28 importer and 295 live CLI parity/lifecycle cases, formatting, default-feature strict Clippy and all Go packages. |
| Server-feature strict Clippy | All targets passed with warnings denied. |

The handler oracle is reconstructed from `9251f53f`. The dispatcher comparison
uses frozen Go source `1f97a3ec`, including the repaired 30-second shared-store recheck.
Go feed transport uses the accepted helper; independent old-parser comparisons
remain in the 295-case CLI suite. TLS trust uses a disposable CA and leaf; tests
assert every request reached the provider and independently assert positive
success, avoiding false agreement when both clients fail before the request.

The queue fixture proves retained retry behavior, not exactly-once Telegram
delivery. A lost provider acknowledgement can lead to a later resend. A lost
delete response after the fixture removed a row does not resend; an uncommitted
delete is retried. The bundle peer records one commit attempt and the existing
abort call after a lost response. It is not a populated Spacetime database and
does not prove rollback of an already committed real transaction.

The real-database fixture complements that wire-level failure test. It publishes
the unchanged TypeScript module into a new local database, writes a stop report
and comment through the frozen Go runtime, and replaces only the public
process with Rust. Rust reads the same incident and cookie, rejects unauthorized
and malformed requests, preserves deduplication, and writes a vote, comment,
area report and privacy-filtered vehicle report. After restarting the database,
Go reads the native-written records and retained cookies. This proves runtime
compatibility over populated durable state; it does not change the database
module or substitute for production browser/provider acceptance.

The shutdown check commits a report at the peer, holds its acknowledgement for
500 ms, then returns it after SIGTERM. The user receives an accepted result,
exactly one report call is observed, its notification is enqueued, and the server
exits. HTTP database requests are independent of background cancellation. An
initial 1.5-second fixture delay exceeded its configured one-second database
deadline; that invalid fixture was corrected rather than called a product bug.

## Differences repaired before checkpoint

- Provider comparisons failed on Go/Rust differences in object validation,
  duplicate fields, scalar nulls, case folding, nested updates and invalid UTF-8
  replacement. The shared object/UTF helpers now preserve those contracts.
- Explicit default-port origins retain their original authority; URL
  normalization must not silently broaden the configured origin.
- New lock/catalog/bundle directories use explicit mode 0755. Independent
  subprocess checks under umask 0002 failed at 0775 before the fix and now show
  matching 0755 parents and 0644 lock files.
- `TZ=Local` is resolved by the shared configuration owner. With this exact
  environment value, Go falls back to UTC on the tested Unix hosts; native now
  preserves that behavior instead of rejecting startup. Named IANA zones retain
  their existing daylight-saving rules. A custom host `zoneinfo/Local` file was
  not exercised.
- Catalog snapshots share immutable data/bytes. Public serialization borrows
  fields; the shared Go-compatible encoder directly writes unescaped fragments.
  [Measurements](../SERVER_MEASUREMENTS.md) retain the initial copying regression
  and remaining cold-start tradeoff.

## Reproduce without live access

From `workloads/satiksme-bot`:

```sh
cargo build --locked --manifest-path rust/Cargo.toml --features server -j1 \
  --bin satiksme-server --example http_probe --example telegram_probe \
  --example config_probe --example database_probe --example catalog_probe
python3 rust/tests/config_e2e.py rust/target/debug/examples/config_probe
python3 rust/tests/database_e2e.py rust/target/debug/examples/database_probe
python3 rust/tests/catalog_runtime_e2e.py rust/target/debug/examples/catalog_probe
python3 rust/tests/http_compat.py rust/target/debug/examples/http_probe --runtime
python3 rust/tests/http_compat.py rust/target/debug/examples/http_probe --runtime --timezone Local
python3 rust/tests/telegram_compat.py rust/target/debug/examples/telegram_probe
python3 rust/tests/runtime_database.py
cargo clippy --locked --manifest-path rust/Cargo.toml --features server --all-targets -j1 -- -D warnings
make test-go
```

Fixture keys, certificates and session secrets are disposable, user-owned and
restricted inside removed temporary directories. Build fixtures and captured
public input stay under ignored `rust/target`. The existing provenance script
retains its Go output and adds `--rust command …` for the same commit, build
time, dirty value, release ID and source digest. Both modes were invoked and
checked with synthetic values.

## Remaining acceptance

The public source entrypoints now select the native binary; canonical image
build, deployment and live acceptance remain root-owned. The populated
disposable database gate has passed. Activate the public service while
retaining the private Go analyzer and rollback, then verify the existing Brave session,
map/incident rendering, advancing positions, appropriate authorized writes and
persisted results, login/session continuity, Telegram delivery to an authorized
target, reconnect/restart and cleanup. A fresh OIDC login is distinct from
cookie continuity and shared-verifier proof.

No database identity/schema change is included. Never start a second live bot
or queue sender. Missing deployed browser, provider or cleanup proof must
remain explicitly unverified.

This first phase replaces only Docker CMD and the public shell wrapper's final
exec. It preserves public analyzer-disable/credential-unset guards, both database
identities, mounts, writable state and saved private session. The private final
exec remains `/usr/local/bin/satiksme-bot --chat-analyzer-only`. The existing
deploy selector expands both Satiksme services; never run an additional public
container, since the outbox has one sender and its read does not claim a row.
For revert, restore both public final exec and Docker CMD to
`/usr/local/bin/satiksme-bot`, keeping the private command and durable state.

The activation-source checkpoint reran `make test-go` (28 catalog checks, 295
live checks and the full Go suite), `make test-js` (163 passes), native
server-feature strict Clippy for all targets, 266 HTTP comparisons, 10 bundle
journeys, the full public process lifecycle/outbox fixture, 18 populated database
handoff/restart/Go-revert journeys and 845 private scheduler/collector/health
comparisons. All passed and temporary peers/state were removed. The unchanged
private binary retains its separately verified 43-journey proof, including the
real 180-second watchdog; that slow check was not repeated for two public
startup-command changes. Local Docker image/Compose execution remains unverified
because the local daemon/Compose plugin is unavailable; the release gate owns it.

## Actual public deployment and browser acceptance, 2026-09-29

Canonical `deploy --services satiksme_bot --validation-profile full` installed
release `rust-satiksme-server-20260929` from the immutable source bundle
`78aaefa57646b53cc713a9a87e349014df6b50c6`. Source archive SHA-256:
`8d1aa7c347ad961921c22340d750548fa987c0a47a819b5688decb5fa495e9f6`.
The public activation is included; private activation `2e10387d` and subsequent
transport extraction are excluded. The sole deployed private writer remains Go.
Do not deploy the private source switch until public acceptance is complete.

The command completed successfully in 486.687 seconds. Full validation passed
at 19:56:54 UTC, including release identity, private session health, public
authentication/security boundaries, anonymous private-table denial, TLS/DNS
and configuration permissions. The bundle cleanup retained active version
`655f4bcaa2a4` and removed zero bundles. Local cleanup scanned 31 releases,
selected zero and removed zero. This is rollout evidence, not Telegram delivery
or a fresh ingestion-to-browser journey. See the user-readable local log
`output/rust-migration/satiksme-native-public-deploy.log` at the ops root.

Brave Work-profile acceptance at approximately 20:14–20:20 UTC preserved the
existing account, cookies and user-owned tabs:

| Scenario | Expected | Observed |
| --- | --- | --- |
| Existing signed-in map | Saved session and live map render | `Telegram sesija aktīva`, mounted Arrow path, 175 vehicle markers in the recorded DOM sample; map tiles visually rendered. |
| Existing vehicle incident | Stored report and detail navigation survive the public switch | Autobuss 8 showed its existing report/count; Detaļas opened the matching public incident, activity and empty comment list. |
| Incident feed | Existing persisted records remain readable | Cēsu iela area, trol 17 and four older public incidents rendered. These records predate the cutover; this is retained-data proof. |
| Incident → map | Correct selected vehicle/detail returns | Parādīt kartē returned to the matching map selection. |
| Ordinary reload | Saved account and selected incident recover | Map remounted Arrow, retained the active session and vehicle detail; 175 markers in the post-reload sample. |
| Stop catalog | Selecting a visible stop displays its identity/routes | Šampētera iela, stop 1429, routes 44, 53, 8, rendered in the popup and selected-stop panel; visually inspected. |
| Browser errors | No new captured warnings/errors | Documented tab log reader returned no captured warnings/errors. |

No votes, false control reports, comments, or source-chat messages were created
for these read checks. The fresh acceptance tab and failed pointer tab were
closed. An older task-created Kontrole tab (`649325236`) could not be closed:
the documented tab APIs reported `Debugger unattached`, and the native-app
alternative was not approved to use Brave. Closure was unverified at that
checkpoint. A later ordinary extension-backed Brave inventory at 22:32 UTC
showed zero task-controlled tabs and no `649325236` in the actual user-tab
inventory; the original Ticket owner tab `649325183` was still present. The
test-tab cleanup gap is therefore closed. No user-owned tab was closed and no
profile, cookies or stored session were changed. This does not resolve the
separate host/device, reconnect or Telegram acceptance gaps below.

### Demonstrated acceptance blockers

After the deployment finished, the execution environment changed to restricted
network access and read-only Git/Pixel paths. The phone loopback health request
failed with `PermissionError: [Errno 1] Operation not permitted`. A separate
read-only `ssh example.invalid true` failed for both the control socket and TCP 22
with `Operation not permitted`. No alternative shell/network transport was
attempted. Direct post-cutover process/image, lock-inode, fresh collector/store,
provider outbox and resource measurements therefore remain unverified.

Browser security review rejected raw CDP on Kontrole because permission was
declined. The planned offline/reconnect simulation was not performed, and no
network emulation was installed. A direct normal navigation to the public
`/transport/live/active.json` pointer returned `net::ERR_BLOCKED_BY_CLIENT`;
pointer advancement was not inferred from marker counts. Ordinary reload and
actual rendered vehicle updates are separate from that missing pointer proof.
The app-control tool also refused to use Telegram (`Computer Use was not
approved to use Telegram`); actual native-bot response/delivery remains
unverified. No alternate route was used to evade these restrictions.

Authorized persisted writes require a suitable disposable or truthful report
target. No production incident was fabricated merely to test its write path.
Real provider delivery, fresh post-cutover ingestion, deployed restart/reconnect,
failure recovery, runtime CPU/RSS/tail latency and final cleanup remain open.
Retain the Go rollback image/source, existing private writer, sessions and data.
The Rust public service is deployed, but full end-to-end acceptance is not
complete.

## September 30 deployment and recovered host proof

Release `rust-satiksme-worker-20260930-r2`, clean source `2bb58075`, retained
this native public owner while activating the private native worker. Full
canonical validation passed at 02:51:19 Riga time. Both old owners exited
before replacements started; every non-Satiksme container ID/image stayed
unchanged. The actual post-start catalog contains 2,324 stops and 323 route
directions, with no fallback/error and unchanged browser asset hashes.

Post-cutover live source ingestion is proved independently of incident input:
at 02:47:07 the anonymous database pointer matched the served HTTPS pointer
`20260929T234707Z-7204b877c90f` exactly. After the private activation it advanced
through `20260929T235214Z-52bbcb747717` and
`20260929T235857Z-bcaab00b6cb1`, with successful publication and public health.
Private network failure did not interrupt the public feed, Telegram polling
or report dispatcher. Pending outbox count remained zero; successful polling
alone does not prove an actual command response or report delivery.

The native private restart and real 180-second transport timeout/reconnect
passed with the same lock/checkpoint/session; see the worker evidence. The
historical host-access blocker above is resolved. Fresh incident writes,
positive classifier output, Telegram delivery and the new signed-in browser
journey remain separate acceptance layers. No false incident was submitted.

The existing signed-in Brave profile then passed the public user journey at
03:19–03:22 Riga on 2026-09-30: root inspected a fresh N22 vehicle, Autoosta
1251a and its routes, seven incident rows, an incident detail and reload, and
returned to the map with the saved login intact and no visible warnings.
Root sent one private `/menu` to the real bot through the official Telegram Web
UI at 03:19:50; the native public server returned the expected current menu and
`https://kontrole.info/app` button. Opening that actual reply launched the signed-in
Telegram mini app, rendered the map and live N22, and its vehicle detail showed
`Atjaunots: tikko`. This proves actual bot reception/reply and mini-app opening.
It does not prove a fresh private source message, model result, or public report;
those remain gated on the normal 05:30 processing window. No fabricated source
messages, public reports, votes, or comments were written.

## Completed natural production report gate

On September 30 the accepted native worker processed real source message 164002,
stored one report for Nacionālais teātris (stop 0610), and the public runtime
served it on the map and incident detail page. The existing signed-in Brave
session followed Detaļas, read the anonymous activity and reloaded successfully.
The existing Telegram report channel showed the exact 07:19:44 report delivered
at 07:20. The durable outbox was empty afterward and runtime health recorded
successful delivery with no Telegram error. No fabricated input or live write
was used for this proof. Full source, batch, claim, stored-row and independent
browser/provider evidence is in [worker-verification.md](worker-verification.md).

The current Go module retains only gotd MTProto transport and interactive session
authorization. Historical business comparisons materialize complete frozen
workload/shared-Go module contexts, so removing current Go owners does not change
their oracle or retained live rollback images.
