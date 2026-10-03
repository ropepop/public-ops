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

Implementation checkpoint, 2026-10-03: the source helper passed 12 disposable
real-Git scenario groups, including incoming work, WIP/deletion saves, unrelated
staged and unstaged files, divergence, cloud branches, detached checkouts,
rejected/racing pushes, and interrupted verification retries. Whole-repository
dependency setup passed twice on Mac. Full component checks, fresh Linux setup,
and the sequential cloud handover remain in progress at this checkpoint.
