# Current cloud-first ops acceptance

Status: unfinished. Private `ropepop/ops:main` is the shared source of truth,
with one writer. Use [Cloud development](CLOUD_DEVELOPMENT.md) for the existing
commands. This file records current acceptance; the
[October 5 report](../archive/cloud/CLOUD_BROWSER_TRIAL_2026-10-05.md) and
[October 4 archive](../archive/cloud/CLOUD_UNIFIED_TRIAL_2026-10-04.md) retain
original failures, timings, identities and historical trials.

The verified common repair checkpoint is
`d9a2ec74ad0256ac3bdfbdba2e507be38f45930f`. Mac saved it; cached Codex and the
second fresh Cursor task received it, passed the affected checks and remotely
verified the same commit. This proves source receipt and those checks, not the
full independent deployment and real-use journey.

## Current evidence

| Area | Verified scope | Still required |
|---|---|---|
| Repository | Pixel history, three reversal commits and all 19 comparisons; preservation, isolation and source-only handover checks | Exact receipt at every new handover |
| Mac | Shared setup, active checks and earlier signed-in journeys/quiet | Full independent cloud acceptance with Mac unavailable |
| Codex | Cached checks and public HTTPS passed; native VPN key saved and published; all eight runtime bindings ready, but managed VPN startup failed and TCP grants remain empty | Recover managed startup, prove fresh coding-task access, durable enrollment, direct deployments and signed-in journey |
| Cursor | Fresh task received clean `083e94b6`, all nine bindings and setup twice; module/server deployment and Pixel artifact/runtime checks passed; later exact `2fbc8713` journey proved activation/code/cleanup; exact `2e3c7bd2` current browser release identity and passive quiet both passed | Whole accepted journey after matching preflight; earlier failed journeys remain failed |
| Ticket server | Direct Cursor release `20261005T115157Z`, clean `083e94b6`, standard validation and all four immutable HTTP release headers matched; database module accepted separately | Independent Codex deployment |
| Pixel | Installed signed `d9a2ec74` APK `1328` independently verified; UID/dataDir and selected configuration/journals retained; six runtime assets fresh, targeted validation and direct idle health passed | Independent Codex deployment; original Cursor lock cause remains unknown |
| Authentication | Raw-token restoration/subscription in both cached clouds and both new Cursor tasks; native signed-expiry and browser replacement/renewal contracts | Fresh Codex restoration; live production-token expiry/vault replacement was not exercised |
| Real use | Cursor's new postdeployment activation/code/dismissal/cleanup at exact `2fbc8713`, with fresh displayed pictures | Its final quiet failed; whole accepted journey in both clouds remains required |

At `99ef0381`, Codex setup took 17.850 seconds, the full synthetic browser
fixture 211.259 seconds and the 44 Android tests 44.809 seconds. Its native
Gradle cache worked without an override. Cursor setup took 12 seconds and its
full native browser fixture 194 seconds. Its first Android launch exited 127
before Gradle started because the receipt helper reset the working directory;
that failure is retained. One separately authorized corrected command passed
all 31 supervisor and 13 Facade tests in 40 seconds, using its native cache.
Original outputs remain private and user-owned; owned fixture resources were
removed. No production operation occurred in these check phases.

## Provider boundaries

The older Codex inventory reported revisions 48/48 with seven optional bindings
and unknown readiness. The published sidebar showed unrestricted HTTP and
Tailscale not set. Presence does not prove delivery to a fresh task.
The old published draft disables editing. The native account-settings route
opened a fresh draft and republished its eighth Personal publisher binding.
The private vault visibly restricts all eight to ops. The new setup runtime
initially confirmed eight nonempty bindings and enforced HTTP, desired/observed
revision 8. Its mandatory later readiness recheck returned unknown; that does
not prove readiness or a denied request. Clean `083e94b6` and two setup runs
were verified, but no native publisher import or production request ran.
VPN remains unconfigured and TCP grants empty. Fresh coding-task selection and
independent deployments remain unproved.

A later read-only capability check of that same published setup reports
matching revisions 11/11, current observations, unrestricted HTTP with unknown
enforcement and all eight bindings with unknown readiness. Its declared tools
still expose no VPN credential/tag field. The bound draft's older base version
does not verify the newer open editor. No credentials or connections were used.

