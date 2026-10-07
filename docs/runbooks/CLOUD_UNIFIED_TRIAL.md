# Current cloud-first ops acceptance

Status: unfinished. Private `ropepop/ops:main` is the shared source of truth,
with one source writer at a time. Use [Cloud development](CLOUD_DEVELOPMENT.md)
for setup, synchronization, deployment and browser commands. This file keeps
current acceptance short; it does not duplicate those procedures.

## Current evidence

The October 6 continuation starts from exact shared source
`4b6ec7dec1c46b3f113722e56b27c197770dd146`. Mac synchronization received that
version with no unpublished commits; unrelated `error.log` was retained.
After the final phone stage, the fresh Cursor task returned source at
`be3fff33d8b5a2dbbd9454f55314c832c98d149e`. Mac received that exact version
with no unpublished commits and refreshed all dependencies successfully.
Unrelated `error.log` remained untouched. At the repair handover, root held sole
source ownership. Cursor's final source-only start/setup/finish received exact
`95c8044d8857ff2b8191c01a667f4cb15a882935`, with a clean tree and no unpublished
commits; all three commands exited zero. That task returned idle at
02:59:37 UTC; root retained source ownership. The October 6 review subsequently received `1988d41d` on Mac;
old task receipts and Build snapshots are not the latest source procedure.

| Area | Verified scope | Still required |
|---|---|---|
| Repository | Pixel history, three reversal commits and all 19 historical comparisons retained; earlier isolation and source-only handover checks passed. Current disposable Git preservation suite passed | Exact source receipt at every new handover |
| Mac | October 6 shared `setup.sh all` passed twice without tracked changes | Full cloud acceptance without using Mac as an execution or deployment relay |
| Cursor readiness | Fresh private ops task booted the successful Build, received clean `4b6ec7`, delivered all nine runtime bindings, passed setup twice, the full active-component check, separate Docker, pinned server/Pixel access, fresh subscription restoration and source-only finish. Later clean `eb5c0b16` passed native checks and direct hotfix installation | Original whole-journey exit 1 remains recorded; quiet is waived for current active-use acceptance |
| Codex readiness | October 7 fresh task selected through the web ops picker started running/connected, received exact `0300300f`, passed `setup.sh all`, HTTPS with normal TLS and eight nonempty runtime bindings; source finish remotely verified | Edit/Republish recovery and private VPN health remain unproved. Raw TCP grants are empty; direct deployment needs a supported provider capability answer |
| Ticket server | Fresh task directly deployed release `20261005T233246Z` from clean `4b6ec7`, passed standard validation and independently matched all four browser release headers | Independent Codex deployment and real use |
| Pixel | Cursor directly installed hotfix APK `3cc874f1` from clean `eb5c0b16` with installer exit 0. Independent hash, production signer, unchanged app identity/data directory, six runtime assets, accessibility and validate-only passed; `2be316c1` and `1328a425` recoveries preserved | Original `2be316c1` install's subsequent runtime mutation refusal remains recorded; its cause is unknown. Independent Codex deployment remains unproved |
| Authentication | One raw Ticket token restored in cached clouds and the current fresh Cursor task; applied subscription and native signed-expiry/replacement contracts passed | Fresh Codex restoration; production-token aging/vault replacement was not exercised |
| Cloud lifecycle | Fresh task's direct deployment enrolled an ephemeral node and removed it on exit. Cached Cursor also enrolled twice and removed both. Approved 15 old offline nodes removed; seven permanent devices have expiry disabled | Interrupted-offline removal; successful Codex managed enrollment |
| Real use | Fresh Cursor activation, code display, dismissal and cleanup passed; its final quiet failed only the capture-inactive condition. Hotfix's signed-in Mac live picture/readiness passed; quiet is now waived for active use | Independent Codex real use; no replay of completed physical actions to erase the failed trial |
| Local routing | ops is the shared Codex project; original Pixel recovery is retained | Obsolete Pixel project remains. Supported native control is denied by this harness; do not edit the app database. Remove shortcut/archive old private repo only after acceptance |

