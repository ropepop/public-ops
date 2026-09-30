# Private native worker verification

The native process now owns the authorized production Telegram session.
Release `rust-satiksme-worker-20260930-r2`, clean source `2bb58075`, was activated
on September 30 at 02:50:53 Riga time and passed full canonical validation at
02:51:19. The Go transport adapter remains the only encrypted Telegram RPC
adapter; immutable prior images remain available for rollback.
Fresh source ingestion, model classification, public reporting and Telegram
delivery passed on September 30, as detailed below.

`satiksme-analyzer` owns collection paging, filtering, checkpoints, the serial
scheduler, model calls, retry eligibility, claim reconciliation, message
finalization and sanitized loopback health. It reuses the existing native
analyzer/effects, canonical database procedures, catalog file, report owner and
durable outbox. The public process remains the sole catalog publisher and bot
sender. Existing claims, IDs, processing-attempt markers and source timestamps
retain their Go meaning.

The narrow `cmd/mtproto-adapter` remains Go because the installed Rust workload
has no MTProto implementation. It retains gotd's encrypted Telegram transport,
peer resolution and crash-safe `AtomicSessionStorage` format. Configuration goes
over inherited private pipes; the helper performs no database or notification
calls. Its environment contains only PATH, HOME and TZ. It shares the private
container's filesystem permissions, so it is not a separate security sandbox.
Rust owns its lifetime. EOF cancels a request, the child is joined, and a five
second bound permits killing a child that fails to exit. A failed collection
discards its entire partial result and starts a fresh child at the next poll.
The transport adapter can be removed only after an independently verified Rust
MTProto binding preserves the existing saved-session format and authorization.

Run from the repository root:

```sh
python3 workloads/satiksme-bot/rust/tests/worker_compat.py
python3 workloads/satiksme-bot/rust/tests/worker_database.py
python3 workloads/satiksme-bot/rust/tests/adapter_protocol.py
```

The first command rebuilds the actual Go implementation from `1e5b09bd`, using
an executable probe only in a disposable checkout. **845 comparisons passed**:
message identities and nicknames, stale/fresh boundaries, non-text history IDs,
bounded forward pages, failures without partial checkpoint progress, inter-page
cancellation, retry markers, inclusive and overnight process windows, throttling,
Riga/New York/Sydney daylight-saving transitions, and sanitized health history.
The matrix caught a native date-normalization mismatch in a skipped New York
hour. The same case failed before matching Go's two timezone-offset lookups and
passed after the correction.

The second command starts an unchanged disposable Spacetime module and OIDC
issuer, then invokes the actual Go/native owners with synthetic inputs. **43
real database journeys passed**: old-source expiration, a ready row behind a
backed-off queue head, unchanged retry markers, Go-to-native handoff and quiet
next pass, reconciliation of an already committed claim without another model
call, database restart, canceled model work with cancellation-independent failed
batch persistence, and a committed message finalization whose HTTP reply is
deliberately lost. That mutation is sent once and the next Go owner stays quiet.
Private batch tables cannot be read through the service identity; the cancellation
check verifies the failed terminal payload and a successful response from the
actual database transaction instead of bypassing that authorization boundary.

It also starts the actual inactive binary, substituting only Telegram's RPC pipe
peer. Initial history establishes its checkpoint, a fresh next poll reaches the
model and durable outcome, and loopback health becomes healthy. A second binary
is rejected. Both idle and blocked-history shutdowns reap the pipe child. The
binary also finds the helper through PATH without an override and excludes
worker credentials from the child environment. Bounded timeout, cancellation
and unauthorized-session error codes retain their Go meaning, discard private
remote error text and recover through a fresh child without model replay.
After a successful collection,
the fixture returns one stale page, then blocks its next history reply. The real
180-second pipe deadline reports unhealthy, reaps that child and discards the
partial checkpoint. The next child resumes from the previous checkpoint and
becomes healthy without another model call. There is no test-only deadline flag.
An unfinished loopback health request previously kept the optimized process
alive beyond seven seconds after SIGTERM; it exited only when that client
socket closed. The same real socket regression now exits cleanly within seven
seconds while the client remains open, reaps its helper and closes its listener.
A replacement acquires the unchanged lock inode, resumes the saved checkpoint
without another model call or public action, and shuts down normally. The
health drain is bounded to five seconds after the worker and helper finish;
it does not shorten durable message finalization or release ownership early.
The gotd callback now observes its own client cancellation while waiting for
the next pipe command, as well as outer EOF/signal cancellation. The
test removes the database, issuer, proxy, model server, children and synthetic
keys. The separate actual gotd adapter check verifies private configuration,
EOF and signal shutdown, safe rejected configuration, and no session creation.

