# RS Telegram Bot and RS Automation Wind-Down

Status: **planned, awaiting go-ahead**. Target completion: after the next example.invalid deploy, leave the ViVi ticket (ticket-remote + phone-broker + ticket-phone-bridge) as the only phone-driven workload.

## Goal

Permanently retire the user-facing RS surfaces on example.invalid while keeping example.invalid working:

- Stop the `rigassatiksme_qr_bot` container. Do **not** touch the `@rs_bilete_bot` BotFather account itself; the account stays live but unreached.
- Stop the `satiksme_rs_acquisition` daemon (already disabled at runtime since 2026-06-02; this plan finishes the repo-side cleanup).
- Strip the `rigassatiksme` owner priority, the `generate_rigassatiksme_qr_batch` / `cancel_rigassatiksme_qr*` commands, the `rigassatiksme_qr_result` event, the `rs_login` admin re-login channel, and the `rsLogin` / `RSQR` analytics rollups from `phone_broker`. `phone_broker` ends up serving the ticket only.
- Archive every removed artifact (sources, SpacetimeDB module, Dockerfile, Swift helper, runbook, architecture doc, pre-strip phone-broker snapshot) under `archive/rs-bot/` so re-enable is a revert.
- Update active operator docs, agent rules, and the local host mirror to reflect the new minimal surface.
- Update the active phone-broker and ticket_remote architecture doc to cover ticket-only operations.

## Out of scope

- The Pixel side: `RigasSatiksmeLoginOperation`, `RigasSatiksmeLoginClassifier`, and the `rigassatiksme_login_*` WebSocket commands live in the external `pixel-phone` repo. Leave them in place; the broker just stops sending those commands. The `rs_auth_blocked` reason can stay on the Pixel side because the broker is no longer the source of any RS code entry.
- Public Telegram users already using the bot. They see the bot go silent after the next deploy. We do **not** post a service-shutdown announcement from this plan; the user can decide that separately.
- The SpacetimeDB database for the bot (`rigassatiksme-qr-bot`) is hosted externally. The plan only revokes the service token and archives the module source. Database deletion is a separate action the user can take.
- `pixel-phone/legacy` material at `/home/example/Documents/pixel-phone/legacy`. Unchanged.
- `site-notifications` workload. Unrelated; it is already excluded from active deploys per `README.md`.

## Phone-broker research conclusion

The RS code in `workloads/phone-broker` is concentrated in identifiable blocks and can be cleanly stripped. Approximate footprint before strip:

- `internal/broker/broker.go` (2225 lines): ~120 RS references across constants, struct fields, HTTP routes, priority-owner logic, batch dispatch, result handling, analytics rollup.
- `internal/broker/rs_login.go` (518 lines): self-contained RS re-login channel.
- `internal/broker/rs_result.go` (111 lines): self-contained RS QR result message evaluator.
- `internal/broker/rs_login_test.go` (364 lines) and ~30 RS-specific tests in `broker_test.go`.
- `internal/broker/rs_result_test.go` (50 lines).

Strip targets in `broker.go`:

- Remove RS-related constants (`rigasSatiksmeGeneratedScreenshotCropPercent`, `rigasSatiksmeBatchBurstWindow`, `rigasSatiksmeBatchMaxJobs`, `expectedRigasSatiksmeSourceApp`, `expectedRigasSatiksmeTicketFlow`).
- Remove RS-related struct fields on `Broker` (`rsLogin`, `rsLoginControl`, `rsLoginCancel`, `rsLoginAttempts`, `rsLoginSuccesses`, `rsLoginFailures`, `rsLoginFailureByReason`, `rsLoginLastAt`, `rsLoginLastState`, `rsLoginLastFailureReason`, `rsLoginLastPhoneLast4`).
- Remove `upstreamRigasSatiksmeBatch` and `RigasSatiksmeBatch` types; keep `UpstreamHealth` generic and reduce the `Phone` health rollup to ticket-only fields if needed.
- Remove `RSLoginPublicSnapshot` from `BrokerState.Public` and `RSLoginAnalytics` / `RSQRAnalytics` from `BrokerAnalytics`. Keep the `Phone` and `Ticket` rollups.
- Remove HTTP route registrations for `/api/v1/rs/login*`.
- Remove `desiredPriorityLocked` and `currentOwnerLocked` branches for `rigassatiksme`. After strip, the function returns `("ticket", ["ticket"])` when a ticket is active, `("none", nil)` otherwise. `b.runningJobID` / `b.runningJobIDs` go away with the queue type change to a ticket-only queue (see below).
- Collapse the QR job model. The current `QRJob` type is RS-specific (RS-actor hash, RS phone summary, RS failure reasons). Replace with a ticket-only model. Because the ticket path uses `TicketStreamService` events (`ticket_state_event`, `control_code_result`) and ViVi-cleanup semantics, the broker keeps the WebSocket-to-upstream connection, the ticket-priority preempt logic, the ticket-lease enforcement, and the `/api/v1/session/start` surface. The RS batch selection (`selectRigasSatiksmeBatchLocked`), the RS command encoding, and the RS-specific job fields all go.
- Remove `RSQRPhoneSummary`, `RSQRAnalytics`, `RSQRTotals`, `RSQRUserImpact`, `RSQRIncident`, and the `cloneRSQRPhoneSummary` / `latencyStats` / `userImpactList` helpers if no remaining caller.
- Remove `evaluateRigasSatiksmeQRPhoneMessage` (file `rs_result.go`) and the dispatcher that calls it (`finishFromUpstreamRigasSatiksmeBatchHealthOnce`, `cropRigasSatiksmeGeneratedScreenshotArtifact`, `normalizeRigasSatiksmeQRFailureReason`).
- Remove the entire `rs_login.go` file and the four HTTP handlers.
- Remove the `Phone RSLogin` field in `BrokerState` and the `Phone RSQR` / `Phone RSLogin` fields in `BrokerAnalytics`.
- Remove RS preempt tests (`TestTicketLeasePreemptsRunningRigasSatiksmeBatchWithoutBurningAttempts`, `TestRigasSatiksmeBatch*`, `TestNormalizeRigasSatiksmeQRFailureReason*`, `TestSemanticRigasSatiksmeFailureRetryPolicy`, etc.) and the `expectedRigasSatiksmeSourceApp` / `expectedRigasSatiksmeTicketFlow` / `SendFailedRigasSatiksmeResult*` / `closeAfterBatchCommandWithRigasSatiksmeHealth` test helpers in `broker_test.go`.

This is a real surgery but it is bounded: the RS blocks are identifiable, the priority-owner model collapses to a ticket-only two-state (`ticket` vs `none`), and the WebSocket upstream bridge stays because the ticket path uses it. No ticket-remote code is touched.

## Archive layout (`archive/rs-bot/`)

The archive lives at `archive/rs-bot/`. It is tracked, included in `.gitignore` for `node_modules/` only, and contains:

```
archive/rs-bot/
  README.md                                # re-enable index
  workloads/
    rigassatiksme-qr-bot/                  # full source tree (cmd, internal, scripts, go.mod, go.sum, spacetimedb, README.md, module.yaml)
    satiksme-bot-cmd-rs-acquisition/       # satiksme-bot/cmd/rs-acquisition-campaign + satiksme-bot/internal/acquisition (kept together for self-contained re-enable)
  phone-broker-rs-snapshot/                # pristine copy of workloads/phone-broker pre-strip
  phone-broker-rs-stripped.patch           # git diff of the phone-broker strip; re-enable applies the reverse
  docker/
    rigassatiksme-qr-bot.Dockerfile        # archived
  tools/
    telegram_target_locked_stress.swift    # archived helper
  spacetimedb/                             # archived SpacetimeDB module source
  docs/
    RS_BILETE_USER_ACQUISITION_CAMPAIGN.md # archived runbook
    RS_VIVI_INCIDENT_ANALYTICS_ARCHITECTURE.md  # archived (kept for archaeology)
  compose-snippet/
    rigassatiksme_qr_bot.compose.fragment.yml  # the deleted service block, for re-add reference
```

`archive/rs-bot/README.md` documents:

