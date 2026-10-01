# Rust migration: ops and Pixel

Status: deployable active migrations and the final Ticket repair are verified as recorded below. Named compatibility blockers and missing real targets remain, with working owners retained. Full acceptance and the original source-reduction target are not claimed. No component is accepted merely because it compiles.

## Contract

Migrate first-party non-browser logic to Rust, preserving public interfaces,
configuration, data, sessions, Android safety fences, and release provenance.
Keep browser code/build tooling, the Pixel Compose UI, necessary Android
framework adapters, and upstream software. Work in the canonical `ops` and
`pixel-phone` checkouts and preserve unrelated edits.

The user narrowed scope to active services and their required code. Leave disabled
services unchanged. Pixel DDNS is excluded; generic disabled-module handling
remains part of active supervision. The user subsequently clarified that Rizhskie
Zaycy chat processing must be restored: its private analyzer is in scope, with
recovery of the existing behavior preceding its Rust migration.

September 30 scope correction: Pixel is limited to Ticket and its required
device-side support, housekeeping, and ADB/SSH access. Existing Tailscale
connectivity is an access dependency, not a duplicate VPS workload. All other
application services run on the VPS. Historical phone workload declarations,
imports and configuration fields are not migration scope or authority to
restart them. The pending phone network/Supervisor rewrite is withdrawn;
the accepted970 rollback release and current access setup are preserved.
A narrowly scoped APK guard/input-reader repair is a separate acceptance lane;
it must not resurrect the withdrawn networking/Supervisor candidate.
Tiny-VLESS is excluded from further migration or redesign by user instruction;
leave its working VPS setup unchanged.

Acceptance for each changed component requires baseline checks, executable
compatibility tests, scoped deployment, and the affected real end-to-end journey.
Use disposable targets for destructive checks. Never run duplicate live writers
or replay an uncertain phone action. Keep the existing deployment and rollback
paths available until their replacements are verified.

## Sequence and acceptance ledger

