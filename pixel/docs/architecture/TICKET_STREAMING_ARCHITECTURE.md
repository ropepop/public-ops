# Ticket Streaming Architecture

## Native keyboard implementation

The bundled root keyboard is built from the standard-library Go command
`tools/go/cmd/ticket-root-keyboard` as Android ARM64 PIE through the existing
build script and Gradle asset task. Its APK asset name, installed
path, input arguments, stdin digits and exit codes are unchanged. It keeps the
2.7-second monotonic deadline, parent-death termination, bounded child cleanup,
secure buffer erasure, and existing InputManager event batch. The Android action
lane, keyboard suppression lease, visual proof, panel protection and physical-touch
preemption retain all authority; Go does not add another input path or daemon.
Process-contract tests are separate from live browser and physical-device acceptance.

This is the deep Pixel stream and capture note. It is not the first Ticket document.

## Private viewer state

The phone subscribes to `ticketremote_service_stream_desired_state` through its
registered service identity. Raw viewer/desired-state rows remain private.
The page's voluntary carriage check-ins are separate database state and never
produce phone commands or stream demand.

## Input-service readiness

Control readiness requires the existing Android Accessibility input service to be
connected as well as a fresh recognized ticket. A connection change invalidates
the previous action context immediately; reconnecting requires a new capture.
Missing input service cannot retain prepared registration evidence or advertise a
ready slider. The five-minute monitoring observation still reports the recognized
ticket screen independently; it never grants input authority.

A retained uncertain recovery navigation is published in the existing control
reason. It blocks navigation and control-code admission before quota or protected
input preparation, while a fresh current-ticket slider retains its registration exception.
That exception retains the exact identity admitted before action ownership makes
readiness busy; fresh same-ticket pictures and the input fence still gate every stroke.
Preparation also requires a fresh full proof that the exact ticket's displayed
date range covers today in Europe/Riga. It reuses current private proof when
available, otherwise requests a bounded full pair; ordinary fast captures still
skip date recognition. Unknown, expired, future or previous-day evidence cannot
reach a registration checkpoint or stroke, and the final input fence rechecks it.

Ticket APK deployment restores its existing input-service permission over both
SSH and ADB and verifies the component is enabled and bound before succeeding.
It preserves other Accessibility entries and does not change notification-listener
permission for a Ticket-only redeploy. A failed activation is never replayed by
this repair.
`health` and `health_component` skip the process force-stop and log reset, so
checking an already installed APK does not interrupt the bound input service.

## Idle same-ticket app restart

The database owns the one idle schedule and delivers an internal `refresh_current_ticket`
visual action. The phone claims it once through `ticketremote_begin_idle_ticket_refresh`
immediately before restarting ViVi; that reducer checks current visible viewer presence, never stream
warmth. A lost claim response or retained navigation journal cannot authorize another attempt.
The existing mutation lane, dark-panel lease, physical-touch protection and terminal outbox
own the entire operation. Temporary capture starts without waking or relaunching ViVi and
uses the existing command-started capture cleanup afterward.

Refresh requires ViVi already focused on a recognized ticket detail with a private identity.
The full action probe reuses the existing digit recognizer on the detail's validity metadata band,
requiring exactly one pair of complete dates. The existing date-based card anchor identifies the
expected ticket before the restart; the fast current/registration probe is unchanged.
Refresh prefers that same card's dated list target for the original activation state. If list
dates are unreadable, only a prior unused detail may probe one independently proved unique unused
opener. That provisional step uses the same prepared journal and cannot select another candidate.
It succeeds only after the restored detail proves the original activation state, exact private
detail signature, exact dated-card identity and validity covering today in Riga. A sole remaining
card never substitutes its identity. Prior activated details gain no provisional route. Missing or
ambiguous targets stop the cycle; capture-source changes invalidate the comparison.
No remembered card association, new salt, or bootstrap navigation is needed. Missing or ambiguous
dates stop before the restart, and none of the private identities is published to the database
or browser. The helper-specific `d_` identity, freshness and physical-touch proof remain required.
After the existing journal and one-time admission, the phone force-stops only ViVi, proves its
process is absent, and launches it once without clearing app data or login. A fresh observation
may prove the same detail directly. Otherwise the existing exact navigation targets reach Tickets,
Time tickets and the matching card, with at most three taps and no repeated navigation kind.
The list match uses the original validity identity even when a different ticket is newest.
Freshly proved restart and tab successors settle the existing navigation journal before the
next exact-target lookup. A missing exact card can therefore fail the refresh without leaving
an already completed tab tap uncertain. Unknown or unproved successors, changed authority and
failed journal write/readback retain the dispatch fence; a retained refresh still cannot restart
or replay navigation.
The live session clears an old attention status only after fresh current-ticket proof,
safe protection finalization and confirmed baseline storage. An unchanged valid picture
with attention uses the same protected recovery owner; a previously settled observation
may enter once, while failed attempts retain the ordinary fifteen-second cooldown.
After restart and each navigation tap, refresh uses the same bounded visual convergence
and single capture-recovery budget as ordinary navigation: five seconds plus an eight-second
observation extension, with interrupted capture bounded by the existing fifteen-second limit.
This waits for fresh agreeing observations; it never repeats the restart or a dispatched tap.
The existing action timing records the first proved post-restart view as `visual_ready_ms`.
Login, missing/ambiguous identity, changed capture source or uncertain execution stops the attempt.
The operation never activates a ticket, requests a code, or retries the restart or input.
A viewer returning after the claim permits this safe completion; physical touch still preempts.

Home navigation is proved by the selected Home icon and all three neutral peer icons. Coarse
ticket/code graphic matches cannot override that fixed navigation proof: the normal service notice
can match those body patterns. Explicit input dialogs, slider geometry and login still block Home.

A viewer joining the still-warm observation session starts the existing capture-preparation job.
That job already deduplicates concurrent starts and waits for the phone mutation lane, so it
enables viewer delivery only after the admitted refresh finishes. An observation-only start
still does not schedule that job. Without a viewer, the existing 90-second cleanup closes the
temporary capture session and restores its settings.

## Retained registration identity

Registration's two post-gesture pictures use the full action classifier and retain
the private validity-pair identity when recognized. Checkpoint recovery accepts
only the same recognized activated card or original exact detail identity; it
never dispatches another gesture. New activated-ticket switch/return requests
are rejected. Historical decoding and terminal settlement remain compatible.
Full detail probes sample the validity strip at 576 by 112 pixels from the same
immutable capture, recycle its bitmap, and do not alter input admission.

## Capture and codec resource lifetime

Each asynchronous ScreenCapture request owns its result until one waiter successfully wraps it.
Timeout, interruption, invocation failure and wrapping failure abandon that ownership; a late
callback closes its returned result and hardware buffer instead of leaving them unclaimed.
Recognition and encoding still share the same immutable captured picture and its reference count.

The encoding owner copies a dequeued output buffer and snapshots its flags, then returns that
buffer before access-unit assembly, startup filtering, output pacing or pipe I/O. Complete frame
writes remain the single flush boundary. There is no additional delivery thread or queue.

The three existing Java Ticket classifiers directly own pixel decisions, date
glyphs, action/route proofs, input/close/slider geometry and signature quantization.
Their DTOs/wire values, source crops, RGB luminance, component/ambiguity gates,
rendered glyph masks, confidence thresholds and four-phase header proof are
unchanged. The same immutable capture supplies all readers and no pixels are
retained by recognition. Ordinary and detail-only paths preserve their current
precedence, activated-only list identities and one captured calendar clock.
A notice grants only its structurally proved close target and bounded private
identity; forms, code results, ambiguous controls and coarse frames never gain
notice dismissal. The current entered-value geometry distinguishes a wider
digit pattern from the Latvian placeholder without recognizing its text.

Date anchors retain their existing private salt path, atomic file adapter and
epoch-day encoding. Live detail/control signatures retain the process-only salt,
SHA-256, quantization domains and restart epoch. Protected capture-only recovery
shares one fresh in-memory 256-bit detail salt across its one-shot helper processes,
then discards it. Only the combined monitoring/action-once mode accepts that bounded
argument; it never enters diagnostics, retained state or control-code signatures.
The recovery source generation and physical/input fences still bound every sample.
Standard Java implementations
own those primitives; no internal JNI or second cryptographic protocol remains.
Malformed arrays/dimensions return empty or unknown and cannot grant an action.
Installed root-process, capture/HDR/calibration and physical acceptance remain
separate from synthetic JVM comparisons.

The Kotlin activation checkpoint owner directly decides transitions, ordinal
admission, identity matching, failure phase and terminal retirement on its
existing typed state. SharedPreferences keeps the same slot/key, synchronous
commit and exact readback. Failed or unconfirmed writes block dispatch; an
uncertain dispatch stays retained after terminal delivery and never admits
replay. Phone-control sessions, freshness/consensus, physical-touch observations
and dispatch ordering remain with their existing owners.

Access-unit assembly belongs to the existing synchronized AutoCloseable Java
owner. It retains the two-MiB bounds, private parameter-set cache, framing
authority, flags and overflow/reset behavior. Inputs and emitted bytes cannot
change cached parameter sets, and close releases the pending/cache references.
The whole codec session still uses try-with-resources for setup failure,
interruption, normal end and teardown failure. Closed owners reject every
operation. There is no global registry, finalizer or new worker.

The existing Java frame record and envelope owners produce and admit the same
THF2/TSF3 bytes, bounds, flags and timestamp order directly. The bounded private
proof is admitted in Kotlin with strict UTF-8, JSON syntax, finite numbers and
its existing exact typed schema before picture bytes are read. Proof bytes stay
attached to their frame and never enter public TSF3. This byte-processing
replacement leaves capture, HDR, codec startup/cadence and visual proof owners
unchanged.

The synchronized Java capture clock owns the ordinary one-second media deadline,
the bounded private navigation capture deadline and one pending ordinary demand opportunity directly. Demand expiry, proof coalescing,
no catch-up frames and deadline-error ordering are unchanged. The existing root
helper keeps its same monotonic clock, waits, command wakeups and capture
ownership; the clock adds no thread or effect. Capture demand/recovery policy
executes directly in its existing typed Kotlin owner.

The root helper's existing fixed-probe sparse-page/black-capture classifier runs
directly in Java. It retains the same RGB-weighted integer luminance, eight
bright-sample floor, range/mean thresholds and two-percent dark-sample floor.
Alpha is ignored, and null/empty samples remain invisible. The sampled crop,
capture buffer and visibility decision's effect positions are unchanged.

The existing Java encoder startup primer directly owns the same bounded three
input posts, 100-ms spacing, first-keyframe/late-sibling decisions and newest
boundary frame reference. The codec input ledger admits its typed immutable
stages directly and retains the same eight-input bound, error order, increasing
output timestamps and exclusive steady-input proof ownership. Codec I/O,
output pacing, cancellation and teardown stay with the existing helper owners.
The same Java encoder owner advances its restart generation with the wrapping
long increment and monotonic-clock maximum directly; this scalar no longer
loads or calls the native library.

The root app_process uses the same APK for its CLASSPATH and executes its Java
capture helper directly. It has no owned JNI library to load or deploy.
Android capture/MediaCodec/Surface and browser/network adapters remain outside
this byte-processing boundary.

THF2 is private helper IPC. Its 69-byte header bounds the encoded payload at
2 MiB and the optional typed control-result proof at 4 KiB before allocation.
The proof precedes the encoded payload and is validated before the picture is
read; ordinary pictures carry a zero-length proof. Only the probe ID, result
classification, close geometry and process-private signature/epoch travel in
that block. They stay attached to the immutable capture through the codec input
ledger and never enter public TSF3. A proof is admitted before posting only when
the startup primer has finished and the ledger is empty. Primer and boundary
outputs carry no proof; a dropped unresolved input reaches the existing encoder
deadline before another steady input can be posted. Completed VCL access-unit
timestamps must increase within the codec session. This establishes exclusive
input ownership without comparing codec timestamps to the elapsed-realtime
clock used for capture freshness and acknowledgement deadlines.

Teardown attempts surface release, codec stop and codec release independently. A failed input
picture remains pinned until codec release succeeds. Unproved surface, codec or retained-picture
release terminates the helper with exit 70; the existing process owner observes exit/EOF and
performs its normal process cleanup before replacement. It cannot create another codec inside
that uncertain process. Ordinary recoverable encoder failures retain their existing owner.

The ordinary media deadline, one-FPS output, 8 Mbps target, crop, scaling, colour matrix, SDR signalling,
hardware codec configuration and startup primer are unchanged. Measurement and acceptance are
recorded in the [history recovery index](../../../docs/archive/README.md).

## Coordinated control-result delivery

The active request selects its result from two agreeing, distinct probes attached
to actual encoded pictures, before publishing the selected TSF3
sequence. No previously published picture is relabeled or resent as a candidate.
The first selection starts one 20-second elapsed-realtime acknowledgement window.
The existing three-second observation refresh may offer at most five replacement
pictures within that same window; waiting, reconnects and blocked writes cannot
restart it. An acknowledgement for any exact previously offered tuple remains
valid until the original deadline and completes the same cleanup owner once.

Pixel advertises `controlCodeCandidateVersion: 1`. Each private media connection
must opt in with `control_code_handoff`, version 1 and its decimal-string
`streamEpoch`; Pixel replies with `control_code_handoff_ready` for that epoch.
Every configuration replacement resets negotiation, including a same-epoch
configuration. Only a negotiated current connection receives a
`control_code_candidate` notice containing request ID, exact epoch/sequence and
the original `ackDeadlinePhoneUptimeMillis` as decimal strings. One socket writer
holds its lock across that notice and its immediately following exact binary.
Partial writes retire the socket; an unsent stale item has no effect. The writer
retains at most one waiting candidate, bounds its write by the remaining
three-second source freshness and request deadline, and adds no frame history.
Old relays receive ordinary binary media without private candidate notices.

