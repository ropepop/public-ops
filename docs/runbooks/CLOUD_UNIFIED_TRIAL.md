# Current cloud-first ops acceptance

Status: unfinished. Mac, Codex Cloud and Cursor Cloud share private
`ropepop/ops`, branch `main`, with one source writer. Follow the commands in
[Cloud development](CLOUD_DEVELOPMENT.md); this file records results, not a
second workflow. Full support requires direct deployment from both clouds.

## Verified earlier checkpoints

- Pixel's 906-file import and unsquashed history, including all three reversal
  commits, are retained. All 19 historical Android comparisons passed.
- The sequential Mac → Codex Cloud → Cursor Cloud → Mac documentation trial
  verified the exact received versions. It does not prove deployment access.
- Disposable Git preservation, conflict, rejected-push and interrupted-retry
  scenarios passed. Cleanup isolation and GitHub Manager ownership checks passed.
- Mac setup and checks passed at the earlier migration checkpoints. Both clouds
  passed repaired setup/checks recorded in their dated receipts; fresh current
  configurations must be verified separately.
- Cursor directly deployed Ticket server release `20261004T121807Z` from
  source `27d9e6d5eca795aaa1b1d868cdc1c15a1bfcc4e1` and independently validated it.
- Cursor installed Pixel exactly once from clean source
  `6d69919cde8882373fa8a31bc076b108d30e4599`. Installer and independent standard
  validation exited zero. Installed APK SHA-256:
  `f55a88b06886680ffbb9d0a5676ff76f8c641f9143b137b610677a400e836ba8`.
  The signing identity matches the preserved installed identity. A later
  read-only SSH stage timed out; reliable repeated connectivity remains unproved.
- Signed-in activation and inspection-code journeys passed on 2026-10-04,
  including durable completion, result dismissal and code cleanup. No effect
  was replayed. Natural quiet was subsequently verified at 17:32:17 UTC below.

## Current simplification work

- Startup identifies the exact received source version before product analysis.
  New tasks and resumed sessions synchronize first; coherent milestones and
  final handovers use the existing scoped finish command.
- Dependency setup resolves Gradle dependencies instead of repeating application
  tests and APK assembly. Native prerequisite tools remain available for
  standalone checks. The existing check recipe still builds and tests the app.
- Real-Git synchronization regressions passed; the received-version assertion
  failed on the prior helper before the repair. Existing preservation, conflict,
  branch/detached, rejected-push and interrupted-retry scenarios remain passing.
- Combined Mac setup passed twice with the revised dependency checks in 37.68
  and 42.17 seconds, against a 96.73-second warm baseline. No application test
  or APK assembly task ran in setup. Preliminary dependency-report-only commands
  were rejected after inspection and are not counted as this verification.
- Cached Cursor received exact `85562252f3efce13089108448af8c2ac9f564e1a`,
  prepared all dependencies twice in 57.848 and 27.235 seconds, and passed both
  synchronization and deployment-runtime tests. Both native Gradle dependency
  validation tasks executed; setup ran no application tests or APK assembly.
  The checkout stayed clean and pathless finish verified GitHub. This is a
  cached task on Build `bld-20261004-00000000-0000-4000-8000-000000000000`,
  not proof of the replacement image or a fresh task.
- Cursor's first read-only authentication to each target passed. The second
  server check (17:09:06–17:09:18 UTC) and second Pixel check
  (17:09:33–17:09:46 UTC) failed before receiving an SSH banner, exit 255.
  Applied configuration and proxy execution were observed. Later native TCP
  diagnostics do not approve the failed authentication. The cloud agent
  incorrectly ran a third read-only check after each failure; those extra
  successes are excluded from acceptance. No deployment child ran.
