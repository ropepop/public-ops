# Ticket native runtime: live verification in progress

Production now serves the clean dedicated native release
`rust-ticket-runtime-20260929-r2`, source
`8589d879a351b09d7ab8c164443e9735e1308b79`, source archive SHA-256
`9df5de3f6a3cc26078fd8f32bccb462a89f6220ae71ea19e34e7435c5f447eb8`.
Full deployment validation passed at 19:21:48 UTC. The running server image is
`163dff5af86f6f21c729076c455b85525ece7154a3911c5a28da7666b435e780`.
The earlier native runtime came from `rust-satiksme-live-analyzer-20260929-r7`,
source `7d1a94ff8cf04441b43ccc7a345678aa8264af44`. The first intended
`rust-ticket-runtime-20260929` rollout was rejected by a validator that searched
optimized executable bytes for retired route literals. Both actual retired
routes return HTTP 410; the validator now checks that contract. Independent full
validation passed at 13:52:32 UTC on September 29.

The automatic rollback exposed a separate fault: the prior global release did
not identify the previously running Ticket component, and `--build` compiled
another native version. It did not restore the old Go image. The original Go
image `cc152883a41b932557bd7c75b1bdcb2429fe73284d0913f1212c9113bd13187f`
and release `ticket-member-order-20260927-645ca903` remain retained. Commit
`cdcdf73c` captures selected components' actual images and resolved prior
configuration, restores without builds/pulls, and checks exact IDs. Mixed-release
rollback, unchanged peers, missing-image/config-drift rejection and private
snapshot permissions pass through the executable fixture. The first production
capture stopped before changes because Compose 2.26 hashes the dependency
selection of `up --no-deps`, and the tunnel binds through `/current`. The owner
now hashes the fully resolved configuration with the recorded dependency and
project-directory selection, then freezes release-owned bind paths.

The corrected owner captured all four actual running Ticket components and the
absent retired component, read-only, with a mode-0600 snapshot. An isolated real
Compose journey on example.invalid used the retained Go image and current native
image: exact Go image/environment restoration, mounted old file, unchanged peer,
new-service removal, restored test pointer, and a second capture all passed.
Every test container and private local/remote snapshot was removed. No production
Ticket component was rolled back for this test; production restoration remains
unverified. Reproduce with `python3 tools/example.invalid/test_compose_rollback_live.py`.

An independent review then reproduced a second provenance fault: an unchanged
external-image container can keep the old bind inode after `/current` advances,
while its configuration hash is identical to the new release. The retained
owner now resolves the container's kernel mount record through the host's
filesystem mounts and verifies the retained source has the same device/inode.
Rollback and Docker retention share this path resolver. The real-container
regression failed on `87e94187` at the intended old-file provenance assertion;
the repair passed with identical external images/configuration, different file
bytes, an advanced pointer, exact old-file restoration and another capture.
The host's separate `/tmp` filesystem is covered. All owned containers and
private snapshots were removed. A fresh read-only capture of the four actual
Ticket components plus the absent retired component passed; no live component
was restored or restarted by these checks.

## Actual browser and phone results

The existing signed-in Brave profile is preserved. No session material was
exported. The installed Pixel recognition package is the exact saved
`rust-visual-20260929` build, source `83de7cd744841ea3e45095b7092456ee026461c1`,
APK SHA-256 `8db9c0b503d29de120158566eecfb1fb0a11fbaa10d2245741d39a6b84a7c718`.

