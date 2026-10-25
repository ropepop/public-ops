# Ticket Remote

Public manager for `example.invalid`.

Start with [CURRENT.md](./CURRENT.md). That is the live Ticket product map: open the signed-in page, get a live picture, swipe the oval, open a fresh unused ticket, or request a control code.

For agent rules and live-page proof, use [AGENTS.md](./AGENTS.md). For start, stop, and health, use the [Ticket runbook](../../docs/runbooks/MODULE_TICKET_REMOTE.md).

The service checks Ticket membership and relays the phone stream to signed-in browsers. Authenticated browsers write bounded Ticket actions directly to SpacetimeDB; the Pixel visually executes those durable rows. Browsers never receive direct phone control.

## Train check-in and viewer privacy

The voluntary check-in above ticket actions is independent of ViVi registration.
Spacetime stores each account's latest direction and carriage for two hours,
marks it inactive after forty minutes, and provides anonymous grouped summaries.
A report may omit its direction and carriage, or specify a direction without a
carriage. Changing details preserves its times; explicit renewal starts a fresh
forty-minute active window and two-hour history window. Early check-out preserves
the history deadline. Every accepted action advances the account revision, so a
delayed action cannot overwrite a newer one. The existing scheduled policy
boundary owns expiry, so pages do not poll.
The 48px bar stays above the mobile menu without moving the stream or existing
menu entries. A first tap on either mirrored direction area checks in with that
direction and an unspecified carriage; the carriage grid is one target that
checks in with both details unspecified. Later taps open management without
renewing or changing the report. A separate disclosure and the existing lower
menu entry open the same panel without checking in. Saving, confirmation and
connection errors appear above the bar without automatically opening it.
The nonmodal panel grows upward to its full content height, with all choices
and actions shown together and no internal scrolling. Opening reveals the panel;
only unusually short screens need ordinary page scrolling. Direction and
optional carriage changes save immediately, one at a time; changing or clearing
direction clears carriage in the same write. The header switches between
Directions and Carriages, remembered until reload. Unknown direction has a
separate badge; unknown carriage has a separate grid column. Exact accessible
counts include these buckets, and each account contributes once. These are
voluntary reports, not passenger counts or ViVi ticket registration.
Closing, Escape and outside gestures dismiss only the panel. Pending or uncertain
actions survive reopening, with an explicit retry retaining its original identity;
newer account state is never overwritten by an old selection. Loading or
disconnected counts show dashes and writes wait for the connection. The v2 views
include unknown details; older views hide partial groups and mark partial own
reports as requiring a refresh. Older check-in and check-out writes require a
page refresh; the server notice claim remains available for older clients.

Viewer rows and raw stream reports are private. `ticketremote_privileged_viewers`
is restricted to current owners/admins and registered services; ordinary members
receive the minimal `ticketremote_member_stream_state` cold-restart view.
The sidecar and Pixel use `ticketremote_service_stream_desired_state`; the sidecar
also uses `ticketremote_service_phone_current_report`. The detailed HTTP health
route requires admin access. Internal presence and stream-demand behavior remain
unchanged. `make checkin-test` verifies real database privacy, migration, timing,
retry and revocation behavior plus the synthetic mobile browser journeys.

## Local Development

```bash
make test
make spacetime-build
make web-client-build
```

The server runs from `cmd/ticket-remote/` and `internal/` using pinned Go 1.26.10.
`make build` writes the native executable to
`bin/ticket-remote`; `make test` exercises it along with the browser, database and
private TypeScript SDK sidecar checks. Its unpruned generated bindings remain
inside `spacetime-sidecar/`; public browser bindings keep their existing pruning.
The database producer is the TypeScript package in `spacetimedb/`.
`make spacetime-test` checks its types, and `make spacetime-build` writes
`spacetimedb/dist/bundle.js`. Both binding generators use that same built bundle.
Feature journeys retain their existing commands and private fixtures.
The existing deployment owner builds the Linux program on the active development
machine and sends it with public CA trust and the small component manifest for
the pinned Alpine runtime. The server verifies and runs it; it does not compile.
The inactive public Rust compiler and comparison routes have been retired after
the accepted Go cutover. Their exact source remains in Git; immutable historical
images remain available for rollback. See [the source and comparison boundary](SOURCE_RETIREMENT.md).

The reusable real-GPU HDR check lives at `web-client/client-hdr-real-gpu.html`. Serve that directory from localhost in a browser with WebGPU enabled; it renders and reads back the internal 1x identity patch plus the 2x, 3x, 4x, 5x, and 6x user-selectable patches through both the linear-canvas and encoded-sRGB paths. This verifies the GPU signal values, not physical display brightness.

## Read-only operator reports