- The existing private Cursor environment's live settings show stale-build
  updating enabled at threshold zero. A non-draft replacement build from
  `main`, `bld-20261004-00000000-0000-4000-8000-000000000000`, succeeded from
  exact `85562252f3efce13089108448af8c2ac9f564e1a` and became active. Fresh
  task `bc-00000000-0000-4000-8000-000000000000` confirmed that actual Build,
  saved start exit zero, native Docker readiness and all seven approved
  runtime-binding presence/nonempty booleans. No Docker repair was performed.
  Combined setup passed twice in 36 and 25 seconds; both native Gradle metadata
  tasks executed without application tests or APK assembly. Source and runtime
  preservation tests and the isolated Linux keyboard container passed.
  Phase one checked exact `0aae48b7d16701c429a4874a4d1d1c600cea8f92` and
  remotely verified it without source changes. It identified the newer
  `3a16e3b8b26892d686d79109d9e5c5c93a02dd9a` without claiming to check it.
  Full active Linux checks of `3a16e3b8b26892d686d79109d9e5c5c93a02dd9a`
  completed once in 3,715,984 milliseconds (61.9 minutes), exit 1. Eleven of
  twelve profiles passed: all except `pixel-runtime`. Cargo checks and the first
  19 runtime fixtures ran; `test_pixel_redeploy_wrapper_contract.sh` printed
  its first PASS and then stopped without a FAIL line. The remaining 23 shell
  fixtures and runtime cleanup journey did not run. The original process was
  neither stopped nor repeated. Source stayed clean and pathless finish verified
  that checked commit on GitHub. Packaging diagnosis is pending; this is not a
  full Linux pass.
  Isolated synthetic runtime/component packaging passed on Mac and Cursor;
  neither packager caused the failure. Tracing the unchanged fixture on Cursor
  at `c2754989da6fabce438dc87bc2260b76f70f6d4d` reproduced exit 2 in its
  `mirror-pull` case. A disposable diagnostic copy retained only synthetic
  child logs: GNU tar rejected the empty archive stream. The fixture's ADB mock
  supported its former pull command but returned no bytes for the current
  streamed root-shell archive. Mac's tar accepted the empty input, hiding the
  defect. The mock now supplies its existing owned archive for that exact
  streamed command; production transport, mirror commands and assertions are
  unchanged. The repaired fixture passed on Mac, including all 133 admission
  cases and the frozen/current dispatch comparison. Shell syntax and whitespace
  passed. Fresh Cursor then received exact
  `e8966cf879f87d9775e55193d44559864ec5a48f`; setup passed in 25 seconds.
  The affected Android profile passed in 551 seconds with 19 JNI parity scripts.
  The runtime profile passed in 140 seconds: all 42 fixtures, including the
  repaired wrapper, 133 admission cases, the frozen/current dispatch comparison,
  53 management contracts and 27 cleanup comparisons. Source stayed clean;
  pathless finish verified the tested commit. The older all-suite failure remains
  recorded, with these affected reruns supplying the corrected verification.
  This fresh VM had no durable Tailscale state and made no private connections.
- Existing deployment-runtime checks, shell/Python syntax and local document
  links passed. The moved historical trial retains its exact original bytes.
  The full active Mac run finished in 1373.5 seconds. Every selected component
  passed except Train's operator fixture: Tokyo had crossed into the next
  calendar day, unlike its populated Riga service-day fixture. The existing
  test now requests that fixture date explicitly and verifies the returned
  date; no product code changed. The complete Train profile rerun passed,
  including 719 operator checks, HTTP compatibility and the runtime journey.
  The fresh Cursor Linux Train profile also passed. Codex checks remain pending.
- The isolated Linux keyboard container passed 36 command cases and owner/child
  cancellation. Its existing helper-owned Colima runtime was stopped afterward;
  the user's default Docker context remained unchanged.
- After the retained warmth expired naturally, the canonical live monitor at
  17:32:17 UTC reported `healthy_idle`, zero failures and two warnings (host
  disk usage and missing standby-device coverage).
  Phone observation was 17:32:15 UTC. Authoritative viewers, relay video clients,
  retained warmth sessions and remaining warmth were all zero; desired stream
  activity was false. Pixel reported `client_disconnected`, inactive hardware
  capture, no encoder, zero video clients and no stuck helpers/start-stop jobs.
  No repair or browser-profile change occurred. This proves the observed
  natural quiet state; it does not add new signed-in or cloud-deployment proof.