| Journey | Expected | Observed |
| --- | --- | --- |
| Existing signed-in viewer | Session retained, real ticket picture and current phone proof | Correct real ticket picture; live media, command and database channels, no browser errors. |
| Open latest unregistered | One browser request completes through durable action and actual phone | `ticket_9f0cd34a-2e0e-46cf-8e75-aae301afd4ae`, 14:05:47.478385→14:05:54.483486 UTC, `succeeded`, `ticket_action_target_visible`; browser confirmed the opened ticket and live frames. |
| Generate and close inspection code | Actual phone result is presented, acknowledged and cleaned up once | `control_code_9b714948-7107-4146-9dd5-8d94f3b3290c`, requested 17:36:06.029810, terminal 17:36:25.445935 UTC; `succeeded`, capture acknowledged, capture required false, cleanup pending false. The expected disposable value was visually shown, then closed through the page. Live frames resumed. |
| Cold stream reset | Browser admin request stops/restarts capture and existing viewer recovers | The admin control accepted the reset; the same viewer returned to `LIVE_FRESH`, sequence 18, media/command/database live, without reauthentication. |
| Viewer language | Selection survives reload | English survived reload; original Russian preference restored. |
| Display settings | SDR/HDR both render; saved boost survives reload | Standard image visible with fresh frames after HDR off; HDR restored. 3× persisted across reload, original 4× and HDR on restored. This proves browser behavior, not emitted phone/display brightness. |
| Android process interruption | Existing service/input connection and browser recover | One deliberate app stop with no running phone action, followed by canonical scoped health, passed in 21.425 s at 17:45:26 UTC. Browser returned to `LIVE_FRESH`, command/media live. |
| Viewer-only network interruption | Controls lose authority while offline; the same session recovers without replay | Connecting state and disabled controls while offline; after restoration, `LIVE_FRESH` sequence 139, age 1,559 ms, media/commands/database live. Temporary network emulation was removed. |
| Schedule creation/cancellation | Future search persists across reload and cancels | Tomorrow's disposable 21:30 schedule `ticket_action_v3_schedule_redetect_1790704167489_jcmi4er9` persisted, then became canceled with `canceled_by_admin` at 17:49:53 UTC. |
| Scheduled actual search | The saved schedule executes once on the real phone | `ticket_action_v3_schedule_redetect_1790704469193_296x62q9`, triggered 17:57:00.002170, completed 17:57:06.130609 UTC, succeeded with `ticket_action_latest_redetected`. Admin page displayed the expected 20:57 Europe/Riga schedule and success. |
| Immediate admin search | Phone redetects the newest ticket and admin sees completion | `ticket_action_v3_admin_redetect_1790704199266_lyvnkyc1`, 17:49:59.943995→17:50:05.662857 UTC, succeeded. |
| Switch to registered and back to unused | Each request settles independently and displays its requested ticket | `ticket_d7874d5a-fcd9-408a-bce6-d734746c3c6e`, 17:50:54.906064→17:51:01.882254; `ticket_1eaf13cc-1bbb-4c54-8896-8305c4f8596f`, 17:51:30.017392→17:51:35.958231 UTC; both succeeded with matching browser picture. |
| Current-ticket slider registration | One authorized gesture registers the exact current ticket | `ticket_71e02579-c24a-47cf-b711-1ab5f2093de2`, 17:52:15.140042→17:52:18.355181 UTC, succeeded, `ticket_action_registered`. Registered phone picture/checkmark displayed; current registration disabled. |
| Open and register latest button | One request opens and registers the latest unused ticket | `ticket_acbd77ac-2ef6-4e93-8434-cd0b7b5254a2`, 18:13:27.274111→18:13:39.657107 UTC, succeeded, `ticket_action_registered`; fresh live picture showed the registered ticket. |
| Statistics | Existing activity loads in compact and detailed views | Compact list and expanded day populated; detailed table rendered 30 daily rows and 24 hourly columns; returned to compact view. |
| Membership safeguards | History renders; first press changes no membership and cancellation survives reload | Inviter/history visible. Add-member first press showed confirmation, then canceled; remove first press likewise canceled with Escape. Reload retained all 16 member/owner entries. No access was granted or removed. |
| Existing invitation sharing | Sharing panel reopens and closes through real routes | Existing Train invitation displayed the sharing panel and a 256×256 QR image. Closed normally; no invitation was created, redeemed or revoked, no sharing credential copied/exported. QR scanning and stable-code comparison remain unverified. |
| Settings/account/help | Existing state and controls load | Owner unlimited, monitoring enabled, Pixel selected, notification status refresh, masked ViVi credential form and account controls loaded. Guide/install navigation opened and closed. Language/display preferences were restored; credentials and access unchanged. |
| Full installation guide rendering | Actual local illustrations and category/back/close paths work | Existing signed-in Brave rendered all six iPhone/Chrome/Firefox illustrations. Native Alpha, browser choices and expanded GitHub instructions opened, returned and closed. The existing GitHub release link resolves. Viewer returned to its visually confirmed registered state with no captured warnings/errors. Public copy-link showed success; the harness clipboard comparison did not confirm the value, so clipboard round-trip remains unverified. No software installation was performed. |

