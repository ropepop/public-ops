# Rust migration: remaining acceptance

The migration is not fully accepted. This is the remaining contract and routing
index; it is not a deployment inventory. The September 29–30 chronology is
preserved in the [original ledger](https://github.com/ropepop/ops/blob/12fc129186241d23ca1ac90ef4d3537d27b4a680/docs/plans/active/rust-migration.md).
Use current component guidance and recheck live identities before resuming.

## Scope and safeguards

- Migrate active first-party non-browser logic while preserving public interfaces,
  configuration, data, sessions, Android safety fences and release provenance.
  Keep browser tooling, Pixel Compose UI, necessary platform adapters and upstream
  services. Work in this canonical ops checkout, with device source in `pixel/`.
- Pixel scope is Ticket and required device support, housekeeping, ADB/SSH and
  existing Tailscale access. Do not revive retired phone services. The broad
  network/Supervisor rewrite was withdrawn; preserve working access and recovery
  artifacts. Ticket guard/input-reader repairs do not reopen that rewrite.
- Disabled services and further Tiny-VLESS migration/redesign remain outside this
  migration's scope. The Satiksme private analyzer's existing behavior remains
  in scope; do not replace it with a second writer.
- Each migrated owner needs baseline/compatibility checks, scoped deployment and
  its affected real journey. Use disposable targets for destructive tests;
  preserve rollback, privacy and at-most-once physical effects. Compilation is
  not acceptance and a later pass does not erase an earlier failed receipt.

## Open acceptance and current owners

| Remaining item | Evidence and next boundary |
| --- | --- |
| Train/Satiksme database modules | Recorded Rust error responses changed the existing client contract despite schema/restart parity. Retain working TypeScript business modules until that contract passes; see [Train fixture](../../../workloads/train-bot/spacetimedb-rust/README.md) and [Satiksme blocker](../../../workloads/satiksme-bot/spacetimedb-rust/BLOCKER.md). |
| Telegram enrollment and eligible report delivery | Keep the upstream transport/session adapter and working enrollment owner. Fresh authorization needs an authorized account/code; a correctly ignored input does not prove fresh report-to-map-to-Telegram delivery. See [Satiksme verification](../../../workloads/satiksme-bot/rust/tests/server-verification.md). |
| Pixel bootstrap, physical touch and account targets | Updating the existing phone is not fresh-device bootstrap. Preserve coupled platform/physical owners until their real target is available; see [Pixel boundary inventory](../../../archive/pixel/reports/2026-09-30-pixel-native-boundary-inventory.md) and [Ticket limits](../../../workloads/ticket-remote/CURRENT.md). |
| Tuvumā provider login | Saved-session and synthetic-user acceptance do not prove a fresh real-provider login; see [current Tuvumā status](../../../workloads/tuvuma/CURRENT.md). |
| qBittorrent full-size storage creation | Existing-image admission and refused creation passed; a successful fresh 25 GiB image was not proved with only about 18 GiB then available. Preserve the working creator; see [operator verification](../../../tools/example.invalid/rust/DEPLOYMENT_VALIDATE_VERIFICATION.md). |
| Source-reduction contract | The unchanged combined cap is 37,622 lines with ten protected-file equality requirements. September 30 recorded 64,355 lines / 2,586,158 bytes and 0/10 protected files unchanged; October cloud evidence records a later still-failing snapshot. These are historical counts. Documentation deletion is not proof of passing the runtime-source contract. Do not relax the counter or restore retired phone workloads to satisfy it. |

The [final September 30 report](../../../ops/reports/2026-09-30-rust-migration-final.md)
retains exact accepted source/artifact identities, phone cleanup/quiet results,
remaining target gaps and measurement limits. The [cloud snapshot](../../runbooks/CLOUD_UNIFIED_TRIAL.md)
records later cloud-specific failures separately. A few full deployments do
not establish p95/p99; retain each measurement's stated scope.

Use root task-based setup/checks and current component owners for any new work.
Do not execute superseded access-repair or rollout instructions from the ledger.
