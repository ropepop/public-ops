# Dzimumakts

Latvia-focused, mobile-first adult meetup preview. Latvian is the default;
English and Russian are available throughout. The ArrowJS client is served by
the TypeScript application. A dedicated TypeScript SpacetimeDB module owns application data,
including image bytes. No application database or photo directory belongs on
the VPS.

The inclusive labels, selected-original evidence, reasoned moderation, appeals,
restricted sessions and deletion/retention rules are specified in the
[public preview contract](PUBLIC_PREVIEW.md). That contract is the owner for the
new companion records and API behavior; runtime acceptance remains a separate gate.

The permanent public origin is `https://dzimumakts.lv`. Internal workload,
database and cookie names retain `tuvuma`; this rebrand does not migrate or
delete application data. Confirm DNS, HTTPS and sign-in during cutover before
describing the new domain as live.

## Local development

- Prepare locked dependencies and Go for deployment with
  `bash tools/cloud/setup.sh tuvuma` from the repo root.
- `web-client/`: `npm run build`; output is `web-client/dist`.
- `server/`: `npm run build && npm start`; default listener is port `9340`.
  The Node26 application uses the locked Sharp image library and SpacetimeDB
  SDK. The browser and dedicated database module retain their existing owners.
- From the workload directory, `make spacetime-build` builds the complete
  JavaScript module in `spacetimedb/`, published to `tuvuma-preview`.
  `make sdk` regenerates the existing public client
  bindings from that same module; canonical table and SQL names remain unchanged.
- `make check` builds and tests the client, checks the TypeScript server and its
  independent behavior harness, and verifies deployment gates.
- `make integration-test` runs the real HTTP/database journeys and account
  recovery checks against a loopback SpacetimeDB server at
  `http://127.0.0.1:9350`. Both tests publish their own temporary databases from
  the module's current JavaScript bundle and delete them afterward; they
  refuse Maincloud. Build the latest module before running these checks.
- `make deployment-check` verifies the deployment spending gate without SSH.
- `make history-test` is the explicit migration/scan-counter owner, required for
  history/schema changes and before a database migration. It upgrades the actual pre-change module,
  verifies interrupted migration and permissions, and compares host rows/bytes
  scanned for 128 versus 8,192 messages. It builds revision `2e63151e` in a
  temporary directory; `TUVUMA_BASELINE_WASM` can supply a verified baseline.
  `TUVUMA_HISTORY_REPORT` optionally saves its synthetic counter results. This
  retained historical owner needs its original Rust toolchain or an existing
  verified baseline WASM; ordinary current development checks do not compile Rust.

For runtime changes, run the repo-level `bash tools/cloud/check.sh tuvuma` gate
and the affected multi-user/browser acceptance. Prepare dependencies only when
needed; documentation-only work needs documentation checks, not runtime setup.

Use separate synthetic identities and neutral images for checks. Do not seed
invented profiles or activity into the public database outside an explicitly
authorized acceptance run. The bounded procedure in
`server/test/LIVE_VERIFICATION.md` creates no map locations, touches only its
own fresh accounts and an explicitly owned moderator, and verifies cleanup.
`/healthz` is the
application and database readiness check; its success does not prove the
multi-user, media-consent or account-recovery journeys.

## Spending protection

The user changed the original database-only 10,000-energy request to a
**40,000 TeV monthly account-wide energy limit**. This is shared by every
Maincloud database in the account, including existing workloads. Check the
provider's saved setting and its enabled state before publishing or changing
the runtime; never increase it automatically.

`TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED=40000` is an operator attestation after that
verification. It neither sets nor independently verifies the provider cap.
Deployment and container startup refuse to proceed without it.

## Runtime configuration

Keep the live environment in `/etc/example.invalid/env/tuvuma.env`, with its canonical
local copy under `infra/example.invalid/host-mirror/etc/example.invalid/env/tuvuma.env`. Pull the
host mirror before editing it; preserve its restricted secret permissions.
Required and optional settings are:

| Setting | Value or purpose |
| --- | --- |
| `SPACETIME_URL` | `https://maincloud.spacetimedb.com` |
| `SPACETIME_DATABASE` | `tuvuma-preview` |
| `COOKIE_SECRET` | Independent cryptographically random secret, at least 32 characters |
| `MEDIA_UPLOAD_TOKEN` | Dedicated upload-only database identity; never use the database owner's token |
| `TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED` | `40000`, only after provider verification |
| `PUBLIC_ORIGIN` | `https://dzimumakts.lv`, with no trailing slash |
| `OIDC_ISSUER` | `https://auth.spacetimedb.com/oidc` |
| `OIDC_CLIENT_ID` | `client_034VEz53nvBJsjbWt2IZ8M`, after its exact public callback is registered |
| `OIDC_CLIENT_SECRET` | Leave unset for the configured public PKCE client |

