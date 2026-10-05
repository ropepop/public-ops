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
| Codex | Cached checks and public HTTPS passed; prior VPN configuration published; fresh Edit failed at VPN enrollment. Replacement Reusable/Ephemeral key now saved in the draft, but publication failed | Recover publication and managed startup, prove fresh coding-task access, automatic enrollment with the accepted key-renewal process, direct deployments and signed-in journey |
| Cursor | Fresh task received clean `083e94b6`, all nine bindings and setup twice; module/server deployment and Pixel artifact/runtime checks passed; later exact `2fbc8713` journey proved activation/code/cleanup; exact `2e3c7bd2` current browser release identity and passive quiet both passed | Whole accepted journey after matching preflight; earlier failed journeys remain failed |
| Ticket server | Direct Cursor release `20261005T115157Z`, clean `083e94b6`, standard validation and all four immutable HTTP release headers matched; database module accepted separately | Independent Codex deployment |
| Pixel | Installed signed `d9a2ec74` APK `1328` independently verified; UID/dataDir and selected configuration/journals retained; six runtime assets fresh, targeted validation and direct idle health passed | Independent Codex deployment; original Cursor lock cause remains unknown |
| Authentication | Raw-token restoration/subscription in both cached clouds and both new Cursor tasks; native signed-expiry and browser replacement/renewal contracts | Fresh Codex restoration; live production-token expiry/vault replacement was not exercised |
| Cloud devices | Exact `ee8b147`: cached Cursor enrolled twice with distinct ephemeral identities, authenticated server SSH and removed both automatically; Pixel SSH passed. Approved 15 old offline nodes removed; all seven permanent devices now have expiry disabled. Codex replacement creation/entry complete | Codex publication recovery, actual key expiry and fresh managed-VPN proof; fresh Cursor Build and interrupted-offline lifecycle |
| Real use | Cursor's new postdeployment activation/code/dismissal/cleanup at exact `2fbc8713`, with fresh displayed pictures | Its final quiet failed; whole accepted journey in both clouds remains required |

The [October 6 lifecycle receipt](../archive/cloud/CLOUD_DEVICE_LIFECYCLE_2026-10-06.md)
records the accepted temporary-device policy, real Cursor reconnect/removal
checks and approved cleanup. The 90-day Codex renewal plan does not establish
a repair for its managed startup failure.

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

### Codex, reassessed from the ground on October 5

Keep one private ops environment and the existing repository commands. GitHub
owns saved source; the published environment owns its prepared tools and access;
each coding task owns its separate working state. A setup conversation, a
legacy cloud task and a fresh task using the current publication are different
receipts. Prepared caches do not replace source synchronization or dependency
refresh before product work.

