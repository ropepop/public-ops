# Live transport Rust migration and private analyzer recovery — 2026-09-29

The transport helper is deployed and its affected map journey passed. The
private analyzer is restored. Retry starvation, output truncation and stale
catch-up publication have been repaired; fresh report delivery still requires
a naturally occurring post-repair report to complete recovery acceptance.

## Native transport

Source `d13f78a3` replaces Go feed parsing, matching, privacy-safe vehicle IDs,
atomic snapshot publication and cleanup with the workload-local Rust helper.
The Go runtime remains the fetch/scheduling owner. The public wire format and
browser implementation are unchanged. Local checks passed 295 executable
old/new transport comparisons, 28 catalog cases, 163 browser checks, full Go
checks, race checks, formatting and strict Clippy.

The first deployment was `rust-satiksme-live-analyzer-20260929`, source
`9251f53f`; the follow-up `rust-satiksme-live-analyzer-20260929-r2` used clean
source `a471c9a09e79ca2718de99eddbb094538e849fba` with source-bundle SHA-256
`bf564ce115d4f3feb8e01a98c7cf2aa36a08a4f8795212dc3677f0de137cc9fc`.
The follow-up changed collector catch-up, not transport behavior. Canonical
deployment validation passed at 12:10:28 UTC. The original catalog-only release
remains available for rollback.

At 12:07:51 and 12:08:02 UTC, the actual public HTTPS snapshot contained 330
vehicles. All 330 public IDs were stable while all 330 rows advanced. Only the
approved arrival, direction, heading, public ID, coordinate, mode, route, stop
and timestamp fields were present. This check ran from example.invalid; the local
Python HTTP client was refused by the edge and is not counted as client proof.

The existing signed-in Brave session rendered the Arrow map with 325 vehicles,
showed an updating route-10 vehicle, and opened Autoosta (1251a) with routes
10, 27, 3, 32, 4, 55, 63, 7, 9 and N3. The incident page loaded without new
JavaScript errors. The task-owned tab was closed. This was before the analyzer
produced new reports; their visibility is a separate acceptance check below.

Point-in-time memory readings were 23.73 MiB before and 21.48 MiB after for the
public service, plus 16.77 MiB for the restored private worker. Workload and CPU
samples were not comparable enough to claim a performance improvement. This
slice has no complete production cold/warm or tail-latency measurement.

## Private Telegram worker

The user explicitly restored Rizhskie Zaycy processing to scope. It had been
disabled in `835021a0`; later credential isolation retained its private session
but left no running worker. Recovery reuses that existing authorized session.
No login, new session, credential rotation or duplicate Telegram collector was
introduced. Private credentials remain restricted and outside the public
container. The private worker has no published port and uses its own writable
state, with read-only access to the public catalog and existing service key.
The existing public process remains the sole bot sender/poller.

At 12:12:42 UTC the restored worker completed real batch
`chat-batch-20260929T121140Z-1790683900457443765`: five messages, two report
decisions, two vote decisions, one ignored decision, two applied outcomes and
zero errors. Stored outcomes contain two applied and three ignored messages.
The public incident table contains the corresponding active stop and area
reports at 12:11:40 UTC. The collection checkpoint advanced from message 163110
on August 29 to 163970 on September 29. Later source-time inspection found that
both applied reports were from September 28. The 24-hour admission window and
processing-time publication incorrectly made them look current. This batch is
therefore evidence of transport and storage only, not correct fresh reporting.
The correction and tighter freshness boundary are recorded below.

The next two model calls failed with provider HTTP 503 and 500. All five affected
messages remained pending, without an applied action. Telegram collection and
maintenance continued with zero errors. These failures are not a healthy
end-to-end result. The existing bounded alternative-model path handled rate
limits, timeouts and invalid output but omitted exhausted server errors; the
same path now handles those errors too. Real HTTP regression cases fail on the
previous code and pass after the one-condition fix, including the two-model
ceiling, selection cache and cooldown.

One report outbox row remained unsent with zero attempts: the public dispatcher
parked indefinitely after an empty queue and could only be woken by its own
process. The private worker could therefore write a row without waking it. The
same dispatch loop now rechecks the shared queue at most 30 seconds later,
including when an older failed item has a later retry time. Existing local
notifications stay immediate. No second sender or queue was added.

The regression uses a separate producer process and a real disposable SQLite
queue, with only the final Telegram recipient substituted. Both the empty queue
and earlier-than-retry journeys fail before the repair and pass afterward;
acknowledged rows are removed and the future retry stays queued. The private
worker's real production Spacetime outbox was drained by the repaired sender.