The Compose service sets `PORT=9340`, `NODE_ENV=production` and the static asset
directory. The startup image is read-only, runs as an unprivileged user, and has
bounded CPU, memory and temporary storage. It publishes no host port. Its
dedicated remotely managed Cloudflare Tunnel shares only the `tuvuma_ingress`
network. Its dashboard route maps `dzimumakts.lv` to `http://tuvuma:9340`.
The connector reads `/run/example.invalid/cloudflared/tuvuma.token` from a read-only
bind mount of `/etc/example.invalid/cloudflared/tuvuma.token`; a missing file fails
startup instead of creating a directory. Keep that host file owned by
`65532:65532` with mode `0600`, matching the unprivileged connector. The local
mirror copy is also `0600` and explicitly ignored by Git. Never print or
commit its token. No local tunnel YAML or account certificate is required.

The active development machine builds the application and browser assets directly
with Node26.12.1, then installs the locked Linux x64/glibc production dependencies.
Application-only delivery needs no local Docker daemon. The existing release owner
transfers that file package and verifies its bytes before mounting it read-only under `/app`.
The pinned Node26.12.1 image is shared with the Ticket SDK service and stays on
the server. App-only updates preserve the tunnel; earlier image releases remain
valid rollback targets. The server does no compilation or dependency installation.

## Database setup

Publish the complete JavaScript module with `--js-path spacetimedb/dist/bundle.js`
and `--delete-data=never` after verifying the saved spending cap and the data
preconditions below. Then create a separate upload identity using the
provided helper from `workloads/tuvuma/server`. It writes the secret directly
to a new file with mode `0600` and prints only the non-secret identity:

```bash
tuvuma_bootstrap_dir=$(mktemp -d "${TMPDIR:-/tmp}/tuvuma-bootstrap.XXXXXX")
node --import tsx provision-uploader.ts \
  https://maincloud.spacetimedb.com tuvuma-preview \
  "$tuvuma_bootstrap_dir/uploader.token"
```

The documented helper builds the TypeScript application and runs its
`provision-uploader` command. The command publishes
the complete private token atomically without replacing an existing file or
symlink. It retains the original fifteen-second connection deadline. Local
proof is reproducible from `server/` with:

```sh
npm run build
node --import tsx test/provision-uploader.ts
node test/transport.mjs
npm run check
```

The uploader fixture owns its loopback database and checks private no-clobber
publication, permissions, real grant/upload/readback, cancellation and cleanup.
It never uses Maincloud or a live credential. Publication fsyncs a private staging
file and links the final name without replacement; tests do not establish every
possible filesystem-instruction interruption. Failed or uncertain provisioning
requires inspection before retry. Transport checks cover real header/body
budgets, cancellation and shutdown; `make integration-test` covers HTTP/database,
image processing and disposable OIDC. These do not substitute for fresh provider
sign-in, actual browser file selection or physical iPhone behavior.

Choose the intended moderator's database identity for `TUVUMA_ADMIN_IDENTITY`
and copy the helper's printed identity into `TUVUMA_UPLOADER_IDENTITY`. As the
database owner, grant only that identity upload authority and configure the
exact authentication issuer and audience:

```bash
spacetime call tuvuma-preview configure \
  "$TUVUMA_ADMIN_IDENTITY" "$TUVUMA_UPLOADER_IDENTITY" \
  '"https://auth.spacetimedb.com/oidc"' \
  '"client_034VEz53nvBJsjbWt2IZ8M"' --server maincloud
```

Transfer the token file's value into the mirrored `MEDIA_UPLOAD_TOKEN` without
printing it, then remove the temporary token file and empty temporary directory.
Do not put a database-owner credential in the web container. The upload
identity may call the validated upload reducer but cannot read private user
tables or moderate content. Upload processing strips metadata, makes a small
thumbnail, and stores both outputs in SpacetimeDB.

## History indexing upgrade

The added history rank and photo-sharing witness fields remain private. Public
snapshots, timestamp cursors and media cache rules are unchanged. Ready threads
read at most 50 message ranks; a nonzero timestamp cursor uses at most 64
single-rank probes. The database host eagerly materializes an index range, so
an open range followed by `take(50)` is not a bounded database read.

Before publication, the owner must privately check `(thread, created_at)` for
duplicate timestamps in the existing message table; a fresh zero-row count
satisfies this check. Any collision blocks publication pending an explicit
owner decision: even the host's additive schema update can reorder tied rows.
Do not publish first and rely on the backfill guard to preserve old tied order.
Supported writers cannot create a new collision between this check and publish.
Publish with `--delete-data=never` after checking the existing spending limit.
The database owner may call `backfill_history` with the two profile IDs for an
existing conversation. Each call updates at most 198 messages plus the two
conversation records. Repeat until both records have `history_ready = true`;
a completed call is safe to repeat. These administrative calls may scan and
sort that legacy thread. Normal reads keep their original behavior until the
thread becomes ready atomically, including when messages arrive between calls.
An empty database needs no backfill; new conversations start ready.