The relay independently authorizes requester delivery, and the browser retains
only the designated picture until its private durable marker matches. The public
TSF3 envelope, shared live picture, input admission, one-time Submit, and physical
cleanup protections remain unchanged. Roll out relay/browser support before the
Pixel and require the existing page reload for the updated capability contract.

## Warm reuse and explicit cold restart

The existing command WebSocket also subscribes to the one desired-state row. Commands and desired state enter one atomic inbox snapshot; disconnect discards both. Cold-stop validation and normal desired-start revalidation use that live snapshot, replacing the former one-second desired-state HTTP polling. Explicit teardown has one process-cleanup owner and requires a valid empty-process readback. Capture-setting restoration performs both independent writes, readback and conditional saved-state removal in one root transaction after reading the saved originals.

Reducer HTTP calls share a bounded OkHttp connection pool with request-local authorization. Bodies are one-shot: connection establishment may recover before transmission, but ambiguous writes cannot be replayed. Coroutine cancellation cancels the affected call, and the whole request has a deadline. This replaces the former close-every-request HttpURLConnection workaround. Capture teardown kills the pipe writers before closing their streams, so an idle encoder cannot hold shutdown while waiting for a frame.

Under the explicit cold barrier, frame publication and new ownership are blocked before teardown. Capture stop and settings restoration can then overlap; the session owner waits for both and verifies both results before acknowledging cold. Ordinary stop retains its sequential ownership boundary.

Capture settings use the already-existing dedicated root worker first, with the general worker as the bounded fallback. Encoder process verification uses the general worker, allowing both cold proofs to progress independently without adding a worker or changing input ownership.

The session owner may reuse an admitted, verified, demand-idle hardware encoder without requiring its last cached picture to remain fresh. The current secure-capture lease must remain active and other physical-action owners must be absent. Fresh picture presentation and action authority retain their existing deadlines. Demand watchdog grace begins at the first successful helper write that expects a picture and is not extended by repeated requests. Reading a current frame clears that expectation. An encoder replacement inside an admitted session starts normally instead of waiting for the prior helper's consumed activation token.

Owner-requested cold restart uses the existing durable stream desired-state row and one `cold_stop` command. The worker revalidates the matching operation and stopping phase before dispatch, blocks all local capture starts/recovery, then calls the session owner's full stop path under its mutex. It acknowledges `cold_capture_released` only after capture is inactive, no encoder/stale capture process remains, and the secure-capture lease has been released. The relay independently cancels real warm timers and clears picture/delivery state before allowing viewer-page reload. Failed or timed-out proof retains the barrier; retries require a new explicit owner request. Ordinary false desired state remains distinct from this explicit, acknowledged shutdown.

## Current command and execution boundaries

The common member-command envelope is version 2; visual Ticket actions are
version 3. [CURRENT.md](../../../workloads/ticket-remote/CURRENT.md) routes to
product contracts. Verify installed release identity separately.

Command HTTP and optional-log HTTP share one bounded request implementation,
with separate credentials, timeouts and execution lanes. Both reject redirects;
failure classification reads only a bounded response and never records its text.
The optional log queue still drops excess diagnostics and cannot delay command
settlement. Routine health-report copies, warm-reuse timing and discarded input
trace calls are removed. Journal, keyboard, capture and service failures pass the
existing typed-field privacy filter and reach the shared operational log.
Readiness capture failures record fixed monitoring stage names for startup,
secure-capture lease, active encoder, probe dispatch, process, timeout, decode
and cleanup; unexpected monitoring exceptions retain only their bounded category.
These diagnostics reuse the private operational log without retaining helper
output, pixels or ticket content, and never add captures or recovery attempts.

Protected-capture settings use one restoration sequence for saved originals and
unowned safe defaults. Both settings are attempted independently, then read back;
the recovery record is removed only after both values are proved. Acquisition,
readback and legacy-state migration share the same saved-state reader and atomic
writer. The existing keys and two-line on-device file remain compatible.

The removed browser recovery paths no longer admit database `keyframe` or
`recover_stream` commands: their retained member entry points require a page
reload. The service admits only stream-start commands through its old stream
command endpoint. Pixel's subscribed worker no longer accepts those retired
recovery/activity commands. Browser connection recovery, the capture watchdog,
ordinary capture credits and the private media keyframe command retain their
current owners. The server no longer publishes a dormant recovery status or
keeps unused connection-restart entry points.
The retained start endpoint grants the idle-opening exception only to the current
page/prewarm reasons and suppresses starts while the relay has fresh live proof.
Its old requester/control-code exceptions and command-specific retry dispatch are
removed. Idle demand clears pending starts; code and visual-action ownership are
unaffected.

The scoped `generate_control_code` command carries request ID, digits and phone
context revision. Fixed owner/app/flow labels from the retired multi-app router
and their duplicate rejection/health bookkeeping are removed. The private Ticket
subscription, database command admission and immutable request identity establish
the operation; Pixel still verifies exact context, ViVi foreground, display/touch
protection and the single physical request. Capture acknowledgements retain the
request and exact picture tuple without those redundant routing labels.

Control-code publications use a typed in-process outbox. The action supplies one
exact epoch/sequence pair for generated results; the sender maps that pair to the
retained database fields. Semantic cleanup uses its own revision with empty frame
fields. Result and cleanup publications precede progress, expire after five
minutes, and remain pending after a send failure. Acknowledging an older send
cannot remove a replacement marker. The old JSON message bridge, lossy queue and
unused successful-result cache are removed; command settlement and the current
request guard still prevent a repeated physical request.

After safe surface and panel finalization, local streaming and foreground checks
resume for both successful and failed code requests. Only a generated result with
its accepted browser acknowledgement publishes captured-result readiness. Failed
requests and later surface recovery publish ordinary cleanup, preserving the
server's existing failure reason or outstanding result-capture requirement. This
prevents an unauthorized readiness message from blocking cleanup in the outbox.

V2 retains the actual encoder startup primer and its capture/activation boundary.
It removes the separate startup-phase and primer-counter diagnostic protocol.
The capture owner remains responsible for visibility failures, cadence, and
source-to-service timing. The delivery health summary reports its own frame
identity, sent-frame age, clients, delivery failures and secure-capture protection;
it no longer duplicates capture settings or keeps separate startup stopwatches.
Capture admission, unused-arm cleanup and scheduling follow one ordered path.
The admitted capture owner proves fresh pictures and handles encoder failures;
historical exits do not require a separate one-frame capture probe on reopening.
Public opening first requests fresh ViVi focus proof from the existing native
focused-window owner; absent proof or an ordinary failure retains the rooted
focus lookup, while cancellation leaves the owner without fallback.
It reuses its current foreground proof and
waits directly for two fresh typed observations; it does not repeat a focus
probe through another readiness adapter.

Phone navigation belongs to the admitted visual action or account-switching
operation. The control-code request owns its result acknowledgement and bounded
popup/result cleanup. Browser dismissal uses that same acknowledgement; the
retired control-exit command and its separate background cleanup executor are
removed. An interrupted request retains its durable fence until a freshly
admitted visual reopen proves the clean detail. The original-detail fence and
final panel/keyboard cleanup decide when control readiness may be published.
Foreground monitoring cannot independently rewrite the request's code state.
An expired foreground check is refreshed before control-code input admission.
New and retained navigation dispatches share one transition reconciler; the next
tap requires a matching typed successor and a verified journal write.
After capture-owner recreation, retained navigation may settle only from two new,
agreeing observations in the current capture generation under one unchanged input
fence and panel lease. The saved pre-dispatch observation remains immutable intent;
its coordinates never authorize redispatch, and explicit action targets and budgets remain.
The exact detail fingerprint is private to one capture-helper process; a stable
validity-period card anchor cannot prove the same ticket after that process changes.
A root/shell-authenticated local `ticket_adopt_current` command with a durable run ID
can instead adopt the human-selected, currently visible unused detail as a new target.
It requires fresh full agreeing pictures under one input fence and capture owner,
safe panel finalization, and a second fresh pair matching the chosen exact detail.
One atomic save publishes the new baseline and terminal receipt while preserving
the unresolved old episode unchanged under a run-specific `SUPERSEDED` record.
The command sends no phone input or restart; repeated or unproved run IDs cannot
adopt again, and public health exposes only the receipt's run ID, status and reason.
Detailed success-phase maps are removed from control-code input, observation and cleanup.
Overall request duration and first-input initiation remain measured; action timing
retains admission, input and completion. Non-consuming Open Latest and Redetect requested
proofs additionally report bounded initial/list/detail stable-wait duration, the actual
accepted pair's capture-start span, and newest-picture age at return in the same private
timing event. A valid optional native completion adds only that newest picture's capture-call
duration; bitmap readback, recognition and reply delivery remain in the remaining picture age.
Raw completion timestamps stay in the private helper reply. Missing proofs or completion
timings remain absent; a live-pair cache hit discards the unused
initial requested-proof timings. These measurements do not publish picture data or IDs.
One additional `ticket_action_proof_timing` sample separates the first typed capture's offset, unknown result and agreement with
the accepted picture from the accepted pair's timing. Each stage also reports whether an unused
reserved sibling remained and was observed before terminal settlement. Exact probe/source IDs
are correlated only in three stage records and three recent in-memory observations; they never enter the event.
The two samples share the existing private action correlation and stay within the unchanged
32-field, 1 KiB operational envelope; the original timing event retains its original phase and proof metrics.
This does not change exact-result
acknowledgement, keyboard restoration or final panel convergence requirements.
Steady-state encoding waits at most three seconds after posting an input for its
complete access unit and honors thread interruption. Timeout enters the encoder
owner's cleanup; the captured bitmap remains retained until codec release. Capture
and typed observation continue independently while encoding recovers.

The V2 private phone interface is health plus the media WebSocket. Start, reconnect
and stop commands arrive through the existing subscribed command worker. The old
private HTTP session handlers and retired RS command socket have been removed.
Foreground checks observe interruption without waking or navigating ViVi.
Background desired-state startup gets one attempt per observed demand episode
and respects explicit stop; an explicit reconnect remains available.

## Independent control observations

Owner-enabled Ticket monitoring consumes the same current-view classifier, through a separate
status-only health publisher. Its sanitized config (`ticketremote_monitoring_config`) travels
on the existing command subscription; `ticketremote_report_monitoring` carries the enable
epoch, current phone session, monotonic sequence and capture time derived from the existing
database clock anchor. The database rejects observations older than 30 seconds, including delayed
HTTP delivery. Active observations are reused only while
fresh (under 30 seconds), with publication on a state change or every five minutes. They never
renew the three-second control authority. Enabling monitoring or reconnecting requires fresh
evidence; missing observations remain distinguishable from a classified non-ticket screen.
Current phone work, physical touch and lifecycle guards override reused observations before
publication. The existing command worker supplies monitoring wakeups, including while disabled.
The existing Kotlin observation and schedule owner directly applies the same
freshness, epoch-reset, five-minute report and bounded fifteen-second recheck
rules with wrapping monotonic clock arithmetic. Its typed DTO schemas and
caller guards are unchanged; no internal schedule JSON/JNI roundtrip remains.
While a warm stream has paused ordinary capture, a successfully dispatched classifier probe
remains pending until its real observation arrives through that owner. It must not publish a
synthetic capture failure ahead of the result. Failed dispatch still reports unavailable;
a missing result retains the database's overdue-observation deadline. No action lock is held
while waiting for the asynchronous result.

Idle monitoring runs one `--monitor-once` invocation of the existing rooted capture helper every
five minutes. This branch captures and classifies once before constructing any MediaCodec
encoder, and emits only a state and local capture time. It neither wakes nor navigates the phone.
The existing phone mutation lane and session lock serialize it with actions and cold teardown;
busy ownership is reported without waiting behind an action. Secure capture settings are acquired
and restored by their existing owner on every check. Cold mode still releases the encoder and
permits subsequent bounded observations. Routine successful checks add no operational log rows;
capture-settings failures retain existing diagnostics. Monitoring remains disabled by default.

Background recovery requires fresh agreeing ticket proof after panel cleanup and before releasing
secure capture. Serial requested captures must each be fresh when received; the latest agreed
capture remains subject to the three-second dispatch limit. Terminal settlement
then rechecks the same source, touch and focused-input
authority plus the current validity day; cleanup time does not grant another input or renew the
picture timestamp. Monitoring retains its ordinary 30-second freshness limit.
Retained navigation reconciles without replay only when the first proof's authority is unchanged,
the latest proof is fresh, and both checks pass before and after panel protection is proved.

After a problem report, the same worker performs up to twelve additional checks,
15 seconds apart within a fixed three-minute window. Each scheduled recheck
requires evidence captured after it starts; a dispatched asynchronous probe stays
pending. Repeated identical failures are not published between ordinary reports,
and extra captures do not move the five-minute check/report deadline. A ready
transition publishes immediately and cancels the remaining rechecks. Changed
problem reasons keep their existing publication behavior without extending the
window. A later ordinary problem report starts another bounded window; disabled
or changed configuration clears it. Delayed wakeups never catch up in a burst.
The server notification rules and all phone ownership guards are unchanged.

The compact slider detector still proves the slider shape and detail context. The existing detailed sample then refines its unpadded orange track and attached dark thumb, excluding dark components that meet the bounded search edge. Browser placement and phone geometry use that sample-space rectangle; the change introduces no capture or image publication.