The current [official environment guide](https://learn.chatgpt.com/docs/environments/cloud-environments)
requires publication followed by a new-task access test. It documents reusable
**and ephemeral** Tailscale keys and split DNS/MagicDNS. Ephemeral means offline
node removal, not indefinite enrollment-key validity. It currently lists native
computer/browser use as unsupported; our command-run Firefox recipe has cached
test proof, while fresh authenticated-task proof remains required. The fetched
page no longer contains the older indexed SSH prohibition. Installed runtime
guidance describes separately granted TCP CONNECT; actual destination policy
and authenticated checks must establish SSH access.

The earlier October 5 UI showed `Environment published`, `Tailscale Configured`,
Only me, `ropepop/ops`, the shared install/start recipes and eight binding names.
The user-created key was privately saved under explicit authorization; it was
not printed or committed. Configuration is
`cecfg_6ac09670163c819c8d552fff6d5972c8`, published version
`cecfgver_6ac3e536e84c819c9f500acdfbf5562c`.

The earlier bound setup-runtime observation was current at revision 19/19:
HTTP unrestricted/enforced, connectivity connected and all eight bindings ready,
but observed startup **failed** with `vpn_enrollment_failed` and
`environment_startup_failed`. VPN is configured, yet TCP domain/CIDR grants are
both zero. Source fetch failed at 18:02:04.573–18:02:05.091 UTC, 0.518 seconds,
exit 1; setup, SSH checks and remote finish were not run. No supported sidecar
diagnostics or exact-configuration restart action was exposed. Reading the saved
conversation again does not establish a newer runtime observation.

Tailscale independently showed a connected `codex-environment` node created at
18:01 UTC, tagged `ops-codex`, with device expiry disabled. The provider exposed
no identity to match that node, so connectivity and the failure remain
unreconciled. Neither observation proves an invalid key or usable SSH. The
earlier repo-native Upgrade 403 occurred before enrollment and has an unknown
responder; it is a separate failure, not an established cause of this one.

On October 5 the creation form was prepared with Reusable on, Ephemeral off and 90 days;
the generated key's exact expiry date and settings were not independently
verified. The prepared form differs from the current official recipe; that is
not a proved cause of startup failure. Disabled device
expiry does not extend enrollment of new VMs. The observed auth-key-only control
does not establish the requested indefinite OAuth enrollment; Cursor's durable
OAuth owner stays separate. Do not rotate keys or add another access layer on
the assumption that either would repair a provider failure. On October 6 the
user accepted cloud-only ephemeral enrollment and key replacement within 90
days. A replacement form was prepared with Reusable and Ephemeral on, 90 days
and `tag:ops-codex`. Human creation and entry are now complete; the key list
confirms Reusable and Ephemeral, but exposes neither its actual expiry date
nor a tag association. The saved draft shows Configured; its publication
failed. This lifecycle change is not a proved repair for managed startup.

The [official CLI](https://learn.chatgpt.com/docs/developer-commands) supports
`codex cloud exec --env` and an environment picker. The installed CLI is signed
in through ChatGPT and its read-only list works. Its actual picker exposes ops
ID `6a12ae9d8f3c8191a198d9fa77691b09`, without configuration/version metadata
sufficient to verify the intended publication. Different identifier formats
alone do not establish different environments. Its task list contains the
earlier legacy task excluded from acceptance because it had no origin or current
runtime metadata. The web Home project picker offers ordinary ChatGPT projects;
the published setup view has no Start a new task control. Root submitted one
bounded read-only task through the offered CLI ops entry:
[`task_e_6ac3ea3d2f5c8328bdf1edb51811ea22`](https://chatgpt.com/codex/tasks/task_e_6ac3ea3d2f5c8328bdf1edb51811ea22).
CLI listed it ready with `updated_at` 18:21:54 UTC. Its inventory exposed shell/web/PR tools but no
managed-runtime identity, publication, status, network or binding API; MCP
resource/template inventory returned zero. It stopped at the binding gate,
without inspecting source or credentials, running Git/setup/finish or making
connections. CLI list confirms ready and zero changed files; the official CLI
conversation viewer supplied the completed receipt. The app thread reader
rejected this task ID, and its generated URL opened web Home rather than the
task. Successful submission and agent completion do not establish its intended
publication, credential delivery or current-environment access. No claim of
unsupported SSH or browser execution follows from that missing metadata.

That identifier-first task was deliberately narrow. Requiring an internal
configuration API before checking safe startup/source evidence would be an
artificial blocker. The separately bounded functional task
[`task_e_6ac3eb451f1483288f70c63fd2dd3be1`](https://chatgpt.com/codex/tasks/task_e_6ac3eb451f1483288f70c63fd2dd3be1)
completed through the same real CLI ops entry. Its `/workspace/ops` checkout
reported branch `work`; the managed policy file was absent and all eight expected
credential presence booleans were false. Git/Python/gh/SSH were present;
Docker/ADB/Tailscale were absent. Mandatory source start ran at
18:26:23 UTC, 0.123 seconds, exit 1: `Git remote failed; work retained`.
The exact received commit and publication binding remain unknown. No remote was
edited and no source, setup, finish, private connection or production operation
followed. CLI status returned ready with no diff. This is an unusable observed
source/access route for this trial, not a universal Codex limitation.
The local official CLI's repository-to-environment lookup also returned HTTP 500
at 18:27:52 UTC; no cause links it to the separate Git or VPN failures.

Next proof must come from a **fresh coding task selected from the current private
ops publication**, proving its effective source/tools/access rather than merely
matching a label or requiring an internal identifier API. In order:

1. Inspect its own supported status and nonsecret policy, recording unavailable
   metadata as unknown. Safe source synchronization can still establish Git
   access. Before private connections, require actual VPN readiness, credential
   delivery and TCP CIDRs covering each deployment destination.
2. Run `python3 tools/agents/sync.py start`, `bash tools/cloud/setup.sh all` and
   `bash tools/cloud/check.sh all`, stopping dependent work on failure. Record
   the exact received source.
3. Run `bash tools/cloud/deploy-env.sh codex server check`, then
   `bash tools/cloud/deploy-env.sh codex pixel check`.
   Keep SSH identity checks and matching grants for `192.0.2.1:22` and
   `192.0.2.1:2222`; unrestricted HTTP is not TCP authorization.
4. Source `tools/cloud/env.sh` in the shell, then run
   `"$OPS_BROWSER_PYTHON" tools/cloud/ticket-browser.py --subscription-check`
   using only the approved Ticket token. This has no activation effect. Finish
   source handover with pathless `python3 tools/agents/sync.py finish`, then
   repeat access and session restoration on resume.
5. Only after those gates pass, independently deploy/validate both components,
   complete the bounded real-use journeys and normal cleanup/quiet with Mac
   unavailable. Preserve signing identity, application data and recovery.

The repaired deployment guard rejects empty/unrelated grants before SSH; its
existing preservation/cancellation fixture passes. This fixes the repository
guard, not provider startup. Original identities, failures and timings remain
in the dated report. No credential, network, production or phone change was
made during this reassessment.

The subsequent approved implementation used Settings → Codex Cloud → the
existing private ops entry → Edit, creating a new setup session
`00000000-0000-4000-8000-000000000000` and a different runtime. Its completed
18:38:05–18:40:02 UTC receipt reports provisioning stage `vpn_enrollment` with
`command_failed`, followed by `vpn_enrollment_failed` and
`environment_startup_failed`. Current observed/spec revision was 4; the draft
base matched the existing published version. HTTP unrestricted reported
enforced, but provider guidance blocked non-platform access. All eight
requirements were declared; all eight readiness booleans were false. Their
values were never read. Actual TCP grants could not be inspected in this failed
runtime; the earlier runtime's zero grants are not its current policy proof.
No executor, detailed enrollment stderr, exact-configuration restart or fresh
coding-task launcher was exposed. Source/setup/private checks did not run;
received source is unknown. Root verified the selected private repository,
Only me scope, scripts and eight declarations in the UI. No source, credentials,
network permissions, production or phone state changed in the cloud; the draft
was not republished. The dated report contains the support-ready identifiers
and local regression results. This new failure keeps dependent deployment and
handover acceptance blocked; it does not establish an invalid key.

The October 6 replacement attempt saved the user-entered key in that same
private ops draft. Save draft changed the VPN status to Configured. Publish
was clicked once and returned `Couldn’t publish environment` / `Your settings
are saved. Try publishing again.` The queued read-only inspector cannot run;
no new publisher version/job/runtime identity, failed stage or detailed error
is exposed. Whether the previous publication remains active is unknown.
This generic publication failure is not proved to share the earlier VPN
enrollment cause. No source/setup/private checks or deployment ran in this
attempt. Its native Report issue Bug form initially rejected a 2,062-character
description; a screenshot exposed its 1,993-character limit. After shortening
to 1,491 characters, Submit closed the form and displayed `Thanks for your
feedback`. No separate page report ID was shown. The sanitized email follow-up
was also sent and independently read back in support case
16533296 at 21:32:55 UTC on October 5, Gmail message `1a10dfbe9ad2c143`, linked
to existing CLI feedback `00000000-0000-4000-8000-000000000000`. A subsequent
verified SENT correction, message `1a10dfde401c33a2`, confirms page acceptance
and withdraws the initial claim of an unresponsive Submit button. Specialist
diagnosis of the publication failure remains pending. The [October 6 receipt](../archive/cloud/CLOUD_DEVICE_LIFECYCLE_2026-10-06.md)
preserves the distinct observations and limits.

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
   Use reusable ephemeral enrollment; the user accepted renewal within the
   supported 90-day limit on October 6. Verify the actual key settings/expiry
   and fresh-task reconnect through the managed VPN and supported TCP route.
   Do not reuse Cursor's executor-owned enrollment to repair the sidecar.
3. Each cloud independently deploys and validates Ticket and Pixel with Mac
   unavailable, then completes one bounded activation/control-code journey,
   exact durable completion, dismissal, cleanup and normal quiet.
4. Verify fresh/cached setup and changed dependencies, finish the complete
   Mac → Codex Cloud → Cursor Cloud → Mac trial, save sanitized results on
   GitHub and synchronize Mac. Use supported app controls for the obsolete
   Pixel project/shortcut; archive its old private repository after acceptance.

Eight inherited code-size failures remain separate, with their limits unchanged.
The implementation recheck passed the source-preservation, deployment-access
and environment/cache suites. Native footprint checking still failed all eight
requirements: combined active source is 63,975 lines versus the 37,622 cap. It
includes no archive/generated paths or identical source copies. No safe small
deletion resolves these requirements; retired protected files were removed in
the retained pre-migration history. Restoring retired code or changing limits
to manufacture a pass is not a cloud setup repair.
Any unresolved required access or verification gap keeps this status unfinished.
