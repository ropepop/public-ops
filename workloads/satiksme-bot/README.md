# Kontrole

Kontrole serves the Riga Satiksme map, live vehicle feed and incident pages.
`satiksme-server` owns HTTP/authentication, catalog/live jobs, public reports,
Telegram bot polling and durable report delivery. The separate
`satiksme-analyzer` owns private Telegram collection, classification, claims
and outcomes. Its narrow Go `satiksme-mtproto` child retains gotd's encrypted
transport and saved-session format. The TypeScript database remains canonical.

## Development and checks

From this workload:

```sh
make test
make build
make run
```

`make test-go` checks current Go packages and the retained SDK/session boundary;
`make catalog-test live-test` checks the actual current native helpers, and
`make test-js` covers browser behavior. `make vet` checks current Go source.
`make spacetime-build` builds the canonical database module. The original Riga
clock regression runs in the Go package checks. `make test-rust` is an optional
historical check recovered from immutable Git source; ordinary checks and cloud
setup do not compile or install Rust for this workload.
`make docker-image-build` builds a Linux amd64 development image through the same
six-program Go producer; ordinary deployment uses the ready bundle below.
Prepare only dependencies needed by the task; do not overwrite an existing local
configuration with an example.

For runtime changes, run the repo-level `bash tools/cloud/check.sh satiksme`
gate and the relevant [focused comparisons](rust/tests/server-verification.md).
They recover replaced Go owners from pinned Git source into disposable storage.
Rebuild changed Arrow source/dependencies with
`(cd web-client && npm run build:arrow)`.

`make build` produces the six existing native program names. `make linux` produces
their Linux amd64 counterparts on the machine doing development and deployment.
On Linux amd64, a combined `make build linux` compiles each program once and
atomically publishes the same native bytes under both existing output names.
The workload pins Go1.27.3 for stable Unicode vehicle identities and embeds the
standard timezone database for Riga/DST behavior. The public server embeds the
existing five release/source facts, never read from runtime overrides.

Ordinary deployment sends one executable bundle, its CA trust file and the existing
manifest. Both isolated public/private containers use the same pinned Alpine
runtime and read-only bundle. The private session, credential and persistent-lock
mounts remain exclusive to the analyzer. The server verifies and runs these
artifacts; it does not compile them. Select `satiksme_bot` for the first cutover
because a historical release has no ready bundle to retain. Stop both old owners
and reap the analyzer helper before starting their replacements; keep the session,
lock inode, checkpoints, claims and outbox. Never replay an uncertain effect.

## Runtime paths and publication

- Source catalog: `/srv/example.invalid/satiksme-bot/data/catalog/source`
- Generated catalog: `/srv/example.invalid/satiksme-bot/data/catalog/generated/catalog.json`
- Public bundles: `/srv/example.invalid/satiksme-bot/data/public-bundles`
- Public runtime state: `/srv/example.invalid/satiksme-bot/state`
- Private session: `/srv/example.invalid/satiksme-chat-analyzer/state/chat-analyzer.session`

`satiksme-catalog` preserves live stop IDs and route identities. The runtime
owns downloads, cache age, refresh and fallback; it replaces catalog files only
after a valid import. `satiksme-live` owns parsing, privacy-safe stable vehicle
IDs, coordinate rounding, matching and immutable snapshots. Publication writes
the payload, atomically replaces `active.json`, performs retention, then
publishes the pointer to the state store. Errors follow the existing failure/
backoff path; an empty feed is not a substitute for a failed helper. Cancellation
must reap the child.

Browser pages use the site's JSON API. Anonymous visitors can read the map and
incidents; Telegram login enables reporting, votes and comments. Browser login
uses `telegram-login.js?3` and verified `id_token`; Mini Apps retain their
Telegram init-data path.

## Map and report presentation

The map and report feed retain sightings for 24 hours. A report is orange
while recent, green when `CLEARED` votes strictly outnumber `ONGOING` votes,
and gray from three hours onward. Votes and comments do not renew the sighting
time. Hidden reports remain excluded; existing storage retention keeps its owner.