The single capture owner shares one immutable picture between classification and the bounded newest-frame encoder handoff. Ordinary and Ticket-action classification may run alongside encoding; both readers retain the picture until they finish. Control-code generation probes retain classification-before-media ordering so the generated-result marker precedes its picture. It does not open a second capture loop or private startup sampling window. The observer publishes current session/context, normalized geometry, readiness/busy reason, observation sequence and source age directly to Spacetime. The module owns its three-second expiry. Since v369, the publisher renews its bounded database clock independently every fifteen seconds, including while observation publication is healthy. Safe health timings distinguish source-to-input, encoding, output pacing, and pipe-to-service delay. Opening measurements separately retain original browser receipt, accepted decoder output, actual decoding duration, first presentation and ten distinct presentations without resetting the navigation clock on reconnect. Existing private startup events bracket preflight/admission, the first accepted source picture per capture generation and first broadcast per stream epoch; missing timings remain absent. Public action timing ends only after the exact successful terminal, fresh independent unused-ticket readiness, usable controls and a distinct picture presented after the terminal. Admin click/terminal clocks can join that exact public ready stamp; they are not themselves a ready-picture measurement. The encoder operating-rate resource hint is 30; ordinary capture, encoding and emitted output remain limited to one FPS. Encoder stalls and missing relay/HDR pictures do not prevent this observation or command receipt, progress and terminal publication.

The command worker publishes retained progress and outcomes through an independent result publisher. Its acknowledgement ledger atomically tombstones settled IDs so late callbacks cannot revive execution. Network retry resends the recorded result only. Existing private dispatch journals and the full two-observation pre-input fence remain mandatory. Browser registration binds the current phone-context revision rather than an encoded frame.

Visibility and recognition share one lazy software readback of each immutable capture.
It is released immediately after recognition, independently of retained encoder hardware.
Non-visibility frames still enter the encoder before software readback begins.

The existing Kotlin subscription and worker directly decode bounded command
messages and select command, desired-state and monitoring rows. OkHttp remains
the sole subscription owner, with identity/initial-snapshot handshake, reconnect
policy, one atomic inbox, expiry revalidation and retained-result publication.
The current ticket/backend scope, table/type allowlists, quoted command fields,
literal/null/duplicate behavior, UTF-16/UTF-8/depth/capacity bounds and single
nanosecond snapshot time remain mandatory. Malformed data fails before command
authority. Re-delivery publishes the retained terminal outcome and cannot
replay an effect or create another snapshot owner.

Control-code generated state is semantic; browser result capture remains separately bound to streamed pixels. After proving original-detail restoration and completing panel protection cleanup, the phone sends a session-bound cleanup revision without requesting another encoded picture. Cleanup cannot renew current control readiness; the observation publisher is its sole owner.



The local read-only [Ticket health monitor](../runbooks/TICKET_HEALTH_MONITOR.md) distinguishes active viewing, bounded page warmth with no browser video client, and settled idle. Warmth is proven from the existing server relay report; it never grants frame/action authority. Absolute capture time, relay report update time, direct phone observation time and monitor report creation time remain separate evidence. The collector is local tooling, not a phone service or another recovery owner.

The local monitor uses the standard-library Go command in `tools/go`.
It retains the collector's
bounded commands, strict schemas, safe projection, verdicts and atomic reports;
native macOS `curl` owns credential-free HTTPS without redirects or `.curlrc`.
The existing Python caller path is a minimal `os.execv` launcher for that built
command; collection and decisions have one native owner. It preserves arguments,
working directory, environment, standard streams, signals and exit status. A
missing binary exits 2 with its build command; no runtime build or Python fallback
exists. The frozen former Python owner is loaded only by offline comparison tests.
This migration creates no daemon, schedule, phone action or recovery authority.
See the [historical verification](../../../docs/archive/README.md).
Canonical invocation checks and separate live proof are recorded in the
[historical verification](../../../docs/archive/README.md).

## Ownership and startup

| Flow | Owner |
| --- | --- |
| Authentication and shared media relay | Ticket Rust server and private phone bridge |
| Admission, quotas, schedules and waiting intent | Ticket SpacetimeDB module |
| Current visual readiness, action dispatch and retained result | Pixel command worker and existing action owners |
| Exact local display and capture acknowledgement | Requester browser |
| Capture, secure settings and stop acknowledgement | Pixel session/capture owner |

The authenticated page opens its direct Spacetime connection and public media
socket. Durable desired state remains authoritative; the private relay handshake
may start admitted preparation. One session owner serializes startup, joins an
already-starting encoder and refuses stale desired state. No phone broker or RS
workload participates. A viewer never gets a private phone URL or general input.

Cold handshakes carry only a validated server-owned `startup_` correlation,
not browser session or authentication material. Pixel answers Ping and bounded
side-effect-free clock probes immediately after upgrade. Capture demand and
keyframes remain disabled until the exact current connection is registered.
Registration and close share one lock; a peer closed during preparation cannot
be added later. Only the admitted current startup generation can publish config,
live state or encoder/watchdog decisions.

Each private socket has one `TicketVideoDeliveryWriter`: configuration first,
one active write and one newest waiting all-intra picture. Config replacement
invalidates queued work. Configuration metadata is frozen when queued; only its
phone uptime is stamped under the socket write lock, after the generation gate,
so an earlier clock reply cannot be followed by an older queued uptime. Binary
delivery is admitted only after that configuration is flushed. An independent deadline closes a stalled exact socket,
including old-generation writes. Only capture configuration or an explicit
engine restart creates an epoch; early callbacks cannot invent one.

Same-viewer reload replaces that page's connections without stopping the shared
phone stream. Commands and media recover independently. Visible pages recover
through their existing owners; hidden pages do not invent stream demand.
Explicit stop and acknowledged cold restart fence old sockets and cached state.
Browser page-version diagnostics distinguish the current page from a stale shell.
The public media, clock, feedback and exact-frame contracts are maintained in
[Ticket README](../../../workloads/ticket-remote/README.md), under Runtime Model.

## 3. Pixel Capture, Root Frames, And Browser Draw

The accepted production public capture path is root-only hardware H.264 over the existing authenticated video WebSocket:

- Pixel output format: self-contained H.264 Annex B access units from the rooted hardware `MediaCodec` input-surface encoder, reported as `captureMode=root_hardware_h264`, `transport=h264-annexb-websocket`, and the exact `avc1.*` codec string when SPS is observed. Each IDR retains exact encoder bytes, gains only a missing cached SPS/PPS when necessary, and keeps exactly one trailing access-unit delimiter. The helper-to-service pipe is a length-delimited `thf2` record rather than an unbounded byte stream.
- example.invalid output format: `ticket_remote` forwards the single private Pixel H.264 stream to authenticated viewers over `/api/v1/stream` without decoding or re-encoding.
- Default quality profile: 994x2046 root hardware H.264 at about 8 Mbps, cropped to the same browser-visible ticket view as before. Ordinary media capture is fixed at one frame per second and every emitted frame is independently decodable. H.264 pads that visible frame to 1008x2048, keeping both the coded-pixel and Level 4 macroblock allocations inside their established ceilings. Codec, crop, BT.709 limited SDR signalling, and the single-encoder contract remain fixed.
- Runtime: Pixel owns root capture start/stop, hardware keyframes, stream epoch, frame sequence, and the bounded capture cadence. `ticket_remote` is a latest-frame fanout, not a media processor.
- Cadence: the helper grants at most one capture per decision. Ordinary media, refresh, registration, control-code and idle proofs retain their one-second deadline. Only Open Latest unused and Redetect may request a private navigation picture at a minimum 500 ms after the previous actual capture. Each stable observation window initially reserves two distinct positive probe IDs before either capture. Further candidates use single navigation probes, so accepting an odd candidate leaves no speculative sibling; a changed source resets initial pairing. After releasing the first recognition reader and its software bitmap, the helper advances only that still-current reservation to its sibling before ordinary work can take the next legal slot; both share the original 2.5-second expiry. Overwriting a reservation never revives its sibling. Completing the final requested proof releases its capture reservation; pending ordinary viewer demand resumes at the existing one-second deadline. Active proof expiry and panel convergence remain unchanged. A new explicit probe or keyframe still wakes the helper at its legal deadline without dropping viewer credit or changing input authority. Single-picture navigation commands use the same bounded reservation; other single-picture probes retain their existing behavior. Initial cache-miss and post-navigation proof use this same capture owner. Intermediate private pictures classify and close without retaining, encoding or broadcasting; media-eligible pictures still share the ordinary one-FPS encoder and output path. A private-only capture neither consumes pending viewer demand nor moves the ordinary media deadline. Both deadlines are anchored to the actual monotonic capture boundary. Late capture work cannot create an early catch-up frame, and delayed primer bookkeeping cannot move the deadline backward. The ordinary helper starts demand-gated; only the finite probe mode runs continuously. A valid current-stream `capture_demand` latches one opportunity through the phone-monotonic 2.5-second deadline. A demand received inside the current one-second period remains latched for the next scheduled boundary; repeated demand still occupies only one slot. After that opportunity is consumed, ordinary capture parks while the same helper and codec remain warm. Startup/primer, keyframe, liveness and proof pictures bypass needing viewer demand; only the explicitly scoped private navigation request uses the shorter capture interval, and media retains its one-FPS/no-catch-up ceiling. If a demand is already pending, the next media-eligible bypass picture coalesces and consumes it rather than creating an extra later picture. This coalescing boundary runs after output pacing and before the first frame-record byte is published, so a later demand triggered by that picture remains pending for the next ordinary boundary. The helper exposes no bitrate, resolution, codec, or cadence reconfiguration.
- Independent frames: `MediaCodec` is configured at one FPS with a zero-second I-frame interval, and the helper requests a sync frame for every input. Pixel advertises the exact contract as `fps=1`, `sourceFps=1`, `keyframeIntervalFrames=1`, and `frameDependencyMode=all_intra`. Any unexpected delta output is counted and dropped before fanout, then requests a coalesced sync refresh. Persistent absence of valid output remains owned by the existing liveness watchdog rather than a new delta-specific restart loop. Health reports encoder configuration, wall-clock frame age, independent-frame counts, unexpected deltas, and recovery requests without recording pixels.
- Browser draw: the public page receives `tsf3` H.264 frames, decodes them with WebCodecs, and draws the newest decoded frame to the stream canvas. Every accepted Pixel media frame is independently decodable, so the relay may keep only the newest current-epoch frame per browser and never lets one slow socket block the phone or another viewer. Startup tracing calls a frame forwarded only after one originating viewer's bounded writer has completed its WebSocket write; relay receipt remains a separate earlier phase, and browser decode/draw remain later phases. The browser sends cumulative epoch/sequence, decoder-queue, rendered-age, and visibility feedback; it does not control bitrate, resolution, color, or codec.
- Sent ViVi ticket media excludes the existing 200-source-pixel top strip. It crops four source pixels on the left and three on the right and bottom: the native display's one-pixel ring plus the live-proven filtered-sampling guard and one final polish pixel on each of those three edges. The guard prevents the filtered 1080-to-994 draw and H.264 4:2:0 chroma sampling from carrying the saturated source edge into encoded outer pixels. One explicit `4/200/3/3` source rectangle is scaled into the configured encoded dimensions and is shared by MediaCodec drawing, visibility probes, Ticket classification, control-code classification, and geometry detection. Pixel reports all four crop edges plus the visible source size in stream config/health. Every detected tap/drag target, including the slider, registration control, activated-status marker, Back, popup, Submit, and close targets, is mapped back through that same rectangle before phone input; browser slider geometry is normalized against the encoded cropped frame.

The normal public stream path must not depend on Android MediaProjection, Android screen-recording permission UI, WebRTC, AV1, H.265, PNG frame streaming, FFmpeg H.264, software stream fallback, or accessibility fallback. If the rooted hardware H.264 path cannot run, the public page shows a clear unavailable/attention state rather than silently changing capture modes.

Earlier measured paths are documented for context only. Root-fed AV1 was too slow for production. Root FFmpeg H.264 improved capture cost with the native helper but had authenticated-browser decode failures. Root PNG was clear but full-resolution capture was too slow and CPU-heavy for the requested freshness target. WebRTC was removed from the current production path in favor of the simpler H.264 WebSocket pipeline.

Frame freshness:

- The current frame envelope is `tsf3`: four-byte magic, one flag byte, then eleven unsigned 64-bit big-endian values for stream epoch, frame sequence, capture-attempt ID, codec generation, capture start, capture completion, codec input, codec output, record emission, calibration generation, and calibration uncertainty. Its header is exactly 93 bytes. Every numeric value is limited to JavaScript's exact integer range (`0..9,007,199,254,740,991`), with the four identity values and capture start required to be positive. Codec generations use monotonic elapsed milliseconds plus a process-local atomic increment rather than raw nanoseconds, so they retain ordering without exceeding that browser boundary during realistic device uptime. Pixel stage times use Android's monotonic clock; Pixel writes zero for relay-owned calibration generation and uncertainty. Under the current all-intra contract, every accepted media envelope has its keyframe flag set.
- Clock calibration is a side-effect-free exchange on the existing video WebSocket. The relay may send `clock_probe` with a 1-64 byte ASCII `probeId` using letters, digits, `.`, `_`, `:`, or `-`, plus a positive `serverSendUnixMicros`. Pixel replies `clock_probe_result`, echoing both values and adding `phoneReceiveUptimeMicros` captured on command-handler entry and `phoneSendUptimeMicros` captured only after the socket write lock is held. Both phone values use Android's monotonic microsecond clock. A malformed probe is ignored and never requests capture, changes cadence, or starts an action.
- A media payload is limited to 2 MiB at assembly, helper-record write/read, and Pixel fanout admission. Invalid lengths, truncated helper records, impossible stage order, or an output without a matching codec input fail the helper generation closed instead of scanning forward into possibly stale bytes.
- Stream epoch changes on capture config changes, capture restarts, and stop/start boundaries.
- The browser and public relay drop frames from old epochs, duplicate or lower frame sequences, and legacy frames once `tsf3` has been negotiated.
- Per-client pending slots and write generations are cleared on reconnect, reload, config change, stream epoch change, and decoder reset so old frames cannot leak into a new view.
- Relay capture demand is an additive strict five-field JSON record on the existing Pixel video WebSocket: `type=capture_demand`, `version=1`, positive JavaScript-safe `streamEpoch` and connection-scoped monotonic `generation`, and `ttlMillis=2500`. Pixel accepts it only for that exact live socket and current stream epoch, removes generation scope when the socket closes, and advertises `captureDemandVersion=1` plus `captureDemandTtlMillis=2500`. Unknown, missing, string-encoded, non-integral, stale, regressed, wrong-epoch, expired, or helper-undeliverable demand grants no capture and no action side effect.