- What each artifact is, with the original path and the last commit before removal.
- The re-enable recipe: copy `phone-broker-rs-snapshot/` back over `workloads/phone-broker/`, reverse `phone-broker-rs-stripped.patch` if the strip has further evolved, re-add the compose service block from `compose-snippet/`, re-add the env vars, redeploy.
- A note that the Pixel side still has the `RigasSatiksmeLoginOperation` machinery in `pixel-phone`; broker side is the only piece archived here.

## Active-code changes

### Compose and deploy

- `infra/example.invalid/docker/compose.yml`: delete the `rigassatiksme_qr_bot` service block (lines 322-369).
- `tools/example.invalid/deploy.sh`:
  - Remove `rigassatiksme_qr_bot` from `ALL_SERVICES` (line 116).
  - Remove `VALIDATE_RIGASATIKSME_QR` and the `mark_validation_group rigassatiksme_qr` branch (lines 102, 889-894).
  - Remove the `rigassatiksme_qr_bot)` case in `resolve_requested_services` (lines 966-971).
  - Remove `rigassatiksme_qr_bot` from `compose_all_non_dns_service_args` (line 1052).
  - Remove `rigassatiksme_qr_bot` from `compute_release_source_dirty` and `compute_release_source_sha256` root lists (line 2144, 2164).
  - Remove `copy_tree_into_release "workloads/rigassatiksme-qr-bot"` (line 2213).
  - Remove `validate_remote_rigassatiksme_qr_bot_workload_health` and its caller (lines 4595-4605, 4741, 4765).
  - Remove `rigassatiksme_qr_bot` from the `repair_remote_portainer` service list (line 4910) and the matching `4927` if it appears.
  - Update the help text in the `print_help` block (line 816) to drop `rigassatiksme_qr_bot`.
- `tools/example.invalid/host_mirror.py`: remove the `rigassatiksme_qr_bot` entry from the known services list and the `etc/example.invalid/env/rigassatiksme-qr-bot.env` mapping (lines 65, 446-447).
- `infra/example.invalid/docker/images/rigassatiksme-qr-bot.Dockerfile`: deleted (also archived in `archive/rs-bot/docker/`).
- `infra/example.invalid/docker/env/example.invalid.example.env`: drop the four `ARBUZAS_RIGASATIKSME_QR_*` vars (lines 23-26). Replace with a comment pointing to `archive/rs-bot/README.md` if anyone needs the prior values.

### Satiksme-bot

- Delete `workloads/satiksme-bot/cmd/rs-acquisition-campaign/` and `workloads/satiksme-bot/internal/acquisition/`.
- In `workloads/satiksme-bot/internal/config/config.go`, drop the `RS_ACQUISITION_*` env-var scaffolding if any is present.
- In `workloads/satiksme-bot/cmd/*` Makefile or `go.mod` includes: drop any test or build reference to the deleted package.
- In `infra/example.invalid/host-mirror/etc/example.invalid/env/satiksme-bot.env`, drop the `RS_ACQUISITION_GRANT_BOT_USERNAME=rs_bilete_bot` line. Push the change with `mirror-push`.
- In the Satiksme Dockerfile (`infra/example.invalid/docker/images/satiksme-bot.Dockerfile`), confirm `rs-acquisition-campaign` is no longer built or copied. If the Dockerfile still emits `/usr/local/bin/rs-acquisition-campaign`, drop that step.
- In `workloads/satiksme-bot/Makefile` (if it lists `rs-acquisition-campaign` as a build target), remove it.

### Active docs to edit