The offered configuration exposes HTTP `allowed_domains`, without a durable
OAuth/tag/non-ephemeral sidecar field, TCP-grant setter or fresh ops task
selector. The observed native editor asks for a reusable auth key; the current
official guide documents reusable, ephemeral keys. Ephemeral refers to offline
device removal, separately from auth-key expiry. Ordinary auth keys expire
within 90 days; durable enrollment through that field remains undocumented.
The signed-in Tailscale key form also enforces 1–90 days. Disabling a device's
key expiry does not extend that enrollment key for new cloud VMs. No key was
generated, saved or presented as non-expiring.
The actual newer open editor was checked separately: draft
`cecfgdraft_22ff51b0fb94819ca40cb483b730357b`, revision 1, is based on the
published eighth-binding version above. Its live tools likewise expose no
managed OAuth/tag setting, and its draft read omits VPN state. The native
Advanced section visibly contains only the reusable auth-key field. Cursor's
existing OAuth secret remains unchanged; copying it into that field would be
an unverified experiment, not durable-access proof. No new key or grant was
created.
The directly opened October 5 guide now supports split DNS/MagicDNS and no
longer contains the older indexed SSH prohibition. The installed runtime
documents raw TCP through its separately authorized listener. Whether native
VPN Save/publication supplies those grants automatically remains unproved;
the preconfiguration VPN=false/TCP=0 snapshot cannot predict that result.
Publication or an ordinary Work chat does not prove a fresh ops coding task.
Missing native OAuth controls alone do not prove a repo-owned route cannot
work. The user requested repo-owned enrollment, overriding the installed
guideline's preference for managed VPN controls; actual proxy denials and
enforced policy remain binding.

At exact `2fbc87131d9db15cacb731657916d2621a129ce2`, the actual newer setup
executor refreshed dependencies in 24 seconds and made one strict public
Tailscale HTTPS request, HTTP 200. A separate authorized native capability
probe used the recipe's checksum-verified Tailscale 1.102.4 without installing
a daemon, authenticating or enrolling a node. Its setup took 22 seconds.
The single native command ran 13:43:27.608–13:43:28.475 UTC, 0.868 seconds,
exit zero, but failed: both outer proxy CONNECT responses were 200, then two
native connection/Upgrade attempts returned `403 Forbidden`. No Noise handshake
or successful identity response occurred. No timeout, certificate error or
HTTP80 fallback was detected. The origin of the 403 is not established.
The native command's zero exit does not make this a pass. Public HTTPS success
does not prove relay transport, OAuth, private SSH or deployment authorization.

The later read-only setup observation was current/running/connected, revision 12/12,
HTTP unrestricted with unknown enforcement and all eight bindings unknown.
VPN remains false and TCP grants empty. Credentials, draft and access settings
were untouched. This proves a blocked native transport in this setup executor;
a fresh published coding-task executor remains untested. Adding an OAuth
branch cannot resolve this observed pre-authentication failure. Keep the one
existing deployment owner and its failed-access guards; no alternative tunnel,
proxy bypass, weaker HTTPS, Mac relay or expiring-key substitute was added.

The independent Cursor control command later completed a Noise handshake and
received the identity response at HTTP 200. It used the same pinned native
version and preserved its saved node state. This establishes a working Cursor
control path at that later time, without identifying the responder responsible
for Codex's earlier pre-authentication 403 or proving fresh Codex access.

The user generated the prepared native Codex enrollment key and explicitly
authorized saving it in private ops. Root privately transferred that existing
key, saved it, closed its one-time display, and published the environment.
The UI now shows `Tailscale Configured` and `Environment published`; Only me,
the shared recipes and eight binding declarations remain in place. Actual
runtime VPN/TCP access and fresh coding-task verification remain separate gates.
The form's prepared enrollment-key setting was 90 days; the generated key's
exact expiry date was not observed. Publication and disabled device expiry do
not establish indefinite enrollment. Cursor's OAuth owner is unchanged.

Postpublication version `cecfgver_6ac3e536e84c819c9f500acdfbf5562c` is reflected
in the same bound setup runtime. Desired/observed revision 16 was current;
HTTP unrestricted/enforced and all eight bindings ready. The actual policy
reported VPN configured, but startup failed with `vpn_enrollment_failed` and
`environment_startup_failed`; no TCP domains or CIDRs were granted. Source
start failed to fetch at 18:02:04.573–18:02:05.091 UTC, 0.518 seconds, exit 1.
Setup, SSH checks and remote finish were therefore not run. Later read-only
revisions 17 and 19 retained the same failure; revision 19 observations were
current, runtime connectivity connected and all eight bindings ready. No
supported sidecar diagnostics or exact-configuration restart action is exposed
by the setup tools.

