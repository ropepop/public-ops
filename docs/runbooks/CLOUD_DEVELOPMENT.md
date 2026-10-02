# Ops source handoff and cloud development

The canonical private source is `ropepop/ops`. Work in the current checkout and branch (normally main); do not create branches/PRs or move worktrees merely for cloud use. GitHub is the source checkpoint handoff authority, not proof of what example.invalid is running.

## Start and finish

Before editing source, run:

```bash
python3 tools/agents/sync.py start --repository ropepop/ops
```

This uses existing Git authentication, verifies the expected origin and single matching push destination, fetches the current branch, and fast-forwards only a clean behind checkout. Dirty work is retained when no incoming update is needed. Dirty/behind, divergence, detached HEAD, an unpublished remote branch, auth/network failures or overlapping helper execution stop rather than overwrite work. Read-only inspection does not require start or a task lease. No `gh` authentication is required, and no repository visibility grant is changed; the expected private origin must already be established by the operator.

After the task's relevant checks and diff review, submit exact intended nonsecret paths:

```bash
python3 tools/agents/sync.py finish --repository ropepop/ops --message 'Task result' -- exact/file.py exact/doc.md
```

Finish re-fetches before staging, rejects incoming/divergent history and existing staged work, commits only named files using normal hooks, then performs an ordinary push and independently verifies the submitted SHA. No force-push, automatic stash/rebase/merge, broad staging or automatic deployment. Use repository-root relative files or tracked deletions. Hook failures can leave intended changes staged; review that index explicitly. Repeat finish with no paths to submit already committed reviewed source or verify a retry. Finish submits all ahead commits on the branch, not just the named task files.

The helper has only a short per-checkout command lock. It holds no task receipt and does not block other worktrees for the duration of a task. Coordinate overlapping writers to the same checkout or shared branch; it cannot detect every external editor/Git operation. Separate clones have no shared lock; fetching and normal non-forced push protect against remote advances. Stop and reconcile explicitly on conflict. An unpublished branch requires an explicit owner decision; the helper never invents a new branch workflow.

## Plaintext configuration stays intact

Preserve the existing plaintext paths, values, history and tracking rules. The active private mirror under `infra/example.invalid/host-mirror/` is intentionally tracked; selected analyzer credentials and historical copies remain ignored. This helper does not change that policy or duplicate the mirror owner's schemas.

Assistant-run finish conservatively stops on credential-bearing/private configuration paths or possible literal credentials in outgoing history, without displaying values. This is the assistant's transmission boundary, not a secret-storage rule or a claim that source scanning proves absence of secrets. For existing credential-bearing history, checkpoint intended nonsecret changes without transmission:

```bash
python3 tools/agents/sync.py finish --repository ropepop/ops --user-submit --message 'Task result' -- exact/nonsecret/file ...
```

Report “local source checkpoint ready; user submission required.” The user personally reviews and submits the intended private branch using ordinary Git. Do not switch repositories, rewrite history, unignore files or invoke another agent push command to bypass that handoff. A cloud checkout of existing tracked credentials is also a user-controlled disclosure step. Build-only work needs no production credential provisioning.

## Host synchronization and deployment

Root AGENTS.md, `docs/runbooks/ROOT_OPERATIONS.md` and `KITTY_GRATION_DOCKER.md` remain authoritative. For authorized host configuration work, use the existing `tools/example.invalid/deploy.sh` mirror-pull/audit/push/deploy-config commands and explicit example.invalid target. The Mac mirror is editable authority after host reconciliation. `current/release.env` is a pull-only snapshot; the mirror engine owns this distinction. Normal deploy already pushes admissible mirror changes before packaging/restarting. Config-only deployment avoids a full build/upload and affects only mapped services.

Git start/finish never runs these operations. Git latest is not latest host config, current release or persistent `/srv/example.invalid` state. Databases, sessions, user activity and Tiny-VLESS live state keep their existing owners. Record source submission, deployed identity and runtime acceptance separately. No automatic checkpoint-deployment worker is introduced.

## Explicit build recipes

Environment provisioning supplies tools; setup only prepares the named workload dependencies. It never scans all tracked lockfiles as an “active” inventory:

```bash
bash tools/cloud/setup.sh ticket-web
bash tools/cloud/check.sh ticket-web
# Other named source profiles: ticket, train, satiksme
```

Default `ticket-web` needs Node/npm; it runs Ticket client tests/build only. `ticket` prepares the current Rust server, module and sidecar plus client and runs Ticket's existing `make test spacetime-build web-client-build`. `train` uses its current Rust/TypeScript modules and existing `make test build`; `satiksme` includes the retained Go MTProto adapter and current Rust/TypeScript modules and runs its existing `make test`. These selected checks do not certify the entire monorepo. Other workloads (including Tuvumā, operational logging and infrastructure tooling) follow their own AGENTS/README and existing commands.

Common source tooling: Git, Python 3 and Bash. Native profiles need Cargo/Rust, make and native build prerequisites. Ticket/Train/Satiksme module builds need the existing compatible Spacetime CLI (Makefiles default to `~/.local/bin/spacetime`); Cargo module tests also require their WASM toolchain. Satiksme needs Go matching its `go.mod`; existing production images use Rust 1.94 and Go 1.26.7. Do not upgrade application toolchains as part of handoff. npm setup disables lifecycle scripts; named builds remain explicit. Go modules and all task-specific build/test dependencies may still require network access on their first run; these recipes do not promise a complete offline snapshot.

## Providers and acceptance

Cursor's `.cursor/environment.json` installs `ticket-web` dependencies. For another workload, choose that explicit setup profile in the environment. Codex should invoke the same script through the setup/install control actually available in the account. Task-start/end instructions belong in agent guidance, not snapshot installation. Provider Git authentication, tool provisioning, filesystem paths and network support must be verified in a fresh task; neither provider is assumed to supply `gh` or the same lifecycle.

For cross-project Ticket operations retain sibling checkout names `ops` and `pixel-phone`: `tools/ticket/bootstrap.sh` defaults to `../pixel-phone` and its mirror. The public viewer and phone implementation remain separate. Ticket changes follow `workloads/ticket-remote/CURRENT.md` and local AGENTS; required signed-in Brave, relay/durable state and phone proof remain distinct from local tests. Production SSH, private network/ADB and Mac browser access are not implied by a cloud build.

Rollback only these handoff instructions/scripts/adapters with ordinary reviewed commits if needed. Preserve original history, mirrors, local state, application scripts and installed/deployed releases. No runtime rollback is needed for source handoff alone.
