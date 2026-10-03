# Cloud-first source handover

The private GitHub repository `ropepop/ops`, branch `main`, holds the latest
saved development work. Mac, Codex Cloud, and Cursor Cloud use that same handover
point. Work in one environment at a time; cloud snapshots and local uncommitted
files are not a substitute for a GitHub checkpoint.

## Start, save, and finish

Before working on source:

```bash
python3 tools/agents/sync.py start
bash tools/cloud/setup.sh all
```

The helper verifies the canonical origin, fetches `main`, and only updates source
when Git can preserve local work. Existing unpublished commits remain intact.
Provider authentication rewrites are checked against that same repository
identity and retained for Git; credentials are never printed or rewritten.
Cloud scratch branches and detached checkouts still use `origin/main` as the
handover destination. `python3 tools/agents/sync.py status` reports the current
source relationship to GitHub.

Run the selected component's checks, review the diff, and save exact task files:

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

## Shared development recipes

`bash tools/cloud/setup.sh` defaults to `all`, preparing the active repository.
It can run repeatedly and refresh dependencies after a pull. On Mac it uses
the existing installed tools. On supported Linux cloud machines it provisions
missing development tools and prepares dependencies from the committed
manifests and lockfiles. Installation does not run source synchronization,
generate tracked application assets, publish databases, or deploy services.
Linux recipes pin Node 26.9.0, Rust 1.94.0, Go 1.26.7, and SpacetimeDB 2.6.0.
Machines without administrator access use verified official user-local CMake
and Brave archives; other required native libraries must be present in the
base image. Mac uses its existing tools. Source `tools/cloud/env.sh` before
direct commands in a fresh cloud shell.

Use the same named profile for setup and checks:

| Profile | Source covered |
| --- | --- |
| `all` | All active profiles below |
| `ticket-web`, `ticket` | Ticket browser client, or its server/module/sidecar and client |
| `train`, `satiksme`, `tuvuma` | The corresponding active app |
| `housekeeper`, `logging` | qBittorrent housekeeper and shared operational logging |
| `infra` | Active infrastructure development tools and web assets |
| `automation` | Active task-executor automation |

Recipes reuse each component's existing checks. Follow its local AGENTS/README
for additional acceptance. Retained historical modules and archive directories
are excluded. Ticket browser builds also require Spacetime and Rust/WASM tools;
Node alone is insufficient. Source checks do not prove live production,
authenticated browser, relay, durable phone state, or physical-device behavior.

## Codex Cloud

Use Settings > Codex Cloud > Environments to create a private `ops` environment
with only `ropepop/ops`. Reuse the connected GitHub account; do not create an
API-key billing path. The current environment's Install script should run
`bash tools/cloud/setup.sh all`. Its Start skill should direct the agent to read
root AGENTS, run `python3 tools/agents/sync.py start`, refresh dependencies, and
follow the task's local guidance. Root AGENTS owns finish and WIP submission.

Allow the package-manager and official tool-download destinations needed by
the recipes and the GitHub destinations needed to fetch and push. Preserve
existing access boundaries; extra network access does not grant credentials.
The verified current Codex preset needs these additional hosts: `nodejs.org`,
`go.dev`, `sh.rustup.rs`, and `storage.googleapis.com` (Go archive redirects).
Save changed domain settings in the environment panel and save the draft
before retrying access; a pending draft alone did not update the live proxy.
Test the prepared environment before publishing, then verify it again in a
new task. Existing tasks retain their own saved workspace state.