Independently, Tailscale shows a `codex-environment` device created at 18:01 UTC,
tagged `ops-codex`, connected, with device expiry disabled. This does not match
an exposed runtime identity or establish usable provider routing. It prevents
assuming that an invalid key caused the provider failure. The causal owner
remains unknown; this failure is not attributed to the earlier native 403.

The existing deployment owner now requires a TCP CIDR matching its selected
literal destination before SSH. Its disposable regression first demonstrated
that the former guard accepted empty domain/CIDR arrays and reached SSH;
the repaired guard rejects missing, empty, domain-only and unrelated grants.
Disabled VPN remains blocked; narrow and whole-tailnet CIDRs admit both fixture
target checks. The complete existing credential/preservation/
cancellation fixture passed. This fixes the repo guard, not provider startup.

Cursor's latest observed active Build is
`bld-20261005-00000000-0000-4000-8000-000000000000`, prepared from `99ef0381`.
Update stale builds remains enabled at threshold zero. Native Start Agent
launched the publisher task from that Build; it refreshed to `083e94b6` before
work. Earlier tasks retain Build `bld-20261005-00000000-0000-4000-8000-000000000000`.
The first rejected GitHub access and stopped; the second deployed Ticket and
built a signed APK. Later successes do not establish the
cause of the earlier GitHub or SSH failures, which remain in the dated report.

The publisher task then deployed/validated Ticket and verified its exact HTTP
release identity. Its final mirror audit exited three for only the new release
metadata. A separately reviewed cloud pull/audit aligned two intended files;
scoped finish submitted and remotely verified
`9ef0113f8d4d654570426c15d5a0bed1febd8114`. Mac received that exact commit,
preserving its report edits and unrelated work. This handover does not relabel
the original audit as a pass or establish Pixel/cloud real-use acceptance.

At clean `b94d6e36760b2f78cf737cfa41307df7ad989687`, Cursor's new passive
quiet check passed, but its temporary installation admission exited 11 before
any installer or targeted validation ran. All reported current capture, lease,
ownership, cleanup and publication guards were inactive. The blocker was a
temporary classifier treating settled `client_disconnected` as active demand.
Independent source review confirmed the canonical monitor accepts matching
`idle`, `stopped` and `client_disconnected`; actual durable demand has separate
typed fields. The original failed receipt and pre-install recovery remain.
A separately reviewed temporary correction passed offline positive/negative
cases, one fresh quiet check and current admission. The existing installer ran
once: package installation reported Success (102468 ms), then
`redeploy_component` rejected another active runtime mutation. The combined
command exited 1 after 283 seconds; targeted validation did not run in that
phase. A later read-only cloud command independently verified the actual
installed APK `1328`, production signer, embedded product `d9a2ec74`, UID/dataDir
and retained configuration/journals. Current lock was absent and direct health
idle. Maintenance receipt read exited 255 and the exact live rejection receipt
was absent; the original cause remains unknown. This diagnosis skipped setup
despite the cached-resume rule; the later phase ran the mandatory refresh.
After that new 12-second successful setup, one existing targeted operational
validation passed: six asset hashes matched before its exact successful
targeted health receipt. The native
command took 46467 ms; its enclosing admission/validation wrapper took 276
seconds, exit 0. Post-validation installed identity was unchanged and direct
health idle. No reinstall or runtime redeploy was needed. The earlier rejected
step remains failed; a complete new real-use journey remains required.

## Product and deployment boundaries

Ticket's Spacetime module and Docker consumers have separate existing owners.
`deploy.sh` does not publish the module. Publish changed module source to the
existing production database with `--delete-data=never` before restarting its
consumers. SSH access does not provide Maincloud publishing access. Keep native
publication acceptance, Docker release and immutable HTTP source headers as
separate proof; standard service validation alone does not establish them.
The first actual native publication in Cursor was rejected with HTTP 403;
that runtime login was not authorized to publish. No consumers restarted
in that phase. Earlier database listing was inconclusive, not this rejection.
Mac's existing native publisher login lists the target. Its existing raw token
has been saved as `OPS_SPACETIME_PUBLISH_TOKEN`, an ops-only Cursor Runtime
Secret; the native vault visibly lists nine bindings. Fresh task
`bc-00000000-0000-4000-8000-000000000000` received all nine and clean
`083e94b6`. Corrected pinned-toolchain build and one native publication accepted
`Updated` of the existing target, with deletion disabled. Uploaded WASM SHA-256
is `3f36ccd9f18abe2a72a587d78e97c7f698eadcfcd9b9a89c216a02d60135b0bc`.
Its first build used Cargo 1.83 because the new shell omitted `env.sh`; that
exit-two failure is retained separately from the corrected build's success.
Codex's native private binding and initial republished runtime delivery are
confirmed; its later unknown readiness and no-publication boundary remain. Use the
temporary native CLI import recipe; never substitute the Ticket cookie.

