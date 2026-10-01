# Tuvumā preview — 2026-09-30

- Public address: https://absence-operators-pioneer-cleaners.trycloudflare.com
- Host: `example.invalid` / `192.0.2.1`, Compose project `example.invalid`.
- Active release: `tuvuma-auto-location-20260930`, app-only quick deployment; web bundle `app-2KKWVVI4.js`. Prior journey release `tuvuma-journeys-20260926`, application source `cbcba86c`; compact dark redesign `c6380887`; location fix `255ff2fa`, initial application sources `aa9c9edc`, configuration restart fix `ab147b5e`.
- Database: Maincloud `tuvuma-preview`, independent from existing workloads.
- Authentication client: `client_034VEz53nvBJsjbWt2IZ8M`; exact public callback registered and verified after reload.
- Monthly account-wide energy limit: **40,000 TeV**, enabled and verified in the provider dashboard. This is shared with the other databases.

## Automatic location request — 2026-09-30

Opening the page requests fresh device location as soon as the session is read,
without waiting for profile loading or a location-button click. Before adult
entry, a successful reading only centers the map at rounded coordinates; it does
not create a profile or publish location. Existing sessions save the approximate
location through the same validated action as the manual button.

The web build and frontend tests passed, including automatic entry requests,
permission denial/timeouts, rounding and cancellation. The new check fails on
the prior source. Fast deployment and standard validation passed. Live Brave
debugging confirmed page opening reaches the native location request; browser
permission was pending, so this run does not certify location acquisition. The
40,000 TeV account limit was verified enabled before deployment.

## Earlier verification

Build, type checks, deployment contracts and the real local database integration
suites passed. Coverage includes adult entry, approximate coordinates, favorites,
private-table denial, image moderation and access, consent and revocation,
idempotent messaging, live updates, blocking, gatherings, reports, suspension,
deletion, account linking and recovery, wrong-audience denial, logout revocation,
and a database outage during logout.

The existing Brave profile verified Latvian, English and Russian, desktop and
391px phone layouts, profile editing, repeated screen transitions, a real neutral
image upload, preservation of unsaved text during updates, and gathering creation
against the local database.

The public deployment passed HTTPS health and actual Maincloud journeys with
separate unnamed temporary sessions: messaging, Cloudflare WebSocket delivery,
image bytes, consent grant/revoke, blocking and deletion. Those temporary profiles
and their messages/photos were removed. No named demonstration users or invented
public activity were added. The owner's unfinished session was preserved.

The app and tunnel have no host port exposure, run unprivileged with read-only
filesystems and bounded resources, and share a dedicated network. Unrelated
services were not restarted. The host mirror audit is clean; secrets remain
restricted and regular source files are accessible to the workspace user.

## Verified owner access

The user selected `user@example.invalid` and authorized retrieving its email
link. The actual provider email verification and callback succeeded. Its stable
account identity is configured as the moderator; the uploader, issuer and
audience remain unchanged. Brave verified the moderation queue and approved a
neutral test photo, and an independent database-backed check confirmed the
approval persisted. The temporary profile/photo were then deleted. A fresh
provider sign-in recovered the same account and retained moderation access.

At initial verification, only the owner's unnamed profile remained. Its name was intentionally empty so it
does not appear as an invented person in public discovery. No account passwords,
email sign-in links or browser tokens are stored in these documents.

## Location correction and verification

The original app displayed its default Rīga coordinates as “Tu” before any
location had been obtained. A profile now remains off discovery, without an own
map pin, until the person explicitly requests device location or selects a city
or map center. Existing locations without that confirmation are also unset;
refresh and select a location once after this update.

Device requests use a fresh high-accuracy reading, show progress, and distinguish
permission denial, unavailable location and timeout. Public coordinates remain
rounded to 0.01 degrees. The location panel shows the saved source and time and
explains that locations are updated deliberately, not tracked continuously.
Ordinary profile edits cannot move location. Leaving a screen, choosing a city,
or changing chats cancels a pending request; exact sharing retains its original
recipient and is cancelled when the conversation changes.

The new regression failed against the old module and passed with the correction.
Rust build, both real-database integration suites, web build, server type check
and deployment checks passed. Integration covers unset discovery, validation,
rounding, durable confirmation, stale profile edits, account linking and deletion.
Brave verification against the local database covered an emulated Ventspils fix,
actual permission denial, unavailable-device feedback, manual selection and
reload. Holding the browser permission prompt while selecting Valmiera proved
that the late Ventspils response did not overwrite it. Switching from chat A to B
before allowing a pending exact-location request produced no location message in
either chat, independently verified in the database. All fixtures stayed local.

