# Cloud-first ops and Pixel workflow

The private GitHub repository `ropepop/ops`, branch `main`, holds the latest
saved server and Pixel development work. Pixel is the flattened `pixel/` subtree, with original history retained. Mac, Codex Cloud, and Cursor Cloud use that same handover
point. Work in one environment at a time; cloud snapshots and local uncommitted
files are not a substitute for a GitHub checkpoint.

This runbook and the received root/service `AGENTS.md` are the shared procedure;
cloud agents must reread them after synchronization on each task or resume.
Personal ChatGPT memory and earlier thread receipts are supporting history,
not prerequisites for understanding or completing the current handover.

## Start, save, and finish

On every new task and resumed session, before studying product files,
proposing product changes or editing, read only the minimal startup guidance
and run:

```bash
python3 tools/agents/sync.py start
bash tools/cloud/setup.sh all
```

Wait for both commands to succeed even on a cached resume. A prior setup pass
or sourcing `env.sh` does not replace this dependency refresh. Run the selected
`check.sh` profile and the service's additional acceptance before claiming
verification; focused tests supplement that gate. Report failures and omitted
checks explicitly. Documentation-only changes need documentation validation,
not application checks or deployment.

The helper verifies the canonical origin, fetches `main`, and only updates source
when Git can preserve local work. It reports the exact received source version.
Identify retained local edits and unpublished commits before product work;
existing unpublished commits remain intact.
Provider authentication rewrites are checked against that same repository
identity and retained for Git; credentials are never printed or rewritten.
Cloud scratch branches and detached checkouts still use `origin/main` as the
handover destination. `python3 tools/agents/sync.py status` reports the current
source relationship to GitHub.

Run the selected component's checks, review the diff, and save exact task files
at coherent milestones and before every final response or handover:

```bash
bash tools/cloud/check.sh ticket
python3 tools/agents/sync.py finish --message 'Describe the task result' -- exact/file.py exact/doc.md
```

Finish preserves unrelated staged and unstaged edits, uses normal Git hooks,
pushes without force, and verifies the saved commit on GitHub. All previously
unpublished commits that are ancestors of the submitted checkpoint also travel
with the push. Run `finish` without paths to retry a saved submission or verify
a task that changed no source.

Save incomplete progress before a handover too. Use a `WIP:` message with a body
listing failed checks and remaining work. Failed checks do not prevent saving
progress, but the next environment and the final response must state what has
not passed. Resolve ordinary Git conflicts with explicit review; never force,
reset, automatically stash, or silently combine unrelated work. If submission
is blocked, preserve the saved checkpoint and report that GitHub was not
synchronized.

After an authorized deployment, source submission is only one part of closing
the task. Complete the post-deployment mirror sequence below, retain sanitized
verification/cleanup results in the appropriate existing product map or report,
then submit the exact final task files and explicitly return source ownership.
Ordinary verification, mirror reconciliation and cleanup are included in the
authorized work. Do not defer them merely because deployment succeeded; an
explicit read-only limit, conflict, denied access or ambiguous effect remains
a real stopping boundary.

## Shared development recipes

`bash tools/cloud/setup.sh` defaults to `all`, preparing the active repository.
It can run repeatedly and refresh dependencies after a pull. On Mac it uses
the existing installed tools. On supported Linux cloud machines it provisions
missing development tools and prepares dependencies from the committed
manifests and lockfiles. Installation does not run source synchronization,
application tests, APK assembly, database publication or deployment. It
resolves Gradle dependencies and builds the native prerequisite tools used
by standalone checks. Application builds, bundled assets and tests belong
to `check.sh`; review their generated tracked changes before saving source.
Linux recipes pin Node 26.9.0, Rust 1.94.0, Go 1.26.7, SpacetimeDB 2.6.0,
Python 3.14.3 (Unicode 16), and Binaryen 130. The Python pin preserves the
existing historical comparisons without changing their expected outputs.
Machines without administrator access use verified official user-local CMake,
Brave, Temurin 17.0.18+8 and maintained standalone Python archives. Linux keeps
the recipe Python environment at `~/.local/share/ops-cloud/python-3.14.3`,
preserving older cached environments. Missing `nc` and `expect` use the package
manager when available, or verified Debian packages on x86_64 with glibc 2.38
or newer. Other required native libraries must be present in the base image.
An incomplete read-only Android SDK selects the user-local SDK. Android uses
a fresh Gradle process so a cached daemon cannot retain obsolete proxy settings.
Managed Codex Java reuses the inherited proxy and a user-local copy of the configured system trust store with the provided public proxy certificate. Explicit caller Java settings retain ownership. TLS verification stays enabled.
Mac uses its existing tools. Source `tools/cloud/env.sh` before direct commands in a fresh cloud shell.
Gradle resolves the received build inputs through its native dependency cache;
setup no longer forces every dependency refresh and task rerun. The APK wrapper
uses a fresh Gradle process on both platforms, including unsigned Mac builds.
Node retains reproducible `npm ci --ignore-scripts` installs; do not add a
second cache owner without a measured bottleneck.
Linux's pinned Dropbear 2025.89 build uses the publisher's official GitHub
source and unchanged release script, verifying its immutable commit before
execution and the existing archive checksum before compilation. Mac and
explicit custom versions retain their existing vendor download path. The
existing access-build owner owns both routes; no Mac copy or private relay is
needed for Linux source acquisition. Linux setup provisions a missing `cpp`
alongside its other existing native prerequisites.
Codex setup does not install a VPN daemon. For TCP deployment, setup uses the managed runtime skill's maintained socat installer, preferring explicit `RUNTIME_SKILL_DIR` and an installed plugin. Resource-only sessions fall back to `tools/cloud/ensure-socat.sh`, an exact copy of cloud-environment 0.1.2's supplied installer (October 7, 2026). Keep that copy aligned when the provider updates its installer; remove the fallback when all supported setup executors expose the plugin filesystem. Its Debian security pins and checksums remain unchanged. Installing socat does not grant TCP access.

Use the same named profile for setup and checks:

| Profile | Source covered |
| --- | --- |
| `all` | All active source profiles below; select the container gate separately |
| `ticket-web`, `ticket` | Ticket browser client, or its server/module/sidecar and client |
| `train`, `satiksme`, `tuvuma` | The corresponding active app |
| `housekeeper`, `logging` | qBittorrent housekeeper and shared operational logging |
| `infra` | Active infrastructure development tools and web assets |
| `automation` | Active server task-executor automation |
| `pixel-android` | Pixel Android modules and their native Rust inputs |
| `pixel-runtime` | Device runtime and historical parity checks |
| `pixel-access` | Dropbear/Tailscale Android access builds; downloads public sources, with no device effects |
| `pixel-tools` | Registry, transport, cleanup, monitoring and documentation checks |
| `pixel-keyboard-container` | Separate isolated keyboard process check; requires a running Docker daemon |

Deployment-reporting integration belongs to `logging` and runs once under
`all`. Changes to deployment behavior should check both `logging` and `infra`.

The explicit container setup profile installs missing `docker.io` on Linux
through the existing package installer and grants its current Build user Docker
group access when needed. A fresh runtime must receive that group membership.
Mac reuses installed Docker. Start the daemon in the runtime and run the gate
separately.

Recipes reuse each component's existing checks. Follow its local AGENTS/README
for additional acceptance. Retained historical modules and archive directories
are excluded. Ticket browser builds also require Spacetime and Rust/WASM tools;
Node alone is insufficient. Source checks do not prove live production,
authenticated browser, relay, durable phone state, or physical-device behavior.

## Codex Cloud

Use Settings > Codex Cloud > Environments to update the existing private `ops` environment
with only `ropepop/ops`. Reuse the connected GitHub account; do not create an
API-key billing path. The current environment's Install script should run
`bash tools/cloud/setup.sh all`. Its Start skill should direct the agent to read
root AGENTS, run `python3 tools/agents/sync.py start`, refresh dependencies, and
follow the task's local guidance. Root AGENTS owns finish and WIP submission.

When execution requires a network grant and the managed harness offers
`request_permissions`, obtain its `permissions.network.enabled: true` grant
before source refresh or other network commands. The fresh setup diagnostic on 2026-10-05 failed at
socket creation with `EPERM` before contacting the inherited proxy; the offered
grant then allowed two exact-version source refreshes. That grant was scoped
to the turn, so request it again in a new turn when required. This execution
permission is separate from saved destination policy and VPN readiness. Keep
the inherited proxy and certificate trust; do not invent an unsupported
command parameter or replacement transport. If the tool is absent or denied,
retain the work and report the actual boundary.

The user approved `Allow domains: All (unrestricted)` for this private ops
environment on 2026-10-04. It was saved and published through the native
environment panel. Keep `Who can use: Only me` and the existing scoped vault
bindings. Internet destination access does not supply service credentials or
establish VPN/TCP deployment access. The former package-manager preset plus
four additional download hosts is historical configuration, not the current
policy. Verify the published setup in a fresh task; existing tasks retain their
own saved workspace state.

The [2026-10-05 dummy diagnostic](../archive/cloud/CODEX_SETUP_DIAGNOSTIC_2026-10-05.md)
verified unrestricted HTTPS, but both native All and the documented all-host
wildcard plus explicit private IPv4 entries left private TCP grants empty.
Do not count either as direct SSH deployment access. Inspect draft readback:
updating `allowed_domains` through the offered API can replace All with custom
rules. Use the native All preset for unrestricted internet and retain the
existing deployment owner's separate VPN/TCP gate; never edit the runtime
policy file to manufacture permission.