Fresh-frame behavior:

- Browser/reload/control-code transitions request one coalesced fresh current-epoch independent frame from the running Pixel encoder.
- Keyframe requests during startup must not restart the encoder while it is already waking or preparing.
- Keyframe requests that arrive while the Pixel stream is inactive are held as the pending startup keyframe for the next capture start instead of being treated as wasted recovery noise.
- Recent config can be sent to new viewers immediately. Recent independent frames can be reused only when they are from the current stream epoch and inside the freshness window. Old cached frames must never be drawn.
- If no fresh same-epoch frame exists, the relay/browser requests a coalesced hardware refresh instead of replaying old video.
- `ticket_remote` keeps at most the newest pending independent frame per video client, so slow viewers cannot delay the current view for everyone else.
- Pixel retains one in-flight plus one newest waiting frame per socket. The local WebSocket slow-write cutoff is 3 seconds instead of the former arbitrary 250 ms; it is measured from local write start, so this first release aligns the bounded duration with the source-usefulness ceiling but does not yet subtract time already spent in capture and encoding. It does not add a media queue or TCP tuning.
- During a control-code request, `ticket_remote` keeps the normal shared stream live. Other authenticated viewers may briefly see the real phone open ViVi's control-code UI, but no viewer receives private phone control or a separate control video stream.
- Restart reasons, suppressed restart requests, keyframe requests, frame sequence, and Pixel ticket events are exposed in health.
- Stop/cleanup stops the active root hardware capture path, clears the current stream epoch/cache, and leaves the ticket service ready for the next authenticated viewer.

Browser decode behavior:

- The browser decodes H.264 from the video WebSocket with WebCodecs and renders the latest accepted frame to the stream canvas.
- On stream epoch changes, the browser resets decoder state and rejects old frames. When decode falls behind, stale frames are skipped and a refresh is requested.
- Watchdogs can request a coalesced independent refresh when the visible frame is stale without leaving the streaming state.
- Video socket failures reconnect the affected browser video path. They should not restart the shared phone stream while the Pixel relay is connected and the hardware encoder is waking or already running.
- Control and video socket open timeouts are intentionally short so the page leaves long connecting states quickly. A two-second loading budget triggers video recovery, then escalates if the stream still does not produce a live frame.

## 4. Request Contracts And Safety Gates

### Unified Visual Ticket Action Contract

Home recognition requires the selected Home glyph and the three neutral peer
navigation glyphs. A notice above the route planner can move its yellow Search
button into the coarse ticket-slider detector's band; that match cannot veto
the independently proved Home navigation. Explicit popup and login proofs still
block Home input. Ticket-detail registration keeps its separate detail proof.

Ticket actions resume ViVi only when the actual focused input window is not ViVi. Registration binds its visual preparation to the exact Accessibility window and generation; a window departure and return invalidates old evidence even when the window ID is reused.

- The signed-in browser writes one durable `ticket_action_v3` command directly to SpacetimeDB. Its targets are `open_latest_unactivated`, `open_latest_and_register`, `register_current`, `redetect_latest`, and the non-mutating `prove_current`. New `show_recent_activated` and `return_to_latest_unactivated` commands are rejected by the database; the phone still decodes historical requests but rejects execution before acquiring any action/capture/panel lease. Their phone navigation paths were removed after admitted work and phone journals drained. Historical target/view decoding, retained geometry and terminal settlement fingerprints remain unchanged; a retained nonterminal journal remains attention-required and is never overwritten by retirement. The server remains the authentication and video relay boundary; it is not an immediate Ticket command hop.
- Ordinary non-registering v3 navigation and re-detection publish only the v3 action projection and acknowledgement. Pixel no longer reads or writes the retired ticket-interaction claim/progress row. Registration geometry travels only with the current v3 proof projection. Pixel retains its physical dispatch checkpoint and terminal envelope, while one idempotent Spacetime finalizer owns the durable terminal action, activation history, interaction state, refresh scheduling, command retirement, lane release, and promotion of at most one waiting intent.
- The Pixel subscribes to every pending Ticket automation row and hands subscription and reconnect polling candidates to one dispatch ledger. Polling is recovery only. `ticket_action_v3` has a dedicated priority subscription consumer, so a keyframe waiting for stream startup cannot delay warm action observation; both consumers still claim the shared ledger before phone handling. After a terminal acknowledgement, the ledger retains a bounded 15-minute ownership tombstone (up to 1,024 entries), longer than the 10-minute command lifetime. A stale pending poll row therefore reuses and re-acknowledges the terminal result without re-entering the phone handler; a stale subscription delivery is read-only and cannot publish terminal state. Active or unacknowledged ownership is never pruned. A phone mutation is never repeated without reconciling its durable journal, activation checkpoint, and a fresh visual observation.
- Every mutating action holds the one phone-mutation lane and advances one proven transition at a time. It also acquires one action-scoped panel-protection lease before any ViVi launch and retains it through visual waits, navigation, Accessibility registration, terminal proof, and final convergence. `prove_current` is the only read-only exception: it takes neither the physical mutation lane nor panel-dark lease, and is fenced by the V3 action generation, mutation generation, rooted physical-touch generation, capture epoch, and capture restart count. It nevertheless retains the single durable Ticket-action slot until its terminal envelope settles. A later Ticket action or ViVi re-authentication waits in the existing one-slot Spacetime queue; the proof's atomic finalizer retires its command and promotes exactly one waiting intent, and Pixel never cancels the running proof. After a dispatched navigation tap, one bounded read-only convergence tail may continue observing the same journaled transition when the first proof window expires; it never repeats the tap. The lease uses `dark`, `visible_window`, or `darkening` mode. An existing physical visibility grant permits the action without a dark helper or fabricated darkness proof; expiry or revocation of that grant makes the same lease reacquire dark protection before further input. In dark mode, the helper checks its exact owner and blank gate every 5 ms, writes raw zero only before readiness or while the gate is not blank, and independently verifies darkness every 250 ms. Darkness is proved by the verified `bl_power=4` gate or the strict requested/actual-zero fallback, not by requiring requested brightness to be zero under an already blanked gate. The 2.5-second post-mutation convergence window begins at the latest possibly dispatched mutation; dark finalization waits only its remainder before fresh darkness and exact helper-shutdown proof. Visible finalization requires its grant and touch authority to remain valid and does not fabricate `freshDarkProven`. A new root-confirmed physical touch permanently preempts that lease: pending input stops, and a possibly dispatched effect becomes attention-needed without replay. `finally` releases any owned helper on success, failure, cancellation, timeout and normal service replacement. A dark helper also exits when its exact Android owner PID/start time disappears; startup removes exact marked helpers left by an abrupt prior process before command subscription begins.
- Owner-requested ViVi reauthentication uses the same single phone-mutation lane and panel-dark lease. It is a separate `vivi_reauth` command, not an implicit stream recovery side effect. The standard non-destructive account switch uses the exact version-3 payload `{version, requestId, credentialRevision, logoutInApp:true}` and a non-empty `vivi-logout-login-` request namespace. Version 4 adds the opt-in fallback-redetection mode with the exact payload `{version, requestId, credentialRevision, logoutInApp:true, redetectAfterLogin:true}` and the distinct non-empty `vivi-logout-redetect-login-` namespace. Version 1 `{version, requestId, credentialRevision}` remains under the non-empty `vivi-reauth-` compatibility namespace. The separately confirmed full reset uses the exact version-2 payload `{version, requestId, credentialRevision, resetAppData:true}` and the non-empty `vivi-full-reset-` namespace. Every mode rejects every other shape and namespace. The Pixel worker reads the matching one-account/one-backend credential row from the service-only view. Password and email values never enter the command, acknowledgement, health report, operational event, or shell command.
- The rooted stream detector classifies activated detail, unactivated detail with slider bounds, ticket lists with card/action bounds, the ViVi route-planning home with a proved Tickets-tab target, the empty Single-use Tickets shell with a proved Time-tickets-tab target, the distinct empty Time-tickets shell with a proved Single-use-tab target, control-code surfaces, login, blockers, and unknown layouts. Ticket-list chrome takes precedence over slider-like card geometry only after the separated selected-tab underline and wide red/orange route-card header bands are both proved; without that list proof, a slider also requires the ticket-detail graphic or its unique top-right close, otherwise the frame remains unknown. Route-home authority comes only from the fixed bottom navigation in two agreeing frames: a bounded orange selected-Home silhouette plus separate neutral ticket-shaped Tickets, Profile, and three-line Menu glyphs. Dynamic news, journey-planner content, route actions, tab-like bands, and the thin separator above navigation do not participate. A missing, malformed, or orange peer glyph, a solid or oversized Home patch, a navigation overlay, login, ticket detail, slider, popup, or generated result fails closed. Empty-tab authority additionally requires exactly one selected underline, both bounded tab-label silhouettes, the central empty-state silhouette, no ticket action/card color, and the selected bottom Tickets glyph. A mutating v3 navigation action journals exactly one proved tab tap before dispatch, re-observes, and continues only from a typed Tickets shell/list; unchanged Home or any ambiguous transition becomes attention-needed and is never replayed. The Time-tickets list is always an intermediate state: every card or status target used for input needs two fresh frames agreeing on both identity and geometry, and a successful terminal or retained result must match the target's activated/unactivated Aztec-detail view. `register_current` rejects both intermediate states, and non-mutating `prove_current` reports them without input. The lightweight visibility probe accepts a sparse dark ViVi page only when it still has sufficient luminance range, mean, dark coverage, and at least eight independent bright samples; uniform black and navigation-pill-only capture remain blocked. Ticket actions do not use UiAutomator or accessibility labels for state, navigation, card selection, registration, or control-code target geometry.
- In the current ViVi monthly-ticket list, the separately detected orange registration control opens the unactivated slider for the next journey. Opening the latest unused ticket, combined open-and-register, and re-detection use that registration-control geometry. Control-code preparation for an activated journey requires the matching card's dedicated compact registered-status target; it never falls back to a generic dated card body. Activated-detail navigation succeeds only after fresh detail with its Aztec graphic is proved, so a plain ticket list is not terminal success. New view-recent-activated and return-to-unactivated actions remain rejected; historical decoding and settlement do not authorize those navigation paths.
- Dated ticket-list choice uses the bounded digit/date recognizer only on demand. Two distinct fresh frames must agree on a confident, uniquely eligible current card. Non-activating discovery can instead open one complete, uniquely proved wide registration control inside the independently proved Tickets list when list dates are unreadable. That bound is provisional: only fresh unused detail with its actual identity and a validity range covering today in Riga can settle the request. It supplies no fabricated latest/date identity, cannot activate, and retains its dispatched journal until terminal settlement. Shared viewing recovery uses the same non-activating opener and current-detail proof. Multiple controls, clipped controls, conflicting list chrome, unknown detail dates and stale proof fail closed; combined registration keeps its dated identity requirements. Exact idle refresh prefers its matching dated card. Only a prior unused detail may provisionally open the unique control when that match is unavailable; success still requires the original state, visual identity and dated-card identity, plus current validity covering today. A wrong detail stops without trying another card. Prior activated details, account restoration and shared exact navigation gain no fallback.
- A registered card's white status body and lower next-journey control can resemble the coarse control-code popup boxes. Once the separated list header, selected inner tab, both tab labels and undimmed bottom Tickets navigation are independently proved, that coarse popup color match cannot veto the list route or its unique unused opener. Covered or scrimmed navigation still fails; exact close conflicts, login, generated-result and ticket-detail gates remain unchanged. This grants no input authority beyond the existing fresh, journaled navigation path.
- Fresh `register_current` preparation reuses two distinct, agreeing observations already classified by the ordinary one-frame-per-second capture path. The existing phone-control owner retains this private pair only for the same ticket context, slider geometry, stream epoch, helper generation, focused-input generation/window, and rooted physical-touch generation. Both real capture timestamps must follow the latest focus/touch boundary and remain strictly less than three seconds old at dispatch. Unknown or changed content, focus departure/rebind, touch or monitor loss, capture replacement, another action, and dispatch clear its authority. A single first-ready observation requests only the next legal capture and awaits the existing observation stream; it does not start another capture loop or raise cadence. Cold startup can reuse this same guarded pair for its current unactivated-ticket readiness check, releasing the mutation lane without two redundant captures; other startup screen states keep their requested-probe path. Read-only visual preparation overlaps action-panel protection while an already-admitted fresh action owns the mutation lane; it never launches ViVi or dispatches input before protection succeeds. Newer agreeing pictures may refresh the pair in the same context without changing the original input fence. Retained checkpoints, uncertain navigation, retries, and combined open-and-register actions keep the requested-probe preparation path. Warm non-consuming Open Latest and Redetect may retain the same already-fresh unused-detail pair solely for their first close. Admission and busy-frame publication preserve that private pair only until the first mutation; public controls remain busy. After protection, newer actually captured agreeing pictures may replace an aged admitted pair only within its original context and input/capture fence; the original capture times are never renewed. Requested proof overlaps protection only when no admitted pair is currently eligible, so full date probes cannot invalidate an admitted ordinary pair. Protection still rechecks the pair; expiry or changed fences use fresh requested proof instead. Existing physical/input/capture fences and both selected capture ages are checked again after the final protection check, inside the command owner before root dispatch, then the pair is discarded. Expiry before root invocation settles only the exact owned no-input journal marker and falls back to requested pictures. List/latest selection and final detail still require fresh requested pairs. Navigation observations consume their two reserved IDs through the existing wait and sliding consensus inside the original deadline; source changes discard the pending sibling. Unknown, missing and invalid replies retain their backoff. Cancelling a host waiter abandons the bounded read-only native reservation; joining that waiter does not claim native capture quiescence, and late IDs cannot answer a later reservation or bypass pre-input fences. During bounded navigation proof, two agreeing predecessor pictures keep observing inside the same existing deadline until the journal proves the typed successor; they never authorize another tap. Notice and security surfaces retain their existing interruption handling. Activation, control-code and exact idle paths keep their ordinary cadence and acceptance rules. Requested probes still require positive probe identity and a real capture timestamp at or after their request; private live observations never fabricate those fields. All paths retain the stable input check, exact ticket and geometry, action/mutation and capture generations, physical-touch and protection checks before durable admission and again before dispatch, plus Android's final focused-window guard.
- A prepared action checkpoints and sends one uninterrupted 400 ms Accessibility stroke. It may send one final stroke only after Android conclusively completed the first, two new agreeing frames still prove the exact same ticket unactivated, a one-second pause, and the complete preparation fence passes again. Both strokes stay inside the same command, action, admission, and quota use; no retry child is created. Android cancellation, rejection, timeout, lost acknowledgement, ambiguous visual state, changed anchor, or a failed second preparation never authorizes another touch. A restart before dispatch without surviving private proof stops safely; a restart after `dispatching` may reconcile the persisted outcome but may never replay the stroke. If both allowed strokes conclusively complete and the same ticket remains unactivated, the action terminates as no-transition. The list-card identity and phone-local salted signature of the stable lower route/date metadata band remain distinct; the rotating ticket-code graphic, upper crop, and slider are excluded from identity.
- `prove_current` requires an already-running fresh capture, observes two distinct agreeing fixed-cadence frames with coalesced immediate refresh requests, and never launches ViVi, changes brightness, takes the physical mutation lane, navigates, recognizes list dates, taps, or drags. An unactivated detail publishes a normal successful `latest_unactivated` action proof and the matching normalized slider bounds. Activated detail, list, login, blocker, and stable unknown states publish only their sanitized view/reason and never authorize registration. A rooted physical touch during observation invalidates the proof; a later explicit action waits for the proof's terminal settlement instead of cancelling it.
- A successful activation retains the opaque activated-ticket anchor needed to reconcile its checkpoint safely. The unused latest-unactivated switch anchor is no longer read or written; existing stored preferences are left untouched. Historical command policy fields remain decodable for settlement. Pixel's monotonic execution deadlines, command expiry checks, at-most-once dispatch journal, and activation checkpoint remain execution-safety mechanisms rather than product-policy timers.
- The public action projection is sanitized to action id, target, status, phase, current visual view, switch state/expiry, proof watermark, fixed safe reason, and timestamps. A separate short-lived slider row may expose only 0–10,000 basis-point bounds relative to that exact encoded frame, tied to proof action id, stream epoch, and frame sequence. All terminals produced while an action owns the panel/capture lease remain provisional through cleanup and final proof checks. The wrapper writes one canonical terminal afterward; staging reads that immutable envelope and cannot rewrite its result. Registration dispatch classification comes from the activation checkpoint, never from a lease flag that also counts navigation taps. Pixel keeps the terminal envelope until the single Spacetime finalizer accepts it. Re-delivering an identical envelope after network loss succeeds idempotently; a revision, command, action, target, attempt, or result mismatch rolls back the whole transaction. Dates, ticket text or numbers, glyph output, screenshots, raw pixels, raw device coordinates, and private diagnostic errors remain on the phone.

