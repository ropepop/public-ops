# Current Ticket Map

Ticket serves the signed-in page at `example.invalid`: one shared ViVi view,
bounded registration, latest-ticket navigation and control-code requests. This
is the entry point, not a release log. Verify installed versions and live behavior
for each task; a historical release number is not current-state proof.

## Where to work

| Area | Current owner |
| --- | --- |
| Product behavior, privacy, configuration and media protocol | [README.md](README.md) |
| Checks and browser acceptance | [AGENTS.md](AGENTS.md) |
| Public page and admin UI | `web-client/`; rebuild with `make web-client-build` |
| HTTP authentication, pages and media relay | `internal/auth/`, `internal/web/`, `internal/phone/` |
| Durable admissions, membership, quotas and schedules | `spacetimedb/src/` |
| Private database access and reports | `spacetime-sidecar/src/` |
| Physical input, capture, visual proof and cleanup | [Pixel streaming architecture](../../pixel/docs/architecture/TICKET_STREAMING_ARCHITECTURE.md) |
| Panel protection and physical-touch priority | [Touch/brightness architecture](../../pixel/docs/architecture/TOUCH_BRIGHTNESS_ARCHITECTURE.md) |
| Deployment, health and compatibility order | [Ticket runbook](../../docs/runbooks/MODULE_TICKET_REMOTE.md) |
| Recovery limits and standby acceptance | [Disaster recovery](../../docs/runbooks/TICKET_REMOTE_DISASTER_RECOVERY.md) |
| Historical releases, measurements and removed documentation | [Recovery index](../../docs/archive/README.md) |

The public server source is Go; its private Spacetime SDK sidecar is TypeScript/Node.
The Go public service has passed source, production and signed-in browser
acceptance. Previous public Rust source is recoverable from Git; immutable
retained releases keep their verified rollback identities. The durable database
module is TypeScript following its retained-data production cutover and rollback.
Edit browser sources, never generated bundles.
Server and Pixel releases are separate deployment targets.

The database producer is the TypeScript package in `spacetimedb/`. The ordinary
build, generated bindings and private fixtures use its native JavaScript bundle;
production publication uses the saved bundle with `--delete-data=never`.
Authentication, invitations, check-in, idle recovery, reports, queue handling,
durable replay fencing, rolling quotas and both Riga DST boundaries passed the
existing native checks. Stored table definitions, privacy boundaries and existing
action signatures remain unchanged. Older check-in pages require a refresh as
described in README. Selected production membership, invitation and history counts
survived the actual update, Rust rollback and TypeScript restore. Arbitrary
population of all 62 tables is not claimed. Current invitation checks republish
their TypeScript fixture over populated state and verify preserved admissions,
private delivery and acknowledgement. This source-local proof does not identify
a saved production rollback artifact. Production recovery requires an exact
verified current-language bundle retaining the complete schema; retired
cross-language execution is no longer part of the checks.

## Current behavior

- The 48px mobile train check-in bar stays above the menu. First direction taps
  check in with that direction and an unspecified carriage; the grid starts with
  both details unknown. Later taps open one nonmodal upward panel for immediate
  detail edits, explicit renewal and check-out. The panel now expands to its full
  content height without internal scrolling or controls hidden under its heading.
  Only unusually short screens need ordinary page scrolling. Existing stream and
  menu document positions stay fixed. Source fixtures cover 320/390px, a short
  viewport and all three languages. Deployed signed-in checks at 320/390px and
  320x360 confirmed the complete form without internal scrolling, unchanged menu
  positions and a fresh stream. The active form and checkout passed too.
  Physical handset touch remains unverified.
- Authenticated members share the phone stream. The browser has no direct phone
  access or arbitrary input. Exact control-code digits and frozen results are
  requester-private; the shared picture may still show code or account actions.
- The database owns admissions, business clocks, quotas and one waiting intent.
  Pixel owns physical execution, visual evidence and retained outcomes. Duplicate
  result delivery is safe; an uncertain physical effect is never replayed.