| Component | Implementation | Local parity | Deployed | End-to-end acceptance |
| --- | --- | --- | --- | --- |
| qBittorrent housekeeper | Rust; Go removed in 107c91ec | 52 process scenarios and real disposable qBittorrent effects passed | rust-housekeeper-20260929-r2 | Six native poll intervals passed, download unchanged, qBittorrent container unchanged; retained rollback image/source verified |
| Host memory reporter | Rust, previous Python removed | 309 byte-exact output comparisons; CLI failure/permissions checks | Native systemd service, 2026-09-29 | Manual command, automatic timer, three report files and rollback passed |
| Local release cleanup | Rust; Python implementation removed | 45 old/new comparisons and seven real disposable CLI scenarios passed | Local deployment entrypoint wired in 17561b51 | Disposable deletion/recovery/permissions passed; actual Train r2 post-deployment invocation passed, 17 scanned, one protected, none eligible for deletion |
| Docker image/release cleanup | Rust; previous Python removed after verification; retained-bind source protection 0c878df8 | 43 exact comparisons, interruption/lost acknowledgements, 21 fail-closed inspect cases and real bind-inode probes passed | Existing `cleanup-docker`; isolated actual-host fixture b55b8bba | Original image/release deletion and ledger proof passed. Additional real-host 14-release fixture at 19:43:26 UTC: preview/apply removed three disposable releases, retry zero, old mounted/current/rollback releases retained, ledger mode/owner preserved; no image deletion, complete host inventories unchanged, all fixtures removed |
| Deployment reporter | Rust and minimal existing launcher, 37e28dc6; replaced shell logic removed | 143 CLI comparisons, detach/interruption, deployment integration and full workload checks passed | Canonical deployment caller, including Satiksme r5 | Real private start/phase/finish rows, lost receipt/retry deduplication, unchanged replay and anonymous denial passed; launcher cost recorded |
| Host configuration mirror | Rust active, 2c2cdd1a; replaced Python removed, Pixel forwarder 7a6e4c0 | 160 CLI comparisons and actual isolated SSH fault/recovery/rollback journeys passed | Canonical local deploy caller, including Satiksme r6/r7 | Actual mirror audit/pull conflict preservation, 37 files/modes unchanged, Pixel forwarding and canonical deploy passed; launcher cost documented |
| Train schedule importer | Rust importer and native runtime storage owner; replaced Go runtime removed; discovered station-link bug repaired | Six official service dates and ten edge cases match; full workload checks passed | rust-train-importer-20260929-r2, subsequently included in the accepted native runtime | Real startup import, stored/served equality, signed-in Rīga/Rēzekne II departures and14-stop Rīga–Ogre map passed |
| Train static bundle generation | Rust generation/collection/publication owner; original generator4fd87a03, replaced Go runtime retired1dfd89a6 | 29 byte-exact cases and real interruption/retry checks passed | rust-train-bundle-20260929, subsequently included in the accepted native runtime | All seven rewritten and served files match; database publication advanced; signed-in Rīga departures,20-stop itinerary/map and reload passed |
| Train remaining server/shared authentication | Full native runtime; original source95a32f5d, Go runtime retired1dfd89a6; native build metadata dc692716 | Historical265 HTTP, four OIDC,113 populated/full-process,120 bot and213 browser checks; final361 metadata checks | Current rust-train-metadata-20260930-r3, clean ed14900d | Final saved-login Rīga schedules, station search and Rīga→Jelgava6741 map/details passed after deployment;13 peers/routes/session metadata unchanged. Historical334 trains/5,633 stops, settings persistence, Telegram reply/Mini App and restart remain prior proof; stable +5.17 MiB RSS tradeoff recorded |
| Satiksme catalog importer | Rust importer/download/publication owners; original importer68aa8958, replaced Go business source retiredfdbe256d | 28 old/new cases,500 quote variants and full captured catalog equality passed | rust-satiksme-catalog-20260929, subsequently included in the accepted native server | Fresh native import, exact catalog contents, new database publication, advancing vehicle data, signed-in stop/routes and incident page passed |
| Satiksme live transport helper | Rust, d13f78a3 | 295 executable comparisons; real captured feed equality and caller measurements | rust-satiksme-live-analyzer-20260929-r4 | Advancing public snapshots/stable private-safe IDs, signed-in map/stop/incident rendering passed; process bridge cost recorded |
| Rizhskie Zaycy processing | Native Rust business owner; peer decisions aeed2a9c; narrow upstream gotd transport/session adapter retained; Go business source retired fdbe256d | Historical845 worker,45 disposable database and250 session checks; final27 protocol,85 descriptor/SDK,11 checkpoint,60 configured authentication, one malformed DTO and three collector-to-adapter controls | Current rust-satiksme-peer-20260930-r3, clean aeed2a9c | Current authorized resolution/collection/checkpoint, restart and no-replay preservation passed. Fresh16402317:18:44→17:19:21Z passed collection/storage/model once and was correctly ignored with zero applied effects. Historical16400207:19/07:20 Riga passed storage/model/effect/public stop0610/saved Brave/Telegram; duplicate-owner denial and real180-second transport recovery passed earlier. Fresh eligible report/public/Telegram delivery remains UNVERIFIED: no eligible new report arrived. Six uncertain rows remain untouched; complete working rollback image retained |
| Satiksme remaining public server/Telegram | Complete Rust public server; original activation56575c67, current metadata/peer source aeed2a9c; Go business owners retired | Historical736 config,266 HTTP+ten bundle,62 provider/bot/outbox and18 populated/session/restart/rollback journeys; separate final peer controls above | Current rust-satiksme-peer-20260930-r3, same public/private image81026e96… | Current saved Brave login, fresh map, stop0610 stored incident/feed/reload and2,324-stop/323-route bundle equality through storage/origin/public HTTPS passed;12 peers/routes/session metadata unchanged. Actual menu/Mini App and natural report delivery remain historical proof. Fresh post-r3 report/delivery, raw-CDP offline and independently authored report-write proof remain unverified |
| Tuvumā server | Rust server retired TypeScript ad7fbbe5; native connector/uploader d4d1a19d | Earlier Linux cookies/messages/permissions/media/restart/login/cancellation; final93 uploader checks and actual two-guest fixture9e73034e | Current rust-tuvuma-connector-20260930-r2, d4d1a19d with explicitly recorded dirty provenance preserving unrelated live UI | Final saved-login moderation, consent/revocation, blocking/unblocking, public/private images, message deduplication, WebSocket reconnect and actual browser reply/stored readback passed; owned guests/media/sessions removed. Six deployed web files exact;14 peers/routes/session metadata preserved. Fresh real-provider login remains unverified |
| Train/Satiksme database modules | Blocked by verified SDK error-response incompatibility; working TypeScript retained | All 35 Train and 26 Satiksme populated tables, visibility, restart and rollback passed; real procedure probes show String panic loses error reason, Result changes status/body/schema | No | Cutover blocked; schema proof retained, unused partial business ports removed. See each module's verification/blocker report |
| Ticket server | Rust running; replaced Go server/development callers retired in58223dbd; existing Rust sidecar and original Go rollback retained | 267 Linux HTTP, five stream processes, 145 populated DB/sidecar/revert cases and paired journey measurements passed; exact Compose/bind rollback verified on isolated host containers. After source retirement528 default checks, frozen Go packages and78 actual default-output HTTP checks passed;36 web assets unchanged | Clean rust-ticket-runtime-20260929-r2, source 8589d879; full validation passed 19:21:48 UTC | Dedicated r2 retained login, actual picture and a single proven registration in3.669s with the installed checkpoint APK. Fresh natural checkpoint quiet passed23:32–23:36 UTC. Later decoder open-unused, inspection code, browser picture/ACK/popup cleanup, reload, restored settings/help and actual clipboard round trip passed; its own final natural quiet passed00:34:07 UTC. Source retirement made no deployment/phone/session change. Distinct-user/access, account changes, notification delivery, train check-in and human physical installation/brightness/touch remain unverified; see rust/LIVE_VERIFICATION.md |
| Pixel native keyboard helper | Rust, commit 2dc9085 | 36 process scenarios and cancellation; APK/installer checks | rust-keyboard-20260929 | Physical typing, two signed-in code journeys, cleanup and one explicitly authorized registration passed |
| Pixel health decisions | Rust JNI, 5c37748 | Existing suites plus actual-device old/new snapshot parity passed | rust-health-20260929 | Read-only native root probe, persisted health, restored supervision and normal health command passed |
| Pixel configuration and persistence | Rust decisions and atomic file owner, 72df229 | Existing suites, 2,025 alias combinations, interrupted writes and old/new parity passed | rust-store-20260929 | Exact records across two actual Android processes, private permissions, unchanged live settings, fixture removal and restored saved health passed |
| Pixel media byte handling | Rust assembly and THF1/TSF3 validation, 08783fb | Existing suites, byte parity, 256 actual root-process owner lifetimes with no heap growth passed | rust-media-20260929 | Signed-in live frames, automatic reconnect, cold opening and two natural quiet cycles passed; final encoder/helper/client counts zero at 13:35:57 UTC |
| Pixel supervisor state/network decisions | Rust, 85fa84f | 2,500+ state/decision comparisons; JNI cost documented | rust-supervisor-20260929T1336Z, included in visual APK | Actual Android start/stop/recover fixture passed, saved settings/SSH/VPN unchanged, standard health restored, signed-in live service and natural final quiet at 18:26 passed |
| Pixel visual recognition/actions | Rust recognition e3dca91, exact installed package source 83de7cd; Android capture/platform adapters retained | 528 JVM checks, 4,343 image comparisons, actual two-process root image/salt fixture; native memory/latency recorded | rust-visual-20260929 | Actual browser code and single registration journeys reached visible phone results, cleanup settled, real Android interruption recovered, final natural quiet passed. Fixed deployed health helper to verify bound input service (dada902). Human emitted-light/physical-touch proof remains unverified |
| Pixel activation checkpoint | Rust source f963624, exact installed APK source 076d0ffc; real production persistence adapter retained | Existing suites and two actual Android processes passed persisted uncertain-attempt/no-replay/retirement checks; disposable state removed | rust-checkpoint-20260929; APK SHA-256 8f5e316f9dbbc7171ec1e97788ebe7d60e0d6a38694981ae5bbffe3297c7ea8f; rollback retained | Browser → durable action → actual phone → visible registered result passed once at 19:29:45–19:29:48 UTC; no replay. Normal null-intent resume and health passed. Fresh natural idle/capture/encoder/action-lease cleanup passed 23:32–23:36 UTC after access restoration |
| Pixel command decoding and health resume | Native bounded decoder f4b72a3; lifecycle fix 7c7b4ac | 221 frozen old/new full-JNI comparisons, 13 real parser/socket cases and 1,156 Android test records passed | Exact rust-command-decoder-20260929 APK installed; SHA-256 3f869f57599125f6a6fe0f01503499a7f98264016c3e29bc34474561f573522c | Scoped install/management health passed. Actual process loss beyond stale-heartbeat limit resumed through health only in31.358s, preserving config/journal/checkpoint. Actual Brave→durable→phone open-unused and fresh code generation/presentation/ACK/popup cleanup passed, plus ordinary reconnect and restoredSDR/HDR/language. This build's own natural final quiet passed00:34:07 UTC, all demand/clients/helpers/actions/forwards zero and cleanup complete; details in Ticket LIVE_VERIFICATION.md |
| Pixel read-only health monitor | Rust native CLI; canonical .py is only a 27-line exec launcher, dd41627. Previous Python runtime removed after parity; oracle is test-only Git source | 57 checks: 44 verdict + 22 config comparisons, 18 verified-TLS collections, interruption/partial writes/perms/privacy/launcher PID and missing executable passed | Canonical local invocation; native SHA-256 3c34c94bab8a0a3f955b49d2eaafe25615073967068dfd5c90958d6fab8acbb0 | Actual canonical warm invocation and earlier active-viewer old/new checks passed. Fresh00:34:07 UTC canonical invocation returned healthy_idle/no failures/no repair; independent phone/durable/relay inspection confirmed actual final quiet and complete cleanup. Non-secret reports remain user-accessible |
| qBittorrent/cloudflared configuration | Native canonical caller; both verified Python owners removed after acceptance | 52 actual process/filesystem comparisons, interruption/permissions/short-write plus actual installer and all configured renderer outputs passed; retained old callers load frozen Git source | Four helpers installed root-owned0755; native qBit maintenance also accepted in rust-native-qbit-20260930-r1 | Actual configured qBit check/apply/retry and exact three tunnel outputs passed. Cold deployment→working release rollback→warm deployment/standard validation passed, all peers/config preserved. Jellyfin Media17items and actual1024-byte HTTP206 stream passed on each release. Real qBit stop/preparation/restart/download/API/Brave plus old/native image recovery now pass |
| Release content identity | Rust canonical local caller f8b4e89d | Root37 and Linux38 comparisons plus five artifact journeys passed; socket/invalidUTF8, interruption/retry covered on Linux. Aarch64 existing SHA acceleration resolved Mac regression | rust-native-tools-20260930-r1/r2, full rollback between them | Native/frozen Python/uploaded content identity all equal1ce5413b1e22607c2b7ce8ea8e921cd8c73a9a974646fcf2a468e706bcbc8235. Cold/warm full deployment123.189/121.967s, native installer70.033/71.624s. Mac full-tree66.8ms vs104.5ms Python;512MiB246.6ms vs264.1ms/lower RSS. Xeon software hash slower, outside canonical local hash path |
| Shared release.env materializer | Rust atomic file owner, canonical both service callers f8b4e89d | Mac26/Linux26user+25root cases, distinct owners/special bits, real chown denial, SIGTERM/retry and both executable caller deliveries passed | Installed root-owned0755; rust-native-tools-20260930-r2 | Actual configured release.env bytes/mode/owner and retry passed. Canonical cold/warm Jellyfin deployments, working rollback and exact native restoration passed. Actual qBit stop/preparation/restart, standard validation and exact old/native image recovery also passed in rust-native-qbit-20260930-r1 |
| Tailscale route decisions | Rust canonical publication/validation/rollback caller f8b4e89d; existing Tailscale commands retained | 1,500 independent comparisons;12scenarios/24 actual caller invocations, ownership races/lost receipts/conflict/refusal passed | Installed native helper; rust-native-tools-20260930-r2 | Canonical existing-route publication/validation and cold/warm media journey/rollback preserved exact full Tailscale state and peers. Linux median2.654ms vs21.185ms Python. Actual owned private HTTPS47197→loopback19197 publication/read/removal passed; full Serve SHA411ecc48a96ce9ef87d7cf05b715b810a26af500f34bb8a104e1255a1098e9fa restored, owned server/stage removed |
| Jellyfin setup policy | Existing-package Rust owner active; replaced Python removed after acceptance | 48 Linux CLI/provider comparisons and pinned Jellyfin12.1 setup/check/idempotence/persistence restart/Python rollback passed | Clean af78e96f, rust-native-jellyfin-20260930-r1, content SHA01dba99dd0acf01a5a829ada078651f3e1bea4586752b7816ebac684161f62e3 | Actual scoped installation and separate standard validation passed; passwordless Media17items/HTTP2061024bytes passed. Only Jellyfin changed,14peers/full Tailscale/qbit exact. Root current→previous→current native callers passed; prior r2 full digest restored and retained |
| Tiny-VLESS host policy/manager | Native workload-local owner; replaced current Python manager and superseded internal-mock test removed after acceptance; historical rollback retained | 62 actual CLI/SQLite/HTTP/transaction journeys, root limiter/firewall parity, interruptions and real isolated Linux TC/IFB/iptables passed; actual cache/caller transactions verified | Clean e51fae56, rust-native-tiny-20260930-r2, content SHA7efd7ab5bb920dcbafcb87f928281bc8b9e212aedb00abaed524b458f418024f | Cold scoped deployment261.255s/warm validation3.484s; all five actual matching-Xray tunnels passed baseline/native/historical rollback/native restoration. Exact profiles, secrets, routes, lock and15 peers preserved; counters nondecreasing/pendingclear/restart0. Historical rollback13.919s/native restoration15.326s and real05:01:49Riga timer passed; artifacts/root permissions/cleanup verified |
| Pixel remaining decisions/state | Native monitoring/inbox/telemetry/capture/phone-control/visual, installation, hashing, encoder admission, backoff, calendar and cleanup owners in b4a66c2 | 645 records/96 suites, eleven installed Android checks, actual old/native cleanup and independent root startup/hash/calendar checks pass;85 retained-owner checks rerun | Exact rust-native-b4a66c2-20260930 APK, SHAa66620b109ecadde415225c64cbfc56df125914bbb047028d2e91fb5b88370ae; prior working APK retained | Signed-in latest-unused and code acknowledgement/cleanup, reload/settings restore pass. New code request24da5037 showed its actual transient code/QR, exact frame acknowledgement and one terminal result. Native/old/native bridge reconnect retained the phone epoch. Natural quiet passed04:00:45Z and again05:15:29Z; independent05:16:25 health and bounded05:35:52 process census show no retained capture/encoder/lease/cleanup owner. Earlier missed code picture remains historical; emitted-light/human-touch/power proof remains unverified and the coupled owner is retained |
| Netdata dashboard installation policy | Rust at the existing .py command path; replaced current Python and private-function tests removed after acceptance | 67 full CLI comparisons plus seven Linux root/sandbox groups and actual setup/rollback/failure callers pass | Scoped clean ab1aab55 source, installed ELFSHAe86ee1ad7c789e0f1bf32d56db82d5fd84f61abcde91172f273655f75dd96c3b | Actual four HTTP entrypoints, desktop live charts and390px mobile live charts/navigation/CPU search passed in saved Brave. Real Python rollback/native restoration preserved HTML/assets/units/routes/release/all16Compose services. Both working rollback snapshots retained; native warm helper median8.993ms versus116.974ms; permissions checked |
| Memory/Netdata deployment acceptance policy | Existing Rust deployment validator replaces six embedded Python owners | Final137 Linux comparisons, three transport denials, four real interrupted reads and285 existing selector checks pass | Clean4cf8c7bb canonical installation; installed GNU ELFSHA91f16eb… | Whole real Netdata and memory checks pass on baseline/native/working old-helper rollback/native restoration; signed-in private Brave dashboard renders fresh382 charts without errors. All15 main-project container/image identities unchanged. Exact backups and operator permissions verified; warm memory-policy median3.888ms versus35.217ms, with CPU and measurement limits recorded in DEPLOYMENT_PLATFORM_VERIFICATION.md |
| Shared deployment validation | Rust replaces480 lines of embedded Python at existing callers | 285 Mac/299 Linux comparisons, eight generated callers and native-storage preflight denials pass; actual deploy-arm failure controls prove build completes before qbit stop | Immutable44336f45 canonical installation; ELFSHA6f555d8b62f9af8b807975a59bafd6832fb3472f78832d3f8a6702c60bb024fd | Real four-service standard validation passed42.714s; missing-helper boundary denied with no activation; retained working Python callers passed43.628s. Exact native restoration and full Train recheck passed13.886s after one unexplained public502. All16 containers unchanged; rollback and operator-readable0755 helper retained |
| Public web and anonymous database validation | Existing-package Rust transport/policy owner;1998 embedded Python lines replaced2cb5a137; setup-only timeout recovery b20a0d7f | 59 former/native Mac/Linux CLI controls, real TLS/cookies/framing/timeout/interruption/lost-acknowledgement checks;125 Train+18 Satiksme populated journeys | Current installed publicELFSHAa500a1da2843800ccacfc2a5ab7638fc0800eec2641e53d63b6d3d8057e7efef | Initial former/native/old/native validation passed34.457/33.600/34.188/34.085s. Later repaired new PASS91.44s (validator63.453s), exact old FAILED43.23s on one already-sent POST, final new PASS43.15s (validator42.815s). No uncertain POST replay. Exact helper restoration and saved Brave sessions passed; tail latency remains unsampled |
| Deployment elapsed-time reporting | Rust stdlib clock at existing reporter path; no extra executable or dependency | Actual interruption, retry and lost-acknowledgement deduplication checks pass | Canonical native reporter invocation | Real private start/phase/finish records for ops-validate-20260930T041256Z-95767 carry4036/4066/4075ms; actual qBit validation caller passed without making report delivery a product dependency |
| MeshCentral deployment validation | Existing Rust helper replaces both current Python policies | 50 old/native container callers,59 actual Linux root/state cases and285 sibling checks pass; configured state/container/PID1 checks pass | Clean2cb canonical generic installation, validatorSHA437a9bf4… | Actual standard Mesh validation passed baseline/native/old helper/native restoration, with all16 IDs/images/routes/release preserved. HTTPS28443 login rendering passed after each renewal; authenticated management writes remain unverified |
| MeshCentral certificate lifecycle | Existing-package Rust owner, old68-line current shell source removed; pinned upstream Certbot retained | 24 CLI/effect and19 actual Linux installer/failure/rollback cases pass; actual MacBash3 failure repaired by equivalent timer guards and preserved regression check | ExactnativeELFe55cf9a3…/sourcef75cf72e… built clean2cb, actual repaired canonical caller d3f3195a | Native→exactold→exactnative ordinary renewal/standard validation/BraveHTTPS rendering passed. Certbot correctly attempted no issuance; certificate/SAN/keys/config/routes/all16 IDs/images/all15 peer starts unchanged. Only the selected existingMesh service restarted as required. Build107s/resume9.74s; private workingold/native rollback copies retained; forced issuance and authenticated management actions were not exercised |
| qBittorrent storage/image admission | Native storage CLI plus musl-native marker/memory admission; thin existing launchers | Storage36 actual CLI cases, memory37 cases and marker/init/exec12 real Alpine namespace cases pass | Clean1f97a3ec rust-native-qbit-20260930-r1, nativeimage68cc7aa6… | Real build-before-stop, storage preparation/restart/download/API/private Brave search/reload, six maintenance cycles, exact old93b99image recovery and native restoration pass. Existing torrent/payload21entries/inodes/25GiB image geometry/units/routes and14unselected peers unchanged. Working-memory point samples18.79/18.92MiB; exactcap/OOM/permission proof retained. Existing25GiB image creator retained: available18GiB cannot prove fresh full-size success |
| Ticket phone bridge lifecycle/health | Existing-package Rust owner, same public command names/UID; upstream ADB/curl/socat retained | 35 health CLI,13 Linux loop and actual configured upstream-image transport/restart/interruption cases pass | Clean1f97a3ec, rust-native-phonebridge-20260930-r1, nativeimage8af54238…; exact historical7ae101f4image retained | Actual browser→bridge→phone→fresh code picture/exact acknowledgement/terminal cleanup passed. Exact old then native image restoration reconnected with saved login, unchanged phone epoch and no replay. Natural05:15:29 quiet, independentphone05:16:25 idle/lease/checkpoint and boundedprocesscensus pass. All15 unselected peers/routes/ADB identities preserved; actual fast/strict health/standard validation and user permissions pass |
| Deployment and remaining substantial shell logic | Rust reporter/mirror/cleanup/configuration/validation/upload, source admission and cooldown; same thin entrypoints; remote bundle cleanup activated2566b9c1 | Shared full contract,219 Mac/Linux policy comparisons,52 cleanup cases,18 generated callers and26 real SSH old/native/old maintenance journeys pass | Installed native helper37d996baf5b7… through Train/Satiksme r3; current canonical cleanup caller2566b9c1 | Actual selective disposable deletion, outside/active/permission preservation, rollback/profile skips and fail-before-GC passed; all owned remote targets removed. Working bootstrap/prerequisite owners remain where fresh-host/device and account proof is unavailable; disabled services and further Tiny-VLESS work are excluded |

