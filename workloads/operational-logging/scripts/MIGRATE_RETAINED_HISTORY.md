# Retained operational-history recovery

The production consolidation completed on July 22, 2026. The standalone
deployment and Pixel databases were deleted. Do not recreate them or run the
historical all-source migration as a routine check.

`migrate-retained-history.sh` is retained for an explicitly selected recovery
or audit. It requires owner authentication and an explicit `--source`:
`deployment`, `pixel`, `ticket`, or `chatgpt`. Inspect its `--help`
for exact database/server overrides, select only existing intended sources and
start with `--dry-run`; `--apply` writes the mapped rows.

## Admission and scope

Before a migration, run from the repo root:

```sh
./workloads/operational-logging/scripts/inventory-private-log-sources.sh
./workloads/operational-logging/scripts/migrate-retained-history.sh --help
```

Inventory uses authenticated database listing and schema descriptions only.
Classify every candidate explicitly in `private-log-source-classification.json`.
Paused/uninspectable databases make the check incomplete. Use
`--allow-incomplete` only after reviewing the named unavailable databases;
it never waives unclassified candidates, public/private mismatches or the
single private canonical log table.

The migration reads only:

- `deploymenttiming_run` and `deploymenttiming_phase`;
- `pixelorchestrator_event`;
- `ticketremote_safe_operational_log`;
- `chatgptbroker_event` and `chatgptbroker_attempt`.

It never queries prompts, results, job secrets, OCR or phone-status tables.
Normal rows require unexpired source retention. Only ChatGPT rows with the
exact zero-expiry sentinel qualify for archive retention.

Verify the target module/import reducer and owner identity before apply.
Move live writers to the canonical destination first; if a selected old writer
can still append during sequential snapshots, do a final catch-up after it
stops. Dry-run output is counts only. Private mapped data stays inside a 0700
temporary directory removed on success, failure or ordinary interruption.

## Apply, retry and parity

Calls contain at most 64 typed rows and 64 KiB. Retries send the identical batch.
Deterministic IDs make exact replays no-ops and reject changed payloads.

After apply, an owner-authenticated read restricted to `legacy-import` rows
compares every still-retained mapped ID, field, metric, timestamp and retention
class. Rows expiring before that check are reported separately. Success requires
`parity_expected_active == parity_verified`; missing/altered rows fail without
printing their bodies. Keep only count summaries in shared evidence.

The normal workload `make test` includes the disposable migration contract.
Its focused command is:

```sh
./workloads/operational-logging/scripts/migrate-retained-history_test.sh
```