Release `rust-satiksme-live-analyzer-20260929-r4`, source
`008b74438125460d7b8f135e37a02c2f251b023f`, passed canonical validation at
12:36:07 UTC. Source-bundle SHA-256 is
`d0d0a87c42b9e22f4804139ffc4b4d45dfc4f52b61977c115ec81e0c6ee72591`;
image is `sha256:fc37d502d8946422f420a7720ea6bf8d159e04e3825415e344a45ccd31715c04`.
The r3 build failed before activation because Cargo example sources were absent
from its Docker context; that packaging error was fixed before r4. The r2
rollback remains available.

The previously stranded report row was acknowledged and removed, with the
existing sole Telegram sender recording success at 12:38:19 UTC and zero
pending rows. A new naturally generated report after that empty state still
needs production verification. At 12:53 UTC, the existing signed-in Brave
session retained its Telegram session after reload and rendered both generated
incidents, their counts and the VEF detail/activity panel without JavaScript
errors. No report, vote or comment was submitted; the owned tab was closed.

Private session, credential directory and env permissions remain 0700/0600;
non-secret local evidence remains user-owned. Collection and maintenance remain
healthy. Model batches at 12:40 and 12:50 still failed with unusable JSON, leaving
their five messages pending. A synthetic request through the worker's unchanged
network path returned valid JSON in 0.919 seconds; this establishes reachability,
not success on the full classifier workload. The host's separate direct request
was rejected for unsupported location and is not the application's path.

## Queue progression and response bound

Release `rust-satiksme-live-analyzer-20260929-r5`, source
`1f62b596de39e98d36a747bf14beb0ddcb9029b0`, source-bundle SHA-256
`223ee484802fbad7a142cb358334785849ca6c2cb65f78e4900b55eddfcaaaff`,
image `sha256:590ffacd0b9578365ceb2394bd67dc3457fdcae987044c6828fb28925543c289`,
passed full deployment validation and cleanup at 13:00:14 UTC.

Five backed-off rows had hidden 34 ready rows because the database limit ran
before retry eligibility filtering. The owner now reuses the existing bounded
5,000-row scan, selecting at most five eligible rows in the same oldest-first
order. A real SQLite regression fails on the prior owner and passes after the
repair, preserving old retry timestamps/attempts and their priority when due.
Full Go tests and focused race checks passed. The first deployed batch at
13:00 completed at 13:01:19: five newer messages terminally ignored, no reports,
no errors. The original failed messages stayed pending for their normal retry.

The next batch exposed the model failure precisely: provider finish reason
`length`, 13,003 returned content bytes and all 4,096 output tokens consumed.
The response was truncated, not an unreachable provider. Live model discovery
advertises 32,768 output tokens for both selected Gemma models. The repair raises
both structured batch/location response allowances to 8,192 while retaining
the 180-second request timeout, two-model ceiling, prompts and validation.
Its affected tests pass; the deployed real-queue result remains pending.
Only bounded response metadata is retained, never source chat text or model
reasoning. A separate full-schema synthetic five-message request returned valid
JSON for all five messages in 3.651 seconds through the actual worker network.

## Evidence and remaining checks

Sanitized local outputs are under `output/rust-migration/satiksme-*`, including
public snapshots, batch counts, outcome status, deployment logs and negative
controls. No chat content or credentials are needed for the acceptance report.

- Passed: real session authorization, collection/checkpoint advancement, model
  success, stored outcomes and public incident projection, graceful r1→r2
  restart, duplicate-owner rejection, local failure/queue regression tests,
  acknowledged delivery of the stranded report, saved-session browser rendering
  of the incident projection, and final permissions after r4. The two original
  reports were stale and are not valid fresh-report acceptance.
- Pending: delivery of a new cross-process enqueue after the queue became empty,
  successful full fresh-report model retry. Newer-row progression while older
  rows back off passed at 13:01:19 UTC; it is no longer an outstanding gap.
- Not claimed: complete Go-to-Rust analyzer or public-server migration. Those
  implementations remain the running owners while native candidates are built.

## Catch-up freshness correction

At 13:16 UTC, comparing applied message source times against report times found
two stale reports. Their original messages were September 28 at 12:26:50 and
13:09:14 UTC, but processing had stamped both September 29 at
12:11:40.457443765 UTC. The private worker was deliberately stopped at 13:17 UTC
while the public map stayed running.