- The supported Codex setup agent rejected the startup-guidance-only update
  with `draft_not_editable` for its already published draft. No change or
  publication occurred. The native app harness separately refused Codex app
  control for safety reasons. The current web Settings → Codex Cloud →
  Environments editor subsequently opened a fresh editable `ops` draft.
  Its sole startup-guidance change was saved and publication completed visibly
  as `Environment published` in task `00000000-0000-4000-8000-000000000000`.
  The install script, private visibility and six runtime requests stayed intact.
  The current web Work composer did not expose the published `ops` selector;
  the setup agent has been asked for native current-runtime status and a
  supported fresh-task launch. Publication alone is not a task/deployment pass.
  Its native status identifies configuration version
  `cecfgver_6ac291175194819c924caab0fb8ae44b`, specification revision 8, with
  current observations and a connected running instance. Network enforcement
  and all six variable readiness states are `unknown`, not `ready`/`enforced`.
  Its credential-free policy snapshot is version 1, `vpn_configured: false`,
  with no TCP destination grants. All six requested variable presence/nonempty
  booleans are true. The setup agent has no supported fresh-task launch tool.
  Synchronization received exact `3a16e3b8b26892d686d79109d9e5c5c93a02dd9a`.
  Setup stopped when replacing its Java trust store on the published instance's
  read-only root overlay. Native diagnosis confirmed the existing regular file
  is agent-owned, its current proxy certificate matches, and its other trust
  anchors match the system store. No remount, permission workaround or recipe
  fallback was added. Repeated setup and tests were not run on that attempt.
  The setup owner now reuses an installed Java trust store only when native
  certificate export matches the current managed proxy certificate exactly.
  This removes its unnecessary cached-store replacement; syntax passed and
  actual cached-instance retesting is pending. A fresh task remains required
  for independent current-configuration and deployment verification.
  The cached retest received exact `8d9086fb82264be5ce2ea0732481a18587173ebc`;
  Java reuse succeeded. Setup then stopped after 0.950 seconds because Rustup's
  unconditional toolchain synchronization tried to create a temporary file on
  the read-only cache. The setup owner now checks the pinned compiler, Cargo,
  Rustfmt and Clippy executables before installing, and adds the WebAssembly
  target only if absent. Syntax and the native missing-toolchain failure path
  passed. The next cached retest received exact
  `7c849dab419351b92df85b62d7a1338b770e6615` and advanced through Java reuse,
  Rust and native dependency builds. Setup stopped after 37.179 seconds when
  Gradle tried to create its wrapper lock in the read-only home cache.
  No alternate cache, remount, skipped validation or retry was added. Repeated
  setup and subsequent tests did not run; a fresh writable task remains required.
  The maintained runtime VPN reference became readable through supported skill
  resources and documents sidecar CONNECT TCP, requiring actual VPN and TCP
  grants. This instance has neither; documentation is not access proof.
  A separate native configuration-tool inventory exposed only HTTP
  `allowed_domains`, with no VPN credential, durable OAuth enrollment,
  non-ephemeral lifecycle or TCP-grant setter. That is a limitation of the
  available controls, not proof that every provider interface lacks support.
  No access settings or credentials were changed during these checks.
  The supported web editor was separately inspected: Advanced shows Tailscale
  `Not set`; its empty form requests a reusable auth key. It exposes no durable
  OAuth renewal, node-lifecycle option or TCP-grant control. The form was
  cancelled, with no field edits, saved changes or additional publication.

## Newer Pixel source and installed runtime

A separate Mac task completed a Pixel activation-checkpoint hotfix while the
Cursor suite was running. Mac synchronized exact
`7025c1fcc7b5533fbaf6c3c84d02e0b1f63b2e69` afterward. The other task is completed;
Mac remains the source writer for this cloud work. Its sanitized
[hotfix report](../../ops/reports/2026-10-04-ticket-slider-hotfix.md) records
runtime source `34114468eb83a54f36bc0e98bbd9f89d1d4ab014`, installed APK
`24aca8a66a69dbd75f51b7b4bf6b24e1349dacaa7ae3c55475724c00434c9464`, preserved
signing identity, Android/native checks and a successful signed-in activation.
Those are the other task's receipts. The server and browser assets stayed
unchanged. The prior Cursor Pixel install and 17:32 quiet observation above
remain historical; they do not establish the current installed app's quiet
state or cloud deployment. Affected Android/runtime cloud checks are required
on the newer source, rather than claiming the older full suite covers it.