The first installed-device instrumentation run left Android's already-enabled
input service disconnected. Durable phone state correctly said
`ticket_action_accessibility_unavailable`, so registration/code controls stayed
disabled. Rebinding that same service restored readiness. The host deployment
helper now verifies an actual bound service for its orchestrator health path,
rebinds only its existing entry, preserves other services, and fails if it stays
unbound. The retained old helper fails the new regression; the corrected helper
and actual restart/recovery passed. Pixel source and detailed proof are recorded
in its own recognition report.

## Outstanding acceptance

Full feature verification was explicitly requested at 17:35 UTC. Actual second-user
membership/invitation access needs a distinct authorized existing Brave session;
the connected profile is the owner. That target question is pending. Account
switch/reset/credential changes, notification delivery and actual train check-in
need appropriate targets; only their read/entry interfaces were verified.
The train dialog reached direction selection without submitting a check-in.
Actual PWA/iPhone installation, physical QR scanning, emitted display brightness
and human physical-touch observation remain unverified. Guide illustrations
passed the later visual check; actual clipboard round-trip remains unverified.
Existing production settings and members are
retained; an uncertain physical action must never be replayed.

At 18:17 UTC the owned viewer/admin tabs had closed during interruption; the
existing warm hold remained active. At 18:26:14 UTC the actual installed phone
naturally reached `client_disconnected`, stream inactive, zero clients/video
clients, inactivity remaining zero, idle capture, encoder inactive, zero encoder
and stale-capture processes, `cleanup_ok` with zero wrappers before/after, and
inactive dark lease with a proven last verifier and no failures. No expiry was
forced and no service was recreated during this quiet cycle.
The clean dedicated release subsequently retained the existing Brave login and
returned fresh actual phone pictures. With the exact saved Pixel checkpoint APK
`rust-checkpoint-20260929`, source
`076d0ffc3b7684d5a013f2be04257c071af2e93d`, one explicitly authorized current-ticket
registration `ticket_c2857a18-0d06-43b2-a1d3-4e2f24fbf8ce` ran
19:29:45.169075→19:29:48.838388 UTC (3.669 s), succeeded with
`activation_proven`, `activated_current`, and `ticket_action_registered`.
The real returned ticket showed its registered checkmark and matching 22:29:48
local time; registration stayed disabled. SDR and restored HDR both displayed
the actual ticket, and no browser warnings/errors were captured. A temporary
blank-looking viewport was below the canvas; scrolling to the canvas confirmed
the picture without another phone action.

At 19:28:08 UTC both the retained Python monitor and the native candidate reported
`healthy_live`, active viewer, live stream, no failures and no repair attempt
(11.758 s and 11.427 s respectively). The monitor's protected navigation probe
uses `/admin`; the intentional public welcome root is HTTP 200. The migration-owned
viewer was then closed, leaving the existing owner admin tab and browser profile
unchanged. This later cycle's final natural quiet state remains pending.

The final canonical monitor invocation used native source/launcher `dd41627`
at 19:52:28 UTC. It returned `healthy_warm`, `warm_no_viewer`, stream `warm`,
no failures and no repair attempt in 12.157 seconds. The report is regular-user
owned, mode 0644; the exact native executable SHA-256 is
`3c34c94bab8a0a3f955b49d2eaafe25615073967068dfd5c90958d6fab8acbb0`.
This proves the original command name reaches the native monitor and correctly
classifies actual intentional warmth. It does not prove an active picture or
eventual idle cleanup.

The subsequent actual phone health request was denied by the changed execution
environment (`PermissionError: Operation not permitted`). A canonical ADB shell
read later failed too: its daemon could not install the listener because that
operation was not permitted. The task-owned local forward was removed and a
local empty forward list was observed before that failed device read. No phone
action, forced warmth expiry or cleanup restart was used to manufacture a pass.
The checkpoint cycle's natural idle/capture/encoder/panel cleanup remains
unverified, as does the saved decoder/lifecycle APK's device acceptance.