Release `rust-satiksme-live-analyzer-20260929-r7` uses clean source
`7d1a94ff8cf04441b43ccc7a345678aa8264af44`, source-bundle SHA-256
`43f86ddb446b9010cd313d42c91829165f4fa7fc865c0df7faed4bfbc9e00e8a`.
Full canonical validation and cleanup passed at 13:28:18 UTC. It includes the
8,192-token bound and changes the private message-age limit from 24 hours to
30 minutes, matching the existing report visibility window. Collection and
authorized-session health passed after restart.

Commit `7df60766` also rechecks source age immediately before each report/vote
effect after model work and durable claim persistence. The real SQLite
regression advances time during the model call: a stale report and clear vote
are ignored with their claims cleared; the fresh sibling applies once, and the
next pass is quiet. The previous code applies all three effects. Full Go tests
and focused race/retry/expiry/recovery checks pass. No vote ordering or schema
was changed; accepted fresh reports retain the existing processing timestamp.

The existing partial service import reducer corrected exactly two immutable
reports, two matching current votes and two matching Telegram audit events.
Each row was re-read and compared before submission; every field was verified
afterward. Only the source timestamps changed. Original IDs, content and
audit history remain. No full snapshot, unrelated row or new public report was
written. Restricted before/correction records stay outside Git under
`output/rust-migration/satiksme-freshness-private/` (directory 0700, files 0600).
Fresh naturally occurring report/model/outbox/browser acceptance remains open.

The first r7 scheduled pass expired 34 old queued messages, then its one
remaining source timed out after 260 seconds (13:30:00–13:34:20 UTC), with zero
applied effects. The final message expired at the next maintenance pass; all
35 old pending messages are terminal without new current reports. Collection
resumed normally. The last-failed-batch health remains degraded and is not
reported as a successful live model recovery.

A single no-effect diagnostic at 13:47:47 UTC reused that already-processed
source privately with the actual Go prompt/candidate builder and full catalog.
It omitted current vehicles/incidents, so it is not an exact replay of the
failed request. Through the existing worker network, Gemma31B returned HTTP200
in 31.417 seconds, 169 completion tokens and valid JSON containing one report
decision. No Telegram collector, state writer or report effect ran. The expired
source was not republished. This proves the model path can classify a real
source, not reliable fresh live processing; a fresh naturally arriving message
is still needed for the complete journey. Raw diagnostic source/request/response
files were removed after extracting aggregate counts; no chat text appears in
the retained public evidence.

At 13:54:58 UTC the first naturally arriving fresh r7 message completed the
actual collector → model → stored-outcome path. Its source time was 13:53:45,
collection time 13:54:08, batch start 13:54:09 and finish 13:54:58. Batch
`chat-batch-20260929T135409Z-1790690049118861785` used `gemma-4-31b-it` and
stored one ignored message, zero reports/votes/effects and zero errors. The
stored reason was a clean/no-control message with no matching active incident
or report, so no new map item was expected. Authorized collection and process
health subsequently passed. This proves fresh classification and persistence;
a naturally occurring report and its cross-process Telegram delivery remain
unverified. Sanitized dates/status are in
`output/rust-migration/satiksme-fresh-message-1354-metadata.txt`.

Fresh positive processing subsequently passed: the source message at 17:11:26
was collected at 17:11:36 and applied at 17:16:45 UTC. Batch
`chat-batch-20260929T171636Z-1790702196948694106` completed with one report, one
applied effect and zero errors, using `gemma-4-26b-a4b-it` after the preceding
31B attempt failed. Durable action `chat-action-09a490cc4ad4e2ed479a4913` is an
area report for E.Smiļģa iela. At 17:38 UTC the existing signed-in Brave session
rendered that exact incident (`area:pub-c337a060`), one control vote and its
20:16 local-time activity entry. No test report, vote or comment was submitted.
The owned tab was closed. Authorized collection, maintenance and processing
health were all healthy at 17:36:48 UTC.

The report outbox was empty. This area case does not test a new outbox delivery:
the unchanged Go analyzer only enqueues stop and vehicle reports for the report
channel, not area reports or votes. The Telegram session's visible channel
preview still showed the earlier stop report. Fresh collection → model → durable
report → signed-in public rendering is now verified; a fresh stop/vehicle enqueue
and delivery remains a distinct gap. Provider failures/retries are retained in
the batch records and are not reported as 100% model success. The native public
runtime/private analyzer candidates remain inactive pending their own acceptance.
