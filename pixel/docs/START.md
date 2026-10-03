# Start Pixel work

Work from the shared ops repository root. Read [root guidance](../../AGENTS.md),
[Pixel guidance](../AGENTS.md) and the selected component's instructions.

```sh
python3 tools/agents/sync.py start
bash tools/cloud/setup.sh all
source tools/cloud/env.sh
```

For phone-only preparation, select `pixel-android`, `pixel-runtime`,
`pixel-access` and `pixel-tools` individually. Shared recipes install missing
Linux tools and reuse the Mac's installed tools. Refresh setup after each pull.

Run the selected checks before saving. Use scoped `sync.py finish` to save,
push and verify intended files before reporting. Setup and synchronization do
not deploy anything. Deployment follows [current operations](runbooks/ROOT_OPERATIONS.md)
and [the shared cloud runbook](../../docs/runbooks/CLOUD_DEVELOPMENT.md).