The canonical monitor ran once at 18:46:22 UTC after the hotfix, exit zero:
`healthy_warm`, zero failures and four warnings, repair disabled and not
attempted, with no browser-profile changes. It observed intentional warmth
without a browser video client, with roughly 19.5 minutes of warmth remaining.
This is a healthy warm observation, not settled quiet or new action proof.
No forced disconnect or shortened timer was used.

Two later monitor observations at 19:06:58 and 19:08:13 UTC reported degraded:
desired activity, viewers and warmth were zero, while phone capture remained
active. The existing shutdown owners have a 60-second relay idle delay and
90-second phone disconnect grace. A bounded observation after those stages at
19:09:39 UTC exited zero, `healthy_idle`, zero failures and two coverage/resource
warnings. Phone observations were 19:09:35 and 19:09:38 UTC: `client_disconnected`,
capture and encoder off, zero video clients and zero stuck helpers/start-stop
jobs. No recovery, stream restart, timer change, input or browser-profile change
occurred. This proves the current app's observed natural quiet; the early
degraded observations are retained rather than relabelled as passes.

## Fresh Cursor authentication trial after publication

Fresh Cursor task `bc-00000000-0000-4000-8000-000000000000` received exact
`a56627f3400156a67e6adba21464b3ec7e8b6895`. Source start succeeded and
`setup.sh all` exited zero in 48 seconds, with the existing native Docker
service ready. Two sequential canonical `deploy-env.sh cursor server check`
invocations ran without deployment:

- 19:12:54–19:12:59 UTC: exit zero, SSH banner received and authentication
  successful.
- 19:13:07–19:13:20 UTC: wrapper exit one, SSH exit 255, `banner_timeout`;
  no SSH banner or authenticated connection.

The trial stopped at the first failure. No third server attempt, Pixel attempt,
deployment, installation, restart, mirror change or phone action followed.
The durable Tailscale directory and state retained private user ownership and
permissions. Source stayed clean and pathless finish verified the same commit.

The failed invocation's bounded diagnostics reported Tailscale running, the
peer online/active and present in the network map, magic socket and engine;
receive/send counters were nonzero before diagnostic probes. SSH configuration
and proxy invocation were applied. Subsequent native ping used a direct route
and TSMP responded. A later native TCP diagnostic reported HTTP upgrade 101,
client exit 52 (`empty_reply`) in 182 milliseconds. That later diagnostic is
not an authenticated SSH connection or a deployment pass. The owned temporary
daemon logs were removed by canonical credential cleanup; durable state
remained. These observations locate the failure before the SSH banner but do
not establish its cause. Broad access alone has not resolved this reliability
gate.

## Historical unrestricted-network publication

After the user specifically approved the broader setting, the existing private
Codex ops environment was saved and republished from native editor task
`00000000-0000-4000-8000-000000000000`. The UI visibly reports
`Environment published` and `All (unrestricted)`. Startup/install guidance,
Only-me visibility and six requested runtime variables remained unchanged.
This replaces the earlier restricted HTTP destination preset; it does not
establish a VPN connection, TCP grants, fresh-task readiness or deployment.
Native verification confirms active configuration version
`cecfgver_6ac2a30323c8819cb2dc666f3ad785b6`, desired/observed revision 7,
current observations, connected/running, and enforced unrestricted HTTP policy.
All six requested bindings are present/nonempty. TCP destination domains and
IP ranges remain empty; `vpn_configured` is false. No destination reachability,
credential validity or fresh-task restoration was tested. No Cursor, Tailscale
or account access setting changed in this publication.