## Required proof

- Web: signed-in Brave, affected reads/writes, durable results, denial cases,
  reconnects, and existing session continuity.
- Train/Satiksme: ingestion through storage to schedules/map/incidents; Telegram
  when affected. Preserve current session material without exporting it.
- Tuvumā: multi-user permissions, media consent/processing/retrieval, messages,
  and authentication continuity; synthetic identities only for test activity.
- Ticket/Pixel: browser request, durable command, phone execution, returned
  result, displayed result, physical behavior where affected, and final cleanup.
- Tools: real invocation, disposable filesystem/API effects, permissions,
  interruption, failure handling, and rollback.

Record exact source/release identities and scenario results when each stage
finishes. A blocked acceptance check remains unverified. Missing evidence is
not an exception to completion criteria.

## Current completion gate and retained implementations

The latest tested phone source is clean `f04aac1`, release
`ticket-code-final-f04aac1-20260930`, installed once at20:43:23.769268Z.
The actual registration slider, failed-code cleanup, three representative
eight-digit inputs and a final-build leading-zero picture/acknowledgement/
dismissal/reload journey passed. The earlier-ticket return option is removed
from the deployed page `ticket-code-settlement-20260930-65c50f60`.
The server's existing30-minute page-opening warm hold and60-second idle release
completed naturally at21:17:02Z with desired false, zero viewers and idle relay.
Final phone quiet passed at21:26:01Z after its separate inactivity window, with
actual capture/encoder/wrapper counts zero, no clients or pending cleanup,
inactive lease and no operator stop. Independent durable reads confirm desired
false, zero viewers/relay clients and no retained public code request.
Older access and acceptance notes below are dated history. Exact artifacts,
remaining database compatibility blockers, target-dependent proof gaps and the
unchanged source-footprint failure are in
[`ops/reports/2026-09-30-rust-migration-final.md`](../../../ops/reports/2026-09-30-rust-migration-final.md).

