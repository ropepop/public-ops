# Tuvumā

Latvia-focused, mobile-first adult meetup preview. Latvian is the default;
English and Russian are available throughout. The ArrowJS client is served by
the TypeScript application. A dedicated TypeScript SpacetimeDB module owns application data,
including image bytes. No application database or photo directory belongs on
the VPS.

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
| `PUBLIC_ORIGIN` | Exact current `https://….trycloudflare.com` origin; no trailing slash |
| `OIDC_ISSUER` | `https://auth.spacetimedb.com/oidc` |
| `OIDC_CLIENT_ID` | `client_034VEz53nvBJsjbWt2IZ8M`, after its exact public callback is registered |
| `OIDC_CLIENT_SECRET` | Leave unset for the configured public PKCE client |

The Compose service sets `PORT=9340`, `NODE_ENV=production` and the static asset
directory. The startup image is read-only, runs as an unprivileged user, and has
bounded CPU, memory and temporary storage. It publishes no host port. Its
dedicated Cloudflare Quick Tunnel shares only the `tuvuma_ingress` network.

The active development machine builds the application and browser assets directly
with Node26.9.0, then installs the locked Linux x64/glibc production dependencies.
Tuvumā-only delivery needs no local Docker daemon. The existing release owner
transfers that file package and verifies its bytes before mounting it read-only under `/app`.
The pinned Node26.9.0 image is shared with the Ticket SDK service and stays on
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

## First preview deployment

Use the existing `example.invalid` SSH alias, which must resolve to
`192.0.2.1`, and the existing `example.invalid` Compose project. Both services have
the `tuvuma-preview` profile and require explicit selection; normal unscoped
deploys do not start, build or restart them.

1. Run local checks, publish and verify the independent database, and verify the
   account's enabled 40,000 TeV limit.
2. Run `mirror-pull`, add the new runtime configuration to the local mirror,
   and review `mirror-audit`. Initially leave **both `PUBLIC_ORIGIN` and
   `OIDC_CLIENT_ID` blank** so the application can start before Cloudflare
   assigns its address. Keep the cookie secret, uploader token and spending
   attestation configured. This bootstrap exposes readiness and the page;
   guest creation is unavailable until the exact public origin is configured.
3. Commit only the release inputs. Standard deployment refuses dirty release
   inputs; the existing fast iteration override remains temporary.
4. Publish both services:

   ```bash
   TUVUMA_ACCOUNT_ENERGY_CAP_VERIFIED=40000 ./tools/example.invalid/deploy.sh deploy \
     --services tuvuma,tuvuma_tunnel --validation-profile standard \
     --ssh-host example.invalid --ssh-user ropepop
   ```

5. Deployment validation prints the public Quick Tunnel address. Save that
   exact origin into the mirrored `PUBLIC_ORIGIN`, register
   **`https://<assigned-host>.trycloudflare.com/auth/callback`** with
   SpacetimeAuth, and set `OIDC_CLIENT_ID` to the configured public client.
   Then apply the configuration without recreating the tunnel:

   ```bash
   ./tools/example.invalid/deploy.sh deploy-config --ssh-host example.invalid --ssh-user ropepop
   ./tools/example.invalid/deploy.sh validate --services tuvuma --validation-profile standard \
     --ssh-host example.invalid --ssh-user ropepop
   ```
6. Verify profile/photo creation, discovery, separate-identity conversations,
   private-photo consent, blocking, reports, gatherings, deletion and account
   sign-in/recovery through the live origin. Run `mirror-pull` and
   `mirror-audit` after deployment to reconcile the active release metadata.

The shell deployment health check verifies the two running services, application
and database health, HTTPS reachability and absence of an app host port. It does
not certify authentication callbacks or application permission boundaries.

## Updates, tunnel restarts and rollback

Deploy application updates with `--services tuvuma` to preserve the tunnel
process and its random address. `tuvuma_tunnel` explicitly selects both services
and recreates the tunnel, which can change the public origin. Quick Tunnels
provide preview hosting without a stable address or uptime guarantee.

After a tunnel restart, discover its new address from the startup message:

```bash
ssh example.invalid 'sudo -n docker compose -p example.invalid --profile tuvuma-preview \
  --env-file /etc/example.invalid/current/release.env \
  -f /etc/example.invalid/current/infra/example.invalid/docker/compose.yml \
  logs --no-color --tail=200 tuvuma_tunnel 2>&1' \
  | rg -o 'https://[a-z0-9-]+\.trycloudflare\.com' | tail -n 1
```

Update the mirrored `PUBLIC_ORIGIN` and its `/auth/callback` registration, apply app-only
configuration, then verify sign-in. Existing cookies are origin-specific;
guests without linked recoverable accounts cannot carry their browser session
to a new domain. Never report the preview ready while auth still points at an
old address.

Use `rollback --services tuvuma --release-id …` for an earlier application
release while preserving the current tunnel. A rollback that explicitly
selects the tunnel also recreates it. Rolling back the first deployment to a
release without Tuvumā removes only the selected preview services.

Do not store private message bodies, photos, precise locations, authentication
tokens or raw browser/session state in logs or evidence. Deployment reporting
uses the existing shared operational logging reporter. Automatic diagnostic
collection omits the application's and tunnel's raw logs.