- Complete fresh Codex `ops` task verification: actual published configuration,
  runtime credential delivery and repeated setup. Task
  `task_e_6ac28eb384fc832889617c9f0fea98ae` was launched through the legacy
  Codex interface. It stopped before setup because its checkout had no `origin`
  and current managed-environment metadata was unavailable. It is excluded from
  current-cloud acceptance. No source, credentials or production state changed.
  Launch a fresh task from the current published `ops` environment instead.

## Remaining completion gates

The October 5 receipt supersedes the earlier publication and connection
checkpoint above. The currently observed Codex setup executor has seven
bindings, an unrestricted HTTP policy and a published environment; its VPN remains
unconfigured and TCP grants empty. A setup executor is not a fresh coding task.
The final supported read-only snapshot reports current observations and matching
revisions 34/34, but HTTP enforcement and all seven optional binding readiness
states are unknown. Its live configuration schema supplies no durable
OAuth/tag/non-ephemeral sidecar fields, TCP-grant setter or fresh-task selector.

- Prove supported durable Codex VPN/TCP access, then independently deploy and
  validate server and Pixel from that cloud. Temporary workers and automatic
  credential renewal are acceptable; routine manual network re-enrollment,
  a Mac relay, a shared deployment substitute or unsupported transport do not
  count.
- Live authenticated-subscription checks passed in both clouds at `3e0e1751`:
  Codex's setup executor in 6.541 seconds and Cursor's reused VM in 4.459 seconds.
  Both restored member authentication and observed the app's applied subscription;
  neither submitted a phone action. The failed anonymous CLI route is removed,
  and Cursor now reuses its installed Brave through the canonical environment.
  Fresh-task and live journey acceptance remain separate.
- Cursor's missing exact-peer startup prerequisite is diagnosed and repaired.
  Two native phone authentications and a subsequent server authentication
  passed. Its signed Pixel build passed and matched the existing certificate.
  A later genuine preflight failure at current source `f20b7b67` still received
  no SSH greeting; its TCP establishment and exact cause are unknown. The cloud
  agent's subsequent forbidden retry is excluded from reliability acceptance.
  Native node continuity and authorization from a clean VM remain unproved.
  Current direct Ticket release `20261005T032844Z` deployed and passed independent
  standard validation. Pixel's owner reported one completed installation of
  the clean-source APK. Separate readback matched the installed hash, signer,
  source and retained data/ownership baseline; numerical package UID remains
  unknown. Independent runtime validation failed at component-health dispatch;
  its actual remote execution remains unknown. A separate current public-browser
  journey authenticated and applied its subscription, then stopped at initial
  readiness in 66 seconds with no opening, activation, code or dismissal attempt.
  The failed readiness component was not retained and cannot be reconstructed
  from the closed page. This does not repair private validation or prove quiet.
  A subsequent diagnostic trial at `0015824a` stopped with no effects after
  63.431 seconds: authentication, current subscription, fresh phone readiness
  and visible enabled controls passed, but no fresh video picture appeared.
  The app starts that video automatically through the existing public HTTPS/WSS
  route; cloud SSH is not the browser's video transport. Video admission,
  receipt and decoding still need direct evidence before proposing a repair.
  At `e4a84228`, Cursor's next single original observer run proved configuration,
  clock and binary receipt, with the app reporting receipt but no decoded or
  displayed picture. It stopped before effects in 63.059 seconds, exit one.
  The actual native event path is verified; remaining clock/input/decoder gates
  and complete real journeys remain unproved.
  Codex's same-source Firefox run did present fresh pictures and complete one
  activation/code result, then stopped at cleanup after a single dismissal
  (89.837 seconds, exit one). Source revealed the helper wrongly required
  `closed` when an acknowledged successful row intentionally stays `succeeded`.
  Its corrected condition retains every exact-frame/native-cleanup/freshness
  requirement. The original run stays failed pending read-only postflight proof;
  those physical effects must not be replayed.
  The independent media portability repair removes the hardware-only decoder
  preference, retaining the native decoder and existing latency setting. Ten
  affected tests, the generated build and all 82 canonical Ticket web tests
  passed locally. It still needs a saved cloud release and native Cursor trial;
  it does not prove the sole cause of the old missing picture. The existing SSH
  owner also removes later target probes and preserves only original failed
  stderr privately. Its preservation/diagnostic fixture passed; old transport
  and health-result failures remain unexplained.
