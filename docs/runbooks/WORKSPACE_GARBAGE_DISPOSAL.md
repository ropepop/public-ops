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

Verification on 2026-09-29 compared the Rust cleanup source (SHA-256
`f55e0a1b2cc69337c806d8bd383d4c248f4ec025f12b40506814b17f188a7e06`)
with the Python implementation at `9ba9f691be31cddcf324a61bf3fab0d637121fc0`:
45 disposable directory comparisons produced identical successful reports and
retained/deleted paths. Seven command-level checks passed through this launcher:
dry runs, actual retention, protected releases, date/name ties, symlink isolation
and byte counts, malformed input, permission failure/retry, and interrupted
deletion/resume. Resumption uses the same retention rules; removing children can
refresh a partial directory's modification time. No production cleanup was run
as an experiment. The next normal successful deploy exercises the automatic hook.

With 100 disposable releases, 11 dry runs each succeeded. First/warm-median/warm-p95
milliseconds were Python 42.95/36.68/43.20, native Rust 9.28/5.12/6.30, and the
launcher 221.93/104.58/110.60. These are first invocation and warm measurements,
not an operating-system cold-cache test. Peak resident memory for Python versus
the native executable was 20.71 versus 4.39 MB. The launcher's Cargo freshness
check adds about 0.1 seconds to the deploy path while ensuring source changes
cannot silently run an old executable. The existing memory reporter's command
test and the Rust compiler/linter checks also passed after adding this binary.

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
revision in `archive/README.md`.

## Evidence And Private State

- If a generated artifact needs to live beyond local troubleshooting, copy or promote it into `ops/evidence/`.
- Do not keep durable files under `.codex-tmp/`; move anything worth keeping into a tracked location before cleanup runs.
- Preserve existing private session files. Browser authentication follows the [shared cloud workflow](CLOUD_DEVELOPMENT.md); do not create new browser-session exports or put sessions in scratch or tracked evidence.
- Archive ad hoc root `evidence/`, `security-audits/`, and `security-audit-evidence/` outside the repo before deleting them locally.