The original matrices passed with debug and optimized native builds; the updated
43-journey deadline/recovery and stalled-health fixture passed with the optimized
build. Select it with `SATIKSME_WORKER_PROBE` pointing to
`rust/target/release/examples/worker_probe`.
Strict Clippy, formatting and the workload's required Go checks passed (28
catalog and 295 transport comparisons, then the full Go suite). No new
dependency or framework was added. The shared native file lock was moved
unchanged so both native entrypoints use the existing one-owner boundary.

This proof does not claim fresh live Telegram collection by the native binary,
real provider reliability, production activation, public/browser delivery or
Telegram notification delivery. The adapter's saved-session authorization and
protocol RPCs still require the root-owned live acceptance window. Serial model
work retains Go's collection interruption and bounded multi-model waits; these
local checks do not establish production latency or a performance improvement.

## Candidate image and cutover boundary

The existing Go and Rust Docker stages now install `satiksme-analyzer` and the
narrow `satiksme-mtproto` alongside the retained Go executable and native public
server in `/usr/local/bin`. The helper is found through PATH; the optional
`SATIKSME_MTPROTO_EXECUTABLE` override remains available. No new dependency,
framework, image stage, mount or environment setting was added. The separate
public activation source checkpoint changed Docker CMD and the public final
exec together to `satiksme-server`. The separate private activation checkpoint
changed only private Compose's final exec to flagless `satiksme-analyzer`;
the retained Go executable still accepts `--chat-analyzer-only` for revert.
That entrypoint-only checkpoint reran the required Go suite (28 catalog and
295 live checks plus all packages), 845 native/Go collection/scheduler/health
comparisons, the actual adapter protocol check and private server-feature strict
Clippy. The private Rust executable was unchanged, so its optimized 43-journey
database/watchdog/shutdown proof was retained without repeating the 180-second
wait. Both state/database identities, the private session and persistent lock
paths, mounts, credentials and public native entrypoint remain unchanged.

The current source selects the native final exec and retains the Go rollback
binary. This is a source-only change to the single startup line, with no live
restart, lock replacement, session change or fallback selector. Read-only host
inspection found one healthy Go private owner, lock inode `526427`, the saved
0600 session and the unchanged 05:30–01:00 Riga processing window. Fresh native
collection → private storage → public serving, provider delivery, resource
measurements and cleanup remain unverified. Do not delete the working Go
business implementation at this gate.

The separate transport extraction candidate reuses `internal/mtproto` from the
helper, session utility and retained Go collector. It removes business/database
packages from the helper's compiled dependency closure while retaining the Go
business owner for rollback. Its independent old/new protocol, session and
resource checks are documented in [mtproto-verification.md](mtproto-verification.md).

After a separate root-owned activation review, preserve each service's entire
existing shell environment-loading wrapper and replace only its final exec:

| Service | Candidate final exec | Retained Go final exec for revert |
| --- | --- | --- |
| `satiksme_bot` | `exec /usr/local/bin/satiksme-server` | `exec /usr/local/bin/satiksme-bot` |
| `satiksme_analyzer` | `exec /usr/local/bin/satiksme-analyzer` | `exec /usr/local/bin/satiksme-bot --chat-analyzer-only` |

Keep public `SATIKSME_CHAT_ANALYZER_ENABLED=false`, its explicit credential
unsets, managed catalog/bundle/lock paths and public HTTP healthcheck. Private
configuration must retain analysis enabled, web disabled, canonical database
settings, private secret files and the same saved-session path. Its health
remains unauthenticated loopback-only `127.0.0.1:9319/health`; it publishes no
port. The helper uses the existing crash-safe session storage and never logs in
or prompts for credentials.

Stop the previous private owner and confirm its helper has exited before
starting the replacement. Preserve the exact configured `SINGLE_INSTANCE_LOCK_PATH`
inside the shared writable private state mount, including the same inode for
both owners; do not remove or replace the lock file. The relative default is in
the read-only private working directory and is not a deployable substitute.
Both Go and native use an exclusive OS file lock. The loopback health socket
excludes duplicates only within one network namespace; separate containers must
share the persistent file lock. Keep the database, checkpoints, action claims,
outbox, saved session and mounts intact for either direction of handoff.

Both existing Satiksme services keep `pids_limit: 128`, 16 MiB `/tmp` and local
logs bounded to three 10 MiB files. Public additionally has its 8 MiB run tmpfs.
Compose declares no per-service CPU or memory cap for either service; this
checkpoint changes none of those limits and does not establish a production
memory or latency improvement. The private helper counts against that same
container process limit. Each pipe exchange has a fixed 180-second deadline,
longer than gotd's existing 35-second dial and bounded RPC retry waits. A
collection has at most four history pages with the existing 250 ms stale-page
delay; a deadline discards all pages before any checkpoint write. Cancellation
still closes stdin immediately, with a five-second child reap bound. The serial
worker alone reports the timeout and decides the next poll; no additional
recovery loop or consequential-effect retry was introduced.
After that worker finishes, its health server has a separate five-second drain
bound, so an unfinished local health request cannot retain the stopped owner.