Supported sends use strictly increasing timestamps in each conversation.
Before any migration writes, duplicate legacy timestamps cause
`history_timestamp_collision`; leave that thread on the original read path and
inspect its provenance before any owner-approved repair. Do not rewrite times,
choose a new tie order, or delete data automatically. Recheck this precondition
at rollout rather than relying on a previous empty-database observation.

Confirm original message content/order, complete ranks and one actual-message
witness per private photo/recipient/thread before closing the upgrade. Keep
the added schema when rolling back application logic; do not remove its fields
as an automatic rollback. Local scan-counter tests do not establish production
spending savings or replace authenticated multi-user acceptance.

## Permanent-domain cutover

Use the existing `example.invalid` SSH alias, which must resolve to
`192.0.2.1`, and the existing `example.invalid` Compose project. Both services have
the `tuvuma-preview` profile and require explicit selection; normal unscoped
deploys do not start, build or restart them.

1. Run the `tuvuma`, `infra` and `logging` source checks for this application
   and deployment change. Verify the account's enabled 40,000 TeV limit.
   Keep the existing database, uploader identity, OIDC client and cookie secret;
   this cutover requires no database publication or migration.
2. In the existing Cloudflare account, activate the domain's nameservers and
   create a dedicated remotely managed tunnel named `dzimumakts`. Configure
   its published route `dzimumakts.lv` to `http://tuvuma:9340`. Preserve the
   other account tunnels and configure `www` to redirect to the HTTPS apex.
3. Run `mirror-pull`, then save the tunnel token privately in the ignored
   local mirror path `etc/example.invalid/cloudflared/tuvuma.token`, mode `0600`.
   Keep the host and mirrored `PUBLIC_ORIGIN` at the running app's old origin
   while reviewing `mirror-audit` and pushing only the new token. Set the new
   host token file's owner to `65532:65532` and mode `0600` before connector
   startup. A new file pushed by the mirror starts root-owned; subsequent
   writes preserve its owner. Then stage `PUBLIC_ORIGIN=https://dzimumakts.lv`
   only in the local mirror and register exactly
   `https://dzimumakts.lv/auth/callback` in SpacetimeAuth, retaining the existing
   public client ID. Set the auth project/client display names to `Dzimumakts`
   without renaming the database. Let deployment's own mirror push apply the
   new origin after it captures the running configuration for rollback. Pre-pushing an
   origin change makes that safeguard refuse deployment. Never paste
   token-bearing dashboard installation commands into the shell or evidence.
4. Save only non-secret release inputs. Standard deployment refuses dirty
   release inputs. Publish only the application and its dedicated connector:

   ```bash
   TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED=40000 ./tools/example.invalid/deploy.sh deploy \
     --services tuvuma,tuvuma_tunnel --validation-profile standard \
     --ssh-host example.invalid --ssh-user ropepop
   ```

5. Verify the named tunnel is Healthy in Cloudflare, public DNS, the HTTPS
   certificate and the `www` redirect. Validate the configured permanent origin:

   ```bash
   ./tools/example.invalid/deploy.sh validate --services tuvuma --validation-profile standard \
     --ssh-host example.invalid --ssh-user ropepop
   ```
6. Verify profile/photo creation, discovery, separate-identity conversations,
   private-photo consent, blocking, reports, gatherings, deletion and account
   sign-in/recovery through the live origin. After recovery succeeds, remove the
   retired temporary callback and logout URLs from the existing auth client.
   Run `mirror-pull` and
   `mirror-audit` after deployment to reconcile the active release metadata.

The shell deployment health check verifies the two running services, application
and database health, HTTPS reachability and absence of an app host port. It does
not certify authentication callbacks or application permission boundaries.

## Updates, token rotation and rollback

Deploy application updates with `--services tuvuma` to preserve the tunnel
process. A named connector restart retains its configured public hostname.
Rotate its token through the private mirror and `deploy-config`; the exact
token mapping restarts only `tuvuma_tunnel`, while `tuvuma.env` changes select
only the application. Verify the connector and public health afterward.

Keep the permanent `PUBLIC_ORIGIN` and exact `/auth/callback` registration
aligned, and verify sign-in after configuration changes. Cookies are origin-specific;
guests without linked recoverable accounts cannot carry their browser session
to a new domain. Never report the preview ready while auth still points at an
old address.

Use `rollback --services tuvuma --release-id …` for an earlier application
release while preserving the named tunnel. Do not select a pre-cutover tunnel
configuration during rollback: it would restore anonymous preview hosting.
Keep the permanent origin and callback registration intact.

Do not store private message bodies, photos, precise locations, authentication
tokens or raw browser/session state in logs or evidence. Deployment reporting
uses the existing shared operational logging reporter. Automatic diagnostic
collection omits the application's and tunnel's raw logs.
