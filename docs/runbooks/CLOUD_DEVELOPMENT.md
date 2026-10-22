# Cloud development and handover

Private `ropepop/ops:main` is the shared source for Mac, Codex Cloud and
Cursor Cloud. Pixel lives in `pixel/` with its original history retained.
Use one source writer at a time and the current checkout unless a separate
worktree was requested. After synchronization, read the received root and
relevant service guidance; earlier threads and Build snapshots are not the
current procedure.

## Choose work by task

For read-only inspection, use `python3 tools/agents/sync.py status`; it reports
the relationship to shared `main` without updating the checkout or pushing.
For edits, read the minimal startup guidance and synchronize at task start or
resume:

```bash
python3 tools/agents/sync.py start
```

Verify the received revision and identify retained edits, staged work and
unpublished commits. Stop and reconcile if synchronization stops. The helper
preserves the canonical repository identity and existing provider
authentication rewrites; never force-push, reset, silently stash or discard
work to make synchronization pass. Read-only tasks report their inspected
revision and any incoming/unpublished work rather than synchronizing it.

| Task | Preparation and completion |
| --- | --- |
| Read-only inspection | No dependency setup. Use existing read-only tools; end with `sync.py status`, not a commit or push. |
| Documentation only | No dependency setup or product deployment. Check affected links, commands and the diff, then save the exact edited files. |
| Code or build work | Run `setup.sh <profile>` only when required tools/dependencies are missing or affected manifests changed. Run the relevant final `check.sh <profile>` and service acceptance. |
| Deployment | Complete the applicable code checks, save intended source, deploy through the existing owner, verify live behavior and close the mirror/source handover below. |

Use focused checks while iterating and the relevant final gate on the final
change. Repeat it when a later change, failure or unresolved concern warrants
it, not merely because a turn resumed. Report failed or omitted checks.
`all` is for whole-repository changes or environment provisioning, not the
default cost of a small task.

For edits, review and save only intended files at a coherent checkpoint and
before final handover; this ordinary source submission is part of the work:

```bash
python3 tools/agents/sync.py finish --message 'Describe the task result' -- exact/file.py exact/doc.md
```

The helper preserves unrelated staged/unstaged edits, runs normal Git hooks,
pushes without force and verifies the submitted commit on shared `main`,
including from cloud branches or detached checkouts. Ancestor unpublished
commits travel with that push: review them first. Pathless `finish` is only
for retrying/verifying a previously saved submission, not read-only work.
Credential files have the separate human-only handoff below.

Finish already-owned cloud source and mirror edits in that same environment
before handover. Return source ownership after the ordinary submission reaches
shared `main`, so the next environment receives one published state.

Save unfinished work with a `WIP:` message describing failed checks and
remaining work. A checkpoint is not a verification pass. On conflict or denied
access, retain work and report that GitHub was not synchronized. End with the
verified source revision, retained unrelated edits, checks and any deployment
or cleanup gaps, then explicitly return source ownership.

## Shared setup and checks

`tools/cloud/setup.sh`, `check.sh` and `env.sh` own tool versions,
dependencies and component recipes. Source `tools/cloud/env.sh` before direct
commands in a fresh cloud shell; it does not load private credentials.

| Profile | Coverage |
| --- | --- |
| `ticket-web`, `ticket` | Ticket browser client, or complete Ticket source |
| `train`, `satiksme`, `tuvuma` | Corresponding application |
| `housekeeper`, `logging` | qBittorrent housekeeper; shared operational logging |
| `infra`, `automation` | Infrastructure tools/assets; task executor |
| `pixel-android`, `pixel-runtime` | Android/native builds; device runtime comparisons |
| `pixel-access`, `pixel-tools` | Access builds; registry, transport, cleanup and monitoring |
| `pixel`, `all` | All Pixel profiles; all active source profiles |
| `pixel-keyboard-container` | Separate isolated process gate requiring running Docker |

Changes to deployment behavior need `infra` and `logging`; `all` already
runs reporting integration once. Retired modules are excluded. Checks may
regenerate tracked assets: inspect their diff before saving.