### Action-start preparation

If the final fence rejects a stroke after durable admission but before the gesture
function is called, the executor commits and reads back cancellation of that unsent
ordinal. This restores first-stroke fresh proof or the preceding stroke's conclusive
no-transition proof, so the matching server-finalized terminal can retire it. Failed
cancel persistence and any possibly sent stroke retain the uncertain replay fence;
cancellation is never inferred after input or from a timeout.

Panel-dark acquisition uses one bounded root call containing two distinct complete helper/owner identity and raw-panel observations, separated by 25 ms. The pair retains the existing one-second allowance per observation, capped by the remaining three-second acquisition deadline; a late successful return cannot authorize the lease. The second observation must succeed before the helper reports two confirmations. A failed read or changed identity discards the pair; physical-touch cancellation, launcher success, the current visibility grant and final mutation checks remain independent authorities. Command-correlated timing separates helper-launch work and acquisition-verification work from total preparation elapsed time. The bounded private action event also marks admission, mutation-lane availability, visual readiness, protection readiness, final checks, input request/return, and terminal settlement. Final convergence still counts from the last possible mutation and retains its 2.5-second bound. At that deadline normal finalization drains any bounded periodic verification before cancelling its loop, then obtains the mandatory fresh final identity/raw-zero proof; it never substitutes a cached result. Physical touch and failure can still interrupt the periodic read and stop the exact helper.

Warm non-registering V3 actions collect their initial two-frame observation concurrently with acquisition of the existing panel-dark lease. The observation is read-only and scoped to that action; launch and input still wait for the lease. It is consumed only if ViVi remains focused, no uncertain navigation journal needs reconciliation, and the capture epoch, restart count, action/mutation generation, physical-touch fence and three-second picture age still match. A required launch cancels and joins the early observer first. Structured cancellation joins the observer before lease cleanup.

Normal `register_current` prepares the stable input window, semantic slider, two fresh agreeing frames and matching encoded watermark once after its no-touch ViVi resume. The initial reconciliation and first stroke share that exact preparation. The private identity/revision is still checked, every final input fence remains in place, and a changed fence triggers the existing bounded re-proof before any stroke. Retained activation checkpoints and uncertain navigation journals keep the original recovery path; the allowed second stroke always prepares anew.

One optional `ticket_action_timing` sample records monotonic elapsed times from phone-handler entry through admission, mutation-lane acquisition, panel readiness, capture readiness, initial proof, first input request/return, cleanup start/end and terminal settlement, plus capture/classification work. Cleanup starts immediately before final panel convergence and ends after the existing panel/capture ownership cleanup; a missing completion is not fabricated. The separate bounded `ticket_action_proof_timing` event compares the first typed picture with the accepted pair using content-free disagreement bits: state=1, identity=2, geometry=4, validity=8 and cards/selected tab=16. These use the same agreement rules as visual proof; neither identities nor validity values are logged. Both events use the command correlation through the shared private operational log. Missing phases are omitted, duplicate strokes cannot replace the first-input timestamps, and publication delay is separate from event time. Android's root `input` command exposes completion, not its first successful input-event write; request/return therefore bound the executor call and do not claim exact physical display-response time. The fixed one-frame-per-second, two-new-frame proof requirement prevents a general 500 ms action-start guarantee.

Capture and observation have one owner. Every ordinary captured picture supplies current-view recognition before it enters the bounded newest-picture encoder handoff. There is one encoder-owned in-flight bitmap and at most one pending bitmap; replacing the pending bitmap closes only that pending bitmap. The encoder retains its source through drain, or through codec release on failure. Codec setup, recovery, GPU work, output pacing and pipe writes run independently of observation. A healthy capture requests codec-only recovery; capture-generation changes invalidate current phone control state. Helpers start demand-gated, so warm holds with absent viewers do not continuously capture or encode. Explicit proof requests use the next normal one-second boundary. The private startup capture window and its protocol, helper, counters and tests are removed.

### Public ViVi Control-Code Contract

The browser opens a local numeric dialog and submits 2–8 digits through the
version-2 common member-command envelope, with the current independent phone
context. Spacetime owns membership, the two-requests-per-minute quota, admission
and the waiting intent. Pixel alone owns physical input. No page-ready event
starts preparation, and the browser sends no coordinates, keyboard events,
ADB commands or screenshot bytes.

The admitted operation claims the phone lane and panel protection, acquires its
request-scoped Accessibility soft-keyboard suppression lease, and proves the
original activated/unactivated detail's private static identity. It taps only the
freshly detected control, proves the popup/field geometry, focuses the field,
clears and enters the validated digits through one rooted InputManager batch,
and requires two fresh value-bearing visual samples before tapping the freshly
detected enabled Submit target. Accessibility does not classify Ticket content,
enter digits, navigate or submit. The configured input method stays unchanged.

If fresh proof shows the popup still open, one complete clear/re-entry/Submit
transaction may repeat once. There is no blind second Submit tap. Generated
success requires the causal Submit transition and two matching observations of
the stable generated code, digits strip and result-close badge, followed by a
matching encoded watermark. The browser must present that exact raw frame;
decorated frames, a rotating Aztec or a generic raw-ticket label cannot substitute.
The SDR copy is always prepared; exact HDR requires completed GPU/compositor
presentation and otherwise falls back to the local SDR result. No pixels leave
the requester as capture proof.

Requester capture acknowledgement, explicit close or named capture failure
releases the same root-only return-to-original-detail routine. Only the freshly
re-proved result X is a cleanup target; header X and registration controls are
never substitutes. Original static identity, fresh visual agreement, keyboard
focus clearing, restoration of software-keyboard mode and final panel protection
must all succeed. Cleanup publishes its session-bound revision without forcing
another encoded picture and cannot renew independent input authority. Ambiguous
cleanup retains the checkpoint and blocks later input. Startup and service
replacement fail closed on an unresolved keyboard ownership marker. Private
signatures cannot authorize replay after their helper epoch changes.

Each completed post-typing visual-proof wait records one bounded operational
outcome: capture availability, fixed classification or existing value-span
rejection, agreeing-pair completion and target presence. Details contain only
existing numeric/boolean fields; no digits, pixels, coordinates or signatures.
These observations neither establish input focus nor authorize Submit.

### Result Vs Cleanup

The product result and cleanup are separate decisions. ViVi control-code delivery is final once `ticket_remote` accepts requester-browser capture proof for the active request, and the browser may send that proof only after its decoded image passes the two-frame visible-paint check. Cleanup is allowed only after browser proof, explicit close acknowledgement, or a named browser-capture failure. Pixel runs the long ViVi generation job off its direct Spacetime command worker so browser-capture acknowledgements can be consumed while the phone result is held. `ticket_remote` keeps publishing that acknowledgement until Pixel reports cleanup, because a successful database write is not treated as phone receipt. Cleanup failure after accepted browser capture records attention-needed state instead of delaying, revoking, or renaming the already accepted request. A generic `raw_ticket` label or a changed rotating Aztec is never promoted into success: the result requires the causal Submit transition plus two matching probes of the stable generated code, digits strip, and result X; that freshly re-proved X is the only cleanup tap after browser acknowledgement.

Safety gates:

- The Pixel normalizes known ViVi states before automation. An already-open control-code popup is a valid submit state. A generated Aztec/result screen is never an idle-ready state; it is closed through the same root-only return-to-raw routine before a new request starts.
- The Pixel refuses only when root cannot inspect/control ViVi or raw-ticket return cannot be confirmed within the bounded routine. The old recoverable “refreshing ticket view, try again” path must not be used for known popup/result states.
- Duplicate request ids replay the cached result and do not execute the phone flow twice.
- Control-code automation is serialized by a Pixel-side mutex as well as the public queue, so overlapping requests cannot interleave physical phone actions.
- During the popup/result transition, foreground/page guards may observe and record state but must not force-stop ViVi, navigate back to Orchestrator, or run fresh reset.
- Cleanup failure records attention-needed and keeps public browser input blocked rather than exposing direct control or starting a new request.
- Active ticket sessions hold the Pixel screen awake and request a wake only if the display is non-interactive, unless touch brightness is enabled. When the screen is already interactive, public stream startup skips the wake key and relies on the wake lock, avoiding a repeated 1-2 second wake command on ordinary stopped-stream reloads. When touch brightness is enabled, touch brightness owns the screen hold and panel writes. Input remains blocked while the display is not interactive; the wake path is used to restore the live stream instead of launching recovery loops against a black/dozing screen. When all viewers detach or the stream stops, the ticket service releases this bright wake lock immediately; the brightness guard may keep the panel dim only when touch brightness is disabled.
- Foreground/page recovery remains fast during startup, recovery, control-sensitive work, and confirmed foreground violations. After the stream is live and ViVi ticket detail has been confirmed, the stable foreground check backs off to five seconds so passive viewing does not keep paying the startup/recovery guard cost.

Control-code request health reports the last request id, digit count, command owner/app/flow, last rejected command owner/app/flow/reason, status, reason, phase timings, root-observation time, phone visual state/proof time, browser-capture acknowledgement time, result-delivery time, total duration, duplicate replay count, cleanup status, and completion age. Public bridge health also reports the latest control-code relay-preparation result and duration plus browser capture fields such as capture-required, capture acknowledgement/rejection, candidate frame epoch/sequence, generated-chip proof, popup-frame rejection, and result-window-closed reason. Do not restore Pixel/phone screenshot delivery for ViVi control-code, public tap/key forwarding, browser image upload, root-hierarchy-only generated-result authority, accessibility-driven control-code entry/Submit, broad accessibility-driven navigation or clicks, software stream fallback, or weaken protected-edge blocking, foreground checks, notification lockdown, secure-window handling, or control-code cleanup verification without updating this document and the relevant tests.