`make activation-report` and `./scripts/trace-spacetime.sh` build and invoke
the existing native executable through thin launchers. They retain the installed
Spacetime CLI's authentication and the original environment settings, dates,
projections and limits. They query private state without starting the Ticket
server or changing phone demand. `make reports-test` checks their current behavior and independent expected
results over an actual populated disposable database; see
[the report verification](OPERATOR_REPORTS_VERIFICATION.md). Keep trace
output private.

## Runtime Model

- Streaming time is sampled once per UTC second by the relay after a fresh picture is successfully written to an authenticated account. Concurrent tabs share one account total. Expired or closed streams stop qualifying; one save runs at a time with a two-second timeout, and missed or failed samples are skipped without retries or catch-up. Earlier page-visible totals are retained separately. The browser’s independent activity check now refreshes versions only.
- Browser failures retain their stage and a fixed error category; raw SDK errors never leave the browser. Reports use the existing authenticated video socket, at most once per reason every 30 seconds after a successful send. Delivery remains best-effort while that socket is unavailable. Statistics calculations live in `spacetimedb/src/statistics.ts` and `spacetime-sidecar/src/app.ts`; `internal/web/pages.go` serves their existing projection. Schemas and administrative access remain unchanged.

- General mode: linked users can view the ViVi ticket stream together.
- Trial invitations and their lookup limits follow the [invitation contract](#invitations-and-lookup-limits) below.
- Control-code requests: a linked user enters 2-8 digits in the webpage, a member-only Spacetime reducer queues the request, the phone automates ViVi, and the requester browser accepts and freezes one exact generated stream frame locally. The ordinary SDR frame remains the capture authority and is always prepared as the fallback. When browser HDR is active, the same HDR view continues through the dialog and phone execution, and the result card may hold the matching HDR frame only after its GPU and compositor presentation milestones complete. Otherwise the browser uses the SDR image only after it has decoded, remained visible through two paint frames, and passed an on-screen bounds check. Assigning an image URL is not an acknowledgement, and Pixel must not send ViVi result screenshot bytes to the browser.
- A requester can submit at most five code requests per rolling 45 minutes. A second successful request replaces the visible result on that user's page.
- The private request owner retains at most six offered frame identifiers with their proof metadata and original display deadlines, matching the phone's bounded presentation wait; it stores no pictures. A delayed acknowledgement may settle an earlier exact offer for the same current requester session. The first accepted picture and its original expiry then remain fixed: retries cannot select another offer, extend expiry, rewind ordinary stream progress or send cleanup twice.
- Registration admission is per authenticated account: one admitted physical registration every 15 seconds and five counted admissions per rolling 30 minutes. Opening the latest unregistered ticket has a separate five admissions per rolling 30 minutes, without a cooldown. Opening and registering consumes only the registration allowance. Control codes allow five admissions per rolling 45 minutes, without a cooldown. Only accepted user commands consume allowances; queued intent, observation, scheduled work and recovery do not. Retried command IDs consume at most one admission. Admins and owners obey the same limits by default; their account-persistent SpaceTime preference may bypass quotas for testing, with bypassed actions retained as non-counting audit events.
- Quota and browser-clock state stays in a private table keyed by the full account scope. The authenticated `ticketremote_member_limits` and additive `ticketremote_member_opening_limits` views returns only the current member or guest session's row; clock refreshes cannot reveal other viewers, and short display aliases never select quota state.
- Membership authority is enforced atomically in SpacetimeDB as well as in the admin page: administrators may add, pause, resume, and delete ordinary members. Pause keeps the membership row and blocks ticket access until an administrator resumes it. Delete removes that person and their source record from the member list without a prior pause, while past activity totals remain without that email label, and a later add or invitation can create them again. Only owners may create, pause, resume, delete, or change administrator and owner accounts, unknown roles are rejected, and the final active owner cannot be demoted or paused. Transfer ownership by creating a second owner first.
- ViVi account management is available only to an active owner. Saving and clearing are revision-fenced database operations and do not touch the phone. The standard separately confirmed account switch enters the shared phone-mutation lane and preserves ViVi app data and its linked-device identity. From an exactly proved ticket detail it retains a private detail identity, navigates through ViVi's own account controls, proves the in-app sign-out, writes each saved field once, submits once, and follows at most three visually typed, journaled steps back to that same detail. A session-only checkbox is off by default and is captured when the confirmation opens. When selected, the phone still tries to restore the original ticket first; only if the original is unavailable may it find and open the newest unused ticket without activating it, or finish successfully after proving that no unused ticket is available. If ViVi is already signed out, it begins from the proven login screen without a prior detail identity to restore. It never repeats an uncertain physical step. A distinct, strongly warned full-reset action deliberately runs one `pm clear --user 0 com.pv.vivi` before its bounded sign-in flow. That deletes all local ViVi app data and the linked-device identity, so an external device-link reset may be required. Neither non-destructive mode falls back to full reset, and the optional fallback cannot alter the full-reset request. MFA/additional verification, device linking, profile choice, CAPTCHA, onboarding, unknown surfaces, and uncertain logout transitions stop as attention-needed. Every successful ticket outcome requires a fresh visual proof bound to a later positive encoded-frame watermark.
- The single backend credential is deliberately plaintext in a private SpacetimeDB table and is returned in clear text through a caller-filtered owner view. This puts database operators and backups inside the accepted trust boundary. The Pixel service identity can read the exact matching row only while a pending/running re-authentication command exists. With the new checkbox off, the current standard command remains exactly version 3, uses a `vivi-logout-login-` request ID, and includes only `logoutInApp: true` in addition to the request ID and credential revision. With it on, the same reducer receives version 4 under the non-overlapping `vivi-logout-redetect-login-` namespace and the command adds exactly `redetectAfterLogin: true`. Queued requests preserve the selected mode with the same exact flags. The separately confirmed full-reset command remains version 2 with only `resetAppData: true`. Version 1 and its `vivi-reauth-` prefix remain accepted for stale-page and in-flight compatibility without being produced by the current admin page. Public projections contain no email or password. Preserve the compatibility deployment and rollback order in the [runbook](../../docs/runbooks/MODULE_TICKET_REMOTE.md#compatibility-boundaries).
- Other viewers stay connected to the shared raw ticket stream. They may briefly see the real phone open and close ViVi's control-code UI, but they never receive direct control.
- Browser users connect directly to the Ticket SpacetimeDB database for authenticated product state and code-request actions. Browser diagnostics instead travel over the existing authenticated video WebSocket so `ticket_remote` can validate and sanitize them before the sidecar writes them to the central operational log. `ticket_remote` is not a second control authority.
- Browser users never talk directly to the Pixel. Immediate Ticket actions and admin re-detection schedules use authenticated Spacetime reducers that atomically create a sanitized action projection and a durable command row; `ticket_remote` remains the authentication and video-relay boundary.
- Expired Ticket action commands retain their exact private correlation for six hours as non-executable records. A delayed matching phone result acknowledges delivery without changing the expired outcome, counting success, scheduling work or replaying input. After history expires, a valid aged receipt is acknowledged without recreating state; retained newer work and mismatched identities remain protected. The phone's uncertain physical checkpoints remain independent of delivery acknowledgement.
- Pixel keeps one subscription for every pending Ticket command and one dispatch ledger shared with reconnect polling. The subscription is the warm path; polling is catch-up and acknowledgement recovery. Registration uses one exact-ticket preparation fence before dispatching an uninterrupted 400 ms stroke. The same action may make one final stroke only after Android conclusively completed the first, two fresh frames still prove the exact same ticket unactivated, and the complete fence passes again. Ambiguous outcomes and failed readiness checks stop without another touch; no retry child is created.
- A single idempotent Spacetime finalizer commits the terminal action, activation history, interaction state, refresh schedule, exact command retirement, lane release, and at most one waiting-intent promotion in one transaction. Network-loss delivery may repeat an identical result, but a conflicting replay changes nothing and can never cause another phone gesture.
- New Ticket action v3 requests support opening the latest unused ticket, opening and registering it, registering the current ticket, re-detecting the latest ticket, and non-mutating `prove_current`. Recently activated-ticket switching and return requests are rejected; retained duplicate receipts, historical decoding and settlement remain compatible. Every mutating target acquires the single phone-mutation lane, observes fresh rooted frames, performs at most one proven transition at a time, and publishes one terminal sanitized result. `prove_current` only observes two agreeing frames and never navigates, recognizes a date, taps, or registers.
- The public action projection contains only opaque action identity, target, progress, current visual view, switch availability/expiry, frame watermark, bounded reason, and timestamps. When an unused ticket is proven, a separate five-minute projection may contain the normalized slider rectangle bound to that exact action and stream watermark so the browser can place a transparent local range input over the live picture. Dates, ticket text, recognized glyph output, raw device coordinates, screenshots, and pixels remain on the phone.
- Spacetime is the sole business-clock authority. It computes quota eligibility, schedules quota projection boundaries, and owns delayed refresh/re-detection rows. Historical smart-switch state remains for compatibility; new switch requests are rejected. Pixel retains only private visual matching evidence, physical-action checkpoints, bounded action timeouts, and transport recovery; none of those phone-local timers may originate a future product action.
- The production backend is the physical Pixel through the private `ticket_phone_bridge`; `ticket_remote` relays media directly from that bridge while SpacetimeDB owns durable stream intent and commands.
- Runtime diagnostics are SpacetimeDB-only in `operational-logging-prod`, under `operationallog_event` rows with `domain = 'ticket'` and six-hour retention. The existing minute sampling for routine informational events remains in the central reducer. `ticket_remote`, the phone bridge, and Pixel ticket automation must not leave local runtime log files behind.
- Browser diagnostics are best-effort: they queue until an authenticated video socket is open and are removed after the WebSocket accepts the send. The server accepts only the reviewed 79-name event vocabulary, caps both each socket and the whole service at 60 messages per minute, removes private keys and values, and keeps the first-rendered-frame lifecycle acknowledgement independent from diagnostic admission. It does not trust browser correlation IDs or acknowledge database persistence; it derives correlation from the authenticated browser session.
- Successful Ticket mutations never wait for audit logging. Audit rows use a separate asynchronous 750 ms deadline, and central cleanup removes up to 1,000 expired rows every five minutes so it safely outpaces the bounded browser path.
- Public video is H.264 over the existing HTTPS WebSocket: the active phone backend emits one private rooted hardware H.264 stream, and `ticket_remote` fans it out to authenticated browsers without public media ports. The browser media socket requires the exact schemeful origin configured by `PublicBaseURL`; this remains valid behind Cloudflare Tunnel without trusting the tunnel-to-origin Host as browser authority.
- Browser HDR is an account-scoped preference, off by default, with exactly 2x–6x boost and a 4x fallback for invalid/missing state. One WebGPU renderer reuses the ordinary decoded source; it decodes sRGB once, multiplies all channels uniformly in linear light, and preserves exact black and RGB ratios. The source remains SDR, so this does not recover highlights lost at capture. There is no alternate engine or HDR media stream. Startup/foreground activation and completed GPU/compositor presentation remain bounded; supported recovery may retain the last completed surface until a valid replacement is ready. Local redraws preserve source age and cannot grant command authority. Unsupported capability, lifecycle/GPU failure or invalid output uses the normal SDR fallback. Browser/GPU telemetry cannot establish emitted brightness or flicker on an iPhone; physical-display observation is separate acceptance.
- HDR remains active while the control-code dialog is open and while the request is queued or running. SDR proof frames continue without HDR backpressure. Once the exact request, stream epoch, and frame sequence are accepted, later HDR frames cannot move the result. The result overlay sits above the held HDR canvas and becomes transparent only after that exact HDR frame is fully presented; its close control remains available and its original database expiry, capped at 60 seconds, runs locally without a visible countdown. Reconnection, missing database rows and HDR recovery cannot renew it. Ordinary connection loss or backgrounding preserves the displayed result only until that deadline; expiry is checked before foreground redisplay and again at HDR presentation. Explicit access removal, authentication denial or a changed account/session clears retained private pixels. Temporary member/guest state-service failures remain 503 responses rather than authentication denials. A frame mismatch, bounded presentation timeout, unsupported HDR, staleness, backgrounding, or GPU failure keeps or restores the opaque frozen SDR result. Dismissal and cleanup dispose the held HDR surface and reacquire from a fresh current-epoch SDR frame rather than resuming the old surface.
- Pixel capture uses one crisp SDR hardware profile: 994 px target width at about 8 Mbps, BT.709 limited color, and one H.264 encoder producing one complete, independently decodable picture per second. Its 994x2046 visible frame pads to a decoder-safe 1008x2048 H.264 surface. The same source feeds SDR and browser HDR. Startup, slider, Ticket-action, and control-code work coalesce refresh demand into one immediate next picture; they do not increase the frame rate or start a burst.
- Browser delivery remains bounded per viewer: one independent picture may be awaiting a complete-message receipt and only the newest independent picture may wait behind it. Source sequence gaps are safe because every picture is independently decodable. The relay requires the exact rooted source contract: `avc1.42C028`, `hardware-h264-annexb`, `root_hardware_h264`, `root_display_capture`, `app_process_mediacodec_surface_secure_screen_capture`, `rootCapture=true`, the `hardware_h264_crisp_all_intra_1fps` quality profile, the fixed `red_blue_swap_high_brightness_sdr_gpu_paint_r1.08_g1.05_b1.03` correction, BT.709 limited SDR signalling, and a nominal configured target of 8,000,000 bit/s. Its 1080x2424 source is cropped left/top/right/bottom by 4/200/3/3 pixels to 1073x2221 and encoded as 994x2046, with explicit `all_intra`, `fps=1`, `sourceFps=1`, and `keyframeIntervalFrames=1`; a missing or contradictory field and every delta picture fail closed before reaching viewers. Both TSF2 and TSF3 remain accepted during the rolling envelope transition, but a legacy TSF2 producer must advertise the same canonical media fields. The relay grants coalesced ordinary capture opportunities but never changes the phone's fixed one-picture-per-second ceiling, resolution, bitrate, color, or all-intra encoding. Each config advertises Feedback v2 with a per-socket config generation. A valid exact-epoch/generation cumulative `receivedSequence` grants the next delivery credit before diagnostic rate limiting; v1 remains diagnostic-only. The relay coalesces all usable visible-viewer credit into one connection- and epoch-fenced 2.5-second ordinary `capture_demand`; the next phone binary completes that opportunity even when frame admission rejects it, and a missing result is retried only at expiry while useful credit remains. Proof, keyframe, startup, and prewarm capture bypass this ordinary gate and consume any already-pending ordinary opportunity, while an older Pixel safely ignores the additive message and keeps legacy periodic capture. A slow browser write may use the picture's remaining absolute three-second source-freshness budget instead of an unrelated 250-millisecond cutoff. After a successful write, a separate three-second receipt-liveness deadline bounds the transport debt; a complete stale picture can restore delivery credit but still cannot become visible authority. If this cutover must be reversed, roll the Pixel back to its legacy TSF2 producer first; the still-compatible relay can consume it. Then restore the older relay release. Never expose the older relay to the new TSF3-only producer.
- New streams advertise the 93-byte `TSF3` frame envelope. It carries epoch, sequence, capture-attempt and codec-generation identity plus monotonic capture, codec, and emission stage times. The relay immediately runs a four-timestamp clock probe on the private Pixel media socket, validates the echoed bounded result, converts every stage to UTC, and writes the mapping generation and uncertainty into the frame. One-way config/health samples preserve TSF2 continuity but never authorize TSF3 freshness, and a delayed first frame is never treated as a clock sample. The browser uses an equivalent generation-fenced probe on its authenticated video socket, retaining one outstanding probe for a bounded three-second reply window. Missing `frameEnvelope` remains `TSF2` during rolling compatibility. Frames must match the current config epoch and increase sequence strictly; a new epoch clears cached visual authority, while sequence gaps remain safe. The public `live` flag and `streamVerdict=live` require conservative `LIVE_FRESH` age; `LIVE_OK` and `DEGRADED` remain explicitly separate visual-continuity states and cannot suppress recovery or authorize an action. The canonical limit is 2 MiB of encoded H.264 payload plus the selected 29-byte TSF2 or 93-byte TSF3 envelope. Phone health uses one replaceable latest-state slot, while accepted ticket transitions use a lossless 64-event FIFO with retry; the normal 40-second stall matrix remains lossless within that bound, and overflow is an observable reconnect/reject fail-safe rather than a replay promise. Database delay cannot block media ingestion. Quiet private sockets use Ping/Pong liveness, reconnect with equal jitter, and reset backoff after a healthy connection. An already-desired relay loop also owns an in-flight handshake, so parallel wake requests join it instead of cancelling and redialing. Pixel services Ping and side-effect-free clock probes immediately after upgrade, before serialized phone preparation, while media commands remain disabled until atomic current-generation registration. Quiet public viewer sockets use the same bounded idle-then-Ping check; a failed probe closes only that viewer and does not change global source health. TSF2/TSF3 still carry no result, request, or requester identity. Coordinated control-code delivery is negotiated per private Pixel connection and stream epoch. The updated browser parks one request interest with `control_code_arm` and waits for its exact `control_code_armed` acknowledgement before submitting; this acknowledgement grants no request authority. The sidecar's service-only delivery view supplies the exact authenticated member or current guest actor and session, status and absolute expiry, without digits. Only a matching requester receives `control_code_candidate` immediately followed by that exact TSF3 picture under one relay writer lock. The designated picture protects the existing pending slot from ordinary replacement, preserves receipt debt and the original three-second source-freshness deadline, and is never replayed. Pixel's existing fresh-proof replacements share one fixed twenty-second presentation deadline; every replacement may shorten but cannot extend that deadline. Configuration changes, hidden state, disarm, expiry and authority loss retire the handoff. Other viewers continue receiving the ordinary shared picture without request metadata. Updated pages require negotiated capability and the matching arm acknowledgement within three seconds before the sole command submission. A failed or cancelled preflight submits nothing; reconnect only re-arms the existing account/session-bound request. The browser retains one designated candidate through decoding and delayed database notification, never a frame history; exact SDR/HDR presentation must complete while that candidate is still fresh. Ordinary stream feedback never rewinds to an older displayed result. Older open pages retain the legacy path until reloaded. No public media envelope contains private request or owner data.
- Interactive browser UI uses ArrowJS for changing presence, status, stream, and control areas. Keep static or no-JS pages simple until they need browser-side interactivity.
- Edit browser UI in `web-client/`, rebuild with `make web-client-build`, and verify the deployed page mounts the Arrow-backed path.

## Invitations and lookup limits

An invitation supplies one limited trial and one member registration. New codes
are exactly eight decimal digits, including leading zeroes; existing canonical
32-character capabilities remain accepted. Trial choices are 5, 15 or 30 minutes
of viewing plus five successful activations and five successful control codes.
Expiry choices are 1, 3 or 5 days or 1–525,600 custom minutes. The admin saves
duration/allowance choices locally, never the label. Revocation/redemption stops
the trial, and a spent or expired trial does not itself erase the registration
capability.

Guest media reserves five-second slices before use and refunds unused time.
Typed proof of no effect releases an action reservation; uncertain phone effects
remain reserved. Only one guest session owns the trial at once; takeover is
explicit. A fresh invitation starts the trial automatically, while a preview
does not. Installation guides pause guest media, and member registration moves
the guest into ordinary member access. Trial statistics use private guest scope,
invitation label and creation time, never the invitation token.

Unknown-code lookup uses one in-memory service limiter: at most 20 checks/minute,
60/hour and 500/day globally, plus six/minute per visitor IP. A known valid code
for that visitor is exempt for five minutes. A wrong form submission can consume
two lookups through its ordinary request/redirect path. Limits reset on service
restart and do not represent a durable distributed abuse budget. The owner is
`internal/web/invitations.go`; do not add a second browser/database retry loop.

## Statistics and check-in presentation

Statistics retain 30 Europe/Riga days. Streaming seconds count successful fresh
relay writes, deduplicated by account and UTC second, rather than page visibility.
Historical page-visible totals remain separately named. Accepted and succeeded
action counts are distinct: a later failure does not erase admission. Retained
history may use its documented unknown fallback where an original identity is
unavailable. Original receipts/timestamps remain the authority for counts.
The visible Statistics page refreshes every 15 seconds with one in-flight
10-second request, retains the last values on failure and stops on access denial.

Check-in opens the compact panel for immediate direction and carriage edits,
explicit renewal and checkout. Choosing or clearing a direction clears carriage
in the same write. Account-scoped revisions fence delayed retries. Closing
the panel, including an outside tap, hides an in-flight save or checkout without
cancelling it. Reopening retains the same operation; uncertain results preserve
the selected values and retry identity until an explicit retry or current server
state establishes the outcome. Completion never reopens a closed panel. A page
reload reads server state and does not replay an operation. Check-in does not
activate a ticket or create phone demand.

## Presentation and stream lifetime

The first mobile viewport contains the stream; status and controls sit below it.
Command readiness uses current `phone_control_state` independently of media.
A retained uncertain recovery navigation disables navigation and control-code
requests before quota admission. A fresh current-ticket slider can still register
that ticket without replaying or clearing the pending navigation.
The page owns one media socket, decoder, newest waiting picture and presentation
path. A picture loses freshness at three seconds. The unavailable panel waits
for 30 visible seconds without a valid frame receipt, excluding hidden or
cold-paused time. Media and command connections recover independently through
their existing bounded attempt/retry owners.
For in-place recovery timing, the page keeps the latest distinct presented stream
epoch, sequence and its first confirmed post-paint time; navigation startup
measurements remain fixed.
A live stream configuration change keeps its socket while a new clock and
picture become fresh. This uses the existing ten-second progress deadline;
further configuration changes cannot extend it or make the old picture fresh.

The registration control snapshots observation, layout and gesture on pointer
down. A rightward gesture of at least 8 px with less vertical travel submits one
bounded command; taps, scrolling, reverse/cancelled gestures, another pointer or
changed context do not. Keyboard activation uses the same command. A local
4.5-second card-colored cover hides slider activation motion without claiming
success; other registration buttons retain three seconds. Its deadline starts
at local acceptance and survives new frames, completion and backgrounding.

The browser slider and wave are composed into the same picture before HDR.
Sample the surrounding card from the already drawn canvas: WebKit ignores a
`VideoFrame` source crop. There is no separate wave canvas or CSS backing.
Font failure preserves native pixels and usable input. Keep the newest raw
source separately; serialized decoration cannot replace a pending source picture
or renew freshness. Frozen control-code results bypass decoration and require
their own completed raw-frame proof. The visible code button and upper-left
half-width/quarter-height hotspot open the same local dialog and do not prepare
the phone.

Opening a page retains a 30-minute process-local warm reference; reopening
renews it, but media reconnect, first frame and closing the page do not.
Expiry removes only that reference, leaving active viewers alone. Warmth grants
neither media delivery credit nor action authority. The owner cold-restart
operation cancels actual timers and waits for acknowledged phone/relay release;
failed proof stays paused. See the runbook for operation and rollback.

Idle same-ticket refresh is scheduled 40 minutes after the last visible viewer
leaves, then every 30 minutes while eligible, without catch-up. Warmth does not
count as a viewer. The phone claims each operation once, restarts only ViVi
without clearing data, and restores the exact previous card through at most
three freshly proved navigation taps. An ambiguous claim, missing identity or
uncertain effect never authorizes another restart, replacement ticket or gesture.

## Privacy and Trust Boundary

- The current release's versioned viewer JavaScript, CSS and slider fonts may stay in the browser's private cache for one hour. Only fixed compiled files qualify, and responses that set session cookies remain uncached. Every actual asset request still checks current member or guest access; HTML, configuration, sessions, API data and phone pictures remain uncached. Shared caches are forbidden for these protected files, and an absent release identity or an old/missing version keeps the original no-store policy.
- Browser control and media setup share only an in-flight fresh session lookup. Cancelling either reader prevents later attempts from joining it; the request stops only when no readers remain. Completed results are never retained, and actor, account and session checks remain mandatory.
- Requester-private data is the exact request digits, exact returned value, and locally held result presentation. Digits and requester email stay in private records, the exact result is routed only to the requester, and the browser holds either the exact HDR canvas frame or its frozen SDR fallback locally instead of uploading a phone screenshot or storing image bytes in SpacetimeDB.
- The live H.264 stream is shared among all authorized linked members. Every connected member receives the same phone frames and may see ViVi's control-code screen while a request runs, so linked membership is the media privacy boundary; requester-private result delivery does not make the live stream requester-private.
- The same shared-stream boundary applies during an owner-triggered ViVi account switch or full reset by explicit product choice. Linked viewers may see the account controls, login screen, and entered email on the live phone picture; there is no temporary privacy curtain. Password transport remains limited to the private database views and the Pixel process, and password values must not enter commands, logs, health, screenshots metadata, shell input, or clipboard state.
- SpacetimeDB's public tables are sanitized operational and activity projections. They may expose sanitized backend/stream state, request status, timing and non-secret proof markers; raw viewer identities/counts remain restricted to privileged views, but they must not contain exact digits, email addresses, exact result values, or result images. Those values remain in private records or requester-only delivery paths.

## Availability Model

Production currently depends on one example.invalid host and one physical Pixel. State and configuration are recoverable, but there is no automatic host or phone failover; see [Ticket Remote disaster recovery](../../docs/runbooks/TICKET_REMOTE_DISASTER_RECOVERY.md) for the recovery and standby requirements.

## Runtime Containment

- The public tunnel, phone bridge, and Spacetime sidecar are separated onto three dedicated Docker networks. `ticket_remote` is the only service present on all three, so the tunnel cannot directly reach the phone bridge or signing sidecar and unrelated workloads cannot directly reach any Ticket service.
- Docker stdout/stderr retention for the four Ticket runtime containers is capped at three 10 MB local-driver files per container. Durable Ticket diagnostics remain in the bounded central SpacetimeDB operational table.
- The Ticket Cloudflare tunnel runs as the owner of its read-only credential file, with a read-only root filesystem, all Linux capabilities dropped, no privilege escalation, and a 64-process ceiling. The production cloudflared image is pinned by digest. If credential ownership changes, update `ARBUZAS_TICKET_TUNNEL_UID` and `ARBUZAS_TICKET_TUNNEL_GID` together after a mirror pull and ownership check.
- Authenticated browser sockets are capped at four per browser session, eight per member identity, and 64 across the service. Closed sockets immediately release their capacity.
- The existing private sidecar event stream supplies complete membership and control-code delivery snapshots on connection and change. Member admission is fenced against concurrent revocation; a committed HTTP removal closes its streams before the response snapshot is refreshed. Missing authority, invalid events or fifteen seconds without a complete event/heartbeat closes member streams until a fresh snapshot arrives. Guest trial access keeps its existing independent owner. Private grants never enter browser configuration, cold-restart state, reports or logs.
- Browser stream admission requests a fresh membership-only private snapshot, retaining the same authentication timeout and revocation fences. It never replaces or refreshes the full page snapshot cache; older sidecars returning a full snapshot remain compatible.

## Required Production Configuration

- `TICKET_REMOTE_AUTH_MODE=spacetime`
- `TICKET_REMOTE_SPACETIME_AUTH_ISSUER=https://auth.spacetimedb.com/oidc`
- `TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID`
- `TICKET_REMOTE_SESSION_SIGNING_KEY`
- `TICKET_REMOTE_STATE_BACKEND=spacetime`
- `TICKET_REMOTE_SPACETIME_DATABASE`
- `TICKET_REMOTE_SPACETIME_OIDC_ISSUER=https://vilciens.kontrole.info/oidc` on example.invalid, matching the public train OIDC issuer that publishes the runtime signing key.
- `TICKET_REMOTE_SPACETIME_OIDC_AUDIENCE=train-bot-web`
- `TICKET_REMOTE_SPACETIME_SERVICE_SUBJECT=service:ticket-remote`
- `TICKET_REMOTE_SPACETIME_SERVICE_ROLES=ticketremote_service`
- the Spacetime module pins all four service-token claims above; change the module constants and deployment environment together so direct reducer calls remain fail-closed
- the stable database-owner identity may connect for operational SQL, but it does not bypass reducer authorization; anonymous and non-member clients remain rejected
- `TICKET_REMOTE_SPACETIME_CLIENT_URL=http://ticket_remote_spacetime_sidecar:9346`
- `TICKET_REMOTE_SPACETIME_SIDECAR_WRITE_TOKEN_FILE=/run/secrets/ticket-remote/sidecar-write-token.secret`
- `TICKET_REMOTE_OPERATIONAL_LOGGING_HOST=https://maincloud.spacetimedb.com`
- `TICKET_REMOTE_OPERATIONAL_LOGGING_DATABASE=operational-logging-prod`
- the sidecar reuses its short-lived signed service JWT for the central `operationallog_append_ticket_event` reducer; the logging database must enroll that identity for the `ticket` domain before cutover
- the Spacetime private signing key is mounted only into `ticket_remote_spacetime_sidecar`; the public `ticket_remote` container must not receive it
- after login and a current membership check, the sidecar issues a five-minute member-proxy token using that key's real issuer and audience; the module separately pins its proxy role, `member:<email>` subject, verified email, and live membership, without granting service reducers. Admin ticket searches and schedules revalidate their HTTP session and exact connection identity, retaining an already-live connection after admission-token expiry; disconnected clients use fresh credentials for replacement
- `TICKET_REMOTE_PHONE_BACKENDS`
- `TICKET_REMOTE_PHONE_BASE_URL=http://ticket_phone_bridge:9388`
- `TICKET_REMOTE_PHONE_TIME_ZONE=Europe/Riga` for the Pixel-local wall clock used by admin-scheduled latest-ticket re-detection
- `TICKET_REMOTE_DEFAULT_PHONE_BACKEND_ID`
- `TICKET_REMOTE_ACTIVE_PHONE_BACKEND_FILE`

Cloudflare remains only the HTTPS tunnel. SpacetimeAuth is the public email-login front door, and SpacetimeDB remains the ticket membership and session state source of truth. There is still no public ADB, browser-direct phone access, Docker control, public media port, separate media service, broad `/etc/example.invalid/secrets` mount, Pixel ADB key mount, or extra ticket Docker unit.
## Readiness notifications

Monitoring starts off. Owners enable it independently of stream/cold mode;
owners and administrators subscribe each browser/device separately. iPhone users
must open the installed Home Screen app and tap the notification control.

Set `TICKET_REMOTE_WEB_PUSH_KEY_FILE` to a private JSON file containing matching
base64url P-256 `publicKey` and `privateKey` values. Production mounts
`/etc/example.invalid/secrets/ticket-remote/web-push.secret` into the web container only.
Keep that key stable: changing it requires devices to subscribe again. Without
the file configured, health monitoring works but subscription is unavailable.
The public service worker at `/ticket-notifications-sw.js` handles notifications
only; it never caches authenticated assets or phone images. Push content contains
only fixed status text and opens `/` through the ordinary sign-in gate.

Monitoring uses a separate status-only observation: a five-minute baseline plus
up to twelve 15-second rechecks after a problem, bounded to three minutes with
no catch-up burst. Ready transitions publish immediately. Every recheck needs
new evidence; old or missing observations cannot become current input authority.
An idle check captures/classifies once without an encoder or wake. When a
recognized interruption is found while Android is already interactive in panel
sleep, the existing persisted recovery owner accepts the open unused or activated
ticket when a full private proof recognizes its displayed date range as covering
today in Europe/Riga, including both endpoints. It leaves that ticket open even
when an older episode remembers a different ticket. A proved expired or future
detail may return to the list and open an eligible unused ticket; unreadable or
ambiguous dates remain unproved and cannot authorize navigation or registration.
Requested private capture-only pairs supply full typed proof; this does not
start public video, publish control readiness or extend page warmth. Physical
touch, a returning viewer, explicit cold mode, competing work and unresolved
action journals stop admission. Two fresh agreeing valid-current proofs may
supersede retained uncertain recovery navigation without replaying it: one atomic
private save preserves the exact old episode as `SUPERSEDED` and installs the
healthy current baseline after safe cleanup. Other pending effects retain their
typed settlement rules. Explicit action targets and exact registration/idle
refresh fences remain separate. Cleanup must prove
both panel protection and secure-capture release before recovery reports ready.
Recovery stops on unknown/protected screens, exhausted budgets and uncertain
effects; monitor rechecks never reset recovery budgets. The notification policy
below distinguishes confirmed problems from uncertain checks.
An allowlisted temporary failure before any recovery input may retry automatically
after all other action owners are clear and protected cleanup is freshly proved.
Failed viewing observations have a fifteen-second cooldown, so an unchanged Home
screen cannot suppress recovery for the rest of the day. Successful unchanged
ticket details remain deduplicated until their identity or Riga date changes.
Database freshness and overdue
status remain distinct from a positively classified non-ticket screen. Only two
fresh matching sign-in, blocked-screen or ticket-list observations at least five
minutes apart create one push warning for the ongoing incident. Busy, unknown,
capture-unavailable and overdue checks show “Unable to check Ticket” inside the
app and never send a push or become proof of readiness. A fresh reliable ready
observation ends the incident without a recovery push. Retained recovery and
uncertain-check deliveries are cancelled, including late send acknowledgements;
push messages already accepted by the provider cannot be withdrawn. Keep
monitoring off during an incompatible rollout; preserve the additive schema
and stable signing key on rollback. See the [runbook](../../docs/runbooks/MODULE_TICKET_REMOTE.md).