A single map tap opens a location draft after the double-tap recognition window;
double taps zoom without opening reporting. Hold the second tap and slide down
to zoom in or up to zoom out; releasing restores ordinary map dragging.
Stop, vehicle and area reporting
retain their authentication, duplicate and rate-limit controls.

New vehicle reports can save a public position rounded to 0.001 degrees in
`satiksmebot_public_vehicle_report_position`. Recent reports attach to a matching
live vehicle; historical or unmatched reports use the saved sighting position.
Older records without coordinates remain available in the feed. Existing vehicle
submission stays compatible; coordinate-capable clients use
`satiksmebot_submit_vehicle_report_at_location`.

New clients carry the selected snapshot's `publicVehicleId` through
`satiksmebot_submit_identified_vehicle_report`. Identified reports match that
vehicle exactly; if it leaves the feed, the saved position remains available.
The existing public incident `subjectId` carries this public identifier without
changing subscribed table layouts. Raw vehicle codes remain private. Older
reports retain their original identities and matching behavior.

Database publication is separate from the Docker deployment. Publish to the
explicit configured server and database with `--delete-data=never`; never reset
the database for this additive update. Before publishing, run
`python3 rust/tests/runtime_database.py` from this workload. It upgrades a populated
disposable baseline database with the canonical TypeScript module and current Go
server/catalog/live helpers, checks reports/votes/comments and saved positions,
then verifies persistence and older Go client compatibility after restart. All
programs and module bundles are built on this machine into disposable storage;
this publication check does not compile Rust or use live credentials.

## Private analyzer operations

The public container requires `SATIKSME_CHAT_ANALYZER_ENABLED=false` and
receives neither personal-account credentials nor the session. The private
container has no published port, reads the catalog without writing it and uses
private `/etc/example.invalid/env/satiksme-chat-analyzer.env`. Only its session/lock
directory is writable. Root guidance owns the three directly managed analyzer
credentials and their mirror exclusion.

Credentials use `SATIKSME_CHAT_ANALYZER_API_ID_FILE`,
`SATIKSME_CHAT_ANALYZER_API_HASH_FILE` and
`SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY_FILE`; a direct environment value takes
precedence. The Google key also supplies the managed model client.

Keep sole session ownership for login or validation: stop the worker in a
controlled handoff and confirm its helper exited first. Never remove or replace
the persistent lock file. From this workload, the retained original helper is:

```sh
go run ./cmd/chat-analyzer-session -list-dialogs=false
go run ./cmd/chat-analyzer-session -validate-only -list-dialogs=false
```

Enrollment promotes a private staging file only after Telegram authorization.
Validation keeps SDK refreshes in memory and does not rewrite the session.
The native equivalent is:

```sh
make session-native SESSION_ARGS='-validate-only -list-dialogs=false'
make session-native-test
```

Fresh native enrollment (phone/code/2FA and real authorized promotion) remains
unverified. Keep the original enrollment command and packaged helper until that
separately authorized proof succeeds. The Go transport remains until a verified
replacement preserves its session format and authorization.

Container-loopback `http://127.0.0.1:9319/health` reports private authorization
and sanitized failure state. Collection/checkpoint and processing timestamps
prove progress separately. Public loopback `/api/v1/internal/health` also
exposes sanitized analyzer status, never message text or credentials.

The serial worker preserves the configured Riga processing window, age limit,
model pacing and bounded fallback. `MAX_MESSAGE_AGE` is 24 hours by default;
the configured production value can be stricter. Old input advances collection
checkpoints without becoming a current report. Check freshness again after
model latency and each durable claim, immediately before effects.
`COLLECTION_PAGE_SIZE` defaults to 25, independently of `BATCH_LIMIT` 5;
history reads forward so bursts are not skipped. Model-call delay defaults to
five seconds. All these suffixes use the `SATIKSME_CHAT_ANALYZER_` prefix.

