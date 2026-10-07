# Start Pixel work

Work from the shared ops repository root. Follow [root guidance](../../AGENTS.md)
and use [the context map](CONTEXT.md) to select the affected component.

```sh
python3 tools/agents/sync.py start
```

Read-only and documentation tasks need no dependency setup. For implementation,
run setup only when required by the affected scope: `pixel-android`,
`pixel-runtime`, `pixel-access` or `pixel-tools`. Shared recipes install missing
Linux tools and reuse the Mac's installed tools. Use `tools/cloud/env.sh` when
the selected checks need the repository toolchain.

Run one final relevant check, plus acceptance needed for the changed behavior.
Use scoped `sync.py finish` for intended edits; read-only work needs no push.
Setup and synchronization do
not deploy anything. Deployment follows [current operations](runbooks/ROOT_OPERATIONS.md)
and [the shared cloud runbook](../../docs/runbooks/CLOUD_DEVELOPMENT.md).