**September 30, 02:29 Europe/Riga:** the user restored full access in this
chat and cancelled the proposed handoff. SSH to example.invalid, actual Pixel
root/model reads, and reversible write/remove probes in ops `.git`, Pixel
source and Pixel `.git` all passed. The prior access blocker is resolved.
Implementation and live acceptance resume here; missing journeys below are
still missing until observed. Root coordinates deployments/browser checks,
with one Pixel operator and one live writer/cutover owner per component.

**September 30, 03:55 Europe/Riga:** native tools cold/warm scoped rollouts and
rollback are accepted. The decoder package's own natural quiet acceptance passed
00:34:07 UTC. Phone and VPN candidates remain separate unaccepted source until
their exact artifacts and deployed journeys pass. The current ledger above is
authoritative; the restricted-access notes below are historical, not current
execution blockers.

**September 30, 08:20 Europe/Riga:** fresh natural Satiksme message164002 completed
collection, storage, one model/effect, the public stop0610 incident, saved-profile
map/detail/reload and actual Telegram delivery. Replaced Go business source is
removed in fdbe256d; the unchanged gotd/session adapter and historical rollback
images remain. Actual public validators pass old/native/old/native with complete
peer/config/session preservation. Mesh certificate acceptance, cooperative bundle
publication/cleanup and the final bridge quiet receipt remain separate gates.