Local packaging checks built all optimized native entrypoints on macOS and
cross-built the Go server and helper as static Linux amd64 executables with the
Docker stage's existing CGO/target settings. Formatting, strict Clippy, actual
adapter EOF/signal protocol, synthetic secret-migration checks and the workload
Go checks passed. `make docker-image-build` was attempted but could not connect
to `/var/run/docker.sock`; `docker compose version` also confirmed the local
Compose plugin is absent. Thus Linux Rust compilation, final image execution
and rendered Compose validation remain root-owned release checks, not claimed
local passes. No live credential or saved-session content was read.

## Actual native cutover and recovery, September 30

The first scoped deployment stopped before image build or activation because
the configuration installer embedded a 153,600-byte source archive inside a
double-base64 SSH command. The command exceeded the multiplex packet ceiling;
ordinary SSH and both existing Satiksme owners remained healthy. The shared
deployment repair streams installer input through the existing stdin transport
and keeps unaccepted utility installation out of ordinary deployment.

Canonical `deploy --services satiksme_bot --validation-profile full` then
installed `rust-satiksme-worker-20260930-r2` from a temporary clean local clone
at exact commit `2bb58075c1b537676b9ee3c1d71831ce68d08937`. The latest local
mirror passed audit before deployment; unrelated Tuvumā work was excluded.
Release source SHA-256 is
`3a6c388ac7a2da17f748b6b7e6a49a03bad88bd9a5cba9c846d75d22d2d74d25`;
installed image is
`sha256:e8904cadd6a8d18ef57fb7081182a6075972c194eca1e7059bb2a8931a217e2c`.
The build completed before activation. Full validation passed at 02:51:19
Riga time; the complete deployment took 218.096 seconds.

| Live boundary | Observed result |
| --- | --- |
| Owner handoff | Docker events recorded old private and public stop/die/destroy before their replacements started at 02:50:53. The private stop-to-start interval was approximately 0.73 seconds. The previous private PID was absent. |
| Native private process | `/proc/1/exe` resolves to `satiksme-analyzer`; exactly one `satiksme-mtproto` child accompanies it. Saved-session authorization, collection and maintenance all succeeded. No login or credential replacement occurred. |
| Lock and checkpoint | The same persistent lock inode `526427` remains at `state/analyzer.lock`. Canonical checkpoint remains `163999`, updated at September 29 19:28:44 UTC, through cutover, restart and network loss. No retained source was replayed. |
| Session privacy | The existing saved-session path remains private, nonempty and 0600. Atomic gotd refresh legitimately changed its file inode; lock ownership, format/path and authorization were preserved. Session bytes were not inspected or exported. |
| Duplicate rejection | After successful native startup established valid configuration, a second native invocation under that exact configuration exited 1 before spawning a helper. The accepted worker stayed healthy. |
| Explicit restart | Worker and helper both exited under bounded stop; the stopped lock was acquirable without replacing it. Restart reused the same inode and authorized session, becoming healthy within the one-second probe interval. |
| Real transport failure | Only the private network was disconnected at 02:54:14. Its next real pipe exchange exhausted the unchanged 180-second deadline, reported HTTP 503 and bounded `timeout`, and reaped the helper; failure was observed at 02:57:34. |
| Reconnect | The original network was restored at 02:57:34. The next poll started a new helper and was authorized/healthy by 02:58:04, with zero consecutive collection/maintenance/process errors. No model call or checkpoint mutation occurred. |
| Public isolation | Public health remained successful and live pointers kept advancing during the private outage. Full validation checked public credential exclusion and anonymous private-table denial. |
| Other workloads | Every non-Satiksme container retained its exact pre-deployment container ID and image, including the latest Tuvumā release. Only the selected Satiksme public/private/tunnel services were recreated. |
| Rollback | Release `tuvuma-auto-location-20260930` and its working public-Rust/private-Go image `sha256:f657fd65f9b70f7c15521c04ca4317524dd2cf7a5cc97fda587baa8ae382513e` remain available. A live return to Go was not performed. |
| Cleanup | The outage was removed, original network restored, event observer stopped, zero bundles/releases selected by canonical maintenance, and all local non-secret logs are user-owned 0644. The 18 MiB immutable release bundle was retained under the canonical local release directory; the 144 MiB temporary source clone and its duplicate private mirror were removed. |

The installed native worker hash remains
`2b9e9fe5189decaf0b3398b14ef551b3f3e26823434beebccde25ce680121423`,
matching the previously packaged candidate. The extracted transport hash is
`6e0075836e200a0dcdad2ad006f9e29496ecbf845866d36c8011c7f94fdf103b`.
Its actual installed executable shrank from 24,867,837 to 19,461,053 bytes;
both executables remain root-owned 0755 and user-executable.