Every source message retains its private action claim. Reconcile an interrupted
finalization against the committed event before new model analysis; do not
replay an uncertain effect. `processingAttempt` counts model/application
attempts; storage `attempts` counts durable writes too. The public sender owns
the outbox and rechecks external enqueues at most 30 seconds later. Accepted
stop/vehicle reports and the existing HTTP area-report path save their delivery
entry in the report transaction; analyzer area reports, votes and comments do
not add deliveries. Stable report IDs prevent an acknowledged report replay
from creating another delivery. Pending history has no age or attempt cutoff:
transient failures retry, Telegram rate-limit deadlines pause the whole queue
across restart, and confirmed success or a clear permanent rejection removes
the entry. Legacy plaintext entries remain readable. Lost provider
acknowledgement can still cause a later resend; do not claim exactly-once delivery.
Internal health's `reportDump.lastDeliveryAt` means successful Telegram API
acceptance, not proof that a person read the message. It is recorded before
outbox cleanup, stays process-local, and resets on restart; an empty queue or
permanent rejection does not advance it. `lastSuccessAt` still records
successful queue work, including an empty queue.

Ordinary report changes rebuild only affected public incidents, including
incidents whose data expires during the change. Catalog/import repairs retain
the full rebuild. The existing retention cutoff also removes completed/failed
analyzer batches and orphaned links while preserving pending claims and running
batches. The Riga processing window uses local clock times on DST days.

When deploying the structured queue payload, prepare the candidate first, then
stop both old runtime owners before publishing the additive module and starting
the new owners. Do not automatically roll back to a sender that cannot read the
new payload. Preserve queued plaintext, sessions and locks throughout.

Public areas use a derived location label, never source chat text.
Google `gemma_parameter` selection ranks compatible models by capability and
size; it does not establish free-tier eligibility. `verified_free` requires
explicit provider metadata.

## Deployment and acceptance

The October 15 Go cutover runs release `20261014T225732Z`, clean source
`f02e422f`. The Mac built and packaged the public server and private analyzer;
the receiver only verified and ran them. Standard validation and Brave map,
incidents and app views passed. The live pointer advanced, and the original
private session, persistent lock and processing window survived the actual
legacy rollback and restoration. Collection succeeded with no errors; natural
model processing and Telegram delivery were not tested outside their window.

The prior actual image belongs to `20261012T081411Z`; its rollback passed in
25.156 seconds. Restoration of the combined current release passed in
36.441 seconds. Select the component's actual retained release for older image
rollbacks. Current measurements and qualifications live in
[Cloud acceptance and timings](../../docs/runbooks/CLOUD_UNIFIED_TRIAL.md).
Only after these checks were the 63 superseded Rust source/assets retired;
optional historical assertions still recover their immutable Git source.

Kontrole and Vilciens keep separate domains and Leaflet map owners while sharing
[appearance, navigation and preferences](../shared-web/README.md). Dark is the
default, using Tuvumā's map treatment; Light, System and LV/EN remain available.
Preferences are saved per origin. Cross-site Telegram sign-in follows the
[shared authentication contract](../shared-go/README.md); both
`SATIKSME_WEB_SSO_ENABLED` and `TRAIN_WEB_SSO_ENABLED` must be enabled. Older
sessions stay valid locally but need one fresh Telegram sign-in before handoff.

### October 10, 2026 shared transit design acceptance

Release `20261010T004657Z` runs clean source
`c9ce47e359dace26d942957e71a01b284f88676d` for Kontrole and Vilciens.
Both scoped source gates and standard selected-service deployment validation
passed. Shared preferences passed five checks; Kontrole passed 182 app checks.
The shared SSO core passed 138 checks, existing auth passed 274 compatibility
cases, and both native owners passed the sign-in/sign-out security journeys.

Brave verified Arrow rendering, current shared/app CSS hashes, saved LV/EN and
Light/Dark preferences, existing signed-in session continuity, live map pointer
advancement, report detail and phone map geometry. Local responsive checks
covered 320, 390, 768, 1024 and 1440 px plus landscape; corrected the collapsed
mobile map before release. No synthetic production report was submitted.
The live SSO start routes and protected flow cookies were verified, but fresh
Telegram handoff and both-site logout with the real account were not exercised.
Real-phone gestures and the native Telegram client remain unverified.

### October 9, 2026 redesign acceptance

