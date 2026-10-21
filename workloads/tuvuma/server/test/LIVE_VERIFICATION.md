# Scoped live acceptance fixture

Run only after the rollout coordinator has activated and identified the release.
This script creates two fresh, clearly labeled guest accounts through ordinary
HTTP calls. Neither receives a location or an account link. It never configures
the database, changes roles, reads browser cookies, or deletes an existing account.
Every modifying phase verifies the recorded guest identity and its unprivileged
status first. A private state file records only the fixture's own capabilities.

Run from `workloads/tuvuma/server`. Use the exact current public origin (no trailing
slash), release ID, and a new absolute state path inside a private directory.
The script creates that directory with mode 0700 and its state with mode 0600.
Do not paste or publish the state file. Stdout contains only IDs, labels and checks.

```sh
node test/live-verification.mjs seed https://CURRENT-ORIGIN /tmp/tuvuma-live-RUN/state.json RELEASE-ID
node test/live-verification.mjs status /tmp/tuvuma-live-RUN/state.json
```

`seed` uploads a public image awaiting review and a private image, then proves that
the other guest cannot retrieve either. The neutral image visibly says
**MIGRATION TEST**, includes the run ID printed by the script, and is also saved as
`state.json.preview.png`. Seed does not place either profile on the public map.

In the existing signed-in Brave moderator session, open Settings → Moderēšana.
Find the image with the exact run ID and confirm its image URL matches the printed
public media ID. Before any decision, compare the same-origin `photos` queue
response with the rendered fixture: one matching case must produce exactly one
card and one decoded preview (`complete` and `naturalWidth > 0`), with no lingering
loading status or `Invalid HTML position` console error. Repeat after reopening
the queue and switching LV → EN → RU → LV. This real DOM check owns the photo-card
binding regression; an API response or the inert client renderer alone cannot
prove that the image card rendered. Do not act on unrelated queue entries.

Approve only that fixture. Record the rendered image and the
successful approval as browser evidence, then run:

```sh
node test/live-verification.mjs verify /tmp/tuvuma-live-RUN/state.json
node test/live-verification.mjs privacy /tmp/tuvuma-live-RUN/state.json
```

This checks persisted approval and media retrieval, stripped metadata,
unauthenticated access and ordinary-user moderation denial, wrong-origin denial,
private consent and revocation, duplicate message nonce handling, live message
notification, reconnection, and readback. All messages stay between the two fresh
guests. If approval is still pending it stops before those writes.
The separate `privacy` phase proves ordinary guests cannot suspend another user,
blocking hides public and private media and prevents message delivery, and
unblocking restores public media while leaving private consent revoked.

The moderation pane has no profile/chat link. To reach the fresh guest from the
existing browser without adding a public location, the coordinator may explicitly
supply the **existing owned moderator's** profile ID to this optional phase:

```sh
node test/live-verification.mjs contact /tmp/tuvuma-live-RUN/state.json OWNED-MODERATOR-PROFILE-ID
```

It sends one labeled invitation from guest A, using a persisted nonce. In Brave,
open that new conversation, inspect the avatar/message rendering, and send the
exact `UI reply RUN-ID` phrase printed by `status`. Then confirm the actual reply
was stored and received by the guest:

```sh
node test/live-verification.mjs reply /tmp/tuvuma-live-RUN/state.json
```

API readback does not claim browser click/render evidence; record that separately.
Do not supply another person's ID or use the contact phase without the coordinator's
explicit choice of the owned target.

Finally delete only the two fixture accounts and their media:

```sh
node test/live-verification.mjs cleanup /tmp/tuvuma-live-RUN/state.json
```

Cleanup first verifies each current session still identifies the original fresh
guest, removes that guest's media and proves it unavailable, then calls the normal
owner account-deletion route. It checks ended sessions and removal of the peer's
conversation, and removes the now-dead capabilities from its private state file.
Confirm the fixture conversation and moderation items have disappeared in Brave
and close only task-owned tabs. Keep the sanitized check record with the release
evidence; remove its preview/private directory when no longer needed.

Commands use a lock and atomic state writes. An uncertain creation/upload is not
automatically replayed. Keep its state, inspect it, and use cleanup for known
identities; an unidentified creation or failed cleanup remains explicitly
unverified. Never substitute a real account's capability to finish a fixture.

The fixture's local tests cover all phases against a populated loopback database.
Record the actual release and separate browser approval/render/reply/cleanup
evidence for each authorized live run; a historical fixture pass is not current
acceptance.
