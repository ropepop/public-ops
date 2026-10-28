# Public preview contract

This is an inclusive casual-meetup preview for adults, with individual profiles,
guest sessions and optional linked recovery. The account owner is the sole
moderator. Age is self-attested; this is not identity verification or broader
launch certification. No real name is requested.

## Entry and optional profile

One explicit adult-and-community-rules confirmation opens the map. Nickname,
exact age, profile details, photos and account linking are optional. Map, Chats
and Profile are the main controls; More contains Places, Gatherings and Settings.
Text chat does not require private-photo consent. Photo and exact-location
sharing retain their separate controls and permissions.

New guests have an empty nickname and numeric age `0`, meaning undisclosed.
`profile` requests accept only integer `0` or `18–99`. Changing a stored
undisclosed age to a supplied age requires literal `ageDisclosed: true` in that
request, so an older page cannot silently save its default age. Clearing age
sends `0`. Existing saved ages remain unchanged. No new schema is needed.

Returning sign-in goes directly to `/auth/login` without creating a guest.
Cancelled, failed and unlinked-account navigation returns to the app with a
translated status. Failures before account linking commits preserve the guest;
an interrupted completed link is recovered by signing in with the same account.

## Discovery

An adult guest with a saved approximate location is discoverable without a
nickname or supplied age. Unnamed profiles use the translated Guest label.
No location is fabricated. The default full age range includes undisclosed
ages; narrowing either age bound excludes them. Age `0` is never displayed.

Public optional multi-choice labels live in a private companion row, projected
with the public profile. Gender choices are man, woman, non-binary and
self-described. Orientation choices are straight, gay, lesbian, bisexual,
pansexual, queer, asexual, questioning and self-described. Custom descriptions
are at most 40 Unicode characters. Looking-for genders are informational and
never restrict contact. Omitting all label fields preserves existing values;
an absent companion row means undisclosed, never an inferred legacy value.

Browse filters are ephemeral. Everyone includes undisclosed profiles. A specific
label filter matches any selected disclosed label and includes undisclosed
profiles only when explicitly selected. Existing conversations and contact
remain available when a person is excluded from the nearby filter.

## Cases and selected originals

`POST /api/action` accepts `report` with `kind` profile/message/photo/place/gathering,
`target`, `resourceId` (profile defaults to target), `reason`, and optional
`evidence`. Evidence contains at most five explicitly selected references:
`{kind:"message",id}` or `{kind:"photo",id,message}`. A private photo requires
the actual received message ID in `message`. The database validates current
access, participation and target association. Extra reference text is discarded.
Message evidence shares actual text only; photos require the separate explicit
photo selection. Media-only and location-only messages cannot create empty text
evidence. No thread or precise coordinate is attached automatically.

Public photo submission explicitly grants review access to that original.
The moderator can read only selected original messages/photos through
`GET /api/case-evidence?caseId=<opaque number>&index=0..4`, using the requesting
session's database procedure. This case grant survives subsequent blocks and
consent withdrawal. It does not widen ordinary private-media access. Deleting
an original removes its evidence availability; no retained content copy exists.
Removing a message blanks its content but preserves its history position.
Broader public profile/listing context still follows ordinary visibility;
blocking or suspension withholds it even while selected originals remain readable.

`GET /api/account` reads current own activity. Moderator-only queue values are
`photos`, `reports` and `appeals`; `activity` is the default. `caseId` uses a random opaque case number. Pagination cursors are local readable
receipt ranks for own activity, or moderator-only ranks for the admin queues;
no global case counter is exposed to ordinary users. Own pagination uses readable owner
receipts; a subject cannot discover a pending complaint merely because they
are its target. Queue reads inspect at most 64 ranks and return at most 25 entries, including across expired/deleted gaps. Unauthorized, missing
and expired specific case reads have the same denial.

`moderate` takes `caseId`, `action` and `reason`. Public-photo submissions are
approved or rejected. Reports may be dismissed, reported content removed,
or access suspended; restoration remains available from the suspended list.
Adverse decisions require a reason. A reporter receives only generic pending,
no-action or action-taken feedback and their own submission/appeal status,
never another person's sanction or moderator narrative. A subject sees only
their own decisions and reasons, never the reporting identity. There are no
report-count bans or automatic moderation decisions.