- `docs/CONTEXT.md`: drop `../workloads/rigassatiksme-qr-bot/README.md` from the workload list (line 20).
- `AGENTS.md`: drop the "Telegram Safety" section (lines 63-67). Without an active bot, the target-locked helper is moot.
- `docs/architecture/INDEX.md`: drop the RS/ViVi architecture row and the two schema rows (lines 19-21). Add a row for the new ticket-only incident model (see "New docs" below).
- `docs/runbooks/ROOT_OPERATIONS.md`: drop the `rigassatiksme_qr_bot` line (line 180). Adjust any other prose that lists it.
- `docs/runbooks/MODULE_PHONE_BROKER.md`: rewrite the runbook. Drop the `rigassatiksme_qr_bot` and `rigassatiksme_login` references. Drop the "Rigas Satiksme QR Bot" and "Rigas Satiksme re-login channel" sections (lines 34-57). Keep the QR Reliability Contract but trim the RS-specific bullets; the contract becomes a ticket-only contract.
- `docs/plans/active/2026-06-04-arbuzas-ram-maxout-investigation.md`: drop the `rigassatiksme_qr_bot` from the phone group line (line 76). This is historical evidence; an editor's note in the plan file is enough.
- `infra/example.invalid/host-mirror/.host-mirror-manifest.json`: drop the `rigassatiksme-qr-bot.env` and its `.bak.20260518T122255Z` entries (lines 93-101) by re-running `mirror-pull` and `mirror-audit` after the host-side file is removed. Do not hand-edit the manifest; let the tool produce a clean refresh.

### Active docs to add

- `docs/architecture/TICKET_PHONE_BROKER_INCIDENT_MODEL.md`: a focused ticket-only incident architecture doc covering `phone_broker`, `ticket_phone_bridge`, `ticket_remote`, and the public `example.invalid` stream. Mirrors what the old RS/ViVi doc covered for the ticket half (priority model, owner state, ticket-lease enforcement, public stream freshness, trace schema). No RS sections.
- `docs/runbooks/MODULE_PHONE_BROKER.md` is rewritten in place (see above).

### Active standards to edit

- `standards/schemas/rs-vivi-incident-trace.v1.schema.json` and `standards/schemas/rs-vivi-qr-analytics.v1.schema.json`: move under `archive/rs-bot/schemas/`. Replace with a new `standards/schemas/ticket-phone-incident-trace.v1.schema.json` for the ticket-only model (drafted as part of this plan; see step 3 below).

## Host-side cleanup on example.invalid

1. Stop the container without removing the image:
   `docker compose -p example.invalid --env-file /etc/example.invalid/releases/<release>/release.env stop rigassatiksme_qr_bot`.
2. Confirm no Telegram activity: `docker logs --since 24h rigassatiksme_qr_bot` and check the access state file at `/srv/example.invalid/rigassatiksme-qr-bot/state/access.json` is no longer being written.
3. Revoke the SpacetimeDB service token for `rigassatiksmeqrbot_service`. The user does this through the SpacetimeDB console; we do not have credentials in this repo.
4. Move `/etc/example.invalid/env/rigassatiksme-qr-bot.env` to `/etc/example.invalid/env/rigassatiksme-qr-bot.env.retired-<timestamp>` so the deploy mirror stops trying to track it. Keep the file on disk in case of re-enable.
5. Optionally stop the host mirror from tracking the file: run `./tools/example.invalid/deploy.sh mirror-pull` after the move, then `mirror-audit` to confirm the manifest no longer references the active path.
6. The Pixel side stays as-is. If the user later wants the Pixel RS code retired too, that is a separate plan in `pixel-phone/`.

## Order of operations

To avoid a broken intermediate deploy, execute in this order:

1. **Snapshot.** Copy the current `workloads/phone-broker` tree to `archive/rs-bot/phone-broker-rs-snapshot/`. Commit.
2. **Capture diff.** Run the phone-broker strip in a working tree, produce `archive/rs-bot/phone-broker-rs-stripped.patch` with `git diff` of just the phone-broker path. Commit.
3. **Stop container.** SSH to example.invalid, stop `rigassatiksme_qr_bot`. Confirm the bot is silent in Telegram. Do this before the code strip lands so the broker has no live RS caller.
4. **Land archive + non-phone-broker deletions.** Apply the source moves to `archive/rs-bot/`, delete `workloads/rigassatiksme-qr-bot/`, `workloads/satiksme-bot/cmd/rs-acquisition-campaign/`, `workloads/satiksme-bot/internal/acquisition/`, the Swift helper, the old runbook, the old architecture doc. Update `compose.yml`, `deploy.sh`, `host_mirror.py`, `example.invalid.example.env`, the Satiksme Dockerfile, `MODULE_PHONE_BROKER.md`, `ROOT_OPERATIONS.md`, `AGENTS.md`, `CONTEXT.md`, and `INDEX.md`. Move the two RS schemas. Commit.
5. **Land phone-broker strip.** Replace `workloads/phone-broker/` with the stripped tree, run `go test ./...` and `go vet ./...` from `workloads/phone-broker/`. Verify ticket-only behavior compiles and tests pass. Commit.
6. **New ticket-only schema.** Add `standards/schemas/ticket-phone-incident-trace.v1.schema.json` and the ticket-only broker analytics schema. Update `INDEX.md`. Commit.
7. **Deploy.** `./tools/example.invalid/deploy.sh deploy --ssh-host example.invalid --ssh-user ropepop`. This pushes the new release without the bot service.
8. **Validate.** `./tools/example.invalid/deploy.sh validate --ssh-host example.invalid --ssh-user ropepop`. Then `./tools/example.invalid/deploy.sh validate --services ticket_remote --ssh-host example.invalid --ssh-user ropepop` to exercise the ticket group specifically.
9. **Host mirror cleanup.** `mirror-pull` then `mirror-audit` to confirm the rigassatiksme-qr-bot.env.bak file is no longer in the active manifest.
10. **Telegram token retirement.** Disable the SpacetimeDB service token. Do **not** delete the `@rs_bilete_bot` account. Document the retirement date in `archive/rs-bot/README.md`.

## Verification (what "done" looks like)

- `git grep -nE "rigassatiksme|rs_bilete|RS_QR|RS_TICKET|rs-qr|rs_qr|rs biļete|rs_login|rs_acquisition|RS_ACQUISITION|RIGASATIKSME|desiredPriority|rsLogin"` returns **no matches** outside `archive/rs-bot/` and the `pixel-phone` repo (which is not in this tree).
- `docker compose -p example.invalid --env-file /etc/example.invalid/current/release.env -f /etc/example.invalid/current/infra/example.invalid/docker/compose.yml ps` on example.invalid shows no `rigassatiksme_qr_bot` service.
- `curl -fsS http://127.0.0.1:9398/api/v1/state | jq` shows `desiredPriority` only contains `"ticket"` or is empty. `desiredOwner` is `"ticket"`, `"none"`, or absent.
- `curl -fsS http://127.0.0.1:9398/api/v1/analytics | jq` has no `rsQr` or `rsLogin` keys.
- `curl -fsS -o /dev/null -w "%{http_code}\n" https://example.invalid/` returns `200` or `302` and the public page still renders the Arrow-backed ticket UI. Authenticated stream stays live.
- `./tools/example.invalid/deploy.sh --help` does not list `rigassatiksme_qr_bot` in the services section.
- `go test ./...` from `workloads/phone-broker` and `workloads/ticket-remote` both pass.
- `make test` from `workloads/satiksme-bot` still passes (RS acquisition tests are gone, Kontrole live-map tests remain).
- `archive/rs-bot/README.md` is present and contains the re-enable recipe.

## Risks and mitigations

- **Stripped phone-broker doesn't compile.** Mitigation: keep `phone-broker-rs-snapshot/` and the strip patch; if the strip is wrong, restore from snapshot and iterate.
- **Missed RS reference surfaces at runtime.** Mitigation: `git grep` for the patterns above, plus a post-deploy `curl /api/v1/state | jq` check.
- **A future change reintroduces RS code without re-enabling the test coverage.** Mitigation: the `archive/rs-bot/README.md` documents the path back in; the test coverage in the snapshot would be the first thing re-imported.
- **The SpacetimeDB token is leaked if the old `.env` is left on the host.** Mitigation: move the file to `.retired-<timestamp>` and document the retirement in `archive/rs-bot/README.md`. The plan does not delete the file; the user can do that explicitly after revoking the token.
- **The `@rs_bilete_bot` account keeps getting messages from users.** Mitigation: per the user's answer, leave the BotFather account live. If they want silence, the next step (out of scope here) is `/setjoingroups` and a friendly service-shutdown post.
