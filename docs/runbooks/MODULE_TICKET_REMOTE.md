# Ticket Remote operations

Start at [CURRENT.md](../../workloads/ticket-remote/CURRENT.md) for the product
map. [README](../../workloads/ticket-remote/README.md) owns behavior, configuration,
privacy and media contracts; [Pixel streaming architecture](../../pixel/docs/architecture/TICKET_STREAMING_ARCHITECTURE.md)
owns physical execution. Follow root **Safeguards** and
[cloud handover](CLOUD_DEVELOPMENT.md). Recovery limits are in
[TICKET_REMOTE_DISASTER_RECOVERY](TICKET_REMOTE_DISASTER_RECOVERY.md).

## Scope and checks

Use the existing `ticket` check profile for implementation changes. Edit browser
sources in `workloads/ticket-remote/web-client/` and rebuild generated assets.
Documentation-only work needs documentation validation. Prepare dependencies
only for the affected scope when needed. Server, database and phone releases
are separate; choose their order from actual producer/consumer compatibility.

For an additive database change, publish from `workloads/ticket-remote/`:

```sh
make spacetime-build
spacetime publish ticket-remote-prod-v3 --server maincloud --js-path ./spacetimedb/dist/bundle.js --delete-data=never --yes
```

Keep the existing production database. Never publish a local fixture module.
For an incompatible cutover, the owner maintenance gate blocks new admissions
and scheduled execution while admitted results and cleanup settle. Prove the
queue, physical effects and cleanup have drained before switching consumers.
Scheduled work retains its original due time while paused. Rollback pauses and
reconciles work; it cannot restore an old outcome snapshot or replay uncertain
physical input.

The private-quota cutover changes `ticketremote_member_limit_state` to private
storage and adds the authenticated `ticketremote_member_limits` view. Publish
the module with `--delete-data=never` before the rebuilt browser consumer.
Already-open older pages fail closed and need a reload; never restore public
quota rows as a compatibility fallback. New full-account rows are recomputed
from retained private preferences and admissions, not copied from old short-key
projections. The additive `ticketremote_service_control_code_delivery` view
must also be present before its sidecar/relay consumer is deployed; it exposes
requester/session/deadline authorization to the service without request digits.
Publish the defaulted private `control_code_owner.resultOffers` column before
deploying a browser that retains an already displayed result across replacement
offers. The reducer signatures and relay messages stay unchanged. A legacy
current marker remains valid after upgrade; its metadata is retained before any
replacement. Never roll back by dropping this column or clearing request data.

## Server and phone deployment

Run from the ops root, with the intended release identity:

```sh
./tools/example.invalid/deploy.sh deploy --services ticket_remote --release-id "<release-id>" --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh validate --services ticket_remote --release-id "<release-id>" --ssh-host example.invalid --ssh-user ropepop
```

This builds and activates only the public web service, while standard and full
validation still check the bridge, sidecar, web service and tunnel. Select each
changed companion explicitly; initial setup must select all four. There is no
server HDR transformer. The bridge alone owns the read-only Android ADB keys
and reaches the Pixel over private Tailscale/ADB. Preserve the `example.invalid` Compose
project, private networks and single public ingress. Phone releases follow
[Pixel operations](../../pixel/docs/runbooks/ROOT_OPERATIONS.md).

The public Go service builds on the active development machine. Its program,
public CA trust and existing manifest run read-only under the pinned Alpine
runtime. The first Go release must select `ticket_remote`; later releases reuse
only a verified retained artifact. Without a local Docker client, a fresh Go
program may reuse only the public CA bundle from a fully verified retained
Ticket package with the identical pinned Alpine runtime. Its captured manifest
and downloaded CA bytes are checked locally before issuing the new package
manifest; missing or changed trust fails the release. The first package still
needs local Docker to extract that trust. Retained releases still need the
consumer compatibility checks below before rollback.

For a private TypeScript SDK sidecar change, select that service directly:

```sh
./tools/example.invalid/deploy.sh deploy --services ticket_remote_spacetime_sidecar --validation-profile standard --ssh-host example.invalid --ssh-user ropepop
```