Setup reuses Mac tools or provisions pinned Linux tools from verified sources.
It prepares dependencies and native prerequisites, but does not synchronize
source, publish a database, deploy or perform phone actions. A cached checkout
skips setup, so `check.sh infra` restores private host-mirror modes locally
before its tests. Preserve existing
caches, caller Java settings, the inherited proxy and certificate trust.
On Linux, public Python/Node/Go/Spacetime/Brave/JDK 17 installs, Android SDK storage,
effective Go/npm caches and npm
logs use writable user storage or the ignored `.artifacts/ops-cloud` workspace store;
valid prepared read-only tools remain reusable. Missing Python packages use a
writable environment with the same base interpreter. This source-owned fallback
retains credentials, proxy/checksum trust, the inherited `HOME` value and
VPN/Docker, and requires no
persistent manual environment setup or new filesystem permission. New Linux
Spacetime installs use the pinned native CLI directly, without an updater;
Mac tools and existing pinned installations remain reusable. Source-only
TypeScript module builds and binding generation use `/dev/null` as their
Spacetime CLI configuration, keeping account settings outside the build;
publishing retains its existing credential owner. Android setup reuses complete
read-only SDKs and caller-owned writable partial SDKs. Managed Java trust storage
uses the same writable fallback, preserving independent JVM options and existing
certificate checks; recipe-owned trust paths stay consistent across all three
JVM option variables. Standalone `pixel-android` skips unused `nc`/`expect`
prerequisites; runtime/access/tools and combined profiles retain them. Unconfigured
Linux Android tools share writable `HOME/.android` or ignored workspace
`android-user` storage between SDK and Gradle, creating new directories as 0700.
Explicit environment/JVM/XDG/test selectors are preserved; an existing read-only
identity directory is refused rather than moved, and private state is not copied.
Actual Codex Go, logging TypeScript and Android setup/source builds passed through
this recipe, including a signed Android `fast` APK. A separate Android preservation
check observed an unexplained home-directory timestamp change; complete directory
preservation is not proved. Broader profiles/publishing remain separate acceptance.
Actual harness denials, missing system libraries and Tailscale stores still
require their existing supported owners; the fallback does not bypass them.

Prepare missing deployment build tools with `bash tools/cloud/setup.sh infra`;
`all` includes this profile.

| Work | Owner |
| --- | --- |
| Build selected images and native programs from public source | Active Mac or cloud development machine |
| Receive, verify and run completed artifacts | Server |
| Provide VPN, network grants and authentication | Existing local or provider access owner |

Satiksme's build owner compiles its six Go programs on the active Mac or
cloud machine. Deployment places the completed programs in the existing pinned
Alpine runtime; the server receives verified artifacts and does not compile.
The analyzer and its session helpers remain part of the same build.