The trial's accepted release, installation and failed journey are documented in the
[fresh Cursor receipt](../../ops/reports/2026-10-06-fresh-cursor-cloud-parity.md).
Its Ticket source SHA256 is
`46b74d267996a722e6031eec0b7a31505c94cb66e9a19542196f8d6bfb4d8bd1`.
The unchanged module was not republished in that trial. The current product map
subsequently records Ticket's `ticket-checkin-direction-20261006-52e18796`
release from clean `52e18796`, SHA256
`813d683014791f372925778db79414c4c3b95a047a89ffd97dce4c7988e28295`;
see [CURRENT.md](../../workloads/ticket-remote/CURRENT.md). This later server
release is separate from the cloud trial and does not change the accepted
phone APK source `eb5c0b16`. Mirror/report checkpoints alone do not change
deployed source identities. The earlier
[Statistics handover](../../ops/reports/2026-10-06-ticket-statistics-cloud-handover.md)
remains historical evidence for its own release.

The fresh Cursor task is
[Fresh cursor ops readiness](https://cursor.com/agents/bc-00000000-0000-4000-8000-000000000000),
private ops environment `00000000-0000-4000-8000-000000000000`, actual boot Build
`bld-20261005-00000000-0000-4000-8000-000000000000`.
Runtime presence is recorded only as name/presence/nonempty booleans; it does
not establish credential validity or production access.

Cursor's original setup exits were zero at `22:21:04–22:21:26` and
`22:21:39–22:21:52` UTC, measured at 22 and 13 seconds. Mac's original setup
exits were zero within clock observation windows `22:24:56–22:25:17` and
`22:25:23–22:25:46`; exact elapsed durations were not instrumented. Its separate
`python3 tools/agents/test_sync.py` passed on this continuation. These runs did
not deploy or act on the phone.

The fresh Cursor task's original `check.sh all` ran October 5 at
`22:22:09–23:24:16` UTC, 3,727 seconds, exit zero. Its native completion receipt
includes cleanup isolation preserving server files, private mirrors, evidence
and state. The separate keyboard container ran `23:24:36–23:25:06` UTC,
30 seconds, exit zero, with 36 command cases and owner/child cancellation.
Pinned server access ran `23:25:34–23:25:40` and Pixel access
`23:25:51–23:25:56`, both exit zero. Each owner removed its daemon and
temporary credential directory. Fresh Ticket subscription restoration ran
`23:26:39–23:26:46`, seven seconds, exit zero: authenticated, HTTP 200,
subscription ready, no console/page errors. Its private screenshot and owned
profile were removed. Source-only finish at `23:27:28–23:27:29` verified clean
`4b6ec7` on GitHub. The task reported READY/IDLE. These checks do not establish
activation/code completion. The later server deploy and independent passive
quiet have their own receipts; neither passes a new whole journey.

The phone admission collector preserved its original exit 127 (`ss` missing)
after the health write. The first corrected saved-health reparse at 00:09:06 UTC
exited 1 because structural XML maps were unavailable; that STOP is retained at
[the immutable review checkpoint](https://github.com/ropepop/ops/blob/9dc0cee25fbb710be0b5b338832e474fb7c5858e/ops/reports/2026-10-06-fresh-cursor-cloud-parity.md).
The later structural read at 00:13:02–00:13:25 UTC exited zero: action and
activation maps empty, visual cleanup false, retained reauth terminal history
preserved. Exact health types and canonical passive quiet passed. These facts
supported preparation. Current admission was then independently refreshed and
saved at `42c4e413f3ad708ddb116b99441eb0cc0f02eb38` before installation.

The one installer ran 00:27:18–00:33:26 UTC, 368 seconds, exit 1. Package
installation succeeded; the later `redeploy_component` request was refused
before that mutation's effects because another mutation held the lock. The
generic error does not identify the competing owner. No sequencing change or
second installation was attempted. Independent identity verification ran
00:34:24–00:37:00 UTC, exit zero: installed SHA256
`2be316c1e060d050ae585d705ee71a1b2369c86468945551666cbea3b1efc547`, production
certificate `a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9`,
UID `10205` and data directory preserved. The separate validate-only operation
ran 00:37:10–00:38:07 UTC, exit zero: all six runtime assets fresh and Ticket
health passed. These independent passes do not change the installer exit.

The new bounded journey ran 00:39:34–01:12:08 UTC, 1,954 seconds, exit 1, after
matching all four actual browser release headers. Activation, exact code
presentation, dismissal and cleanup completed. Natural quiet failed only
`capture_inactive`; every other quiet guard passed. Console errors were 1,
page errors 0. A later plain health read at 01:13:23–01:13:30 UTC showed capture
bypass false. It does not retrospectively pass the failed journey. No extra
installation, activation, code, restart, timer cancellation or journal clearing
followed within that trial. Task-owned profiles and sensitive evidence were removed.

`activation_media_present=false` checks optional durable frame identifiers;
it does not inspect displayed images or establish a renderer failure. The
helper's separate activation wait passed saved exact success, activated-detail
readiness and current fresh visible stream predicates. Connection-wide
rendered/presented booleans do not establish an exact post-result presentation
or semantic picture content. Keep that evidence limit separate from the
confirmed quiet failure.

Source review found that the final full-health quiet read was one-shot, after
the existing bounded SDK wait. Routine cold monitoring briefly acquires and
releases its own capture lease; the native helper is bounded to eight seconds
and its executor to ten. This is a plausible transient observation, not a
proved cause of the failed journey. The verification repair belongs to the
existing quiet owner and original deadline; it must require a fresh inactive
sample and preserve every other guard. Do not patch unrelated device recovery
branches or count a fixture as production acceptance.

The repaired quiet verifier passed its complete existing suite on October 6:
199.863 seconds, exit zero, including 65 browser-backed scenarios and owned
profile/cache cleanup. The targeted regression failed against the original
verifier in 0.868 seconds before the repair. Independent review found no
blocking issue. The user subsequently waived passive quiet and warm/cold
waiting as acceptance for this actively used product. Do not force a pause or
repeat the completed physical actions. This local pass and changed acceptance
do not retrospectively pass the failed journey.

### Live Ticket alert and recovery

The owner's 04:34 Riga screenshot reports two matching phone problems. The
signed-in monitoring page and its authenticated response confirmed `not_ready`
with reason `ticket_list`; the live stream actually showed ViVi's ticket list.
A retained `refresh_current_ticket` action started at 01:20:05 UTC and ended at
01:20:18 with `needs_attention` / `ticket_action_visual_target_ambiguous`.
Earlier refreshes of unused tickets succeeded. Source review confirmed that
the deployed classifier drops activated-only lists because date recognition
and card emission require an unused registration band. That defect is
consistent with this retained failure and successful unused-ticket refreshes;
the original list pixels/card inventory was not retained, so this incident's
exact visual cause is not proved.

One ordinary Open latest unused action at 01:38:18 completed successfully.
The signed-in page reported visual confirmation and `LIVE_FRESH`, with action
freshness true and rendered age 944 ms. The separate, previously accepted
activation-expiry reset at 01:39:43 was left unchanged and completed normally.
Monitoring's 01:39:51 sample is `ready` / `ticket_detail_unused`, with
`alertSent=false`. No activation, inspection-code action, forced restart,
timer cancellation or journal clearing was used for this recovery.

The minimal repair changes only the existing native classifier: full list
recognition retains dated activated cards even without a registration band,
and the newly exposed activated-only path requires the existing safe-screen
check. Exact date identity, duplicate/missing-card refusal and input fences
remain unchanged. The actual-JNI activated-only regression failed on deployed
source; the ambiguous-tab negative failed on the initial candidate and passed
after tightening its existing guard. Final visual parity passed 33 tests,
including 24 idle-refresh cases, in 34 seconds. Independent review found no
remaining blocker. Native production code decreased by two lines; one
19-line regression was added to the existing fixture. Mac's full
`bash tools/cloud/check.sh pixel-android` passed on October 6, including
debug/release unit tests, APK/instrumentation APK builds and all 19 JNI parity
scripts. `cargo test --all-features` also compiled successfully; that native
crate reports zero Rust unit tests, so the classifier regression proof is the
JNI fixture rather than that command.

Cursor's one hotfix installation ran 02:46:39–02:49:55 UTC, 196 seconds,
exit 0; `redeploy_component` / `ticket_screen` reported success. Independent
device and pulled-APK hashes match
`3cc874f198aa7de462fb170888d34644769facb6f1628050dc2db2a686fb0084`.
The production signer, app identity 10205, existing data directory, all six
runtime assets and enabled/bound accessibility passed. Both recovery APKs
remain private and intact. Existing validate-only ran 02:54:41–02:55:32 UTC,
51 seconds, exit 0. No second hotfix installation or physical journey ran.

Root's signed-in Mac viewer then showed the live ticket detail with connected
control, visual confirmation and `LIVE_FRESH`; action freshness was true and
rendered age 1,280 ms. Monitoring reports Ready to use from its post-install
02:55:25 UTC check. The page was returned to Admin without activation or code
submission. Quiet and warm/cold waiting are waived for this active-use repair;
the original failed receipts remain unchanged. No warm/cold product behavior
was removed or forced off.

The expanded Tailscale replacement-key row confirms Reusable/Ephemeral,
`tag:ops-codex`, description `OpsCodexCloudEphemeral`, created October 6, 2026
and expiry **January 3, 2027**. Replace it before that date using the accepted
human creation/entry procedure. This verifies the saved key's metadata; it
does not prove that the failed Codex publisher consumed that credential.

## Actual blockers and remaining gates

1. The original fresh Cursor readiness run passed. `check.sh all`
   covers twelve active profiles and excludes the separate
   `pixel-keyboard-container`, Git preservation and exact browser-journey gates.
   Its original exits/timings and cleanup were reviewed; no generated changes
   remained. Its deployed-artifact and real-use evidence is separate below.
2. Fresh Cursor directly deployed and validated Ticket; its host mirror was
   reconciled and saved. Pixel installation, signer/data identity and independent
   runtime validation passed. The later native hotfix installed and validated
   with exit zero; this does not establish the cause of the earlier installer's
   runtime mutation refusal. Report-only commits do not require rebuilding
   or redeploying unchanged product files. Keep saved source, server release and
   installed artifact separate.
3. Preserve the new journey's completed physical actions and failed quiet
   receipt. The bounded verification owner is repaired and locally tested.
   Passive quiet and warm/cold waiting are waived for the active-use repair;
   verify the installed update and signed-in live operation instead. Preserve
   in-flight physical-action, identity, signing, data and mutation-lock guards.
   Any later real journey needs new current admission and its own eligible
   bounded action; never replay a failed or ambiguous prior action.
4. Recover Codex through supported provider controls. The existing Edit ops
   conversation `00000000-0000-4000-8000-000000000000` again reported
   “Couldn’t publish environment” and “Your settings are saved. Try publishing
   again” after one native Retry on October 5 around 22:17 UTC (October 6 Riga).
   No new publisher/runtime/version or inner failing stage was exposed. This
   generic publication failure is separate from the earlier proven
   `vpn_enrollment/command_failed` startup failure. More keys, dummy environments,
   cache resets or executor-side tunnels are not a verified fix.
   A further user-requested native Retry on October 6 briefly showed Publishing,
   then again reported the same generic failure, confirmed by 05:35:24 UTC.
   The existing repository, scripts, Only me scope, bindings and VPN declaration
   were not edited. Exact publication elapsed time, inner exit/stderr and a new
   published version were not exposed. No fresh coding-task or deployment gate
   ran after that failure; do not call the older VPN error its proved cause.
5. Support case `16533296` is escalated; no specialist diagnosis was available
   at this recheck. The native page report was accepted, with no separate ID,
   and the confirmed CLI feedback reference is
   `00000000-0000-4000-8000-000000000000`. OpenAI's
   [incident notice](https://status.openai.com/incidents/01M46KED6KQ6PR195KZYYVNY8W)
   reported Monitoring during the earlier recheck; the fresh recovery attempt
   below records its later Resolved status. Neither establishes this failure's cause. Require
   the provider's actual failed command/exit/readiness and supported recovery,
   saved-key consumption, fresh coding-task selection and managed TCP proof.
   A sanitized follow-up containing the latest Retry and uncorrelated persistent
   node observation was sent through Gmail and read back with its SENT label;
   messages `1a10e370d406d1a8` and `1a10e744812be9b4`, existing thread
   `1a10dbd6cff701c4`. The second includes the newly observed uncorrelated
   22:45 UTC persistent node and the replacement key's January 3 expiry.
   Neither asserts which credential the failed publisher used. The earlier
   October 6 full-thread recheck found no specialist diagnosis. A third uncorrelated
   persistent `ops-codex` registration was observed with creation 00:02 UTC,
   last seen 00:03 UTC and the same literal older public OAuth reference;
   dashboard times have minute precision. No further operator Retry or
   credential change occurred. Its provider/runtime ownership is unknown;
   new registrations are not covered by the earlier deletion approval.
   Previous correlation update `1a10ed06122fcb80` was sent in the same support
   thread and read back with its SENT label, adding that observation and the
   independently verified Cursor server/Pixel deployment scope. No secrets,
   private logs or account/application content were sent.
6. After Codex recovery, repeat its independent setup/access/deployment/journey
   gates and the exact Mac → fresh Codex coding task → Cursor → Mac handover.
   Earlier exact handover used a Codex setup executor. Save sanitized receipts
   on GitHub, synchronize Mac and explicitly return source ownership.

### October 6 fresh setup after incident recovery

Support message `1a10f583e9c592f6`, received at 03:53:22 UTC, says recovery
changes were applied and asks for a retry. It is explicitly AI-generated and
provides no runtime-specific diagnosis. The official incident page was checked
again at 13:58:08 UTC and reports Resolved; this does not prove ops recovery.

Root used the documented Settings > Codex Cloud > Environments > ops > Edit
route, opening fresh conversation `00000000-0000-4000-8000-000000000000`.
This reused the existing environment and created a fresh draft/runtime; no
duplicate environment, account preference, credential or policy was changed.
Native readback retained `ropepop/ops`, Only me, the existing install/start
recipes and eight personal binding declarations. Root's Mac start/setup
passed at `71163391`; unrelated `error.log` remained untouched.

Provisioning first reported pending/offline, then failed before any executor
was available. Failure was confirmed by 14:00:15 UTC:

| Observation | Fresh result |
|---|---|
| Stage / reason | `vpn_enrollment` / `command_failed` |
| Runtime / VPN failure | `environment_startup_failed` / `vpn_enrollment_failed` |
| Provider message | Tailscale enrollment failed; VPN unavailable and non-platform network access blocked |
| Executor / connectivity | Not ready / offline |
| Draft | `00000000-0000-4000-8000-000000000000~cecfgdraft_bb8d2ec14240819ca247c908e77c9363`, revision 1 |
| Runtime | `ccarenv_b64_Y2NhcmVudl8zZDQ3YzFjMDVmYTA4MTkxYjJmY2FjZjcxMDkxN2Q0Yg`, spec/observed revision 4/4 |
| Published/base version | `00000000-0000-4000-8000-000000000000~cecfgver_6ac3e536e84c819c9f500acdfbf5562c` |
| Internet / bindings | Unrestricted policy reported enforced; eight requirements present, all deliveries skipped and readiness false |

The original enrollment command, process exit, stderr, duration and consumed
VPN credential reference remain unavailable. The UI's 1m21s is the agent turn,
not an installation or enrollment-process measurement. Skipped binding delivery
does not prove saved values are missing. No source/setup command, HTTPS/TCP
test, publication, deployment or phone action ran in this cloud attempt.
The fresh enrollment failure is distinct from the older generic publication
failure; its result does not diagnose that earlier publisher.

Sanitized follow-up `1a11184197830d82` was sent to `user@example.invalid` in
existing case `16533296`, thread `1a10dbd6cff701c4`, linked to feedback
`00000000-0000-4000-8000-000000000000`. Readback confirms SENT and the fresh
runtime/failure references. It asks for the actual enrollment error, consumed
non-secret reference and supported recovery. Whether new Edit provisioning
uses an older published VPN reference while the replacement remains in an
unpublished draft is an explicit correlation question, not a proved cause.
No secrets, files, full logs, screenshots or account/application contents were
sent. The failure screenshot stays local and private. No further startup or
publication was attempted; Codex is IDLE and independent cloud parity remains
unverified.

### October 7 fresh coding task and support response

Support reply `1a1141233526468b` at 01:54:59 UTC asked about publication and
account/workspace selection. Native Settings showed private `ops` with
`ropepop/ops` and no Unpublished badge. The current web Codex picker, opened
from that same signed-in personal Pro session without switching accounts,
listed both ops environments. Selecting `ops` created fresh coding task
`00000000-0000-4000-8000-000000000000` at 02:21:05 UTC; it completed at
02:24:20 UTC. Local CLI status confirmed ChatGPT authentication only, not an
account/workspace identity match. Legacy catalogs are not this web trial.

| Observation | Fresh result |
|---|---|
| Runtime status | Pending/offline became running/connected; observations current; startup and VPN failure null |
| Runtime | `ccarenv_b64_Y2NhcmVudl9hZmI4ZGFkYzMzMGM4MTkxYjEzYTJjYTk0ZmUwMDYxNg`, spec/observed revision 2/2 |
| Configuration / version | Existing `cecfg_6ac09670163c819c8d552fff6d5972c8` / `cecfgver_6ac3e536e84c819c9f500acdfbf5562c`; status exposes no publication flag |
| Source start / finish | Both exit 0; clean received and remotely verified `0300300f66087846f26c47f948b1563181bd96fd` |
| Setup | `bash tools/cloud/setup.sh all` exit 0, command duration 55.330 seconds; Pixel Rust and Gradle prerequisite tasks passed |
| Public HTTPS | GitHub returned 200, TLS verification 0, inherited proxy and normal certificate verification |
| Runtime bindings | All eight requested names present/nonempty; provider delivery metadata unknown; values not printed |
| Private deployment | VPN configured in policy snapshot, but TCP domains/IP grants empty and maintained socat absent; SSH preflights skipped |

The task obtained its offered turn-scoped execution-network grant. Its initial
repository lookup in `/workspace` failed harmlessly; it located `/workspace/ops`
and synchronized before product inspection. Nonfatal setup warnings concerned
read-only Android analytics settings and SDK XML versions. Setup success does
not establish active-component check, signed-in browser or deployment parity.
No configuration, credential, persistent permission, source or production change occurred.
Running/connected and a null VPN failure do not prove private endpoint access
or repair the earlier Edit/Republish failures. No blind enrollment retry or
permission bypass followed.

Reply `1a1142dcb64909e8` was sent in existing case `16533296`, thread
`1a10dbd6cff701c4`, retaining feedback `00000000-0000-4000-8000-000000000000`;
independent readback confirms SENT. It answers the publication/account questions,
reports the successful fresh task, corrects the case's stale failure reference
to include October 6's later Edit failure, and requests technical escalation:
a supported raw SSH/TCP grant procedure or an explicit unsupported-capability
answer, plus the failed Edit enrollment details and consumed non-secret
credential reference. Whether Edit uses an older published VPN reference is
still a question, not a diagnosis. No secrets, account contents, attachments,
screenshots or full logs were sent. Root's Mac start/setup passed, unrelated
`error.log` was retained, and the screenshot stays local/private. The cloud task
returned source ownership; root saves this receipt and returns ownership too.

### October 7 specialist-requested Edit/Republish recording

Bianca's support reply `1a1167464bfda6f6` acknowledged the working fresh coding
task and requested a recording of the separate Edit/Republish failure. At
15:55–16:00 UTC, root recorded Settings > Codex Cloud > Environments > ops >
Edit, the unchanged settings, one supported startup wait and one native Save
and publish attempt. New task `00000000-0000-4000-8000-000000000000` failed before
an executor with `vpn_enrollment / command_failed`, `environment_startup_failed`
and `vpn_enrollment_failed`. Publication then showed “Couldn't publish
environment. Your settings are saved. Try publishing again.” Its inner cause
was not exposed. No source, credential, network-setting or production change
was made; the working coding-task result above remains separate.

Fresh runtime is `ccarenv_b64_Y2NhcmVudl80ZDg1YWY4ZmM1NTg4MTkxYTYyNmY3MGZmZmY1NzA3Ng`,
specification revision 4; draft is
`00000000-0000-4000-8000-000000000000~cecfgdraft_e53650ab1314819c9ce580acd855b531`,
revision 1, using the same configuration/base version as the earlier trial.
The visible settings showed Only me, Tailscale Configured and user-provided
binding names; no credential field was opened. HTTP policy reported
unrestricted/enforced. Skipped runtime deliveries do not prove missing values.

Reply `1a11719709ca953e` in case `16533296` retained the feedback reference,
supplied these fresh references and attached the reviewed 2,292,216-byte MP4.
Independent Gmail readback confirmed SENT and the expected video filename,
type and size. Video decoding passed; SHA256 is
`fadd8d3a2a9901c74eca83313112d8641b5abfa94aa29d1d4490fe448310c48f`.
The tab-only recording contains no audio; disclosed capture pauses hold the
last frame. Recording and final screenshot remain private under ignored
`ops/evidence/cloud-2026-10-07/support-recording/`; generated frame intermediates
were removed. The reply requests engineering review, evidence acceptance,
a next update date or supported recovery action, and an explicit raw SSH/TCP
capability answer. No repair or response deadline has been promised by support.
Mac start/setup and documentation checks passed; unrelated `error.log` remains
untouched. Root saves this receipt on shared main and returns source ownership.

### October 7 announcement-based dummy retry

Retried the existing private `ops-vpn-diagnostic-20261005` after reviewing
[Tailscale's October 6 announcement](https://tailscale.com/blog/codex-cloud-tailscale)
and current [OpenAI documentation](https://learn.chatgpt.com/docs/environments/cloud-environments).
The native UI still showed no install/start scripts, no runtime variables or
network secrets, Only me, All/unrestricted internet and Tailscale Configured.
No key, saved policy, product source, production service or published `ops`
configuration changed. The existing dummy's documented reusable/ephemeral
credential was retained; this retry did not inspect its value or independently
recheck its issuance properties.

| Path | Actual result on October 7 UTC |
| --- | --- |
| Fresh Edit, task `00000000-0000-4000-8000-000000000000` | Single readiness wait failed at 16:38:01, confirmed 16:38:04: `vpn_enrollment / command_failed`, before executor |
| Fresh published task `00000000-0000-4000-8000-000000000000` | Ready at 16:38:50; later running/connected, current revision 4/4 |
| Source start | Initial fetch failed after agent omitted the execution-network grant; after the offered turn-scoped grant, exit 0 and one incoming commit received |
| Public HTTPS, 16:41:10 | Tailscale article: curl exit 0, HTTP 200, proxy CONNECT 200, TLS verification 0 |
| Private HTTPS, 16:41:27 | Existing Jellyfin `/health` on `example.invalid:29096`: same passing results, no credentials, body discarded |
| Source finish | Exit 0, remote verified `4f357dc7559bc15e4b9c90c1ef9d2b14f1979dfe`; clean, ahead/behind 0/0 |
| Raw TCP / SSH | Policy snapshot still has empty domains and IP ranges; no attempt or bypass |

The private endpoint is owned by the existing
[Jellyfin Tailscale runbook](JELLYFIN_TAILSCALE.md#manual-health-checks).
This proves that endpoint's private HTTPS reachability through the inherited
proxy with normal TLS, not deployment, general split DNS or browser acceptance.
The article says arbitrary TCP through `proxy:8088` while saying SSH is
unsupported; it says MagicDNS/split DNS do not work, whereas current OpenAI
documentation says they do. Supplied runtime guidance still says
`accept_dns=false`. Keep those conflicting claims separate from the actual
full-hostname HTTPS pass. Root reviewed the actual curl and Git receipts.

Both paths used config
`00000000-0000-4000-8000-000000000000~cecfg_6ac3f45cb9fc819eaf1cc0da5335d838`
and base version
`00000000-0000-4000-8000-000000000000~cecfgver_6ac3fde4a890819e87637d037b6b1739`.
Failing Edit runtime:
`ccarenv_b64_Y2NhcmVudl84NDc0MzJlNTQwNjQ4MTkxYmRjNWIxOWY1YjBjMjMzZA`, spec 4;
draft `00000000-0000-4000-8000-000000000000~cecfgdraft_850430cd4808819e98430c4688c87ed7`,
revision 1. Working published runtime:
`ccarenv_b64_Y2NhcmVudl9hMmY2MDFmMDU3ZmM4MTkxOTk3YzU0N2Q0N2U5NTRlMg`.
Edit still exposes `environment_startup_failed` and `vpn_enrollment_failed`,
without underlying command, exit or stderr. No second publish was attempted
after failed readiness; the successful published version was retained.

Support update `1a1173f38fcc42f8` in existing case `16533296` gives this paired
comparison and the announcement, retaining feedback
`00000000-0000-4000-8000-000000000000`. It requests engineering comparison of
consumed non-secret credential references and enrollment errors, the actual
supported TCP-grant control or explicit SSH limitation, current DNS semantics
and a next update date. No root cause or repair is claimed. Screenshots remain
private under ignored `ops/evidence/cloud-2026-10-07/`.
Mac source start and whole-repository setup passed; the bounded cloud network
trial intentionally omitted builds, component checks and deployments. The
unrelated Mac `error.log` remains untouched. Cloud source ownership returned;
root saves this receipt and returns ownership after documentation validation.

## Keep these safeguards

One raw Ticket token in each provider's existing private runtime vault owns
authentication; the product owns expiry and renewal. Preserve Mac's profile and
unrelated cookies. Use normal sign-in and
the user's passkey when available. Do not copy profiles, add a session store or
weaken HTTPS/browser protections. Live production-token aging was not exercised;
waiting for its natural expiry is not an additional acceptance gate.

Keep server/phone host pins, the installed Android signer, application data,
recovery copies, saved terminal results, journals, device ownership and mirror
conflict checks. Fresh health alone is not a pre-install drain; stop on active,
ambiguous or unknown required work. A safely admitted ordinary Ticket restart
must stop successfully before starting, then obtain a new populated report and
active-use health verification. Quiet and warm/cold waiting are waived for
this repair. No deep/forced restart, timer cancellation, journal clearing or
installer wrapper may substitute for physical-action admission.

Private runtime material stays outside Git, Build snapshots, logs and exported
artifacts. Remove owned browser screenshots/profiles and temporary credentials;
leave non-secret outputs accessible to the regular user.

## Retained history and inherited failures

The [complete immutable pre-continuation ledger](https://github.com/ropepop/ops/blob/4b6ec7dec1c46b3f113722e56b27c197770dd146/docs/runbooks/CLOUD_UNIFIED_TRIAL.md)
retains every previous failure, timing, identity and admission limit. The
[October 5 report](../archive/cloud/CLOUD_BROWSER_TRIAL_2026-10-05.md),
[October 4 archive](../archive/cloud/CLOUD_UNIFIED_TRIAL_2026-10-04.md) and
[October 6 lifecycle receipt](../archive/cloud/CLOUD_DEVICE_LIFECYCLE_2026-10-06.md)
remain unchanged. Later passive quiet does not retrospectively pass an earlier
failed journey. Cached changed-dependency tests in both clouds passed with that
limited scope; they do not prove fresh coding-task setup.

Eight inherited reduction requirements still fail. The native check at exact
`4b6ec7` reports 63,976 active lines / 2,572,686 bytes against the 37,622-line cap;
Ops has 37,640 lines and Pixel 26,336. Protected originals remain 0/10. The old
63,975-line receipt remains historical. Archive/generated paths and identical
copies are excluded. Keep comparison commits and limits unchanged; restoring
retired code or changing limits would manufacture a pass, not repair cloud
setup. These failures and any required access/verification gap keep acceptance
unfinished.