This builds the locked private JavaScript bundle on the operator host, sends its
checked bytes and manifest, and runs it under the pinned official Node26.12.1
runtime. The server does not compile the sidecar. The first bundle deployment
must select the sidecar; later unrelated releases retain its checked artifact.
No separate trust bundle is carried: Node uses its public certificate roots.

This activates only the sidecar while retaining full standard Ticket
health, privacy, ingress and consumer checks. The unchanged public image keeps
its original release headers and container identity; compare those with its
saved release rather than assigning the new sidecar release to it. Mixed
selections build and activate only their selected Ticket components.

After deployment, complete the host mirror audit/reconciliation and scoped
source handover described in the cloud runbook. A pushed commit does not prove
deployment or mirror agreement. A later mirror/documentation commit does not
change the deployed source identity.

## Compatibility boundaries

Optional-detail train check-ins require the v2 action and both authenticated v2
views before the browser consumer. Older check-in writes fail closed and require
a page refresh. After partial reports exist, retain the v2 database and a
compatible frontend when rolling back. The verified compatible fallback is web
release `20261020T121555Z`, source `3e5efcc0cd6a2bbadf785aa91c779090f6c5a989`;
it manages partial reports while retaining full-selection creation. Earlier
database or browser versions are not a routine rollback target for these rows.

For the non-destructive ViVi account switch, preserve the compatibility order. First deploy a Pixel that continues to accept versions 1, 2, and 3 and also understands version 4, while retaining every earlier version's semantics. Next publish the module that admits version 4 on the existing `ticketremote_owner_request_vivi_reauth_logout_login` reducer. Last, deploy the rebuilt admin page and generated browser bindings that can produce version 4. With the session-only fallback off, version 3 remains exact: a `vivi-logout-login-` request ID and only `logoutInApp: true` in the private command. With it on, version 4 requires the distinct `vivi-logout-redetect-login-` namespace and adds exactly `redetectAfterLogin: true`; it restores the original ticket first and searches for the newest unused ticket only if the original is unavailable. Version 2 full reset stays separate and unchanged with only `resetAppData: true`, and version 1 keeps its prior compatibility semantics. To roll back, remove or disable the version 4 web producer first, wait until no matching queued, pending, or running version 4 attempt remains, then remove module admission if needed and downgrade the version 4-capable Pixel last. Never reinterpret versions 1 through 3, automatically fall back to full reset, or downgrade Pixel while a version 4 command can still run.

TSF3 media rollback must first restore a legacy TSF2 Pixel producer while the
compatible relay still runs, then restore the older relay. Never expose the
older relay to a TSF3-only producer. Both producers must retain the canonical
all-intra media contract; see README for exact envelope and freshness bounds.

Monitoring schema changes are additive: publish the compatible database first,
then compatible phone/server consumers, keeping monitoring off during rollout.
Rollback disables monitoring and retains the additive schema and private Web
Push key. Never rotate that key as a routine deployment step.

## Start, stop and cold opening

A page opening retains the relay/phone for 30 minutes. Media reconnects and first
paint do not extend that timer; closing the page does not cancel it. Active
viewers continue beyond its expiry. Warmth creates no viewer identity or action
authority and does not permit delivery without browser credit.

Owners use **Sleep / cold mode** at `/admin?tab=tickets` for an acknowledged cold
opening, including with connected viewers. It rejects active actions/cleanup,
cancels warm holds, clears relay pictures, proves Pixel capture and secure-lease
release, then reconnects pages in place. One retained operation survives relay
restart. False desired state alone is not proof of stopped capture. Failure or
timeout retains the barrier; investigate before an explicit new retry.

The same Tickets tab schedules one-time latest-ticket re-detection in
`TICKET_REMOTE_PHONE_TIME_ZONE` (production `Europe/Riga`). The database owns
the durable timer and enqueues the normal action; browser/server/phone restarts
do not erase it. Acceptance alone is not completion: match terminal state with
Pixel visual proof. Owner account switching is on the Account tab.

## Health and acceptance

Detailed `/api/v1/health` requires administrator access. For private-path failures,
inspect the existing bridge and sidecar before attributing them to the browser:

```sh
ssh example.invalid 'docker compose -p example.invalid --env-file /etc/example.invalid/current/release.env -f /etc/example.invalid/current/infra/example.invalid/docker/compose.yml exec -T ticket_phone_bridge /usr/local/bin/ticket-phone-bridge-health'
ssh example.invalid 'docker compose -p example.invalid --env-file /etc/example.invalid/current/release.env -f /etc/example.invalid/current/infra/example.invalid/docker/compose.yml exec -T ticket_remote sh -lc "wget -q -T 8 -O - http://ticket_phone_bridge:9388/api/v1/health"'
ssh example.invalid "docker compose -p example.invalid --env-file /etc/example.invalid/current/release.env -f /etc/example.invalid/current/infra/example.invalid/docker/compose.yml exec -T ticket_remote_spacetime_sidecar node -e 'fetch(\"http://127.0.0.1:9346/healthz\",{signal:AbortSignal.timeout(8000),redirect:\"manual\"}).then(r=>{if(!r.ok)throw Error();return r.json()}).then(b=>{if(b.status!==\"ok\")throw Error()}).catch(()=>process.exit(1))'"
```

For a retained older sidecar image, use its existing `curl -fsS
http://127.0.0.1:9346/healthz` through the same Compose exec route. Ordinary
standard and smoke validation select Node when installed and preserve this
legacy curl path during rollback.

The bridge checks boot completion, the exact ADB forward and the forwarded
endpoint; a listening proxy alone is insufficient. Source media contract,
calibrated frame age, browser receipt/presentation and independent input-service
readiness are separate checks. The sidecar's `operationalLogging` status is
informational and needs explicit inspection for logging acceptance.

Verify the signed-in public page draws a fresh ticket and serves the intended
Arrow UI (`document.documentElement.dataset.ticketUi === "arrow"`). Keep the
first mobile viewport stream-only. For an authorized action journey, correlate
its durable identity, phone execution, browser result, cleared cleanup barrier
and released ownership. Do not replay an uncertain physical effect. For a code,
prove the requester's exact local raw-frame presentation, then Pixel's return to
the original detail; do not retain code pixels. For HDR, numeric/GPU proof does
not establish physical iPhone brightness or flicker.

The [read-only health monitor](../../pixel/docs/runbooks/TICKET_HEALTH_MONITOR.md)
separates active viewers, intentional warmth and settled idle. It uses absolute
frame time and report time, not a zero-valued legacy relative-age field. Normal
viewing alone is not a reason to wait for quiet; perform a quiet test when requested.
Record unavailable proof layers and the open limits in CURRENT explicitly.

## Operational logging

All new Ticket diagnostics use private `operationallog_event` rows in
`operational-logging-prod`, with six-hour Ticket retention. Browser events use
the authenticated media socket, server sanitization and the private sidecar;
Pixel writes the same domain reducer directly. Preserve reviewed event names,
fixed failure categories, bounded rates/payloads and best-effort delivery.
Diagnostics cannot delay successful product-state changes. Never restore local
Ticket log files, screenshot history or a workload-local logging fallback.

```sh
cd workloads/ticket-remote
./scripts/trace-spacetime.sh
```

The existing native report owner keeps bounded query results in memory and
sorts locally; keep output private. Legacy Ticket logging rows are drain-only
and their append reducers reject writers. If changing that compatibility edge,
first enroll and verify central writers on both sidecar and Pixel; only then
reject older producers. Removal requires proof that old writers stopped and
more than the six-hour retention period elapsed.

## Cloudflare Access fallback

Configure a self-hosted Access app for `example.invalid`.

- Login method: One-Time PIN / email.
- Policy/session duration: `1 month`.
- Bootstrap admin/member email: `user@example.invalid`.
- Service validates `Cf-Access-Jwt-Assertion`; set the app audience tag in `TICKET_REMOTE_CF_ACCESS_AUDIENCE`.
- SpacetimeDB controls linked ticket membership after Cloudflare confirms identity.
- After that membership check, the isolated TypeScript SDK sidecar signs a five-minute member-proxy token with its real issuer and audience. The Spacetime module requires the dedicated proxy role, exact subject/email binding, verified email, and current membership; it does not grant the service role.

Historical cutovers and measured releases are recoverable through the
[history index](../archive/README.md). They are not current deployment instructions.