Tuvumā builds on the active machine with Node 26.12.1, then installs its locked
Linux x64/glibc production Sharp dependencies into the application package.
Its setup also prepares Go. This file-package producer needs no local Docker
daemon; the server receives completed files and retains its pinned Node runtime.
Mac and cloud runtime changes retain the existing [spending protection](../../workloads/tuvuma/README.md#spending-protection)
and per-operation `TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED=40000` attestation after provider verification.
When upgrading the shared Node pin, select `ticket_remote_spacetime_sidecar`,
`ticket_remote`, `ticket_remote_tunnel`, `tuvuma` and `tuvuma_tunnel` together;
the two Node packages and their consumers must pass the same release admission.

MeshCentral and the separate VPN use the same local image archive and receipt
owner. MeshCentral derives the pinned official 1.3.0 Debian image and installs
the signed, checksum-verified Node 24.22.1 package. Both image repositories name
the patched app/runtime versions and use unique release tags; previous tags
remain available for exact rollback. The VPN keeps panel 3.8.5 and rebuilds its
Go runtime, without a database-version migration; see its
[security image contract](../../infra/example.invalid/tiny-vless/README.md#security-image-builds).

Local image builds require Docker, Buildx and an accessible Unix-socket engine for
Linux amd64. A Ticket-only Go release can build without Docker when its public
CA bundle is reused from a fully verified retained Ticket package with the same
pinned Alpine runtime; the captured manifest and downloaded bytes are checked
locally, and the new program receives a fresh package manifest. Missing or
invalid retained trust fails closed. Deployment image export also requires `docker image save --platform`. Reuse the offered healthy engine or
existing Mac engine, including an existing default Colima socket. Preserve its
global context and the supplied proxy and certificate trust. Build certificates
stay out of the programs and runtime images; builds without them retain ordinary
trust. Setup does not start another daemon or select a remote builder. Cursor's
existing Start hook owns its daemon; the protected keyboard gate keeps its
separate prerequisites. Source checks do not prove deployment readiness or timing
parity.

Codex prepares missing socat at deployment preflight, after validating managed
TCP admission; source setup does not require forwarding tools. The prerequisite
uses the managed runtime skill installer. The resource-only fallback,
`tools/cloud/ensure-socat.sh`, is the supplied
cloud-environment 0.1.2 installer copied on October 7, 2026. Keep it aligned
with that provider installer; remove it when supported executors expose the
plugin filesystem. Installing socat does not grant TCP access.

## Provider configuration

Keep each environment private, scoped to `ropepop/ops`, and on existing
ChatGPT/GitHub authentication. Do not introduce API-key billing, another
Pixel repository or a Mac deployment relay. GitHub Manager treats this
canonical private repository as externally managed; its public copies are
historical outputs, not another source writer.

### Codex Cloud

Use the supported Settings > Codex Cloud > Environments workflow. Retain the
working published production environment until its replacement starts; a
bare diagnostic environment does not own production bindings.

- Install: `bash tools/cloud/setup.sh all` for environment provisioning.
- Start guidance: read root guidance, synchronize source, then follow the
  task-based preparation above; do not repeat the full install each turn.
- After publication, verify the updated setup in a new task. Existing tasks keep
  their own files and installed tools; see the [official environment lifecycle](https://learn.chatgpt.com/docs/environments/cloud-environments#reuse-and-update-saved-state).
- Preserve Only me, the approved All/unrestricted HTTP policy, managed
  Tailscale configuration and scoped credential delivery.
- When the active harness offers and requires `request_permissions`, obtain
  its `permissions.network.enabled: true` grant before network commands.
  This is turn-scoped execution permission, separate from saved policy/VPN.
  The supported network-only grant also restores local Docker access. Do not add
  a filesystem grant for the socket file: the current sandbox treats it as a
  directory and fails before command execution. Verify Docker and target policy
  separately after the network grant; it does not add a managed TCP destination.
  Do not invent a parameter when that tool is absent.
- Direct deployment additionally requires the managed VPN and reviewed TCP
  grants for `192.0.2.1/32` (server port 22) and
  `192.0.2.1/32` (Pixel port 2222). HTTP All, configured VPN, HTTPS success
  and credential presence alone do not prove those grants.

Use only supported provider controls for missing access. Never edit runtime
policy metadata, bypass the inherited proxy, install executor-owned Tailscale
to repair the managed sidecar, or introduce a relay. If publication or Edit
fails before an executor, retain the working environment and report the failed
stage. The [acceptance and timing record](CLOUD_UNIFIED_TRIAL.md) owns observed
provider gaps, support case references and the accepted key's expiry.

### Cursor Cloud

The repository's `.cursor/environment.json` is the provider recipe: Build
prepares `all` and the separate `pixel-keyboard-container` prerequisites;
Start only prepares the native Docker daemon. Command-phase work follows
the task workflow above, including on cached resumes.

Keep Update stale builds enabled with threshold `0`. Start from `main`
and publish through the shared finish helper; do not change account-wide
model, repository or PR preferences for this workflow. A fresh Build/task must
prove its received version and actual runtime readiness when that capability
is under test; a ready snapshot is not an executed check.

The native Docker start reuses a healthy daemon and fails if an existing one
is unavailable; it does not create a second daemon or enroll a private-network
node. Its private log is `~/.local/state/ops-cloud/docker/dockerd.log`.
The separate container gate requires actual daemon access, not installation
alone. Keep private logs out of reports.

### Freebuff Cloud

Freebuff authenticates private `ropepop/ops` fetch and push through the offered
`cloud_git` provider tool; this shell's plain Git has no credential source, so
do not copy GitHub credentials or bind a token in the environment. Use the
provider owner with an explicit branch for every remote operation.

- Fetch and verify: fetch `main`, confirm the fetched revision is the expected
  source, then fast-forward only. Keep the local `main` branch at the intended
  HEAD and stop on divergence instead of resetting, rebasing or force-pushing.
- When native `sync.py` stops because shell Git cannot authenticate, retain the
  work and use the provider tool; do not invent a credential or a manual
  environment workaround.
- Publish ordinary exact-file commits with the repository's normal hooks, then
  push the explicit `main` branch and fetch again for independent remote
  verification. Stop on source divergence, unrelated committed paths or denied
  access.

Server deployment and validation reuse the same
`tools/cloud/deploy-env.sh cloud server` owner documented under
[Credentials and deployment access](#credentials-and-deployment-access); the
three-file credential handoff needs no cloud secret environment setup.

Workload tooling still requires its relevant setup and profile checks, and this
provider's Docker/administrator limitations plus separate Pixel, signing, Ticket
browser and Maincloud identities prevent claiming full ops parity.

## Credentials and deployment access

Shared credential files live in `tools/cloud/credentials/`. Follow the
[user-performed handoff](../../tools/cloud/credentials/README.md) for copying,
public signer verification and publication. Only the user may perform those
secret-bearing transfers, inspect values, commit/push them or trigger their
cloud checkout. Agents may maintain the non-secret instructions/loaders.
Keep values out of chat, logs, evidence and Build snapshots.

| Input | Shared filename |
| --- | --- |
| Server identity and selected host pins | `OPS_DEPLOY_SSH_KEY`, `OPS_DEPLOY_KNOWN_HOSTS` |
| Existing Android signer | `OPS_ANDROID_KEYSTORE` |
| Signing password, alias, key password | `OPS_ANDROID_KEYSTORE_PASSWORD`, `OPS_ANDROID_KEY_ALIAS`, `OPS_ANDROID_KEY_PASSWORD` |
| Native cloud Tailscale OAuth | `OPS_TAILSCALE_OAUTH_SECRET` |
| Ticket browser session | `OPS_TICKET_SESSION_TOKEN` |
| Maincloud publisher | `OPS_SPACETIME_PUBLISH_TOKEN`, or existing native CLI login |

Pixel SSH stays in `pixel/access/pixel_ssh` and `pixel/access/known_hosts`;
Mac server SSH keeps its native configuration. Do not copy other identities,
host pins, profiles, databases or sessions. Scalar files hold raw values,
not shell assignments or base64; the keystore stays native binary.

Selection is an explicit matching `NAME_FILE`, then the shared file, then
the existing local/runtime fallback. Existing `~/.config/ops/NAME` scalar
files precede exported variables; legacy key/keystore `*_B64` bindings
precede implicit home-directory identities. Selected invalid files fail
closed. Shared files are restricted to mode 0600 by their consumer; Git does
not preserve that mode. Keep compatibility bindings until the file route is
verified in both clouds, then remove the obsolete decoder/bindings.

Setup/checks strip inherited `OPS_` bindings. Deployment accepts only its
declared access/signing inputs and clears the Ticket cookie. Browser children
receive only the needed session through the browser owner. Adding a vault
binding does not authorize every subprocess to receive it.

For server-only access, use the [three-file human handoff](../../tools/cloud/credentials/README.md#server-only-cloud-handoff)
once. Fresh cloud checkouts then need no exported deployment bindings. Keep the
repository private: its readers and code-access integrations can receive the
credentials retained in Git history.

The existing access owner performs pinned SSH authentication before delegating
a command. The provider-neutral selector detects managed Codex and uses its
supported VPN route; other Linux clouds use the existing userspace owner:

```bash
bash tools/cloud/deploy-env.sh cloud server check
```

Deployment is never implicit: `check` authenticates only. For authorized
deployment, follow [Server deployment and mirror closure](#server-deployment-and-mirror-closure).
Existing `mac`, `codex` and `cursor` selectors remain valid. Pixel retains its
separate access files and signing requirements.

On native Linux, deployment installs missing Tailscale binaries in the user's
home directory from the pinned, checksum-verified official archive. It does not
run the broad development setup or require sudo, Docker, a TUN device, or shell
startup edits. Installation children receive no `OPS_` bindings. The host must
already provide the wrapper's basic shell, Python, SSH and archive/download
tools, allow background processes and outbound Tailscale control/relay traffic,
and have writable user storage. Workload builds retain their own prerequisites.
Provider restrictions remain authoritative; managed Codex still needs its VPN
and TCP grants and never starts a second Tailscale daemon.

Server identity remains `example.invalid` / `ropepop` at `192.0.2.1`;
the cloud route is `192.0.2.1:22`. Pixel is
`192.0.2.1:2222`. Pixel's connection-only `check` does not need or
materialize a signer; its `-- COMMAND` route does. Preserve strict host
pins, installed signing identity, device locks and temporary-file cleanup.

Native clouds, including Cursor and Freebuff, use the existing OAuth scope
`auth_keys` / `tag:ops-cursor` to
enroll a preauthorized ephemeral node with native memory-only state per bounded
invocation. The exclusive owner verifies the selected peer in the native map
under its existing startup deadline before one SSH network authentication. A
30-second stage timeout covers the native `tailscale up` command, including its
OAuth resolution; controller startup and required cleanup lie outside that timer,
and peer readiness keeps its original deadline. Graceful shutdown attempts
Tailscale's native logout for the ephemeral node; backend removal after shutdown
or interruption needs separate verification.
Keep legacy private node files as recovery material, not active state.
Codex uses its managed reusable ephemeral key, renewed before its recorded
expiry within the accepted 90-day limit. Do not change permanent-device expiry
or the global authentication period.

On non-Mac hosts, server and Pixel access authenticate once in a foreground OpenSSH
master owned by the invocation. One 20-second deadline covers master startup,
its private socket, the local `-O check` and the identity test through it,
including group cleanup after that test; a master already known dead fails
admission; readiness waits for the final socket name, not OpenSSH's temporary
one. Server commands reuse `master-%C`; Pixel's existing transport reuses
`control/%C`. Both live inside the mode-0700 runtime directory `/tmp/ops-deploy.*`,
with a private Pixel control directory and short paths regardless of `TMPDIR`.
Generated settings keep `ControlPersist no` and set `ForkAfterAuthentication no`
ahead of the caller's configuration, so an
inherited fork setting cannot move the master out of the owned group or hide a
remote exit status. Reuse is not atomic: if the socket is
missing or the master has died, OpenSSH opens a new connection with the same
pins and proxy, while a command whose master dies mid-session fails and is not
replayed. Cleanup stops the delegated command, then the master and proxy, then
restores SSH configuration and stops Tailscale before removing the runtime and
releasing the lock. Mac routing and caller settings are unchanged. `setup.sh infra`
provides the loopback `sshd` its fixture needs: an installed usable one, or the
pinned official Ubuntu 24.04 package extracted privately without maintainer
scripts, services or accounts. Run as a regular user with Kerberos off, that
fixture sshd needs no system `sshd` account; run as root it needs the existing
privilege-separation account and its safe compiled directory, which `sshd -V`
does not check. Outbound deployment SSH needs neither.

The first failed connection remains failed. Use the owner's bounded diagnostic
and retained mode-0600 error file; keep it private and remove it after
classification. Do not add another ping, SSH retry, tunnel or login to turn a
failed original attempt into a pass. Stop the dependent operation after
supported diagnostics and a justified targeted repair fail; continue independent
work.

## Cloud browser verification

On Mac, use the existing extension-backed Brave profile and preserve sessions
and user-owned tabs. In cloud, inventory native controls first; use the
existing browser helper or provider controls where they cover the task.

```bash
source tools/cloud/env.sh
# Codex: prepared Firefox, inherited proxy/CA, normal TLS.
"$OPS_BROWSER_PYTHON" tools/cloud/ticket-browser.py
# Cursor: existing Brave with its sandbox enabled.
"$OPS_BROWSER_PYTHON" tools/cloud/ticket-browser.py --browser chromium --executable "$TICKET_BRAVE_BIN"
```

The helper reads the shared raw Ticket token, with existing local/runtime
fallbacks. Only that cookie may be copied from Mac, never the whole profile or
unrelated cookies. Verify restoration in resumed and fresh tasks when claiming
that capability. Invalid/expired tokens stop before viewer loading; the product
owns renewal and the user updates the saved token through the secure handoff.

| Mode | Effect and proof |
| --- | --- |
| Default | Verify active membership, load viewer, save a private screenshot and sanitized receipt; no activation/code command. |
| `--subscription-check` | Passively prove the app's existing applied subscription and required result/state fields; no extra database login or action. |
| `--journey` | Only for an explicitly authorized real trial: at most one needed open, one activation, one ordinary code and dismissal, then natural quiet. |
| `--quiet` | Observe Admin quiet without opening the viewer, taking a screenshot or replaying a journey. |

Use one mode per invocation. An interrupted journey retains attempted-action
flags: inspect its exact existing result before considering another physical
operation. Activation/code results must match the submitted request; connection
readiness alone is not completion. The quiet owner keeps its original
warmth-expiry-plus-180-second deadline and requires fresh, matching inactive
capture with every other guard satisfied. It never forces quiet or extends the
deadline to hide a failure. A later passive pass does not rewrite an earlier
failed journey. Quiet/warm-cold waiting applies when requested or needed to
verify an affected lifecycle, not merely because the product is actively used.

Consume only the Ticket token and strip every inherited `OPS_` binding before
driver/browser children start, including for page-specific checks. Keep TLS
and browser sandbox protections. Missing libraries or a UID-map restriction
require supported provisioning or command-specific review, never a sandbox
disable. Setup, login-page access and screenshots alone do not prove signed-in
readiness or a real journey.

Screenshots may contain account/ticket data: keep them private and outside
provider artifacts. Retain sanitized proof, remove task-owned sensitive
screenshots and verify profile/cache cleanup. Graceful failure/TERM runs the
owner cleanup; after a hard kill, remove the owned private profile before
reusing task state. Keep request IDs, code digits and raw state out of reports.

## Server deployment and mirror closure

Read [Docker operations](KITTY_GRATION_DOCKER.md) and the workload's guidance.
Source submission alone never deploys, syncs a mirror or acts on the phone.
Authorized deployment includes its ordinary verification and cleanup; a conflict,
denied access or ambiguous consequential effect remains a stopping boundary.

Before changing configuration, pull/audit through the existing mirror owner.
An audit exit zero can include local desired changes; inspect its actual result.
Normal deployment pushes the whole eligible mirror, so unrelated local changes
must not silently travel with it. The ignored Satiksme analyzer credentials
remain host-owned and excluded; absent cloud copies do not authorize deletion
or copying them into Git.

Use the build and access owners above through the existing deployment entrypoint.
The main upload contains release metadata, `infra`, required `generated`
artifacts, ten existing host hardening/validation files from the Train,
Satiksme and Ticket static roots, and the analyzer-secret migration helper.
Complete compiler and embedded-static staging stays on the active build
machine. Operator programs use their verified installation/staging owners;
Tiny retains the source-bound inputs required to verify its received programs.
Public source extraction preserves archived permissions independently of the caller's
umask; private staging parents and release configuration keep their restrictive modes.
The existing entrypoint batches remote preparation/validation calls while
retaining their checks, failure propagation and staging/activation boundaries.

The existing deployment owner omits a repeated image archive only after exact
selected-image verification against the generated receipt. It reuses retained
Tiny programs and two receipts only when their modes, lengths and hashes match,
rechecking the pinned base and staged copies before publication. A cache miss
uses the normal transfer; the active development machine still generates
artifacts, and existing upload, staging and activation checks remain in force.
Selected SDK packages reuse retained artifacts only when their optional
consumed-input digest matches and existing artifact checks pass. Reuse preserves
the original source/release, manifest and receipt, rechecking retained bytes
before and after staging. A selected legacy SDK manifest rebuilds once.
Housekeeper still requires its complete public source fingerprint to match.
Tuvumā always builds a fresh local application and complete manifest. It omits
only dependencies whose exact rows and pinned runtime match a verified retained
receipt; otherwise it sends the full package. Receiver checks still cover every
declared file, including reused dependencies.
Missing or changed inputs take the normal local build path; a different retained
Tuvumā runtime sends fresh dependencies. Malformed retained metadata stops
deployment even on a cache miss. Matching candidates must pass complete byte
and runtime checks before reuse; invalid matching artifacts stop deployment.
Component admission and private configuration use their existing Go owners; Bash retains deployment sequencing.

Temporary operator staging uploads its fresh validator once. That verified copy
also checks the following tools archive, which omits the duplicate validator.
All requested programs still pass the existing native and executable checks.

After successful compression, the pack owner emits `Release archive bytes: N`
from filesystem metadata before cleanup. Record that normal output with the
deployment receipt; a missing line remains unavailable, and length alone does
not prove completed delivery. Current measurements live in
[Cloud acceptance and timings](CLOUD_UNIFIED_TRIAL.md).

Private release metadata, host mirrors and deployment credentials stay outside
the staged build context. Deployment and rollback refuse missing artifacts before
activation. Preserve the existing mirror, validation and recovery owners;
Codex's managed TCP prerequisites still apply.

From saved source, run the existing selected service deployment through the
cloud owner. For example:

```bash
bash tools/cloud/deploy-env.sh codex server -- \
  ./tools/example.invalid/deploy.sh deploy --services ticket_remote \
  --validation-profile standard --ssh-host example.invalid --ssh-user ropepop
```

Deployment runs its validation profile. Required consumers of an unchanged
product image use their own existing owners separately. A Housekeeper-only
release does not give unchanged Train, Satiksme and Ticket images new release
provenance; avoid combined validation that assumes all three were rebuilt.
Use the existing `validate` action for a required additional check or fresh
uncertainty; do not repeat a deploy to obtain a cleaner receipt. For a Ticket
deployment, independently compare its `x-release-id`, `x-release-commit`,
`x-release-dirty` and `x-release-source-sha256` with the affected Ticket image's
saved release, then verify the affected signed-in behavior. Docker validation
does not establish database publication, device execution or physical success.

Close the server handover through the same cloud wrapper:

1. Run `mirror-audit --ssh-host example.invalid --ssh-user ropepop`. Remote
   release-record drift is expected after deployment but still needs closure.
2. For expected task changes, run guarded `mirror-pull` and review the exact
   diff. Check release ID, source commit, dirty flag and hash; preserve unrelated
   edits and stop on unexpected configuration or conflict.
3. Audit again after reconciliation. Require no unresolved task drift/conflict.
4. Save only intended files with `sync.py finish`. Release-only reconciliation
   normally changes `infra/example.invalid/host-mirror/etc/example.invalid/current/release.env`
   and `infra/example.invalid/host-mirror/.host-mirror-manifest.json`. Keep product-local
   behavior context in its owning guide and cross-provider comparisons and
   deployment acceptance in [Cloud acceptance and timings](CLOUD_UNIFIED_TRIAL.md).
5. Verify task-owned connection/credential cleanup and regular-user access;
   classify retained edits and return source ownership.

Keep the deployed source commit separate from the later mirror/documentation
commit; metadata-only closure does not require redeployment. If closure is
blocked, retain work and save WIP, reporting deployment and incomplete handover
separately.

## Ticket database publication

Publish changed module code from saved source before restarting its consumers.
Use the existing Maincloud publisher and database with data preservation; the
Ticket cookie and fixture CLI identity are not publication credentials.
With an existing native login:

```bash
(cd workloads/ticket-remote && make spacetime-build && \
  spacetime publish ticket-remote-prod-v3 --server maincloud \
    --js-path ./spacetimedb/dist/bundle.js --delete-data=never --yes)
```

If temporary login is necessary, first build the saved module with runtime
bindings removed and set `built_module` to its actual `dist/bundle.js` artifact. Then run this
in an owned **Bash** child with output captured privately; it preserves the
task's global CLI login:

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
  --server maincloud --js-path "$built_module" --no-config --delete-data=never --yes
```

Native login may exit zero without saving its config; keep the private exact
comparison. Its token is transiently in process arguments: never trace or print
the command. Do not persist the temporary config, revoke/logout the existing
login, or include credentials in Build snapshots. Stop on missing access or
ambiguous publication; never create a replacement database. Docker rollback
does not undo a module publication.

Read-only operator SQL can use this same temporary import and the native
`sql --server maincloud --no-config` command instead of `publish`. Retain
the expected-operator identity check and project only needed fields. Ordinary
browser journeys need no operator credential.

## Pixel deployment

For APK generation on the active development machine, run
`bash pixel/tools/build_orchestrator_apk.sh --profile standard` directly.
This runs all runtime-core and app debug unit tests and builds the signed debug
APK in one Gradle invocation; `--profile full` retains all variant unit tests.
The builder loads the four approved repository signer files itself; no phone
wrapper or manual credential export is needed. Existing Gradle/SDK signer
checks still apply. `--print-provenance` loads no signer files. Building an APK
does not connect to or install on the phone.

Read [Pixel guidance](../../pixel/AGENTS.md) and reuse its transport, signer,
freshness, installer and validate-only owners. Check current admission before
installation: health alone is not an atomic drain. Stop on unknown required
facts, active/ambiguous physical effects, unresolved result/code cleanup,
device mutation or nonterminal recovery. Preserve journals, terminal results,
replay fences and recovery APKs.

Completed code `succeeded` and terminal reauthentication history (including
`needs_attention`) need not reset to idle. Current relevant lane work controls
admission. Normal viewers, streaming/capture and retained page warmth alone
do not require a quiet wait for active-use repair; native mutation locks still
apply. Phone/relay `updatedAt` values change with state rather than an
independent heartbeat, and the Admin viewer list is advisory.

For a missing health observation, use the existing transport's temporary
loopback SSH forward to phone port 9388 and cloud curl with
`--noproxy '*' --connect-timeout 2 --max-time 5`. Require its known control
master, an unused local port and strict host pins; save only private mode-0600
output and report allowlisted fields. Verify the owner's socket/listener cleanup.
A failed collector leaves that observation unproved, not permission to reinstall.

```bash
bash tools/cloud/deploy-env.sh codex pixel -- \
  bash pixel/tools/redeploy.sh --scope ticket_screen --profile standard \
  --mode auto --transport ssh --ssh-host 192.0.2.1 --ssh-port 2222
```

For an existing verified APK, `pixel/tools/deploy_orchestrator_apk.sh` accepts
`--skip-build --install-apk --action redeploy_component --component ticket_screen`
with the same profile/transport. High-level `redeploy.sh --skip-build` without
`--apk` suppresses installation. For Ticket, explicit `--apk PATH` snapshots the
selected bytes and passes them to the same installer, including with `--skip-build`.

Keep build, fresh admission, one installer invocation and independent validation
in order. Verify actual installed APK hash, production signing certificate,
data preservation and required runtime acceptance. A disposable cloud signer
is only for offline checks. A signing mismatch or ambiguous effect never
authorizes uninstalling, clearing state or replaying a physical action.
Queue steering during consequential work; interrupt only at a verified safe
boundary. Record source, server release and installed artifact separately.