At the post-recovery idle sample, Docker displayed private/public working
memory of 9.914/30.85 MiB, 0.00% CPU and 11/4 Linux tasks respectively.
Private worker/helper `/proc` resident-memory values were 13,720/13,352 KiB,
with three/eight threads. Docker's working-memory display and process RSS are
different measures; these are point samples outside model processing and do
not establish a whole-journey speed, RSS or tail-latency improvement.

Sanitized evidence is under `output/rust-migration/satiksme-native-worker-*`:
deployment, owner events, active health, duplicate rejection, explicit restart,
actual network failure/recovery, installed resources and process RSS.

The 05:30–01:00 Riga processing window is unchanged. At approximately 03:00,
there were no fresh post-cutover messages or batches, and no model/effect work
ran outside that window. Real fresh collection → storage → classification →
public report, and a naturally generated stop/vehicle outbox delivery, were
still pending at that observation. Area-only reports do not enqueue a Telegram
report. No false public report was created for proof.

The normal window opened at 05:30 Riga on September 30. Scheduled maintenance
ran at 05:30:00 and collection continued successfully. At 05:40:15 the accepted
owner remained authorized with zero collection/process/maintenance errors, no
model or process attempt, no today's source rows/batches, and the same checkpoint
163999. A fresh task-owned tab in the existing signed-in Telegram profile
independently confirmed the source chat's latest visible message was September
29 22:28:24 Riga; its displayed message ID decodes to 163999, matching storage.
No source message, report, vote, replay or session replacement was performed.
At 06:48:11 Riga, real source message `164000` arrived. The accepted native
owner stored it at 06:48:15 and advanced the checkpoint to `164000` at 06:48:16.
Batch `chat-batch-20260930T034816Z-1790740096186322339` completed at 06:49:10
using `gemma-4-31b-it`: one message, one attempt, zero errors, and a legitimate
`Normal chat/question` ignore. No report, vote or applied action was produced.
This establishes fresh real ingestion, storage and model classification. It
does not establish a fresh public report or Telegram report delivery; those
gates were still awaiting suitable real reports at that observation. The observed 59 seconds from source
timestamp to completion describes this single message, not a latency benchmark.
The existing Go business source and working rollback were retained at that point.
Sanitized SQL receipts are `satiksme-native-worker-natural-positive-*`.
Real message `164001` subsequently arrived at 07:00:12 Riga, was stored at
07:00:15 and completed at 07:01:33 using the same model, again with one attempt
and zero errors. Its clean/gone reply had no active incident or report to vote
on, so the stored result correctly ignored it without creating a report or
vote. Independent saved-profile Telegram reads confirmed both source times.
Neither message itself satisfied the fresh report/outbox gate.
Read-only watch evidence is under
`satiksme-native-worker-window-open-*` and
`satiksme-native-worker-natural-watch-*` in `output/rust-migration/`.

## Fresh report, public page and Telegram acceptance

Real source message `164002` arrived at 07:19:28 Riga on September 30 and was
stored at 07:19:43. Batch
`chat-batch-20260930T041944Z-1790741984451586445` started at 07:19:44 and
completed at 07:20:25 with `gemma-4-31b-it`: one report, one applied action and
zero errors. The stored action `chat-action-e266725aa93347028f8089b6` targets
`sighting:stop:0610`; its terminal status is applied with no last error.
Storage `attempts=2` counts the separate durable claim and final outcome writes;
it is not two model attempts or two report effects.

The real public row `stop-report:pub-55a1daf9` belongs to incident `stop:0610`,
Nacionālais teātris, with report time 07:19:44. Read-only public and private
queries confirmed the stored report and active incident. The durable outbox
had no remaining pending delivery and public runtime health recorded successful
report delivery with no Telegram error. The active public/private release and
database identity remained unchanged throughout this natural journey.

Independent verification in the existing signed-in Brave profile opened stop
0610 on the map and its 07:19 report, followed Detaļas to
`/incidents?incident=stop%3A0610`, read the actual detail and anonymous activity,
and reloaded successfully. The source Telegram chat showed the real 07:19
message. The signed-in `@satiksme_bot_reports` channel displayed the exact
2026-09-30 07:19:44 report for Nacionālais teātris (0610), delivered at 07:20.
Screenshots are `satiksme-native-incident-details.jpg` and
`satiksme-native-telegram-report.jpg` in the parent's task-owned browser
receipts, with private 0600 permissions. No source chat message, report, vote,
replay or session replacement was manufactured for acceptance.

This completes the natural positive gate for the deployed native worker and
public runtime. Historical immutable Go images remain for explicit rollback;
the current source can now retire the replaced business owners while keeping
the narrow gotd transport and interactive session authorization helper.