The October 7 announcement-based retry verified private HTTPS in a fresh
published dummy task: the existing Jellyfin `/health` endpoint on its full
Tailscale hostname returned 200 with normal TLS through the inherited proxy.
Source synchronization passed after the offered turn-scoped network grant.
The same configuration's fresh Edit runtime still failed at VPN enrollment;
do not label the working published-task path as wholly unavailable.
[Tailscale's announcement](https://tailscale.com/blog/codex-cloud-tailscale)
describes TCP CONNECT but says SSH is unsupported, and its DNS claims differ
from current OpenAI documentation and supplied runtime guidance. TCP grants
remain empty in the tested task. Treat direct SSH deployment and general DNS
behavior as unresolved, not as capabilities proved by HTTPS success. See the
[dated receipt](CLOUD_UNIFIED_TRIAL.md#october-7-announcement-based-dummy-retry).

An edit-environment trial shell can expose user-local tool directories as
read-only through its execution sandbox. The supported command-specific
review allowed the unchanged setup command to prepare those existing
directories in the verified trial. Use that execution mode only when the
calling harness permits it; preserve work and report a denied review. Do not
change `HOME`, rewrite network policy, change broad account permissions or
create another installer/cache path to hide this restriction.

Current provider reference: [Codex Cloud environments](https://learn.chatgpt.com/docs/environments/cloud-environments).

### Minimal Codex reinitialization handoff

Use the existing private production `ops` configuration; retain the working
published environment until a replacement starts. Do not copy settings from a
bare or diagnostic environment: those do not own production bindings. The Mac
repair supplies the resource-only socat installer fallback; no production,
credential, VPN or provider policy was changed by that repair.

Through the supported environment configuration workflow, review only these
remaining connections:

1. Keep `ropepop/ops`, Only me, All/unrestricted HTTP, the managed Tailscale
   configuration, and Install `bash tools/cloud/setup.sh all`. Start must retain
   the root source-sync/dependency-refresh instructions.
2. Confirm required local credential files, or compatibility runtime bindings,
   using presence metadata only. Use the user's secure file handoff for missing
   inputs; do not reconstruct credentials or transmit them in chat. Cursor's
   OAuth secret is not consumed by Codex.
3. Request reviewed managed TCP CIDRs `192.0.2.1/32` (server SSH port 22)
   and `192.0.2.1/32` (Pixel SSH port 2222). HTTP All and a VPN declaration
   do not provide these grants. If the configuration workflow exposes no TCP
   control, support case `16533296` must provide that control or confirm the
   capability is unsupported. Do not edit the runtime policy or introduce a relay.
4. Publish through the supported control and start one fresh coding task with
   the new version. Inspect current readiness and binding presence without
   values; confirm the two CIDRs in its policy snapshot. Obtain its offered
   execution-network grant before source sync. Run setup once, then only
   `bash tools/cloud/deploy-env.sh codex server check` and
   `bash tools/cloud/deploy-env.sh codex pixel check` for bounded read-only
   authentication. Finish source handover. These checks do not authorize a
   production deploy, phone mutation or a full application journey.

If Edit fails before an executor or publication fails, retain the old environment
and report the actual failed stage. Do not repeat working build or HTTPS gates
to substitute for missing bindings, TCP grants or provider publication authority.

## Browser and deployment capability gates

The acceptance target is the complete development, deployment and signed-in
browser journey from either cloud, with the personal Mac offline and no extra
hosting charge. Cloud tasks may be temporary and must enroll automatically from
their private provider configuration, without a per-task human login. Cursor
uses its local OAuth file (or existing runtime variable); Codex uses its managed VPN key field. The accepted Codex
managed-VPN route requires replacing its reusable enrollment key before the
recorded expiry, within 90 days; Cursor's OAuth credential remains valid until
revoked.
Product behavior and historical comparison limits remain unchanged.

Inventory actual native tools first. Cloud testing may use any suitable browser;
prefer the provider's installed browser and control tools. If native browser
control is missing, test command-controlled browsing inside the executor with
existing libraries and the shared setup recipe, using a temporary
unauthenticated loopback fixture. Mac keeps its existing signed-in Brave profile.
Prove loading, typing, clicking, rendered output, screenshots, console/network
evidence and timing before testing public app reachability. This diagnostic
does not prove provider-supported browser use or authenticated acceptance.

Ticket reads `tools/cloud/credentials/OPS_TICKET_SESSION_TOKEN`, with the prior local file/runtime paths as compatibility fallbacks.
The user authorized copying only the existing Ticket authentication cookie, not
the personal Mac profile or other cookies. Restore and verify this token in both
a resumed and fresh task. Only the user may commit the specifically requested raw Ticket token through the handoff below; other session material remains excluded. A loopback-only diagnostic, public login
page, screenshot, installation, network setting or setup instance is not a
substitute for the missing layer of proof. Keep control endpoints private;
preserve TLS, SSH host pins, signing identity, mirror conflicts and device locks.

Verify repeated read-only authenticated connections before any deployment.
The repository owns deployment commands and Cursor enrollment. Cursor's existing
`deploy-env.sh` owner already handles durable OAuth. Codex's prepared route
uses managed VPN/TCP access; verify the supported sidecar and TCP grants in a
fresh executor before relying on it. Do not replace that sidecar with
executor-owned enrollment. Do not edit policy metadata, bypass the
inherited proxy or weaken HTTPS to obtain access. Save source
before deploying, and record source commit, server release and Pixel artifact
separately. Only a successful real browser journey plus durable completion and
normal cleanup establishes end-to-end acceptance.

When a gate fails, run supported diagnostics and one justified targeted repair.
Stop that dependent operation if it remains blocked, retain all work and record
the exact failing layer. Continue independent checks. Do not purchase hosting,
invent another control service or quietly reduce acceptance to fit a provider.

### One-token Ticket browser check

Setup prepares pinned Playwright in the existing recipe Python. Codex prepares
its matching Firefox; Cursor reuses installed Brave. The local plaintext token file is the normal source; the existing private
`OPS_TICKET_SESSION_TOKEN` runtime variable remains fallback. The browser temporarily restores its HTTPS cookie;
the token is never supplied on the command line or saved in a Build/profile snapshot.
An apt package preview is not a browser runtime check. On hosts without
administrator access, official Firefox installation retains its host-library
warnings; setup success alone does not establish readiness. Require the
bounded browser command below to launch and verify authenticated access before
continuing. A missing shared library requires supported base-image provisioning.

```bash
source tools/cloud/env.sh
# Codex: provider proxy/public CA, profile-local trust, normal TLS validation.
"$OPS_BROWSER_PYTHON" tools/cloud/ticket-browser.py
# Cursor: installed browser, normal TLS validation and browser sandbox enabled.
"$OPS_BROWSER_PYTHON" tools/cloud/ticket-browser.py --browser chromium --executable "$TICKET_BRAVE_BIN"
```

The command first verifies active member authentication, then loads the viewer
and saves a private screenshot and sanitized receipt. It submits no activation
or control-code command. Temporary profile/cache are removed after normal
completion, failures and graceful TERM cancellation. An uncatchable hard kill
cannot run cleanup; discard that task's private profile before reusing its state. The
restricted evidence directory may contain ticket/account content and must stay
outside Git and public artifacts. The token is removed from driver/browser
subprocess environments; setup and source checks also unset it.

Use the existing browser helper or provider's native controls where they cover
the requested page. For a page-specific check, reuse the installed browser and
the same credential boundary: consume only the Ticket token, then remove every
inherited `OPS_` binding before starting driver/browser children. Keep TLS and
the browser sandbox enabled. Do not replace the shared authentication/cleanup
owner with an ad-hoc login or export account/ticket screenshots to provider
artifacts. Remove task-owned sensitive screenshots after retaining sanitized
proof, and verify temporary profile/cache cleanup before the final response.

For the bounded trial's durable-result reader precondition, add
`--subscription-check` to the same browser command. The helper passively observes
the app's existing authenticated database connection. It requires an applied
subscription followed by the expected action, control-code and phone-control
state fields; a connection reporting “live” alone is insufficient. Only readiness
booleans are retained. It creates no database connection or separate login and
submits no phone command. This establishes the live read route; it does not prove
an activation, code result or final quiet. The earlier anonymous CLI probe failed
because that route requires separate authentication and has been removed.
Remove the helper-owned private screenshot after retaining its sanitized receipt.

For an explicitly authorized real trial, use `--journey` with that same browser
command. It uses only the app's existing authenticated subscription and controls:
at most one separate open operation if needed, one activation, one ordinary
four-digit control-code submission and one result dismissal. It checks existing
quota controls before opening and correlates each result with the exact request
stored by the app before its original handler clears that request. Activation
requires the saved completed result, fresh activated-detail readiness and a fresh
visible stream; optional activation frame counters are supporting evidence.
Code acceptance requires the exact acknowledged frame and normal visual cleanup.
No combined open-and-activate control, retry, extra login or database credential
is used. A stopped or interrupted trial retains attempted-action flags: inspect
the existing result before considering another real operation.

After dismissal, the same browser moves to Admin, which observes without
retaining viewer warmth. The trial waits for the existing warmth expiry (normally
30 minutes), current durable no-work reports and a fresh full phone-health check
with no active capture or display leases. It never forces quiet. Within the
original warmth-expiry-plus-180-second deadline, the same owner may repeat its
paired health reads only when capture is explicitly active and every other
guard passes, allowing a bounded monitoring lease to finish. Passing still
requires fresh, matching full health with capture explicitly inactive. Missing
fields, stale data, lost authority and other failures stop verification;
capture that stays active exhausts the original deadline, not a new timeout.
Only fixed stage/proof booleans leave the browser; request IDs,
ticket contents, code digits and raw state are not exported. The screenshot is
from the initial signed-in check, not the code result. Remove it after the trial.
This command must pass in each fresh cloud task after that cloud's independent
deployment when the full quiet trial is requested; a synthetic fixture or
setup-executor receipt is separate evidence. On October 6 the user waived
quiet and warm/cold waiting for the actively used product. This repair verifies
installed identity, runtime health and signed-in active use without running
another journey or quiet mode. Historical failed trials remain failed.

To inspect current quiet without replaying a stopped journey, use `--quiet`
instead of `--journey` or `--subscription-check` on the same cloud browser
command. It verifies the member session, goes directly
to Admin and uses the same quiet owner, timers and fresh-health guards. It does
not open the viewer, take a screenshot or submit activation, code or dismissal.
It reuses the existing bounded health/API reads. Quiet failures report fixed
boolean/null conditions and whether the final reads occurred. Missing facts remain unknown. A later current
quiet check never turns an earlier failed journey into a pass.

The existing server owns expiry and renewal. Invalid/expired tokens stop before
the viewer loads. A renewed token is reported only as a boolean; replace
the local token file (or compatibility vault binding) through the secure user handoff before the saved token
expires. No refresh service, session database or custom encryption is added.
Prefer the existing passkey flow when normal sign-in is needed.

Codex's observed default executor could not launch Firefox because its UID map
was read-only. Use its supported command-specific review when required, without
an unrestricted default, reusable approval prefix or sandbox/TLS-disable flag.
The [dated receipt](../archive/cloud/CLOUD_BROWSER_TRIAL_2026-10-05.md) records
signed-in Firefox restoration and graceful cancellation in the observed setup
executor. Fresh published coding-task acceptance and direct private deployment
remain unproved; the setup executor does not establish either.

## Cursor Cloud

Update the existing personal `ops` environment for only `ropepop/ops`. The repository's
`.cursor/environment.json` invokes the same shared dependency setup during the
Build. Cursor's native checkout supplies the requested source. Before editing,
and on every cached resume, run this in the agent's command phase:

```bash
python3 tools/agents/sync.py start && bash tools/cloud/setup.sh all
```

Wait for both commands to succeed before continuing source work. The shared
helper safely brings in `main`, including on cloud branches and detached
checkouts, then setup refreshes dependencies from the received manifests.
Cursor's Build runs `all` setup followed by the explicit container setup profile.
Its provider `start` command prepares only the installed native Docker daemon;
source preparation remains under the shared agent instructions. The fresh
Cursor runtime has no service manager, so startup uses noninteractive sudo and
`nohup dockerd`, retaining its default socket, configuration and data directory.
It clears inherited runtime credentials, reuses a healthy native daemon, and
fails without launching another if a daemon already exists but is unavailable.
Startup bounds readiness checks and fails if the launch stops or the socket is
not ready. Its private log is owned by the runtime user at
`~/.local/state/ops-cloud/docker/dockerd.log` (directory `0700`, file `0600`);
inspect it privately rather than copying it into a handover report. This start
command does not run in the Build or authenticate any private-network node.
Verify daemon access and run `bash tools/cloud/check.sh pixel-keyboard-container`
in the actual fresh Cursor runtime; installation and daemon readiness do not
prove the gate. Direct daemon startup follows
[Docker's manual startup guidance](https://docs.docker.com/engine/daemon/start/).
Earlier automatic-fetch failures remain recorded in `CLOUD_UNIFIED_TRIAL.md`.
A fresh task from the revised Build must verify the exact received commit and
successful preparation before editing; changing phases alone is not that proof.

Enable Update stale builds with Staleness threshold `0` for this environment.
The October 5 01:58 UTC live Edit page verifies updating enabled and threshold
`0`. An earlier observation displayed `24`; retain it as historical evidence,
not the current setting. The environment remains repository-managed, with
Update Environment disabled. No unsupported JSON field or account-wide setting
was added. Keep explicit sync/setup mandatory on each command-phase resume.
See the [current acceptance report](CLOUD_UNIFIED_TRIAL.md) for actual
fresh-task and Build results; the
[October 5 receipt](../archive/cloud/CLOUD_BROWSER_TRIAL_2026-10-05.md) is historical.
Use `main` as the starting reference, publish through the shared finish helper,
and avoid creating an unnecessary PR for the handover. When the provider offers
a direct current-branch setting, use it. Do not change global repository/model/
PR preferences or other environments to achieve this repo's behavior.

Provider references: [environment setup](https://cursor.com/docs/cloud-agent/setup),
[Build freshness](https://cursor.com/docs/cloud-agent/builds).

## Private configuration and production ownership

Preserve the intentionally tracked private host mirror and existing ignore
rules. Do not print credentials, copy them into recipe output, or add live
databases, sessions, caches, or activity state. Source finish does not run mirror synchronization, production deployment, or phone actions. For a task requiring deployment, the environment doing the task runs the existing server and Pixel deployment owners directly. Preserve mirrors, source provenance, strict host identity checks, device mutation locks and the installed signing identity. Cloud setup/start never deploys automatically.

## Handover verification

Use small documentation updates for a sequential Mac > Codex Cloud > Cursor
Cloud > Mac trial. Record the received and submitted commit IDs and the checks
actually completed at each step. Run fresh Linux setup twice and rerun Mac
setup twice. Verify each received version against the preceding GitHub push.
Keep verification gaps explicit; an environment being created is not proof
that source was fetched, tested, and pushed successfully.

The [current acceptance report](CLOUD_UNIFIED_TRIAL.md) distinguishes completed
checks from pending cloud deployment and live-use proof. Earlier server-only
preparation is preserved in its [dated archive](../archive/cloud/CLOUD_SERVER_PREPARATION_2026-10-03.md).

## Unified migration and deployment verification

The current migration imports Pixel's local revision and complete history into `pixel/` without squashing. Its active folders are `android`, `runtime`, `access`, `tools` and `docs`; historical source is under `archive/pixel`. The single root sync helper owns shared `main`. Do not create another Pixel repository or cloud environment.

GitHub Manager must treat this private canonical repository as externally managed. It must not stage all source changes or discover nested private files for public publication. Existing public copies remain historical snapshots during this migration.

Cloud deployment uses bounded `tools/cloud/deploy-env.sh` invocations around
existing commands. Its help documents runtime bindings and strict preflights.
Cursor uses the repo-owned native userspace Tailscale route with durable OAuth;
Codex requires its managed VPN sidecar and supported TCP CONNECT proxy. Follow
[Plaintext files and direct deployment](#plaintext-files-and-direct-deployment)
for those access boundaries. The [current acceptance report](CLOUD_UNIFIED_TRIAL.md)
owns provider readiness, actual Codex key expiry and trial results. Replace the
accepted reusable ephemeral Codex key before its recorded expiry, within the
supported 90-day limit; device cleanup is independent of credential renewal.

Each environment builds, signs, deploys and verifies directly after its gates
pass, without a Mac relay. Preserve the inherited HTTP/Git proxy configuration,
installed signer, application data and recovery safeguards. Keep the canonical
`example.invalid`/`ropepop` target and `192.0.2.1` server identity; the cloud route
connects to `192.0.2.1:22`. Pixel remains `192.0.2.1:2222` with its existing
key and host pin.

Private Android deployment signing must match the installed app; a disposable cloud debug key is suitable for offline checks only. Do not uninstall or clear application data to overcome a signing mismatch. New runtime credentials must stay outside source and cached build outputs, with private permissions and no secret output. Existing private configuration/history and ignore rules remain intact.

Run the unified handover and direct-deployment trial sequentially. Record received/submitted source commits, cloud image/build identities, server releases, installed APK hashes and public signing certificates separately. The final signed-in browser activation/code acceptance is a bounded real operation, with no replay after an ambiguous outcome. Verify required action and code cleanup. Check natural quiet separately when requested. Keep ticket/code contents and account data out of saved evidence.

The earlier source-only trial above does not establish cloud deployment readiness. The new unified trial results are recorded in `CLOUD_UNIFIED_TRIAL.md`; completion requires fresh and cached setup, active checks, both cloud deployments, real acceptance and final Mac synchronization.

## Plaintext files and direct deployment

The shared layout is `tools/cloud/credentials/`. Follow its
[user-performed handoff](../../tools/cloud/credentials/README.md) for the exact
copy, public signer-certificate check, hidden scalar entry, exact-path Git review,
commit and push commands. That handoff is prepared code/documentation; no
credential transfer was performed by the agent. Do not relocate existing
identities or generate another Android signer.

| Credential | Shared file under `tools/cloud/credentials/` |
| --- | --- |
| Server SSH identity / selected example.invalid pins | `OPS_DEPLOY_SSH_KEY`, `OPS_DEPLOY_KNOWN_HOSTS` |
| Android signer | `OPS_ANDROID_KEYSTORE`; user verifies the existing owner's public certificate pin before copying |
| Signing password / alias / key password | `OPS_ANDROID_KEYSTORE_PASSWORD`, `OPS_ANDROID_KEY_ALIAS`, `OPS_ANDROID_KEY_PASSWORD` |
| Cursor OAuth | `OPS_TAILSCALE_OAUTH_SECRET`; existing approved scope/tag unchanged |
| Ticket browser token | `OPS_TICKET_SESSION_TOKEN` |
| Maincloud publisher | `OPS_SPACETIME_PUBLISH_TOKEN`, or the existing native Spacetime CLI login |

Pixel SSH remains in `pixel/access/pixel_ssh` and `pixel/access/known_hosts`.
Mac server SSH keeps its native configuration. No duplicate Pixel identities,
browser profiles, unrelated host pins, live state or logs belong in this layout.
The signer is a native binary file; scalar files contain only an existing raw
value, without quotes, `NAME=`, base64 or shell commands. A trailing newline is
accepted. Every consumer discovers its own file without sourcing another script.

Selection order is an explicit matching `NAME_FILE` override, the shared
repository file, then the previous local-file/runtime path. Existing scalar
`~/.config/ops/NAME` files still override exported variables. Existing `*_B64`
SSH/keystore bindings remain ahead of implicit home-directory defaults, which
may be provider-owned identities. Empty, linked or unreadable selected files
fail closed rather than silently selecting another identity.

The deployment owner loads only required credentials; the Ticket browser reads
only its token and strips all `OPS_` variables before launching children.
`source tools/cloud/env.sh` does not load values. A publisher explicitly calls
`ops_load_credential OPS_SPACETIME_PUBLISH_TOKEN` as in the recipe below.

The user explicitly chose private Git as transport for these nine named files.
Only the user copies, reviews, commits and pushes their credential contents,
and controls the subsequent cloud checkout. Agents must not perform those
secret-bearing operations. Keep the repository private and never put values in
chat, logs or evidence. Preserve old vault bindings until file operation is
verified in Cursor and Codex, then remove the compatibility decoder/bindings.
No fallback bypasses host pins, APK signer verification, the managed TCP gate,
or cleanup of temporary runtime copies.

The published `ops-fresh-20261007` environment started on October 7 with the
correct clean checkout, but its eight declared Personal variables were absent
at runtime. Its actual TCP grants were empty for both deployment destinations.
File loading resolves neither missing credential delivery nor the provider's
TCP policy; do not claim private deployment readiness from publication alone.

Cursor's runner passes the OAuth secret through a private file to the pinned native client with `ephemeral=true`, `preauthorized=true` and only `tag:ops-cursor`. The OAuth authorization remains usable until revoked; no periodic auth-key replacement or Mac login is needed. The native client handles token creation. Each bounded invocation uses native memory-only node state and registers a temporary device. On graceful daemon shutdown, native Tailscale logs it out and removes it; after an interrupted VM, Tailscale normally removes an offline ephemeral node within 30–60 minutes. The existing private directory at `~/.local/state/ops-cloud/tailscale` owns only the exclusive runner lock; legacy node files are untouched recovery material and are no longer read. Fresh and resumed tasks enroll again using the same file or fallback runtime credential, so removal does not require a Mac login. Verify actual enrollment, authenticated access and removal across two invocations; never put authenticated node state into a Build snapshot. See [ephemeral nodes](https://tailscale.com/docs/features/ephemeral-nodes), [Tailscale OAuth clients](https://tailscale.com/docs/features/oauth-clients) and [credential lifetime](https://tailscale.com/docs/reference/trust-credentials).

A repo-owned durable Codex enrollment route was investigated using this
owner. The user has since accepted the managed route with key renewal within
90 days. An October 5
secret-free probe in its setup executor preserved the inherited proxy and CA:
strict public HTTPS returned 200 and both outer proxy CONNECT requests returned
200, but Tailscale 1.102.4's native control-protocol upgrade received
`403 Forbidden` twice. No Noise handshake or successful protocol identity
request was established; no OAuth credential, enrollment or private connection
was attempted. The probe's exit zero is insufficient because the native debug
command logs connection failures while returning success. The infrastructure
origin of the 403 is unknown. See the [actual trial](CLOUD_UNIFIED_TRIAL.md).

This blocks that tested executor before authentication; it does not establish a
universal Codex limitation. The accepted Codex route uses its managed VPN;
do not reuse Cursor's executor-owned enrollment to repair that sidecar. Do not
add an unverified OAuth branch, an alternative tunnel or a repeating startup
probe. The managed route remains available only after its actual VPN and TCP grants are verified;
HTTP allow-domains alone do not establish those grants.

The observed native sidecar field accepts reusable auth keys, with no advertised
tag setting. On October 6 the user accepted renewal within the supported 90-day
limit and selected cloud-only ephemeral enrollment. Use a reusable **ephemeral**
key for the private ops environment and record its actual expiry date; replace
it before that date. Existing persistent cloud nodes must be removed separately.
Ordinary auth keys have a separate 1–90-day enrollment expiry; disabling a
device's key expiry does not authorize new cloud VMs after that key expires.
The VPS, Mac and phones keep their own permanent device identities and expiry
settings. Leave the global authentication period unchanged. The managed startup
failure still requires a supported fix and fresh-task verification.
See [auth-key lifetime](https://tailscale.com/docs/features/access-control/auth-keys),
[OAuth node registration](https://tailscale.com/docs/features/oauth-clients#register-new-nodes-using-oauth-credentials)
and the [Codex guide](https://learn.chatgpt.com/docs/environments/cloud-environments#private-networking-vpn).
The guide and installed runtime reference can describe different versions;
verify actual policy and connections without changing policy metadata or
bypassing a denied route.

The user subsequently approved unrestricted access within the existing Tailscale network, replacing the proposed two-port restriction. The live policy retains its original wildcard source/destination/protocol grant, existing SSH rules and Funnel attributes; only the two cloud tag definitions were added. Existing human-owned devices keep their access. Cursor's OAuth scope registers its own tagged devices; it does not require account-management API permissions to provide unrestricted network access. Keep the private provider vaults restricted to `ropepop/ops` and preserve SSH host and signing identity checks.

Connection-only Pixel `check` needs its SSH access files and cloud network grant,
not Android signing inputs. It clears unused signer bindings and creates no
keystore. The `-- COMMAND` route still requires the existing signing identity.
The deployment owner clears Ticket's session token before any child process;
browser authentication remains a separate operation.

Preparation and checks discard every inherited `OPS_` binding before invoking
dependency tools. The deployment owner accepts only its declared access and
signing inputs; unrelated private bindings must not reach its children. Normal
Git and HTTP proxy configuration remains available. Adding a binding to a vault
does not authorize unrelated tools to receive it.

For a production trial, use the existing mirror audit and its conflict rules.
Exit zero can mean local desired changes are ready to push; it does not always
mean no changes. Normal targeted deployment pushes the whole eligible mirror,
so verify those paths belong to the saved intended configuration. Never discard
local changes or pull over them merely to obtain a clean label. The final push
rechecks remote drift and conflicts.

The ignored Satiksme analyzer credential directory is host-owned and excluded
from mirror transfer. A fresh cloud checkout must not interpret absent copies
as host deletion, hydrate them into another store or publish them to Git.
The same packaged operator command manages the existing host files directly;
see [private configuration rules](KITTY_GRATION_DOCKER.md#private-configuration-rules).
Other mirror paths retain their normal local-edit/conflict/push behavior.

Before phone installation, use the existing bounded phone observations and
checkpoint readers. Stop on active or ambiguous action, publication or cleanup;
health alone is incomplete. Keep saved terminal results and replay fences.
The installer verifies the signer and preserves application data, but its later
runtime lock is not an atomic preinstallation drain. Unsent code publication is
partly in memory. Do not clear journals or repeat ambiguous actions to obtain
readiness.

A retained terminal reauthentication record, including `needs_attention`, is
completed history and alone does not block installation or registration.
Preserve it. Current relevant lane work/readiness controls admission;
nonterminal recovery, unresolved physical dispatch and pending terminal delivery
still require their existing fences.

The existing Ticket session and public subscriptions provide exact durable
activation completion, code acknowledgement and cleanup completion for these
bounded journeys. Match the result to the attempted action privately and record
only sanitized success/cleanup status. A lane-wide private SQL audit and a
maintenance pause are additional operations, not prerequisites imposed by the
canonical installer. The browser journey needs no database-operator credential;
publishing changed module code requires its existing production publisher.

Follow the active harness's confirmation and human-submission rules when granting new production access or creating credentials; this runbook does not add a separate approval workflow. Keep the existing server/phone identities and application signing identity; do not generate a replacement phone signer. Use the existing signing file in the environment performing the work so cloud updates preserve application data independently of the Mac. The runner materializes temporary credentials with restricted permissions only for its bounded invocation, verifies host identities, and removes temporary access files and task-owned connections on exit. Cursor's authenticated node state exists only in memory and is discarded on shutdown; the next invocation enrolls again from its existing file or runtime credential. The existing Android build and deployment owners verify the public signing certificate; a connection-only preflight does not establish signing readiness. `OPS_ANDROID_KEYSTORE_FILE` accepts the existing signer path; cloud commands receive a temporary private copy.

From the saved source, first run both read-only preflights, replacing `codex` with `cursor` for Cursor:

```bash
bash tools/cloud/deploy-env.sh codex server check
bash tools/cloud/deploy-env.sh codex pixel check
```

The Cursor owner requires the exact selected address in native status
`Peer[*].TailscaleIPs` before its single SSH attempt. Native `up` waits for the
local node, so it can finish before that peer reaches the control map; starting
`nc` then can select ordinary kernel TCP instead of userspace networking.
The prerequisite shares the original 30-second startup deadline, caps each
native status read at five seconds or the remaining budget, and overwrites
the existing private snapshot. Native `Peer: null` means an empty map and waits
under that same deadline. Missing peers at the deadline, invalid status
or a failed snapshot write stop before SSH and the deployment command. No
ping, connection retry, service or additional stored state is introduced.
Peer `Online`, `Active` and `InEngine` flags are not prerequisites. An exact
map entry establishes route selection at that sample, not reachability or
authentication; the original pinned SSH check remains the authentication gate.
Native `tailscale wait` does not wait for this selected peer. The owner records
elapsed times for Tailscale startup and the SSH preflight.
Cursor retains only a failed original SSH attempt's error output in one
user-owned, mode-0600 temporary file outside credential-runtime cleanup.
The typed failure summary reports its path, the original exit code, fixed
error category and observed configuration/proxy/identification/banner/key-
exchange/authentication markers. Allocation or copy failure reports no retained
path and still preserves the original typed failure. `false` means unobserved;
`null` means the source log was unavailable. Neither proves transport absence.
Successful checks and cancellation before failure retain no error file.

The failure parser reads existing local status with a five-second limit and
bounded private daemon output. It opens no subsequent target ping, TSMP or
banner connection. The first failed SSH remains failed and blocks deployment;
a later warm connection cannot relabel it. Keys, signing material, temporary
configuration and the task daemon still disappear on exit. Read the retained
error privately, keep it out of Git/reports, then remove it after classification.
Mac, Codex and delegated commands retain their normal verbosity and timeouts.

When Ticket's database module changes, publish it from the saved source before
restarting its consumers. Setup installs the CLI; SSH access and a disposable
test identity do not provide production publishing access. Use the existing
Maincloud publisher login and the existing database, retaining all data:

```bash
(cd workloads/ticket-remote && spacetime publish ticket-remote-prod-v3 \
  --server maincloud --module-path ./spacetimedb --delete-data=never --yes)
```

Stop on missing publishing access or an ambiguous submission. Do not use the
fixture's disposable CLI configuration or create a replacement database.
Record source and native publication acceptance separately from the Docker
release; Docker rollback does not reverse database publication.

Use an existing native CLI login directly on any provider, as on Mac. When a
temporary login is needed, load the existing plaintext publisher-token file
with `ops_load_credential OPS_SPACETIME_PUBLISH_TOKEN`; a runtime binding remains
fallback. This credential is separate from the Ticket cookie. Native CLI 2.6 has no token
environment hook. Build the saved module with runtime bindings removed first,
and identify its actual WASM path as `built_wasm`. Run the following in an owned
Bash child, with original output captured privately; `${!OPS_@}` is Bash syntax,
not a command for Mac's default zsh. Mac may use its existing login
and the direct command above. Cloud import is temporary and leaves that task's
existing native CLI login unchanged:

```bash
set -euo pipefail
set +x
source tools/cloud/env.sh
ops_load_credential OPS_SPACETIME_PUBLISH_TOKEN
publisher_token="${OPS_SPACETIME_PUBLISH_TOKEN:?Missing publisher credential}"
for runtime_input in ${!OPS_@}; do unset "$runtime_input"; done
umask 077
publisher_dir="$(mktemp -d /tmp/ops-publisher.XXXXXXXX)"
trap 'rm -rf -- "$publisher_dir"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP
spacetime --config-path "$publisher_dir/cli.toml" login \
  --token "$publisher_token" --no-browser >/dev/null 2>&1
PUBLISHER_TOKEN="$publisher_token" python3 - "$publisher_dir/cli.toml" <<'PY'
import os, pathlib, stat, sys, tomllib
try:
    path = pathlib.Path(sys.argv[1])
    if (path.is_symlink() or path.stat().st_uid != os.getuid()
            or stat.S_IMODE(path.stat().st_mode) != 0o600
            or tomllib.loads(path.read_text())['spacetimedb_token'] != os.environ.pop('PUBLISHER_TOKEN')):
        raise ValueError()
except (OSError, KeyError, ValueError):
    raise SystemExit('Publisher credential import was not verified; publication stopped.')
PY
unset publisher_token
spacetime --config-path "$publisher_dir/cli.toml" publish ticket-remote-prod-v3 \
  --server maincloud --bin-path "$built_wasm" --no-config --delete-data=never --yes
```

Native login can return success after failing to save its config; the exact
private comparison prevents an absent token from falling through to another
identity. The token is transiently present in native login's process arguments;
do not trace commands or print them. Do not copy browser/web-session credentials,
persist this CLI config, log out/revoke the existing login or include it in Build
snapshots. Fresh tasks must prove runtime delivery and actual publication access.

Read-only operator SQL uses that same temporary login import, replacing the
final publication command with `spacetime --config-path "$publisher_dir/cli.toml"
sql --server maincloud --no-config ...`. Retain the existing expected-operator
identity check and project only the fields needed for admission. Cached cloud
CLI logins can have another identity; leave the global login unchanged and
remove the owned temporary configuration when the read finishes.

Pull/audit the current host mirror with the same server wrapper before changing configuration. Deploy and validate Ticket with the existing server owner; retain the reported release ID:

```bash
bash tools/cloud/deploy-env.sh codex server -- \
  ./tools/example.invalid/deploy.sh deploy --services ticket_remote \
  --validation-profile fast --ssh-host example.invalid --ssh-user ropepop
bash tools/cloud/deploy-env.sh codex server -- \
  ./tools/example.invalid/deploy.sh validate --release-id '<reported-release-id>' \
  --services ticket_remote --validation-profile standard \
  --ssh-host example.invalid --ssh-user ropepop
```

Standard validation checks the service, bridge and sidecar, but does not prove
the published module version or Ticket's exact source. Independently compare
Ticket's existing immutable `x-release-id`, `x-release-commit`,
`x-release-dirty` and `x-release-source-sha256` response headers with the actual
saved release. No additional publisher or version store is needed.

### Close the server deployment

Before handover, use the same cloud server wrapper (`cursor` for Cursor,
`codex` for Codex) to run the existing `mirror-audit`. A remote-only change to
`etc/example.invalid/current/release.env` is expected after a new release, but exit 3
still means the saved mirror is stale; it does not establish an access failure.
For expected deployment changes, complete:

1. Run `mirror-pull --ssh-host example.invalid --ssh-user ropepop` through that
   wrapper. Preserve the owner's conflict checks and all unrelated work.
2. Review the exact diff. For release metadata alone, verify the release ID,
   deployed source commit, dirty flag and source hash against the saved release;
   require other configuration values unchanged. The existing manifest refresh
   belongs to the mirror owner. Unexpected changes require explicit review,
   not blind staging, overwrite or deletion.
3. Run `mirror-audit` again through the same wrapper; require no remaining
   drift, conflict or unrelated local change before calling reconciliation done.
4. Save only the reviewed task files with `sync.py finish`. For metadata-only
   reconciliation, the mirror paths are
   `infra/example.invalid/host-mirror/etc/example.invalid/current/release.env` and
   `infra/example.invalid/host-mirror/.host-mirror-manifest.json`. Also save the sanitized
   release/check/cleanup receipt in the existing product map or report.
5. Verify final GitHub submission, task-owned connection/credential cleanup and
   regular-user access, classify retained unrelated edits, then return ownership.

Keep the deployed source commit separate from the later mirror/report commit.
That follow-up commit does not require redeployment. If reconciliation cannot
finish, preserve work, save the sanitized blocker as WIP and report deployment
success and incomplete handover separately. Never turn an audit failure into a
pass or repeat a deployment to make the mirror appear current.

### Pixel deployment

Then use the existing bounded Pixel deployment owner:

For a detailed pre-install health read, use the existing Pixel transport's
temporary SSH forward to the phone's loopback port 9388, and the cloud's curl.
Do not depend on an unmanaged curl binary installed on the phone. Select an
unused local port, retain the private owner directory and strict SSH identity
checks, and require the known control master before one bounded HTTP request.
Use `--noproxy '*' --connect-timeout 2 --max-time 5`; save the response only in
a 0600 private file and report allowlisted state fields. The forward binds to
127.0.0.1 and fails on a port collision. Let the existing cloud owner perform
its bounded control-socket cleanup, then verify the exact socket and local
listener are absent. This health document is a partial observation, not proof
that all durable device work has drained. Preserve the existing update journals
and stop on an observed active or ambiguous action.

Use the existing runtime's state meanings when reducing this observation:
`idle`, `stopped`, and `client_disconnected` are accepted settled session
states by `pixel/android/pixel-health/src/bin/ticket-health-monitor.rs`.
The disconnect owner stops capture and releases its screen/secure-capture
ownership; an unproved release changes the state to `needs_attention`.
A control-code status of `succeeded` records a completed request, while
`queued` and `running` are active. Do not require a completed request's
historical status to reset to `idle`. Stop on unknown required facts, active or
ambiguous ticket actions, unresolved result/code cleanup, physical-action
ownership, device mutation or nonterminal reauthentication/recovery. For an
active-use repair, normal viewers, admitted streaming, capture and retained
page warmth alone do not require a quiet wait. Preserve the installer's native
locks, data safeguards and durable effect fences; this is not permission to
bypass a refused mutation.

Phone/relay current-report `updatedAt` values advance when reported state
changes; they are not independent heartbeats. Retained warm sessions, active
browser media clients, the phone's upstream client and visible viewer presence
are different observations. The Admin member-viewer list is advisory. Read
current visible-presence/idle-refresh rows for scheduling; warmth itself does
not cancel that timer. A later positive health read is not proof that all
required device work has drained.

```bash
bash tools/cloud/deploy-env.sh codex pixel -- \
  bash pixel/tools/redeploy.sh --scope ticket_screen --profile standard \
  --mode auto --transport ssh --ssh-host 192.0.2.1 --ssh-port 2222
```

For a separately built, verified APK inside the same bounded cloud owner,
the existing installer is `pixel/tools/deploy_orchestrator_apk.sh` with
`--skip-build --install-apk --action redeploy_component --component ticket_screen`
and the same standard profile and SSH transport. The high-level
`redeploy.sh --skip-build` also suppresses installation; do not use that
option to install a prebuilt APK. Keep the build, fresh pre-install gates,
one installer invocation and independent validation in their required order.

Verify the actual installed APK hash and public signing certificate independently of a successful build message. Keep the saved source commit, server release and installed artifact as three separate results. Preserve application data and the previous APK recovery copy. A signing mismatch or ambiguous device effect stops this operation; it does not authorize uninstalling, clearing state or replaying the action.

Reuse the signer, runtime freshness and validate-only owners before writing
private collectors. Keep any missing read-only projection small, with bounded
requests and the same credential/cleanup boundary. Use task-specific shell
names such as `ops_app_id`; never assign Bash's read-only `UID` or replace
`HOME`. A missing diagnostic utility, unreadable required preference map or
collector error leaves that observation unproved; it does not prove a product
failure or authorize another installation. Preserve its original exit and
correct only the read, keeping unknown required admission facts as stops.
If an action is already running, queue steering until its result is recorded;
use immediate message interruption only at a verified safe boundary.