`appeal` takes `caseId`, the original `decisionId` and `text`.
`reviewAppeal` takes those identifiers, `outcome` uphold/reverse and a reason.
The original eligible decision can be appealed once; appeal outcomes do not
generate another appeal. Deleted content cannot be recreated by reversal.
A restriction records its current originating case. Reversing an older
decision cannot lift a newer restriction or override a newer photo verdict; duplicate active suspension is denied.
Identical completed legacy photo verdicts keep the same original decision.
Only public submissions offer approval/rejection; ordinary photo complaints
offer dismissal, removal or suspension, including complaints about private photos.
Deleting a pending public original ends only its open submission without an
adverse decision or appeal. Ordinary complaints and existing adverse history
remain reviewable; photo deletion does not start the account-deletion clock.

## Restricted sessions and deletion

A suspended bound identity retains its cookie and restricted session. It can
read its own activity, appeal an eligible original decision and delete its own
account. Normal discovery, messaging, media, uploads and ordinary actions remain
denied. A valid linked-account login can bind a fresh restricted session. A lost
guest capability cannot be recovered. Status events keep restriction distinct
from session deletion; they expose no case contents. Each session-status read
uses the bound caller's database procedure. Empty cached views and unavailable
status probes cannot invalidate a still-valid guest capability.

First deletion of an involved account ends the multi-party case/appeal and
atomically strips parties, resource/evidence references, all narrative text,
moderator text and appeal text. Only an opaque number, category, status/outcome
codes, dates and fixed expiry remain for 30 days from that **first** deletion.
The surviving participant keeps only an authorization receipt for their safe
outcome; otherwise the minimized row is moderator-only. Later deletion never
extends expiry. Every account/evidence read checks database transaction time;
scheduled purge removes expired cases and receipts. A cached view is not an
expiry-sensitive case read.

If that deletion would strand a surviving account's current restriction, a
self-only review keeps the same original decision identity and content-free
appeal state. It contains no deleted person, old complaint or evidence. A pending
request remains the same pending request without copied text; a completed appeal
does not gain another chance. This is the surviving account's ongoing state,
not an extension of the old case's retention. Purging the old case neither
restores access nor deletes the self-only review route. Account deletion still
removes that account's content and ends its sessions.

## Compatibility and proof

Existing domain tables and message history are preserved. Additive private
companions, procedures and the minimal own-status view ship before the app.
Older profile clients cannot erase labels by omission. Old adverse mutation
callers must provide reasons; refresh a previously open moderator tab.

Legacy reports are imported as profile complaints using only their recorded
reason; missing original evidence/decision reasons are marked explicitly.
Legacy import inserts at most 25 cases per call and scans the legacy prefix
until its one-time done flag is set. This is not a constant-scan migration for
large old datasets. The pre-rollout read-only aggregate was zero legacy reports
and zero pending public photos; recheck before publishing. If nonempty retained
history is substantial, stop and review the import cost before upgrading.
Ordinary reads return immediately from migration after the done flag.

Use the existing scoped gate, real HTTP/database and OIDC owners, independent
privacy checks and the explicit history upgrade owner in [README](README.md).
Browser acceptance must use the exact copied candidate before public rollout,
then the deployed bytes. Live synthetic deletion intentionally leaves minimized
anonymous case receipts until their fixed expiry; do not claim zero case rows.
The October 21 fresh magic-link flow reached the callback and returned
`adult_guest_required` for an unmapped provider identity without a linked adult
guest. The existing moderator session remained authenticated; fresh linked
recovery is not proved, and no retry is implied. Physical iPhone and real-GPS
behavior remain separate proof.

For the restricted-screen lifecycle regression, compare the real same-origin API
with the rendered page: one eligible case/decision must produce one restriction
notice, one case card and one appeal form. Repeat after reload, language changes
and polling before submitting once. The existing inert client renderer alone
does not establish DOM lifecycle behavior.
