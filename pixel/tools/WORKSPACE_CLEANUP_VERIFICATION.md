# Local workspace cleanup contract

The cleanup/retention shell entrypoints call the feature-gated
`pixel-workspace-cleanup` binary in the existing `pixel-health` package.
Cargo's locked incremental build owns source freshness. Existing packaging and
best-effort retention hooks remain the callers; this tool has no phone authority.

Keep cleanup scoped to approved generated directories under the Pixel subtree.
Tracked files, browser/session state, evidence and outside targets are protected.
Reject non-finite retention windows. Skip linked roots and linked workloads;
never follow them outside the approved tree. Missing Git/metadata or a closed
reporting pipe must fail before deletion. Permission failures report remaining
output, and interrupted deletion must be safe to rerun without removing recent
or protected files.

`python3 pixel/tools/tests/test_workspace_cleanup_rust.py` compares the real
old executables frozen at `62d1023` with the native CLI over disposable Git/filesystem
journeys. It also checks unsafe retention/link inputs, permission and reporting
failures, interruption and restart. The deployment-artifact retention contract
test exercises the actual packaging caller: full packaging may prune stale
artifacts, fast packaging does not, and the original manifest identity survives.
Fixtures remove their disposable outputs.

Local workspace cleanup and on-device cleanup are separate owners with separate
acceptance. Historical timings and acceptance receipts are recoverable through
[the history index](../../docs/archive/README.md); single timing samples do not
establish tail latency or current resource use.