The saved bootstrap repair initializes an absent phone report while preserving
an existing report and its original timestamp. Server demand and relay resets
are unchanged. Old-code regression failed; the repaired normal suite and actual
deployed-source upgrade passed, followed by affected checks in both clouds.
It prevents future overwrites; it cannot reconstruct an already-erased report
or make change-driven phone reports into a heartbeat.

The quiet owner now allows both sequential shutdown graces and accepts exactly
`idle` or `succeeded` as settled code health. Current work, authority, freshness,
capture and ownership guards remain. Exact journey completion remains separate.
Manual supervisor restart honors stop failure and reports failure before an
old healthy listener can hide it; cancellation propagates. Old-code failures
are retained. Fixed native fixtures, all 44 Android checks and independent
reviews passed.
These repairs have not established installed-device acceptance.

The second fresh Cursor task's original passive admission failed at natural
quiet, before installation. Membership restored and no action/viewer ran, but
compact inactivity was not established. A later independent health read found
settled stream/client/encoder/capture/panel and recovery state. It did not prove
relevant saved fences, queued work, installed UID or recovery. Missing fields
are unknown, not proof of active use or permission to install.

A new passive `99ef0381` check passed in five seconds with no viewer/action.
Its success receipt omitted attention/outcome facts. A synthetic regression
then proved that the final asynchronous reads could miss a late blocked state;
the existing checker now rechecks those typed facts after the reads. This does
not prove that the earlier live check encountered that race. Both clouds
passed the saved repair's full native fixture. Cursor's subsequent passive check
passed with attention, bad outcome and subscription failure explicitly false;
journals and recovery remain separate from quiet and installation admission.

Cursor's pure signed `d9a2ec74` build and read-only recovery completed. Installed
package UID is 10205, valid canonical configuration was retained, and the actual
installed APK recovery matched its remote hash and signer. The first ephemeral
parser classified the reauth journal as ambiguous. Comparison with the actual
owner proved a consistent retained `needs_attention` terminal, with no active
product work. The original parser receipt remains unchanged; physical
uncertainty is preserved and no replay is allowed. That recovery phase admitted
no lifecycle/install and changed no journal. The later package-install Success
and rejected runtime action are recorded separately above. Recovery files
remain private and user-owned. APK recovery alone is not app-data restoration
proof.

Current admission must use the existing applied product snapshot, server relay
demand, fresh phone health and relevant saved checkpoints/journals/mutation
owner. Stop on active or ambiguous consequential work. A normal native Ticket
stop/start, if needed and safely admitted, must stop successfully before start;
require a new populated report and new quiet check afterward. Do not use deep,
force, timer cancellation or a wrapper that could install/stop the whole app.
Restart itself is not quiet proof. Preserve old terminals and uncertain effects.

The earlier Cursor activation/code journey completed its exact results and
cleanup, then failed final quiet. Older Codex cleanup/quiet also remain unproved.
Later passive observations do not convert those attempts into passes. Do not
replay their actions. A new trial after deployment is a new bounded operation.

The new exact `2fbc8713` Cursor journey ran 13:09:28–13:42:02 UTC, 1954 seconds,
exit one. Its new activation, control-code presentation and cleanup milestones
passed by 13:10:38, with authentication/subscription and displayed video proven.
It stopped at the single final full-health refresh: `capture_inactive=false`;
all other inactivity, warmth, ownership and freshness guards passed. This flag
means `secureWindowCaptureBypassActive` was not exactly Boolean false. It does
not distinguish true from a missing/malformed field, nor prove an active
capture process. The original flag value and cause were not retained in the
sanitized receipt. One console error and absent optional activation frame
counters remain separate evidence limits.

