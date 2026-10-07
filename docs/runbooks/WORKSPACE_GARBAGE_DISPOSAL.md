# Workspace Garbage Disposal

## Policy

- Generated output and Codex scratch are temporary local scratch.
- Durable evidence belongs under `ops/evidence/`.
- Generated reports under `ops/reports/` are local report output unless promoted into a runbook or durable evidence bundle.
- Release bundles must not include top-level workload runtime state, database, lock, or session-secret files.
- Managed garbage roots are:
  - `.codex-tmp/`
  - `output/`
  - `.artifacts/`
  - `workloads/*/.artifacts/`
  - `workloads/*/output/`
  - `ops/reports/`

## Cleanup

### Automatic local release cleanup

Every successful example.invalid deploy, including `fast`, `standard`, and `full`, runs a narrow cleanup of direct child directories under `output/example.invalid/releases/`. The deploy's own release id is always protected. By default, other local release bundles are removed when either condition is true:

- the bundle is older than 72 hours;
- the bundle falls beyond the newest 10 entries in its release family.

The explicit protected release can temporarily make the retained count exceed 10. The helper ignores files and symbolic links in the releases root and cannot remove anything outside that root. It does not inspect or remove `ops/evidence/`, `state/`, browser sessions, host mirrors, secrets, databases, or workload runtime data.

Preview the policy without deleting anything:

```bash
./tools/example.invalid/local_release_gc.sh \
  --releases-root output/example.invalid/releases \
  --protect-release-id "<current-release-id>" \
  --max-age-hours 72 \
  --keep-per-family 10 \
  --dry-run \
  --verbose
```

Deploy-time settings:

- `ARBUZAS_LOCAL_RELEASE_MAX_AGE_HOURS=72`
- `ARBUZAS_LOCAL_RELEASE_KEEP_PER_FAMILY=10`
- `ARBUZAS_LOCAL_RELEASE_CLEANUP_DRY_RUN=false`

Set the dry-run switch to `true` to exercise the automatic path without removing a bundle. Local cleanup failures are reported as warnings after successful validation and do not turn a working deploy into a failed deploy.

The launcher builds the workload-local Rust executable with Cargo, then runs it
with the same arguments. It requires the local Rust toolchain. Its retention,
dry-run, protected-release, and reporting behavior is unchanged. The previous
Python implementation remains recoverable from Git if rollback is needed.

Historical migration comparisons are recoverable through the
[documentation index](../archive/README.md); they are not a required cleanup step.

### Manual broad scratch cleanup

List disposable paths before deleting anything:

```bash
find . \
  \( -path './.codex-tmp' -o -path './output' -o -path './.artifacts' -o -path './workloads/*/.artifacts' -o -path './workloads/*/output' -o -path './ops/reports' \) \
  -prune -print
```

Inspect each candidate before deletion. These roots can contain tracked reports,
active release bundles, or private evidence; their location alone does not make
every file disposable. Check Git status and tracked contents, active users and
release references, and retain anything needed for an unresolved incident.
Use the release helper above for its managed subtree, and
`pixel/tools/cleanup_workspace.sh --dry-run` for Pixel workspace candidates.

For other scratch, list the exact paths and estimated reclaimable bytes first.
Remove only confirmed disposable files; do not recursively delete `ops/reports/`
or the other roots as a blanket cleanup. Committed historical material can move
to Git-only recovery after current references are repaired; keep its recovery
revision in [documentation recovery](../archive/README.md).

Before a Git-only removal, verify each exact path exists in the saved recovery
commit. An ignored or untracked report is not protected by Git history; preserve
it unless its separate deletion was explicitly requested. A directory scan is
not a tracked-file inventory.

## Evidence And Private State

- If a generated artifact needs to live beyond local troubleshooting, copy or promote it into `ops/evidence/`.
- Do not keep durable files under `.codex-tmp/`; move anything worth keeping into a tracked location before cleanup runs.
- Preserve existing private session files. Browser authentication follows the [shared cloud workflow](CLOUD_DEVELOPMENT.md); do not create new browser-session exports or put sessions in scratch or tracked evidence.
- Archive ad hoc root `evidence/`, `security-audits/`, and `security-audit-evidence/` outside the repo before deleting them locally.