The subsequent September30 acceptance checkpoint supersedes the pending Mesh
and bridge gates in the08:20 entry: ordinary Mesh native/old/native renewal and
HTTPS rendering passed, and the bridge reached natural quiet at05:15:29Z with
independent phone/process proof. Ticket's72 obsolete files were retired only
after the native and frozen comparison tests passed. The later final acceptance supersedes the remaining deployment gates: both
cooperative publishers passed scoped rollout and saved-browser checks, and the
installed native cleanup passed26 real SSH old/native/old disposable journeys.
The canonical Python cleanup body is replaced in2566b9c1. Source admission and
cooldown passed219 comparisons on both Mac and Linux plus actual standard
deployments. No registration was repeated. See the final closure report below
for the separate final phone acceptance and remaining proof gaps.

## Historical restricted-access checkpoint (superseded)

At the end of the 2026-09-29 acceptance window, host and device operations are
blocked by the session environment. Direct SSH TCP/control-socket requests and
the phone HTTP forward failed with `Operation not permitted`. A later canonical
ADB shell read also failed: the daemon could not install its listener because
the operation was not permitted. Cached/local ADB control had allowed removing
the task-owned `tcp:51359` forward and returned an empty forward list before
that failed device read. This local cleanup does not prove phone quiet state.

**September 30 access correction:** fresh actual ADB reads now return
`Pixel 9a`, root identity and the installed app path. Basic phone/root access
is available again; earlier listener failures above remain dated evidence.
SSH is still locally denied, and Pixel source plus ops `.git` remain read-only.
No installation, phone action or quiet-state acceptance was performed during
this access investigation. Permission-only task records identify the first
restricted turn at September 29, 22:56:16.664 Europe/Riga, after earlier full
access. The exact selector/trigger remains unknown. See
`ops/reports/2026-09-30-session-access-investigation.md` for the timeline,
current checks and supported correction path. Earlier acceptance gaps in the
table remain open until their actual journeys are repeated and observed.

