# Update Pixel

Pull shared main and refresh dependencies before editing; save and verify the
combined source through the root synchronization helper before deployment.

Runtime templates have one owner:
`pixel/android/app/src/main/assets/runtime/templates/`. Edit those assets
and run the selected shared Android/runtime checks. Do not restore the retired
forwarding or template-copy scripts. Configuration examples and boot hooks are
under `pixel/runtime/`; current private device configuration is handled by the
existing mirror pull/audit/conflict workflow.

Use [current operations](runbooks/ROOT_OPERATIONS.md) for scoped deployment,
installed artifact/signing checks, recovery safeguards and affected acceptance.
Server workloads use their existing ops owners. Source synchronization, setup
and production deployment remain distinct operations.