- New actions open the latest unused ticket, open and register it, register the
  current ticket, re-detect the latest ticket, or observe `prove_current`.
  Recently activated-ticket switching and return requests are retired. Historical
  decoding, receipts and uncertain checkpoints remain for safe settlement.
- Controls use fresh independent phone observations and the current input-service
  connection. Media freshness is a separate display contract. The browser does
  not create automatic `prove_current` actions to make controls ready.
- Registration uses an exact-ticket fence and an uninterrupted 400 ms stroke.
  One final stroke is allowed only after a conclusively completed first stroke
  and fresh proof that the same ticket remains unused. A failed pre-input fence
  settles as cancelled only when no gesture was dispatched; an uncertain
  dispatch retains its checkpoint and blocks replay.
- Control-code requests accept 2–8 digits. Rooted visual proof gates entry,
  Submit, exact stream-frame delivery and cleanup. The requester acknowledges a
  completed local presentation before cleanup proceeds. Phone screenshots are
  not result delivery or test evidence.
- One rooted H.264 source feeds SDR and optional browser HDR. Source freshness,
  transport receipt, presentation, input readiness and physical display brightness
  are distinct facts. README owns the bounded media protocol.
- Page opening retains a 30-minute warm hold. Owners can request an acknowledged
  cold restart from the Tickets admin tab. A failed stop stays paused until an
  explicit retry. Normal viewing does not require a quiet wait before deployment.
- Database-scheduled idle refresh restarts ViVi without clearing data and restores
  only the exact prior ticket; it cannot substitute a newer ticket or activate it.
- Fresh observations during startup or viewing trigger bounded recovery of
  recognized interruptions: at most two distinct notices, four navigation taps
  and one data-preserving restart. A properly recognized open unused or activated
  ticket is healthy when its displayed date range includes today in Europe/Riga;
  recovery leaves it open regardless of an older remembered identity. Expired or
  future details may navigate to an eligible unused ticket. Unknown dates stop
  without input. Viewing recovery never registers a ticket. Two fresh agreeing
  valid-current proofs can supersede uncertain recovery navigation after safe
  cleanup, atomically preserving the exact old episode without replay. Existing requests keep their own target
  and action owner when clearing notices. The persisted episode shares the phone
  mutation lane, yields to physical touch and cannot replay uncertain input or
  interfere with control-code, registration or account work. Unknown surfaces
  require attention. Enabled readiness monitoring can repair the same recognized
  interruptions while Android is already interactive behind the verified panel
  clamp. It uses bounded private capture-only probes, never starts public video,
  wakes the phone or extends page warmth, and preserves unresolved journals.
- Invitations, train check-in, statistics and readiness notifications are separate
  product state. Check-in and coarse monitoring observations never grant phone
  input authority; recovery requires its own full private visual proof.

## Verification boundaries and open limits

Use the relevant checks and prove the affected live journey. Source tests,
release identity, authenticated page, durable result, device execution, cleanup
and physical-device observation are separate evidence. Run quiet-state testing
when requested; a later repair does not turn an earlier failed receipt into a pass.

- Desktop WebGPU checks prove signal values and browser handling. Actual iPhone
  HDR brightness, flicker, finger gestures and installed-app launch/relaunch need
  physical-device observation; synthetic input, health or desktop screenshots
  cannot establish those results.
- Invitation redemption and account isolation require distinct authorized
  accounts. ViVi account switching and destructive reset require their own
  authorized journey; source tests are not live account acceptance.
- Notification delivery, an actual train check-in, physical QR scanning and
  human touch/side-button behavior require their own appropriate target and
  live evidence. Historical component comparisons do not establish those checks.
- Cloudflare managed NEL/Report-To behavior can expose invitation query strings
  in network reports. A clearing rule was prepared, but account rule access and
  browser sign-in blocked live verification. Treat that privacy gap as unresolved
  until live response headers and policy prove otherwise; see the Cloudflare
  configuration guidance.
- The original October 6 unknown-screen alert cannot be reconstructed because
  its pixels were not retained. Subsequent recognized-screen and activation
  proof establishes recovery, not that original classifier cause.

Keep dated proof outside this map. Update the owning contract when behavior
changes and retain only unresolved limitations here.