The Pixel checkout and ops `.git` are now read-only. Ops source and task evidence
remain writable. No escalation or replacement network transport was attempted.
The transport extraction, source-only activation deferrals and updated ledger
remain uncommitted; earlier successful checkpoints are retained. Existing dirty
AGENTS/mirror/environment changes are unrelated and preserved.

The pending private Satiksme activation was returned to its working Go final
exec in current Compose source. Native public serving remains selected. Native
configuration installation remains an explicit preparatory command; canonical
Python configuration calls stay active until actual host installation, outcome
and rollback proof pass. This prevents another ordinary deployment, validation
or rollback from depending on an unaccepted private writer or absent tools.
There is no runtime existence switch or dual writer.

The browser saved-profile checks remain available. Kontrole ordinary map,
incident, stop selection and reload passed after deployment. Raw CDP offline
testing was rejected by browser security review because permission was declined;
no override was applied and no workaround was attempted. Direct public-pointer
navigation was blocked by the client. Telegram app control was not approved.
Those are distinct blockers, rather than a missing browser tool or a failed
product test. Real report writes require a truthful or disposable authorized
target; no public incident was fabricated.

Practical Pixel policy still needing separate native ownership was confirmed by
tracing active callers, not inferred from the language chart:

- `TicketMonitoring.kt`: observation/freshness/cadence/recheck/report state;
  called by the Ticket worker, stream service and root capture owner.