Maincloud accepted the additive private location metadata table without deleting
data. The app-only deployment passed public health checks and a live 391px layout
check, with no fabricated own pin and no browser errors. The tunnel URL and
container were preserved, as were all 12 unrelated service containers. Mirror
audit and permissions passed. These checks do not establish physical iPhone GPS
accuracy or its Safari permission state; that requires a fresh request on the phone.

## Dark-only redesign

The image-generated [reference, prompt and layout checks](design/README.md) guide
the native charcoal interface. The header, navigation, nearby list, profile and
location forms, chat, settings and entry now share compact dark surfaces. The
reference bitmap is documentation only and is absent from runtime assets.

Local checks covered 320px entry, 360px and 390px phone layouts, a 768px tablet and
1440px desktop, including long Russian labels, a long unbroken profile name,
populated lists, filters, profile editing and constrained-height chat. Type checks,
web build, server checks and deployment contracts passed. Independent source
review found no further regression after the dialog focus correction.

The live signed-in Brave session verified the new `map-first-dark` bundle at
390x844 and 1440x900 without horizontal overflow or console errors. Its phone
header is 48px and empty nearby panel about 108px; desktop header is 56px and
empty panel 300px wide by 193px tall. Linked account and moderation access were
preserved. All 28 visible desktop map tiles loaded. These are browser viewport
checks, not physical iPhone/Safari keyboard tests.

The app-only release passed HTTPS health with the database available and sign-in
enabled. The tunnel's exact container and start time, public address, and all 12
unrelated containers were unchanged. No database or configuration change was
needed. Mirror audit and file permissions passed. Local QA helpers were stopped,
their retained database files remain user-accessible, and task-only browser tabs
were closed with normal browser sizing restored.

## Meeting controls and journey verification

Places and gatherings now allow city, existing-place and inline map selection
without closing the draft. The submitted point is visibly rounded to the same
0.01-degree precision that is saved. Gathering dates use separate date and time
fields, a future default, Today/Tomorrow shortcuts and a timezone label. Invalid,
past, daylight-saving-gap and more-than-90-day times are rejected. Description is
optional. Owners can remove their places and gatherings after confirmation.

Journey fixes preserve chat drafts and loaded history, cancel stale photo sends
and listing responses, expose private-photo removal, and handle multilingual
character limits consistently. Suspended hosts cannot receive gathering joins.
Two tabs now refresh their own selection after a change instead of receiving one
another's selected snapshot. Map changes outside the latest database selection
can still wait for the existing 60-second refresh or a focus/navigation refresh.

The real local database integration and authentication suites, Rust module build,
server types, deployment contracts, web build and complete frontend tests passed.
Frontend coverage includes date/time boundaries, 13 delayed-action checks and
151 messages across 51 live pagination windows. New regressions were first shown
to fail against the old behavior. Real HTTP/WebSocket checks found no feedback
loop or notifications caused solely by snapshot and thumbnail reads.

Existing-profile Brave checks against the local database created a gathering at
Ventspils and a map-selected place; independent reads confirmed their coordinates
and exact meeting time. Chat delivery, isolated drafts in two tabs, private-photo
thumbnails, consent denial, a 60-character Cyrillic name and keyboard focus were
verified. Automated browser file selection was blocked by the extension's file
access permission in this run; storage/access tests and thumbnail rendering passed,
but this run does not certify the actual browser file-picker step.

The deployed app passed signed-in desktop 1440x900 and phone 390x844/360x640
checks. Tomorrow, city selection and map taps updated the draft correctly; the
expanded map and submit button remained reachable, with no horizontal overflow
or console errors. Account linking and moderation access remained visible. Public
forms were left unsubmitted; synthetic data stayed local. These viewport checks
do not certify a physical iPhone keyboard or Safari permission behavior.

Maincloud accepted the module with data deletion prohibited and no migration
operations. Public health reports the database available and authentication
enabled. The account-wide 40,000 TeV limit was freshly verified enabled. The
tunnel container, its start time and all 12 unrelated containers were unchanged.
Mirror audit and permissions passed. Local helper ports 9340 and 9350 were
stopped, temporary fixture credentials removed, and all 648 retained test-database
paths checked for regular-user access. Browser sizing was reset and attached
verification tabs closed; two older local test tabs had detached from browser
control and were left untouched.

## Updating

Follow [README.md](README.md). Use `--services tuvuma` for app updates so the
random tunnel address stays unchanged. A tunnel restart can assign a new address;
update both the mirrored origin and exact provider callback before calling the
preview ready. Guest sessions do not transfer between domains.