- Preserve retained phone results and use fresh bounded observations to stop
  on active or ambiguous work before the update. Exact durable trial results
  are available through the existing product session; an extra operator login
  and lane-wide private SQL audit are not canonical deployment requirements.
- The saved narrow analyzer credential exclusion passed both Linux executors:
  two new preservation cases and 160 historical comparisons. Cursor's actual
  mirror audit was clean, and privileged reads proved all three host files
  retain their baseline contents, sizes, root ownership and `0600` modes.
  Preserve those files during deployment; future edits use the same operator
  command on example.invalid. Other mirror conflict rules remain unchanged.
- Complete fresh and cached dependency verification in both clouds. Current
  Cursor affected checks, Android builds and the container gate passed; the
  original full check finished with only its two historical Logging/Infra
  failures. Current Logging passed separately. Existing prepared Builds and
  the Codex setup executor do not prove clean-image preparation.
  Codex's cached setup executor received and verified exact `df25b9e8`, then
  passed combined setup in 16.715 seconds and the full Pixel runtime profile
  in 157.895 seconds through exact-command review, without production actions.
  At `0015824a`, reviewed Codex setup passed in 42.773 seconds and the complete
  canonical synthetic browser fixture in 117.519 seconds, with privacy/cleanup
  assertions passing. Cursor reused setup passed in 13 seconds. These remain
  cached/synthetic scopes rather than fresh or complete production acceptance.
  Both Linux environments subsequently received exact saved repairs `e0908e02`
  and passed combined setup, the deployment-runtime preservation fixture,
  complete canonical synthetic browser fixture and all 82 Ticket web tests.
  Codex setup/fixtures/web took 16.704/94.101/184.487/190.847 seconds; Cursor
  took 14/61/170/244 seconds. Outputs remain private and pathless finish verified
  the same source. These do not prove fresh images or production acceptance.
  Codex separately changed a synthetic native Gradle dependency from 1.0 to 2.0
  with the same cache and no forced refresh. Both wrapper calls and exact
  received-artifact/old-copy/sentinel assertions passed (5.768/4.984 seconds).
  This closes only that cached Gradle scope; fresh images and Cursor's equivalent
  changed-input sample remain separate.
- Independently deploy and validate Ticket and Pixel from each cloud, then
  complete one bounded activation and control-code journey from each cloud
  with the Mac unavailable. Verify exact durable results, preserved application
  data and normal quiet. The source-only handover already passed; it does not
  replace this production trial.
- The unused one-time local runtime-credential import is now in the existing
  private recovery directory outside Documents, with original ownership and
  restricted permissions preserved. It has no active tracked consumers.
  Original Mac identities and provider runtime vaults keep their existing owners.
- Earlier-checkpoint affected Cursor checks and natural quiet passed as recorded above.
  Keep unchanged-layer evidence tied to its original source and scope; the
  latest installation still needs successful runtime and quiet verification,
  and the new app needs independent deployment from both clouds.
- The original pre-install numerical UID was not retained by an ignored
  checker. Current app-data ownership and required paths matched this run's
  genuine pre-install file-stat baseline; numerical package UID remains unknown.
  Do not reconstruct the missing historical value or repeat that installation
  for evidence.
- Use supported controls to remove the obsolete local Pixel project entry;
  then remove its temporary shortcut. Archive the old private repository only
  after the complete cloud acceptance trial passes.

The eight inherited code-size reduction failures remain separate work, with
their original limits unchanged. They are neither cloud-workflow passes nor
requirements of this revised completion effort.

All historical failures, receipts and evidence limits remain preserved in the
[dated trial archive](../archive/cloud/CLOUD_UNIFIED_TRIAL_2026-10-04.md).
The [2026-10-05 receipt](../archive/cloud/CLOUD_BROWSER_TRIAL_2026-10-05.md)
records source handover, simplification, build, authentication and browser
capabilities separately from production acceptance.
Keep credentials, account data and ticket/code contents out of this report.