- Command subscription/results/outbox and worker: admission, expiry,
  publication priority, retained outcomes, acknowledgements and safe projections.
- Telemetry client: queue expiry/eviction/in-flight protection and retry policy;
  used by the service and dashboard.
- `TicketVisualAction`/`PhoneControlState`: request admission, two-observation
  agreement, context/freshness fences, journal reconciliation and terminal output.
  Native visual recognition and checkpoint persistence do not replace these
  remaining decisions.
- Capture demand, cadence, visibility and generation fencing; stream startup,
  recovery and cleanup policy. Required Accessibility/MediaCodec/root calls
  remain Android adapters.
- Remaining supervisor restart/backoff, automation scheduling, cleanup retention
  and artifact validation, all with live callers. Uncalled DDNS/manifest helpers
  and disabled service code are excluded.

Each listed remaining owner retains its working implementation. Pixel edits,
device installation and their required actual journeys are blocked. No build
in another directory is presented as a change to the canonical Pixel checkout.
Remaining deployment/boot/installation migrations also depend on unavailable
host/device acceptance and unresolved predecessor gates; broad unaccepted
rewrites are deferred.

The ops caller audit found these remaining first-party policy owners:

- `deploy.sh` release-content hashing, duplicated atomic release.env updates,
  and Tailscale exact/absent/conflicting route decisions. These are reachable
  through release preparation, qBittorrent/Jellyfin preparation, publication
  and rollback, beyond the accepted reporting/mirror/cleanup commands.
- Jellyfin bootstrap policy and Tiny-VLESS manager: media permissions/library
  configuration and matched SQLite backup/pending-rollback/configuration policy.
  Keep their existing authorization, ownership and rollback boundaries.
- Ticket phone bridge reconnect/failure/forward cleanup and marked qBittorrent
  storage creation/refusal/journal policy. Their necessary ADB/socat/mount
  calls may remain small platform adapters; policy is not wholly Rust yet.
- Source-wired rate-limit timer validation, ThinkPad fan hysteresis/watchdog,
  Netdata dashboard generation, certificate/boost helpers and manual repair
  tools still exist. Their current live enablement is **unknown** in this final
  read-only audit; source/service declarations alone are not live proof. Do not
  migrate disabled or unproved services merely to change language totals.
- The external scheduled runner declares admission/backoff/continuation policy,
  but its actual GitHub execution/enabled state was not verified. It is separate
  from example.invalid and must first have its authority/status confirmed.

These are a caller inventory, not completed migrations or proof that every
declared service is running. Working implementations are retained. Actual host,
container, mount, provider, restart/rollback and device acceptance cannot be
completed with the demonstrated connection restrictions.

The accurate Ticket-only source-footprint contract still fails: 49,217 ops
lines plus 27,512 Pixel lines = 76,729 against the unchanged 37,622-line cap;
2,983,292 bytes. Required protected-file equality also fails (0 of 10 unchanged
against that older baseline). This is the existing Ticket reduction contract,
not a count of the whole repos or a GitHub language percentage. Dedicated native
production owners are now counted, mixed shared files remain excluded, and no
threshold was relaxed or failure hidden. Retained unaccepted Go and remaining
Kotlin policy prevent a claim that the full reduction is complete.

The plan cannot be marked complete: it contains demonstrated blockers with
working implementations retained, plus deployed components whose final
acceptance is still open. Resume from the recorded exact releases/artifacts;
do not repeat an uncertain phone action, duplicate a writer, replace a session,
or erase the earlier proof while closing those gaps.

## Historical 2026-09-30 restricted-access continuation checkpoint (superseded)

The observations in this section precede restored access and the later deployed
acceptance above. They are retained history, not current access or caller status.

The current-tool inventory has no dedicated SSH or Android transport. A fresh
canonical SSH read to `example.invalid` still fails at TCP connection with
`Operation not permitted`. A trivial ADB `shell true` returned zero, but the
subsequent meaningful root/device baseline failed because the ADB daemon could
not install its listener on port 5037 (`Operation not permitted`). The trivial
result is not evidence of usable phone access. No APK was installed, service
restarted, action submitted or writer handed over in this continuation.

The next bounded local candidates use the existing tools package and dependencies:
release-content identity and the duplicated atomic release.env materializer.
Their current Python callers stay active until actual host acceptance. Candidate
source, disposable command/file checks and measurements are separate from a
deployed replacement. No normal-deploy activation, fallback or new build policy
is introduced.

Read-only review confirmed the exact saved decoder/lifecycle app and test APKs
still match their recorded hashes. The canonical Android helper has a fixed
`app-debug.apk` path and no `--apk` override. Its current fixed artifact also
matches the saved app, but the path and hash must be verified again before use.
Use the standard skip-build health action after exact-artifact installation;
the fast profile can install a different local artifact even with skip-build.