## 5. Stop, Cleanup, Reconnect, And Tunnel Behavior

Stop paths:

- Explicit Stop arrives through the durable command worker and fences later starts from the same stopped demand episode.
- Service stop clears stream state, stops active capture/encoding, closes clients, disables notification lockdown, disables secure-window bypass, and clears active control-code request state. With the durable ticket service still enabled, browser Stop keeps the local service and tunnel ready but does not start ViVi or capture again until a viewer asks.
- During streaming and after a session ends while the durable ticket service remains enabled, the ticket brightness guard enforces safe dim panel brightness only when touch brightness is disabled. When touch brightness is enabled, the ticket guard parks, reports that touch brightness owns panel brightness, and does not write or restore panel brightness. Saved ticket brightness is restored only when ticket service is turned off, touch brightness is not owning the panel, or the phone is intentionally handed back to physical use.
- After explicit Stop, health should report inactive stream, zero clients, no active control-code request, and no active app-owned capture process.
- Capture cleanup retains the 150 ms reaping grace after each successful TERM/KILL pass; a pass that signals no process skips that wait. Parent-process termination, coroutine joining and verified zero-process readback still precede cold-stop acknowledgement.
- A stopped or idle stream must actively close leftover Pixel video sockets before accepting a fresh start request, and the serialized session start must return within its bounded timeout instead of hanging behind stale cleanup.
- Stopping capture clears old frame counters, frame ages, dimensions, bitrate, and helper state that would otherwise make inactive health look like it is still sending frames.
- Viewer inactivity timeout is also a non-destructive stop. It may stop capture, close clients, and block browser auto-start until a fresh viewer request arrives, but it must not schedule fresh ticket recovery, force-stop ViVi, or navigate back to Orchestrator.

Reconnect paths:

- Page reload should replace same-viewer public sockets without interrupting the shared phone stream.
- If all Pixel-side relay clients disconnect or the public relay goes idle, the service parks capture: it records detach state, stops the root hardware H.264 helper, disables protections, keeps ViVi available, and enforces dim brightness only when touch brightness is disabled. Parked capture must not start ViVi recovery loops.
- Before cached durable demand may restart an inactive Pixel session, the worker re-reads the authoritative desired-state row. A newer zero-viewer revision suppresses the stale start and refreshes the phone report, so the end of reconnect grace cannot resurrect capture with no viewer.
- The Pixel Spacetime worker keeps one coordinated command path. Its JSON subscription selects every committed pending Ticket automation row, including stream/keyframe work and `ticket_action_v3`, using the existing service identity and uncompressed text. A V3 priority consumer is independent of background/keyframe waiting, while subscription and reconnect polling still hand candidates to the same durable per-command dispatch ledger. Unacknowledged terminal results remain journaled; after acknowledgement, bounded TTL tombstones continue to own those command ids so stale pending scans can re-acknowledge them without another physical action. Only acknowledged tombstones are pruned; active, running, uncertain-registration, and unacknowledged entries cannot be silently evicted or physically replayed. Polling is reconnect/catch-up recovery and remains the sole terminal projection/acknowledgement path, not the warm command path. Start-before-keyframe ordering and the 75 ms active lane remain intact; the compact command signal and one-second desired-state read keep idle polling bounded without creating unchanged durable writes.
- Reload should replace same-viewer sockets and reach a visible frame from the active stream quickly.

Control-code cleanup paths:

- Public `ticket_remote` does not send `control_exit`, `reset_ticket`, or user tap/key commands for the request flow.
- The Pixel treats popup/result close as one mandatory root-only return-to-raw path. It must not use `FRESH_RESET`, `am force-stop`, navigation back to Orchestrator, accessibility clicks, accessibility text entry, or software/screenshot fallbacks for normal request completion.
- The cleanup path distinguishes raw ticket detail, the ticket-list card, the keyboard/input popup, generated control-code Aztec/result screen, and other known ViVi states. The healthy generated-result close uses two fresh cleanup-scoped rooted H.264 visual classifications; each exact sample has its own probe id and may request one coalesced immediate independent frame, after which the scheduler starts a new one-second period. The overall cleanup proof remains bounded and still requires two distinct consecutive raw-ticket samples. Unknown or ambiguous visual evidence fails closed; there is no ViVi hierarchy fallback. It closes the generated-result badge X using current detected bounds, then accepts only fresh visual ticket-detail proof; the ticket-header X and yellow registration control are never cleanup targets.
- Every success, failure, explicit close/expiry cancellation, and prepare/submit normalization path runs the same return-to-raw routine. For generated ViVi control-code success, that routine starts only after `ticket_remote` acknowledges requester-browser capture of the generated stream frame. Pixel-image acknowledgement is not a ViVi control-code path. A successful healthy cleanup emits `ticket_state_event(raw_ticket)` only after two agreeing fresh visual detail samples, restored keyboard/panel protection and the matching session-bound cleanup revision. A failed cleanup records attention-needed while keeping the stream available and public input blocked.
- A durable `control_exit` remains actionable after the last viewer disconnects. Pixel must close a leftover ViVi popup/result without restarting capture, then return health to the prior inactive session state; disconnect must not turn the command into an acknowledged no-op.

Ingress behavior:

- `ticket_phone_bridge` reaches the Pixel privately and example.invalid owns the only public Ticket ingress. The Pixel does not ship or supervise `cloudflared`.
- The durable orchestrator toggle controls whether `ticket_screen` may auto-start. Browser explicit Stop stops the stream session but does not turn this orchestrator toggle off.
- ViVi/Ticket state, navigation, card selection, registration geometry, public-open proof, active recovery, and control-code target geometry use rooted H.264 visual observations. The existing continuous observation stream can identify an interruption; requested probes establish mutation authority. Two distinct fresh samples must agree before a state or geometry is accepted; unknown evidence fails closed. The Ticket service has no ViVi `uiautomator dump` entry point, does not request Ticket Accessibility snapshots, and does not retain hierarchy bytes in state memory.
- Public-open and extended recovery use the same visual observation shape. A proved detail can complete readiness; a proved ticket list may supply one bounded typed target followed by a new two-frame detail proof. Registration journeys use only the registration-control target, while activated-detail and control-code recovery use only the compact registered-status target. A generic card body is not an action target. Only the separately recognized informational-notice state permits notice dismissal; login, other blockers, unreadable, ambiguous, or redesigned layouts remain fail-closed. The visual detector never stores or exports frames, OCR text, ticket content, or raw pixels; opaque identity anchors stay in private phone state.
- Public open first asks the V3 current-view detector for two agreeing fresh frames. A proved activated detail, unactivated detail, or ticket list is sufficient to keep viewing live. Stream readiness does not itself authorize navigation: the bounded recovery owner below or an explicit Ticket action must independently prove every mutation. Stream readiness does not require legacy hierarchy, the legacy Aztec-only classifier, Back geometry, control-button geometry, navigation, or any phone mutation. Login, unrecognized blockers, unknown, and conflicting results remain fail-closed. The explicit Ticket actions retain their stricter mutation geometry and terminal-proof contracts. The top-right header button is not a control-code cleanup target.
- Public `ticket_remote` must restart its phone reconnect loop whenever a new authenticated video viewer arrives and the relay is desired but not actively reconnecting. A stale desired state after phone reboot must not leave the public page waiting forever for the phone bridge.
- `ticket_phone_bridge` must not expose stale ADB forwards after reboot. It waits for `sys.boot_completed=1`, proves Pixel `/api/v1/health` over the forwarded port, and kills/recreates the local proxy when health probes fail or turn into EOF.
- `ticket_remote` clears cached config and cached frame state when the phone bridge disconnects. A newly opened browser video socket must not receive an old pre-reboot config unless the phone is currently connected and the config is fresh.
- The public server serves the current ticket app HTML for any non-reserved GET path. `/api/...`, `/static/...`, and `/admin...` remain strict/reserved.

The ticket component still follows the stack-wide operation model in [Pixel Stack Architecture](PIXEL_STACK_ARCHITECTURE.md): `redeploy_component ticket_screen` refreshes the Pixel-side ticket surface, while public bridge/page deploys are separate.

For `example.invalid`, the configured Ticket authentication mode validates membership. The browser talks to `ticket_remote` for media and directly to Spacetime for commands; the private bridge carries phone media. Cloudflare Access is a configured fallback, not a second command owner. Public socket identity should be visible in `ticket_remote` health, and the relay identity/page version should also be visible in Pixel `streamPipeline` health.

All authenticated linked viewers may receive the live video stream at the same time. There is no public private-control mode: viewers cannot claim the phone, tap the stream, or type into ViVi directly. A control-code requester receives only their private generated result, while other viewers continue seeing the shared raw ticket stream and may briefly see the real phone automate the request. A viewer reload or decoder reset must not restart or starve the shared phone stream for other authenticated viewers.

### Automatic interruption recovery

During startup or an active stream, two fresh agreeing observations of a recognized interruption can begin recovery immediately. Recovery consumes the existing observation stream and capture cadence; it adds no polling service and never wakes an idle phone. Source capture time, advancing captures and the current capture generation establish freshness, not receipt time or repeated frames. Informational notices require their own structural classification and unambiguous close bounds, separate from control-code, login, payment, consent and unknown surfaces.

Enabled readiness monitoring also admits bounded background recovery when Android is already interactive in touch-brightness panel sleep. It reuses the existing monitor cadence, shared mutation lane, persisted recovery episode and panel-dark lease. Ordinary rooted monitoring remains one sample. The existing salted private recovery invocation instead acquires exactly two independent full-action samples before any encoder is constructed, closes each frame before the next acquisition, and retains the existing 100 ms separation. Both probe IDs are reserved before launch. Exactly two ordered records must prove per-sample freshness at native completion; their original capture timestamps remain unchanged and the second/newest frame must still be within three seconds at receipt and input. Each complete pair owns its own agreement check: partial batches fail, mismatched batches never bridge, and no leftover sample survives into another invocation. Fixed display geometry and one scoped source generation remain mandatory; no sample enters public control readiness or media delivery. The original five-second proof budget and bounded helper cleanup remain unchanged. This path never starts a Ticket session, changes `streamActive`, acquires a screen wake hold or extends page warmth. A viewer/start request preempts it and joins protected cleanup before acquiring capture ownership. Missing/disabled panel protection, a physical visibility grant/contact, cold mode, competing work or a retained action journal prevents admission. Outside the valid-current navigation supersession below, uncertain recovery effects retain their typed settlement rules without another dispatch. Success is retained only after non-cancellable panel convergence, exact helper shutdown and secure-capture release. Cleanup failure cannot publish ready. Fixed categorical probe failures use centralized operational events without pixels, anchors or arbitrary helper text.

Navigation waits retain the same physical dispatch while observing unchanged predecessor and transient unknown frames until the bounded successor deadline. They never repeat a tap to accelerate convergence. An interrupted active capture receives the same absolute recovery budget whether detected at the initial or convergence boundary; extending a wait does not renew that budget or reset a same-source candidate.

Visual bounds and gesture limits use the same current full-display dimensions and crop as capture, including navigation, registration and control-code targets. The shared visual-navigation tap publishes only its root-call success, numeric exit code, duration and screen tap coordinates through the existing private operational event owner. This distinguishes a failed input call or wrong screen target from an unproved visual successor without storing commands, ticket content or helper output. A successful root call still requires independent successor proof.

Retained uncertain navigation blocks readiness and new Ticket, account, control-code and standalone input even after its terminal result is acknowledged and the action journal is retired. Failed observation, cancellation or finalization writes preserve that uncertainty until the existing protected current-ticket reconciliation succeeds. A failed transfer to the recovery record keeps account and control-code owners blocked through the original uncertain action journal. The existing exact register-current exception applies to a pending recovery record alone, never to retained external uncertainty or interrupted navigation.

Home routing uses the selected orange Home glyph and all three separate neutral peer glyphs before interpreting the changing public body. Coarse popup/login color matches, ticket/result graphics and Search-button slider matches cannot override that route or grant registration authority. The only Home target is the actually detected Tickets glyph. Independently proved informational notices with an exact close X retain precedence, even when the body resembles a coarse result or login; a scrimmed or covered navigation bar cannot prove Home. Login, input and generated-result views without Home navigation retain their existing blockers. Every navigation still requires the existing fresh agreeing probes, action owner and successor proof.

Requested visual consensus requires increasing positive probe IDs and capture timestamps inside one positive capture generation. A replacement capture source must provide its own two agreeing samples even when an armed startup fallback does not increment the restart counter; matching pictures from separate sources cannot authorize input.

The phone owns one persisted recovery episode inside the shared phone-mutation lane. Each episode allows at most two distinct notice dismissals, four navigation taps and one app-data-preserving ViVi restart, within the existing observation deadlines. Each effect is journaled before dispatch and followed by fresh successor proof; an uncertain effect is reconciled without replay. Frames, reconnects and process restarts do not reset its budget. Existing requests clear notices inside their current action owner and retain their requested destination. Recovery yields to physical touch at every mutation boundary and cannot interfere with registration, control-code or account operations, their cleanup, or unresolved dispatch checkpoints. Restart requires those owners and checkpoints to be clear.

Autonomous viewing and monitoring recovery accept a properly recognized unused or activated detail whose displayed date range covers today in Europe/Riga, inclusive. The existing reader evaluates the unique complete numeric date pair once in the private capture helper; only the nullable verdict, evaluated Riga day and opaque card identity leave that helper. Full consensus includes the verdict/day, so midnight cannot reuse a previous-day acceptance. Ordinary fast frames remain glyph-free. Monitoring retains only the actual full observation and its original capture time/generation/day; fast frames cannot renew its evidence. Viewing suppresses repeated failed observations for fifteen seconds, not the whole Riga day; a successfully proved unchanged detail stays deduplicated until its identity or Riga day changes.