Current provider reference: [Codex Cloud environments](https://learn.chatgpt.com/docs/environments/cloud-environments).

## Cursor Cloud

Create a personal `ops` environment for only `ropepop/ops`. The repository's
`.cursor/environment.json` invokes the same shared dependency setup. Installation
belongs to the cached Build; root AGENTS still requires a fresh source start
and dependency refresh at the beginning of a task.

Enable Update stale builds with Staleness threshold `0` for this environment.
Use `main` as the starting reference, publish through the shared finish helper,
and avoid creating an unnecessary PR for the handover. When the provider offers
a direct current-branch setting, use it. Do not change global repository/model/
PR preferences or other environments to achieve this repo's behavior.

Provider references: [environment setup](https://cursor.com/docs/cloud-agent/setup),
[Build freshness](https://cursor.com/docs/cloud-agent/builds).

## Private configuration and production ownership

Preserve the intentionally tracked private host mirror and existing ignore
rules. Do not print credentials, copy them into recipe output, or add live
databases, sessions, caches, or activity state. Source finish does not run
mirror synchronization, production deployment, or phone actions. Those retain
the owners and commands in root AGENTS and the production runbooks.

## Handover verification

Use small documentation updates for a sequential Mac > Codex Cloud > Cursor
Cloud > Mac trial. Record the received and submitted commit IDs and the checks
actually completed at each step. Run fresh Linux setup twice and rerun Mac
setup twice. Verify each received version against the preceding GitHub push.
Keep verification gaps explicit; an environment being created is not proof
that source was fetched, tested, and pushed successfully.

Verified preparation, 2026-10-03:

- The source helper passed 12 disposable real-Git scenario groups on Mac and
  Codex Linux: incoming work, WIP/deletion saves, unrelated staged/unstaged
  files, divergence, cloud branches, detached checkouts, rejected/racing pushes,
  and interrupted verification retries.
- Whole-repository dependency setup passed twice on Mac and twice consecutively
  on fresh Codex Linux (UID 1000). The initial missing-sudo and redirected Go
  download failures were repaired and retried successfully.
- Mac checks covered all active profiles. Train runtime journeys and Tuvuma's
  disposable database integration passed. Infrastructure used current native
  fixtures; the retired Jellyfin Python test and stale extracted-shell release
  permission wrapper were replaced with existing native checks. Native release
  env verification passed 26 file cases, interruption, ownership, and retry
  checks. The complete Linux-root Jellyfin HTTP fixture and live host/device
  acceptance remain outside the portable source recipe.
- Mac system proxy interception was reproduced; command-scoped loopback proxy
  bypass fixed the disposable Housekeeper checks. The full Housekeeper checks
  then passed. Linux's disposable Brave fixture also passed in Codex.
- Cursor's private personal `ops` build
  `bld-20261003-00000000-0000-4000-8000-000000000000` prepared all dependencies
  successfully from `fb027be4b42d084d900b7811a9fb250645c48b7e` and was activated.
  Its environment is `00000000-0000-4000-8000-000000000000`, with stale-build
  updating enabled at threshold zero.
- Codex's private `ops` environment was published with Only me access and
  restored successfully in a new task. Both clouds proved their existing
  GitHub connections can write through real, ordinary pushes to shared main.
- The active Cursor image was refreshed to
  `bld-20261003-00000000-0000-4000-8000-000000000000`, built from
  `9185d6be361acfe4f6bb34a95f44144492445d95`. Its full installation passed.
  A new task's automatic start then pulled the exact newer Mac checkpoint,
  refreshed every dependency profile, and exited zero. Cached setup passed
  again, followed by the source helper and automation checks.

Sequential source receipt/submission proof is recorded separately in
`CLOUD_HANDOVER_TRIAL.md`. The final Mac → Codex Cloud → Cursor Cloud → Mac
documentation trial completed with exact received commits and document blobs
verified at every handover. The provider-credential regression is fixed and
all 13 real-Git scenario groups passed in Mac and both clouds. Cursor's older
cached startup error was resolved by the refreshed active image, and its fresh
automatic-start check passed. The Mac is synchronized with the saved results.

Full component checks were run on Mac. Cloud verification covered complete
dependency setup, source synchronization, automation checks, and Codex's
disposable Brave fixture. Full component check runs in both clouds and the
Linux-root Jellyfin HTTP fixture were not run. Live host and phone acceptance
require their separate operational workflows.
