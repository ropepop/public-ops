# Train release checklist

For an authorized runtime release:

1. Run the task's relevant checks from [README](../README.md); exercise the
   official feed with `make scrape` when importer or schedule behavior changes.
2. Use the README's scoped `train_bot` deployment and validation commands.
3. Confirm the affected public journey serves real content and retains required
   authentication, data privacy and schedule freshness.
4. Record the deployed source/release and verified rollback target. Diagnose
   container DNS before changing host-wide settings.
5. Complete mirror reconciliation, cleanup and source handover under root guidance.

Documentation-only changes require documentation validation, not deployment.