Its extra version preflight failed before that journey and used the wrong
`/api/v1/auth/session` route. Only `/api/v1/livez` emits the four immutable
release headers. Expected-release HTML and passive quiet passed, but continuing
without the full preflight match remains a procedural gap. No Cloudflare header
stripping was established. One corrected `/api/v1/livez` postcheck at
13:49:48–13:49:49 UTC also exited one; HTTP200 and all four match flags were
false. Its original receipt omitted numeric status and error details, so the
cause is unknown. That phase refreshed dependencies in 13 seconds and stopped
without a quiet check, retry or action. Both failed checks remain failed.

One subsequent read-only Cursor snapshot used the existing deployment/SSH
owner and direct Pixel health reader, 13:56:49–13:57:09 UTC, 20 seconds, exit
zero. The field was present, Boolean false; live `ro.debuggable` and
`disable_secure_windows` were both zero, with no saved restore file. Session
was `client_disconnected`, recovery idle, and stream/clients/encoder/panel
inactive. An idle `--monitor-once` process was present. This establishes those
current settings and inactivity facts, not the original failure's cause or a
complete browser quiet pass. No product repair is justified by this snapshot.
The diagnosis initially read product files before mandatory start; that
procedural deviation is retained. Source start then verified exact `2fbc8713`
and setup passed in 11 seconds before any connection. No repair, restart,
settings write, new journey or replay occurred.

A new Cursor passive check at exact `2e3c7bd2` passed on October 5,
17:31:36–17:31:41 UTC, five seconds, exit zero. Authentication, applied
subscription, every fixed quiet guard and the final reads passed; the derived
capture-inactivity guard was true. No viewer, action, forced cleanup or extra
health read was used. This proves current quiet, not the original failed
journey's cause or retrospective acceptance.

Its separate anonymous `urllib` release probe received HTTP 403, with no
redirect and none of the four release headers. The expected cleanliness value
was corrected to `clean` before that request: the server's field is the
`clean`/`dirty`/`unknown` enum, not a Boolean string. The response does not
establish that the deployed release changed or identify which responder denied
the request. Current release identity requires its own successful observation;
the earlier failed probes remain failed.

A separate read-only native Brave navigation at 17:35:07–17:35:09 UTC,
two seconds, exit zero, received HTTP 200 without a challenge or redirect.
All four release headers were present and matched the actual accepted server
release, including `x-release-dirty=clean`. It used no session token and kept
TLS and sandbox enabled. Current release identity and passive quiet are now
verified separately; neither observation repairs the original journey's
missing pre-action check. The anonymous standard-client 403 remains a failed
request with no established causal owner; use the working native-browser route
for browser acceptance instead of weakening server or network protections.

## State ownership and remaining acceptance

Use one `OPS_TICKET_SESSION_TOKEN` in each existing private runtime vault;
keep Mac's signed-in Brave profile. No copied profiles, Google cookies, custom
session store or credential output. The product owns expiration/renewal; native
real-server tests reject correctly signed expired sessions, and representative
browser tests cover replacement and renewal. Production-token aging and live
vault replacement were not exercised; waiting for natural expiry is not an
additional acceptance gate. Replace an expired token through normal sign-in,
preferring the user's passkey.
Keep production identities, application data, journals, mirror conflict checks,
device locks and recovery safeguards. APK recovery does not prove app-data
restoration. Keep private material outside source, Build snapshots and reports.

1. Use the verified native browser for Cursor's release preflight and complete
   a whole accepted journey after that match. Current passive quiet and release
   identity, module/server deployment and Pixel artifact/runtime checks passed;
   the earlier failed journey remains failed and must not be replayed.
2. Recover the existing published Codex ops VPN through supported provider
   controls, then prove fresh coding-task readiness and matching TCP CIDRs.
   Establish durable enrollment or its renewal procedure; the saved native key
   does not establish indefinite fresh-task access. Reuse repo-owned enrollment
   only after actual native transport and enforced policy permit it.
3. Each cloud independently deploys and validates Ticket and Pixel with Mac
   unavailable, then completes one bounded activation/control-code journey,
   exact durable completion, dismissal, cleanup and normal quiet.
4. Verify fresh/cached setup and changed dependencies, finish the complete
   Mac → Codex Cloud → Cursor Cloud → Mac trial, save sanitized results on
   GitHub and synchronize Mac. Use supported app controls for the obsolete
   Pixel project/shortcut; archive its old private repository after acceptance.

Eight inherited code-size failures remain separate, with their limits unchanged.
Any unresolved required access or verification gap keeps this status unfinished.