Foreground and background admission may reopen an allowlisted transient failed episode only when it attempted no notice, navigation or restart and retains no selected target, pending effect or interrupted navigation. External action, activation, control-code and account journals must be clear. Before replacing the failed owner, the current panel lease must prove safe final convergence and exact shutdown, then a new lease and fresh full observation prepare the recovery. A cleanup failure, corrupt journal, exhausted budget or any possibly dispatched recovery effect remains blocked; rechecks never reset its counters or authorize replay. An explicit action with unproved navigation first commits and reads back a non-rearmable recovery attention reason before its terminal journal can be published or retired. An empty acknowledged action journal therefore cannot silently permit automatic repetition of its uncertain tap; existing attention reasons are preserved.

Panel cleanup can outlast the three-second picture lifetime. Autonomous completion therefore obtains a fresh stable full proof of the same chosen detail after panel convergence, with the capture owner still held. Background capture release follows that proof, then the unchanged input/source/touch fences and freshness are checked again. The fresh final observation becomes the result and baseline; cleanup never renews an old picture. Observation-only failure leaves a retained uncertain navigation record verbatim, while existing session status and operational events carry the failure reason.

After confirmed recovery-owner cleanup, public control state discards its last protected busy observation and registration evidence. It publishes unknown and not ready, preserving remaining-owner busy state and any pending-recovery restriction, then requests a fresh observation only when the existing stream is active. Failed cleanup cannot release that state. This prevents a final protected capture from leaving viewing controls permanently busy when no later frame arrives; it does not invent readiness or wake an idle phone.

A valid current ticket stays open regardless of the old remembered identity. A proved expired or future detail may return to the list and select an unused card whose range covers today; unknown/ambiguous dates stop unproved without input. An unresolved recovery navigation may instead be superseded after two fresh agreeing valid-current full proofs, unchanged input/capture/touch authority and safe finalization. One atomic private save archives the exact prior episode as `TicketSupersededRecovery` with `SUPERSEDED` disposition and establishes the current baseline; it does not claim the earlier dispatch succeeded. Failed finalization or archive commit/readback retains the old replay fence. Explicit commanded destinations, exact registration input identity and exact idle-refresh restoration retain their own contracts. Recovery never registers a ticket. Exhausted budgets, ambiguous targets and unproved successors still need attention, reported through existing fixed status and private operational logging without ticket pixels or credentials.

ViVi recovery launches `com.pv.vivi/.MainActivity` through the normal app intent and a root `am start` fallback. The fallback is required for post-reboot recovery because Android may leave Messages, Orchestrator, or another app in foreground while the ticket service is already ready.

ViVi reauthentication is an explicit owner action. The admin side saves one plaintext email/password pair and opaque revision for the configured Ticket/backend pair in a private database table. A caller-filtered owner view returns those cleartext values only to a currently active owner; a service-only view returns the matching row only while an exact pending or running reauthentication command exists. Public state contains configuration/revision and sanitized attempt metadata only. Plaintext storage is a deliberate operator trust boundary: database operators and backups can contain the credential. Saving is separate from reauthentication, and stale admin tabs are rejected by the loaded revision. Version 3 is the standard, app-data-preserving account switch: it uses ViVi's own in-app sign-out and then enters the saved credentials. Version 4 is the same non-destructive sign-out/sign-in operation with an explicit post-login latest-ticket fallback. Version 1 remains the older prove-or-login compatibility mode. A separate, deliberately destructive version-2 full-reset request clears `com.pv.vivi` exactly once before opening it and continuing through the same login flow. The four modes require distinct `vivi-logout-login-`, `vivi-logout-redetect-login-`, `vivi-reauth-`, and `vivi-full-reset-` request namespaces with a non-empty unique suffix. No mode may accept another mode's namespace or fall back to app-data clearing. Preserving app data is required because ViVi binds the account to its local app/device identity; erasing it can make otherwise valid credentials require an external device-link reset. The normal rooted H.264 stream deliberately remains live during any action, so authenticated viewers can see the phone automation; this is the chosen product behavior, not a privacy curtain or a separate private stream. If the action itself had to start that stream and no viewer ever attaches, terminal action cleanup gives it the same 90-second warm window as a browser disconnect, then parks only that exact session generation. A viewer, a replacement session, or any active stream-start, control-code, Ticket-action, or reauthentication owner prevents the cleanup; inherited streams are never claimed by this action-only lease.

After opening ViVi, Pixel ignores transient unknown launch frames for up to the bounded login deadline and requires two distinct agreeing rooted visual proofs. Version 1 and version 2 retain their existing bounded prove-or-login behavior, and version 3 retains its exact-return behavior unchanged. Preflight and post-submit sign-in proof in every mode can use the independent lower-tab result when the dynamic body remains unrecognized, but an explicit login, ticket detail, popup, or generated-result blocker keeps its primary precedence and is never overridden by tab pixels behind it. Versions 3 and 4 prove their ordinary starting route only from the fixed four-icon lower navigation: exactly one Home, Tickets, Profile, or Menu icon must be orange while the other three independently remain neutral. Dynamic news, ticket, account, and header content never participates. A ticket detail has no lower navigation, so either mode may leave it only through the freshly detected top-right close geometry, with its one tap journaled before dispatch; the following picture must freshly prove the lower navigation before Profile may be selected. The live Latvian Profile semantic label is exact `user`, and every subsequent account mutation is preceded by a fresh selected-Profile visual proof. Pixel accepts the observed direct account screen or the one exact unlabeled account-controls button, performs at most one journaled scroll, and selects only one exact `Iziet` button while simultaneously requiring the distinct `Dzēst kontu` button below it as a rejection guard. Those three post-scroll full-display anchors keep exact horizontal coordinates and allow at most two pixels of vertical Accessibility rounding, with at most one pixel of height variance; their labels, classes, direct-node selection, uniqueness, order, and non-overlap remain exact. It never clicks a parent, partial label, guessed coordinate, system Back, or account-delete control. An exact initial login skips sign-out and continues directly. Device-link, login blockers, or an unproved route stop versions 3 and 4 before any recovery force-stop or other phone mutation.

The older version-1 safe mode alone may use the existing exact initial `DEVICE_LINK` refresh: one journaled, app-data-preserving `am force-stop --user 0` plus relaunch while the same mutation lane and panel-dark lease remain held. Pixel then takes a new stable visual proof and performs exactly one reclassification. Full reset never uses this refresh, and a device-link surface produced after credential submission is never refreshed or retried. A proven legacy light or current dark login continues to the saved credentials. Pixel then uses a purpose-built Accessibility selector for exactly one email field above exactly one password field. The current Flutter-compatible selector admits a non-editable node only when it is an enabled, bounded, clickable and focusable exact `android.widget.EditText`; all other non-editable shapes fail closed. Each field is activated first, then reselected from a fresh Accessibility tree after Flutter focus recomposition before its single Android `ACTION_SET_TEXT`; one bounded 150-millisecond settling interval remains after each write. The selector can wait through transient trees and admits an enabled, bounded, clickable, focusable exact `android.widget.EditText` when Android temporarily marks it non-visible, but duplicate or ambiguous inputs still fail closed. Credential values are never passed through shell input, clipboard state, command payloads, logs, health, screenshots metadata, fixtures, or support bundles. Pixel waits for the exact visible `IEIET` button itself to become enabled and clickable, clicks that unique target once, and then only observes; an enabled page-level ancestor cannot stand in for a disabled submit button. It does not retry an app-data clear, route tap, scroll, field write, or submit. A durable local journal records the exact mode and fences the ViVi launch, optional one-time clear, legacy device-link refresh, detail close, Profile selection, account-controls selection, scroll, exact logout, both credential writes, submit, original-ticket restoration, and version-4 fallback navigation. A process restart or ambiguous return therefore cannot repeat any possibly dispatched action, and duplicate delivery replays only a retained terminal result for the same request, credential revision, and exact mode. Reuse of a request ID with any different revision or mode fails before credentials are fetched or phone state is changed.

Success requires fresh rooted visual proof of a signed-in ViVi surface plus a positive encoded-frame watermark produced after that proof. Version 4 first accepts the exact retained pre-login ticket when it can be restored safely. Otherwise it remains inside the same reauthentication ownership and runs the established view-only latest-ticket route: a fresh unique latest unactivated card may open through its registration control, but no slider, activation gesture, nested Ticket action, or app-data clear is permitted. The selected card identity must be carried across a fresh list-to-unactivated-detail transition and a new encoded watermark before `saved_credentials_latest_ticket_redetected` succeeds. A wrong post-login detail may be closed once, then Tickets must be proved before fallback continues. Only a fresh owned Single-use-empty to Time-empty transition with the existing strict two-tab geometry and a positive watermark may succeed as `saved_credentials_no_ticket_proven`. Unknown, ambiguous, or dispatch-uncertain outcomes end as `needs_attention` and are never replayed. Additional verification, device linking, profile selection, CAPTCHA, onboarding, and unrecognized login surfaces also end as `needs_attention`; rejected credentials fail with a fixed, sanitized reason. The Pixel publishes `running` before the first physical boundary and publishes the terminal attempt through `ticketremote_update_vivi_reauth_attempt` before acknowledging the command. A publication failure leaves the command pending, while the durable phone journal prevents replay after any possibly dispatched mutation. Health reports support, status, phase, fixed reason, whether a credential revision was observed for the last request, and completion age only; current configuration authority remains the database projection. The older implicit env-file loader and its shell/clipboard entry path were removed from the Ticket runtime; `/data/local/pixel-stack/conf/apps/ticket-screen-vivi-login.env` is no longer read by Ticket automation.

Command-started capture cleanup owns only the exact cold session generation
admitted by that action. After terminal panel convergence, zero-client capture
gets the existing 90-second grace. A viewer cancels cleanup, a temporary action
owner defers it, and a replacement or inherited session cannot be stopped by
that lease. The inactivity timer obeys the same ownership fence.

ViVi ticket-list recovery is date-aware. It parses visible time-ticket cards, ignores expired cards, prefers a card valid on the current date with the latest end date, and only chooses the soonest upcoming card when no current card exists. New-registration journeys open the selected ticket through its detected yellow `Reģistrēt biļeti` control. Activated-detail and control-code journeys require that same resolved card to expose one unambiguous compact registered-status target. Generic parent-card bounds are identity evidence only and are never tapped. Every activated journey must end in a fresh `TICKET_DETAIL` proof with the Aztec graphic; if the required typed target is absent or duplicated, the operation fails closed. Upcoming-card selection is surfaced as a warning-style recovery action (`open_upcoming_time_ticket_card`) in health events. The old first-visible-card rule is not valid for time tickets, because an expired cached card can appear above the fresh purchased ticket.

Public verification needs both the authenticated Brave picture and matching
current Pixel/relay evidence: an admitted stream, valid configured source,
connected delivery path and conservatively fresh `LIVE_FRESH` picture within
three seconds. Current view and input readiness remain separate observations.
A screenshot cannot override degraded health or authorize input. Record a
picture/health disagreement explicitly rather than calling it a complete pass.

## 6. Health Counters, Events, And Measurement Caveats

The ticket session state machine uses bounded user-visible states: `starting`, `live`, `control_transition`, `control_exit`, `soft_recovery`, `needs_attention`, and `stopped`. Public pages should present control-code request progress separately from the stream state as `queued`, `running`, `succeeded`, `failed`, `expired`, or `closed`. Active transition states have a one-second budget. If the stream is active, recovery is not running, and ViVi is already on ticket detail, health reports `live` rather than staying stuck in `recovering`.

Important health surfaces:

- `serviceReadiness`: durable ticket-service toggle state, last ensure result and age, local ticket server reachability, tunnel readiness, and component status.
- `streamPipeline`: clients, configured/running state, frame envelope, stream epoch, frame sequence, quality profile, configured size/bitrate, recent frame/keyframe byte sizes, estimated send bitrate, encoded/sent/keyframe counts, dropped frames, slow writes, closed slow clients, replaced clients, and secure-window bypass state.
- `streamVerdict` and `visibleFrame`: the fast public-health verdict and recent rooted frame age; public media authority requires conservative `LIVE_FRESH` age within the three-second bound; phone-input readiness is separate.
- `rootCapture`: support, active state, size, bitrate, fixed one-FPS media target, frame counts, restart counts, restart reasons, last restart age, and suppressed restart requests. The legacy `ffmpeg` health object, if present, reports removed/unavailable only.
- `hardwareH264`: root capture availability and active state for the current production capture path, including fixed one-FPS media cadence, `frameDependencyMode=all_intra`, deadline misses/skipped ticks, current interval, complete-frame liveness, and the count of rejected unexpected deltas. Public verification requires `hardwareH264.active=true` and `hardwareH264.state=active`; configuration and health prove the intended media contract, while physical freshness, thermal, memory, and browser paint still require device-matrix verification.
- `startupTrace`: the latest public stream startup timeline. The public relay trace follows authenticated prewarm, video socket open, Spacetime command write/dispatch, phone config/health/ticket-state events, first relay keyframe receipt, first successful viewer-writer keyframe/frame, and browser first-rendered-frame. Browser navigation, decoder configuration, first decode, and first canvas draw also carry the browser's source epoch and monotonic-performance timestamps. The phase `at` and `elapsedMillis` fields intentionally remain server receipt time; browser-performance deltas, Pixel-uptime deltas, and server-receipt deltas are evaluated within their own clock domains and are never subtracted across clocks. A private video socket may make the serialized immediate local session request before the durable start command reaches Pixel, so the trace preserves that actual causal order and never backdates command receipt. Correlation refresh is passive and never cancels or restarts a media connection. In the rare overlap where navigation B replaces A while A's private handshake is already in flight, media still proceeds, but B's Pixel segment may remain incomplete until the next normal private connection. Required Pixel startup markers transfer through a fixed-capacity, five-minute in-memory retained lane whose background sender cannot delay command handling; the newest startup replaces older retained startup generations, a worker reconnect returns undelivered messages to the phone outbox, and latest-ticket final markers retain their prior higher-priority identity. That capacity applies only to startup diagnostics: functional ticket-state and control/RS result, progress, and cleanup messages retain their existing TTL-based retry semantics independently and are delivered first; startup diagnostics never displace them. The Pixel trace follows phone session start, wake phases, ticket-ready proof, root H.264 start, config send, keyframe request, first encoded keyframe, and first visible frame sent. Both traces expose phase durations, the last phase, completion, and whether the 5-second public-open target was exceeded.
- `brightnessGuard`: active state, safe target percent, current display/panel values, last enforcement age, failure count, last reason, and message. A parked message means touch brightness currently owns panel brightness.
- `actionPanelDarkLease`: current action owner, active/age state, last independent zero-confirmation age, cumulative failure count, latest safe failure token, physical-touch preemption, and release reason. No panel path, raw command, pixels, coordinates, or touch details are published.
- `controlCodeRequest`: active state, last request id, digit count, command owner/app/flow, last rejected command envelope/reason, status, reason, total duration, phone phase timings, root-observation time, visual-marker time, result-delivery time, marker delivery state, duplicate result replay count, cleanup state, and completion age.
- `pixelTicketStateEvent`: latest Pixel-authoritative ticket state event, event sequence, request id, stream epoch, frame sequence, minimum frame sequence, reason, and age. Public/database/browser state should mirror this event stream and ignore stale lower-sequence events.
- `ticketState`: current bounded state, state age, last reason, over-one-second transition detail, and ViVi hard-reset count/reason.
- `viviState`: fresh Pixel app-state proof with state, source, reason, and observation age. Current viewing can accept a visually proved ticket detail or list; mutation targets require their own stricter proof. Stale memory or unknown/conflicting observations grant no action.
- `automation`: root-only automation mode, root-readiness result/age, and redacted ViVi login recovery status. It may report that login credentials are configured and the last login status/reason; it must not expose the login email or password.
- `loading`: most recent browser loading completion and over-budget phase/duration.
- Public relay `page`: latest HTML version, cache policy, and last client page version. Pixel health has no page/bootstrap/cache fields.
- `recentEvents`: server-side lifecycle, recovery, client, and input events.
- `recentClientTelemetry`: browser-side startup, media decode, visible-frame, watchdog, and socket events.
- Public relay `/api/v1/health.controlKeyframes`: historical keyframe-pulse counters plus sent cached keyframes, phone keyframe requests, and last pulse age. New control-code requests must not reintroduce controller-only video ownership.
- Browser `window.ticketStreamDebug.controlCodeCapture`: latest control-code frame-proof state, including marker age, candidate frame epoch/sequence, accepted or rejected reason, and keyframe retry count. This is requester-side display evidence and the normal ViVi result authority after Pixel's generated-state marker.
- Public relay `/api/v1/health.spacetime`: ticket-only SpacetimeDB call counts, errors, slow calls, snapshot/member cache hits and misses, presence throttling, compact phone-health writes, skipped stable phone-health writes, and the latest phone-health compaction result.
- Public relay `/api/v1/health.telemetry`: client-log counts, server-side suppression counts, aggregate log counts, state-broadcast counts, and state-broadcast suppressions. These counters prove whether public UI diagnostics are calm without removing important error/input/loading events.

SpacetimeDB is the source of truth for ticket membership, browser presence, control requests, and current compact phone state. The old public control-ownership/socket flow is not part of the browser product. `ticket_remote` keeps a short in-process read cache for non-mutating health and media setup, plus the requester-only rendered result. Pixel health is stored in SpacetimeDB as a compact material summary and is written only when that summary changes or a keepalive interval passes; the full current phone diagnostics stay in `ticket_remote` process health for operations. Compact phone health must preserve the root-derived fields needed by public verification: `streamVerdict`, `visibleFrame`, `ticketState`, `viviState`, and `hardwareH264`.

Admin-scheduled latest-ticket re-detection uses a private one-shot SpacetimeDB schedule rather than a web-process timer or Android alarm. The admin submits native date and time fields that `ticket_remote` resolves in the configured Pixel IANA time zone, currently `Europe/Riga`, before storing the absolute UTC instant. Only one future schedule may be pending for a ticket/backend; replacement and cancellation are transactional and guarded by the schedule ID. At the due instant, the internal scheduled reducer emits `ticket_action_v3` with target `redetect_latest`. Pixel consumes it through the same subscription-first dispatch ledger and visual executor as immediate actions; the durable action journal and terminal projection preserve recovery across service or phone restarts without a second navigation tap. `tickets_single_use_empty` remains only an intermediate left-tab state with one proved Time-tickets target, and `tickets_time_empty` is a distinct right-tab state with one proved Single-use target. A cycle already on Time-tickets first journals and taps back to Single-use; if that tab is empty, it journals and taps forward again. A remembered Time-tickets selection reached from Home follows the same reverse-then-forward proof. An old activated card with no registration control may also leave a nonempty tab list; two agreeing list observations with proved inner-tab and bottom Tickets chrome permit only a journaled opposite-tab tap for redetection, never a card tap. The return to Time-tickets is bounded; if the nonempty list still lacks a proved eligible registration, it stops for attention rather than claiming absence. Either owned tab transition may instead reveal a non-empty ticket list and resume ordinary latest-card discovery. Only two new agreeing `tickets_time_empty` frames reached directly from a fresh, owned `tickets_single_use_empty` transition can report that nothing was found. That expected negative result is published as `failed` with reason `ticket_action_latest_not_detected`, public view `unknown`, and a positive encoded-frame watermark; it never claims `latest_unactivated`. Like a successful visual proof, this negative proof is journaled only after safe panel-lease finalization and after its watermark and generation are revalidated. Any missing tab selection, conflicting geometry, stale frame, unsafe finalization, or unknown state fails closed instead. Expired commands are never started. Schedule and outcome rows are private and reach only the authenticated admin surface through the service projection; member/public state does not expose them.

The unattended repository health monitor verifies that the current CLI login matches its configured public operator identity before SQL and stores no authentication token. Its complete configuration uses an exact schema and rejects missing, extra, mistyped, unsafe, duplicate, or non-finite values before probing. Each query is accepted only with its exact columns and strict value types. Pixel live and idle health have explicit required typed fields; an incomplete report fails the Pixel surface before any derived stream verdict. A healthy idle result additionally requires matching idle/stopped session and ticket state, inactive-but-available hardware capture, no failed or blocked recovery, and a successfully collected, strictly typed Ticket lifecycle summary. Exact Ticket start/stop shell owners, the packaged native executable with those original basename dispatch arguments, and linked command-reading helpers become stuck after 60 seconds; an exact helper reparented to init remains detectable. The monitor saves only their counts and oldest age, never command arguments, and reports `pixel_ticket_lifecycle_stuck`. Failed Spacetime or Pixel collection stays unknown and must not generate secondary live/idle, portrait, frame, capture, pipeline, or ticket-state findings. Persisted states, including Docker and ADB status, use per-field enum maps and fixed fallbacks rather than a shared generic token rule.

Host and Pixel resource summaries are bounded allow-lists: host uptime, memory, root disk and configured-container CPU/memory/process counts; Pixel battery, thermal status, RAM and data-disk usage. Every collected resource has a strictly validated warning and failure threshold. Warnings preserve an otherwise healthy verdict, while failure crossings add a specific degraded finding; unavailable primary host or Pixel state suppresses derived resource findings. Command output is continuously drained and remains within the fixed per-stream ceiling after decoding. Raw CLI output, full status payloads, ticket content, private identifiers, secrets, and unrelated container or device data are excluded from saved reports. Latest state and compact degraded summaries are written atomically with user-readable modes. Compact monitor-only evidence is capped by configured count; legacy directories and evidence with operator-added files are outside automatic pruning.

Durable product context for incidents flows through the private `operationallog_event` table in `operational-logging-prod`, not local files or a Ticket-local log table. Pixel publishes bounded `ticket_trace_event` diagnostics for ticket reselect, ticket-card choice, control-code queue/run/result/cleanup, and stream-health transitions through `operationallog_append_ticket_event`. Durable trace strings are fixed allowlisted states; detail is numeric/boolean only. Pixel sends only valid flat scalar JSON up to 1,024 UTF-8 bytes; invalid, nested, or oversized detail falls back to `{}` instead of being byte-truncated. Raw viewer/correlation identifiers, malformed phone-message content, exception text, and arbitrary helper output are not stored; identifiers needed for matching are represented by a short one-way hash, while failures and rejected inputs use fixed categories and lengths. `ticket_remote` exposes only sanitized admin summaries; raw control-code digits, screenshots, tokens, private URLs, paths, UI text, and full health payloads must not appear in public/member/admin responses. Ticket membership, commands, control requests, and current phone state remain in `ticket-remote-prod-v3`.

An ambiguous visual navigation target records only bounded recognized-card, latest-card, registration-target, activated-target and eligible-card counts, plus fixed screen/detail-validity verdicts. Background proof failure records the last bounded wait's attempted helper invocations (`count`), usable frame samples (`private_samples`), elapsed time and existing timeout budget. Incomplete batches fail as missing proof; differing completed pairs remain disagreement, and zero-sample timeout is distinct from a returned missing batch. These failure diagnostics use the existing private operational owner; they expose no ticket identity, validity dates, text, pixels or target bounds and grant no navigation authority.

The Pixel direct worker reuses its authenticated Ticket identity for logging but selects the bounded `OPERATIONAL_LOGGING_DATABASE` separately. An invalid logging database name disables only diagnostics; Ticket state and control continue using their own validated database. Logging enters a 64-event, drop-oldest queue held only in process memory and is uploaded by a separate worker with a dedicated 1.5-second connection/read timeout. A full queue, cloud outage, upload failure, worker restart, or shutdown may discard diagnostics but can never wait in front of Ticket polling, command handling, acknowledgement, or phone-state publication. Shutdown cancels the upload worker and the queue creates no file, database, cache, or backup on the phone.

Public status UI should be calm. The scroll-menu status line is a derived presentation state, not a raw health log: repeated equivalent states are debounced, lower-priority phone/health messages do not overwrite the current live stream or active code-request state, and the browser counts down the private result locally instead of requiring per-second server state broadcasts. Noisy browser telemetry such as frame received/drawn and repeated loading phases should be sampled or summarized; page boot, over-budget loading, decode errors, code-request changes, and hard failures remain immediate.

When authentication blocks verification, preserve the existing Brave profile and report the specific blocker. Do not export credentials, clear stored sessions or substitute an unauthenticated page for member acceptance.

Known caveats:

- The current public production path is rooted hardware `MediaCodec` H.264 from the phone, carried to browsers as latest-frame H.264 over the authenticated `ticket_remote` video WebSocket.
- WebRTC, PNG streaming, AV1, FFmpeg software paths, browser image upload, Pixel/phone ViVi control-code screenshot transfer, temporary virtual-input devices, and broad accessibility-driven ticket navigation are historical or diagnostic-only. Normal ViVi control-code entry uses a request-scoped Accessibility soft-keyboard suppression mode plus one rooted Android InputManager key-event batch; rooted H.264 proves the entered value twice, and a separate root tap submits it.
- Public Cloudflare timing requires authenticated access; unauthenticated redirects are only tunnel reachability evidence.
- The strict freshness lane intentionally has no degraded admission fallback in this release. If calibrated one-way source age remains above 3 seconds, the relay holds the last good picture instead of admitting late media, so a persistently high-delay connection can preserve continuity while not visibly advancing. JIT demand, latest-only fanout, and proof bypass improve recovery around spikes and loss, but do not make a physically late frame fresh.
- Reports can preserve dated measurements, but architecture updates should describe the stable behavior after changes land.

## Pure-state owners

The existing Kotlin/Java owners directly decide storage, health, artifact
admission, supervisor/backoff, cleanup calendar/metadata, brightness/redeploy,
telemetry, command inbox/expiry/results, capture admission/cadence/recovery,
activation checkpoints and action/control journals/evidence/publication.
They retain their typed schemas, private paths, locks, clocks, cancellation,
persistence/readback, rollback and physical/network effect positions. Internal
JSON/JNI policy dispatch and the visual JNI library are removed; the existing
JSON library still admits real wire data at its bounded trust boundary.

Malformed command/action/proof identities fail closed. Retired navigation
targets remain denied while valid historical terminal settlement stays readable.
Current context, input/focus/touch/capture identity, freshness, ambiguity,
checkpoint, dark-panel lease and acknowledgement fences remain action authority.
The public detail/registration/code-result protocols and generated-artifact
identities are unchanged. `app_process` loads the existing product APK classes
without extracting or naming a native library; no new process/framework is added.

Current unit checks exercise these owners directly. Original/current-native
migration comparisons stay private instead of being regenerated from Git during
ordinary checks. Installed root runtime/media/visual fixtures preserve their
real assertions, date-salt persistence, process-identity invalidation and measured
cold/p95/CPU values; Java and platform heap measurements are distinguished.
A JVM pass does not prove Android packaging, rooted capture, HDR, calibrated
hardware or a physical action. The separate root/local CLI replacements and
full Rust package retirement remain gated on their own accepted cutovers.

Removed release diaries and measurements are recoverable through
[the history index](../../../docs/archive/README.md). Keep current contracts here
and unresolved product acceptance limits in
[CURRENT.md](../../../workloads/ticket-remote/CURRENT.md), under Verification Boundaries.