There is no existing on-device test of the native command decoder or its
subscription caller. The root native-load test does not supply that proof.
After a verified install, a new private `pixel_direct_command_subscription_ready`
event proves the installed decoder received IDENTITY and the matching initial
request-zero response. It precedes inbox application and therefore does not
prove row handling or a complete command journey. Check for subsequent
disconnection/worker errors and healthy state, then verify an authorized real
browser-to-phone journey without replaying an uncertain action.

The existing `SupervisorStateInstrumentedTest` can prove the installed engine's
active-resume and STOPPED guards in disposable state, but cannot prove the facade
health-resume fix. That requires a separate actual lifecycle check: after
settled action/journal/checkpoint evidence, record the running PID and owned
state, cause process loss without STOP_ALL or configuration changes, prove no
automatic resume happened, and let the saved heartbeat become stale. Invoke
only the canonical standard skip-build health action. Require a new PID, helper
success, fresh generated health, healthy supervisor/deploy verdicts, a heartbeat
within its reported freshness limit and resumed supervision without startAll
replay. Observe the actual app-owned state under
`/data/data/lv.jolkins.pixelorchestrator/files/stack-store/orchestrator-state-v1.json`,
retained action fences and unchanged configuration, then prove natural final
quiet. These checks remain unperformed because the real device read failed.

At 22:32 UTC, ordinary extension-backed Brave inventories showed no remaining
task-controlled tabs and no older task-created `649325236` among the actual
user tabs. The original Ticket owner tab `649325183` was still present. The
earlier test-tab closure gap is closed without changing the user profile or
touching user-owned tabs. Host/device acceptance and the previously declined
CDP/Telegram actions remain separate gaps.

Both new tools were independently exercised from their actual release binaries.
The final root reports are
`output/rust-migration/release-source-e2e-root-final.json` and
`output/rust-migration/release-env-e2e-root-final.json`. All-bin locked offline
Clippy, formatting, deployment shell syntax and whitespace checks passed. Source,
tests, reports and generated evidence remain owned by the regular user; the
Cargo lockfile and current canonical Python callsites were not changed by these
two candidates. The independently tested binary SHA-256 values are:

- `arbuzas-release-source`:
  `74b75ddad0b5df51abbdfb59bc7610eeeb862516e54d9599d48f83e647e7a585`.
- `arbuzas-release-env`:
  `2c174f6587df20dc67eb14f4f8005bef91cbeb55e547aa5b6ad915af3f3af2bc`.

The hash fixture attempted an actual Unix socket bind; the root sandbox denied
it with EPERM. It still checks FIFO/link behavior, but does not label that socket
case passed. The resource collector independently failed on
`sysctl kern.clockrate`; CPU/RSS remain null/unverified in the root report,
while cached-file elapsed measurements succeeded. The ownership-denial probe
proved its child did not start: `sandbox-exec` returned 71 with `sandbox_apply`
EPERM and no entered-child marker. That cannot count as a real chown denial.
These are fixture capabilities, not candidate failures or deployed acceptance.
Separate successful agent-layer socket, ownership and resource observations are
retained without substituting them for the still-missing actual Linux/host proof.

## Initial baseline

Ops HEAD at start: `b617fa4d`. Pre-existing changes: root AGENTS.md and host
mirror manifest/release environment plus an untracked Tuvumā environment file.
Those changes are not migration edits. Pixel checkout was clean.

Local Rust 1.94 and Android NDK 27.1 exist. The Rust Android target was absent
at inspection. The user explicitly clarified that the old proposed remote
builder was never implemented: keep the existing local build and deployment
workflow. Do not impose the proposed 1 CPU/1 GiB builder on this migration.

Production baseline: all affected running containers were healthy at initial
inspection. Housekeeper image: `20260904T025801Z`; Tuvumā:
`tuvuma-journeys-20260926`; Ticket: `ticket-member-order-20260927-645ca903`;
Train/Satiksme: `20260917T013105Z`. The active release pointer is
`security-vpn-20260928-r2`, so preserve per-service image identities during
scoped deployments. Spacetime's signed-in settings page freshly confirmed the
40,000 TeV monthly account limit is enabled on 2026-09-29.

## Memory reporter acceptance, 2026-09-29

The unchanged `deploy.sh memory-report` entrypoint reads the real host meminfo
and runs the local Rust reporter. The scheduled host service runs the native
Linux executable. `install-memory-report` and its validation passed; the timer
then ran unattended at 08:59:43 UTC, with service result `success` and exit 0.
All three `latest.json`, `latest.txt`, `latest.prom` files have mode 0644.
The installed executable has mode 0755, owner ropepop, and SHA-256
`83fe08f68ae77342709b684dd6d6d2618d27d643e1b88b8c2edaaca5ff961a06`.

Restored the previous service unit and successfully ran the retained Python
executable, then reinstalled Rust through the same deployment command. The old
host executable remains solely for rollback; the replaced source and old
implementation-specific test were removed. The Rust executable check covers
CLI formats, calculations, fallback fields, malformed inputs, failed-run
snapshot preservation, replacement, and permissions. Deployment contract checks
passed. Nested Cargo output directories are excluded from release packaging.

Local executable measurements (51 runs, not SSH/deployment latency): Rust
first 53.4 ms, warm median 2.71 ms, p95 3.41 ms, peak RSS about 2 MB; Python
first 39.1 ms, warm median 38 ms, p95 40.8 ms, peak RSS about 21.4 MB. These
measurements establish lower warm process overhead, not a host-wide saving.