Release `20261009T125029Z` runs source
`90c89a936e01569eaa9c86cec77623eb302b6cbb`; the container's internal version
matched the clean release record and source hash. The canonical database was
published separately with data deletion disabled.

The Satiksme source gate and 174 browser-logic tests passed. The populated
database fixture passed 31 HTTP journeys, including additive upgrade, saved
positions, hidden-report privacy, restart and older-client compatibility.
The HTTP comparison also passed 266 handler cases and 10 bundle-publication
cases, plus the process lifecycle checks.

Signed-in Brave checks covered the map, feed and `/app` navigation, tap/zoom,
status colors, live snapshot advancement, account controls, mobile details/back,
and narrow-screen fit. No synthetic production report was posted. Telegram's
native client was not verified; the user selected browser verification instead.
The handover record excludes unrelated host credentials, which remain in the
private working mirror.

### October 9, 2026 polish acceptance

Release `20261009T140757Z` runs source
`c400050898d6a681b02442d1fca1aace2f9c0b66`. Internal health confirmed the
clean source identity, and the browser served matching JavaScript/CSS hashes.
The Satiksme source gate and all 176 app tests passed. Gesture, focused-input,
retained-detail and Back/refresh regressions failed before their repairs.

Browser checks covered widths 320, 390, 768, 1024 and 1440, phone landscape,
enlarged text, the 56px mobile header, 44px controls and zero map/navigation gap.
An isolated shortened viewport verified sheet scrolling, reachable submission,
and retained input after failure. Fixture reports verified active, cleared and
old states, long names and Back surviving the timed feed refresh.

Signed-in Brave verified `/app` map/feed navigation, existing vehicle/report
details, single-tap location drafts after vehicle follow, and one native simulated
double-tap gesture zooming once without reporting. The live snapshot pointer
advanced, matching snapshots loaded, and no browser warnings/errors appeared.
No synthetic production report, vote or comment was submitted. The temporary
preview, fixture request overrides and viewport overrides were cleaned up.

Physical iPhone Safari toolbar, keyboard, rotation and finger gestures remain
unverified: iPhone Mirroring timed out connecting. Browser touch simulation is
not physical-device proof. Native Telegram remains unverified. This polish
changed no database schema, public API or dependencies.

### October 9, 2026 one-finger zoom acceptance

Release `20261009T200001Z` runs clean source
`093a3f8c5b96db13a72283dbb0896a2268a0a50e`. Internal health and the browser
served the matching app asset hash
`d852f197dc8b201e3291404ad07d2383720ed50b382e2a5fa80c935caad9b617`.
The Satiksme source gate, 179 app tests and standard deployment validation
passed. Three new gesture regressions failed on the previous implementation.

Native simulated touch sequences in isolated and signed-in Brave verified
tap-and-hold sliding in both directions, reversal, pinch handoff and subsequent
ordinary dragging. Single-tap location reporting and ordinary double-tap zoom
remain available; no production report, vote or comment was submitted. Tests
also cover zoom limits, fractional zoom snapping, held taps and cancellation.
Temporary preview files, touch logging and viewport overrides were removed.
Real iPhone Safari touch feel remains unverified. No database, API or dependency
changes were needed.

For authorized runtime changes, from the repo root:

```sh
./tools/example.invalid/deploy.sh deploy --services satiksme_bot --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh validate --services satiksme_bot --ssh-host example.invalid --ssh-user ropepop
```

This selector includes the public service and private worker. Preserve both
identities, persistent state, session and lock through either deployment or
rollback. Verify the affected map/incident/authenticated journey and actual
stored results. Private analyzer changes need a natural eligible source →
classification → public result → Telegram delivery when that path is affected;
health, empty queues or an ignored input do not prove report delivery. Never
fabricate a public incident just to close acceptance.

The September 30 peer-policy release had verified ingestion and a correct
ignored outcome, but no fresh eligible report/delivery after that change.
That historical acceptance gap and native enrollment remain explicit until
fresh proof closes them. [Focused verification](rust/tests/server-verification.md)
records further limits. The existing TypeScript database stays canonical;
the unused Rust schema experiment was removed. Root guidance owns mirror/source
handover.