The saved replacement APK has exact Android inputs from `7c7b4ac`, release
`rust-command-decoder-20260929`, SHA-256
`3f869f57599125f6a6fe0f01503499a7f98264016c3e29bc34474561f573522c`.
Its build and 1,156 Android test records passed; it was not installed. The
working installed checkpoint package and rollback artifact are retained.
Do not claim the earlier 18:26 cleanup, a build or monitor warmth covers these
remaining actual-device acceptance steps.

## Restored access and decoder acceptance, 2026-09-30

The former execution restrictions are resolved. The unchanged canonical monitor
and actual Pixel observation proved the checkpoint package naturally idle at
23:32–23:36 UTC on September 29: zero viewers, clients, video clients, pending
stream commands and warm holds; idle capture, no encoder/capture/wrapper
processes, inactive action lease and no failure. This closes that checkpoint's
later quiet-state gap; it is a fresh observation, not the earlier 18:26 result.

The exact saved decoder/lifecycle APK above was installed through the scoped
canonical `ticket_screen` deployment. Configuration stayed unchanged, management
and supervision health passed, and the checkpoint rollback APK was retained.
After 140 seconds of actual process loss, exceeding the saved 80-second heartbeat
limit, the standard health action alone resumed the app in 31.358 seconds with
a fresh PID/heartbeat. Journal, checkpoint and cleanup state stayed unchanged.
Private command-subscription readiness was observed after install and resume.

The same signed-in Brave owner session then passed these current-device checks:

| Journey | Observed result |
| --- | --- |
| Saved owner limit setting | Normal limits saved and survived reload; original unlimited setting restored and independently reloaded. |
| Open latest unused ticket | `ticket_a2824633-cbdb-4131-8de9-da8d981b7023` completed `succeeded/complete/latest_unactivated/ticket_action_target_visible` at 23:46:02.125552 UTC. The phone reported the same durable command ID; the pending command table emptied and the browser showed the actual unused ticket. Phone action timing was 6,950 ms. The action row's stream epoch/frame sequence were 0/0; actual fresh media is independent evidence. |
| Ordinary reload/reconnect | Existing login retained; current phone readiness, actual picture and one viewer returned without resubmitting a ticket action. |
| SDR/HDR and language persistence | English and HDR-off survived reload; the actual SDR ticket picture was inspected. Original Russian, HDR-on and 4× preference were restored and survived another reload. Actual emitted brightness was not measured. |
| Fresh inspection code | A one-digit input could not submit. One new bounded synthetic six-digit request `control_code_a83e0531-87f4-4ae6-9888-e411751d0289` succeeded/generated in 17,085 ms. Browser receipt acknowledged `exact_phone_result_picture_presented`; phone popup closed automatically and cleanup pending became false by 23:50:35.935238 UTC. Browser displayed code-ready/result-close; closing it restored live picture and enabled actions. No ticket registration or old request was replayed. |
| Help and installation navigation | About → install → iPhone → back → Android → Native Alpha opened normally in the saved session; the actual instruction text and public links rendered. No installation was performed. |
| Public copy-link round trip | The actual button copied exactly `https://example.invalid/` through the harness clipboard. The previously empty clipboard was restored. This closes the earlier clipboard verification gap. |

The owned viewer was closed after terminal result cleanup. At 00:34:07 UTC on
September 30, a fresh canonical monitor and independent actual-phone observation
proved this decoder build naturally quiet: zero durable viewers/pending commands,
false stream demand, zero relay/video/phone clients and warm holds, idle capture,
no capture/encoder/start-stop helpers, inactive action lease, secure-window bypass
false, code cleanup pending false and no task ADB forwards. The monitor returned
`healthy_idle` with no failures or repair. The earlier transient warm hold was
allowed to expire normally; neither an action nor a service restart was replayed.
Evidence: Pixel `output/rust-migration/pixel-decoder-settled-quiet-*`.
Distinct-user permission/invitation,
notification delivery, account reset and physical-device checks still require
their appropriate targets and remain separately unverified.
