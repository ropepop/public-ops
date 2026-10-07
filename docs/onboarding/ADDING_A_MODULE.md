# Adding a module

Put a new component in the existing `workloads/`, `automation/` or `infra/`
domain. Reuse the closest component's build, check and deployment conventions.
Do not add another wrapper or evidence directory before it is needed.

For a managed module that needs a `module.yaml`, the existing scaffold can
create its directory, manifest, README, runbook and evidence directory:

```bash
./tools/import/new_module_scaffold.sh '<module_id>' '<domain_dir>' '<component_a,component_b>'
```

Use it only for a new module: it writes its generated files. Fill in the real
component IDs and health commands. Put run/check/deploy/recovery instructions
in one owner and link from the generated runbook if the README already covers
them. Add component-specific checks to the existing workflow and update the
[context index](../CONTEXT.md) only if the new component needs routing.

Verify the module's relevant checks, referenced paths and documentation links
(`bash tools/docs/check_links.sh`). Create a sanitized evidence index only when
there is useful proof to retain; an empty directory is not an acceptance gate.
