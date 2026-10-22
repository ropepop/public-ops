# Security patching — 22 October 2026

## Scope and deliberate exclusions

Approved work covered live services and relevant projects under Documents. SSH password/root-login settings, MeshCentral two-factor authentication, the intentional plain-HTTP VPN subscription listener, and firewall policy were excluded. No PHP-owned runtime was found in the inspected deployment inventory.

## Published source and deployed websites

- Ops source `e62cd5cf5922d23d1e84858627314ef61363fb38` updates active Node/Go build and runtime pins, Cloudflared pins, matching validators, fixtures and operating documentation. Node 26.12.1, build-only Node 22.23.4, Go 1.26.10/1.27.3 and Cloudflared 2026.10.3 are pinned. Source publication alone does not prove runtime installation.
- Jolkins source `f211cdb7e469d1eb628511bebf7bbb28f65543c8`, production deployment `dpl_83uaSUB66ExspCZ4zdRzj32Y3hTz`: Next 16.4.1, React/DOM 19.2.9, Sharp 0.35.5. 105 unit checks, lint/build and 44 source browser smoke checks passed. Production dependency audit had zero findings. Existing original screenshots were preserved.
- Links source `d380cec26ac5b09215ed7efee064ec91ef5cb33f`, production deployment `dpl_9BH3UMhPkzVJMHWfLXqeGsPUtFEA`: Next 15.5.28, React 19.2.9, Sharp 0.35.5 and required transitive fixes. Under Node 24.22.1, 121 tests, strict lint, types, middleware and build passed. Production dependency audit had zero findings. Existing broad formatting/size-budget failures were not weakened.
- Alinas Residence was redeployed from unchanged source `10f7d5d` as READY deployment `dpl_8c48w5ntQDJVzo55rg1baTtLUprD`; its identified contact handler has no external dependencies.
- Existing authenticated Brave verified the Jolkins homepage/about/map and a changing phone filter, Links public homepage/login and expected unauthenticated rejection, and Alinas public page/contact GET rejection. No contact message or login credentials were submitted. Source browser smoke checks were mistakenly run with a disposable managed browser before routing was corrected; those artifacts were removed. Live verification used the existing Brave profile.
- Links Standard Protection now protects generated immutable deployment URLs, including old vulnerable releases; its public domains remain reachable. Previous protection was null; rollback is `ssoProtection: null`. Provider metadata access returned 403, so the configured internal scheduler base URL and an authenticated scheduled run remain unverified. A configured generated hostname could require Vercel authentication.

## Host maintenance verified live

- Docker engine/CLI 29.9.2, containerd 2.4.2 and runc 1.5.2; signed official packages. Rebooted Debian 13 into kernel 6.12.113.
- Netdata 2.12.1, Tailscale 1.104.2 (Go 1.27.3), Nginx 1.26.3-3+deb13u10 and BIND tools 9.20.30. No pending APT updates remained at the host-maintenance check.
- All 16 containers recovered; defined health checks and public application routes passed. Netdata's repository validator passed before and after reboot.
- Compose client was deliberately restored to signed Debian 2.26.1-4 after 5.6.1 changed configuration serialization and failed the strict rollback comparison. All 11 original comparisons then matched. Engine/containerd/runc updates remained installed. This old client embeds Go 1.24.1; the observed workflow uses local configuration and the Unix Docker socket, not HTTPS endpoints or remote includes.
- Restored the existing saved credential for the same Tuvuma Cloudflare tunnel after reboot exposed a previously deleted host file; verified tunnel identity privately and restored through guarded mirror operations. No new tunnel, scope or routing was created. Four connections registered and the public route recovered.
- SSH/MeshCentral settings and HTTP listener were preserved. No manual firewall-policy changes were made. Routine Tailscale restart reordered its jump ahead of Fail2ban; the firewall backend/policies remained unchanged. Nginx configuration hash remained unchanged.

## Outstanding build and vendor limits

- No local Docker build engine is available. Repository instructions require local builds and prohibit creating another daemon or using a remote builder. A user decision on installing a standard local engine was requested; no answer has been received. Train, Satiksme/Kontrole, their tunnels, MeshCentral and VPN updates remain material pending work. Housekeeper and phone-bridge image refreshes are hygiene work without confirmed exposure in their observed current paths.
- Actual remaining runtime markers: Train Go 1.26.7; Satiksme bot/analyzer Go 1.27.2; MeshCentral Node 24.18.1; VPN panel Go 1.27.1 and Xray 26.9.9/Go 1.27.1. Train/Satiksme use outbound HTTPS, so affected Go certificate-validation paths exist. Their tunnels remain Cloudflared 2026.5.2. Housekeeper embeds Go 1.26.7 and supports HTTPS, but its observed normal configuration calls qBittorrent over HTTP; no confirmed CA exposure was established in that path.
- Phone bridge PID 1 embeds Go 1.26.7, but the bridge command imports no Go HTTP/TLS/x509 code and delegates its local HTTP operations to curl. This is not confirmed exposure to the Go CA advisory. Its optional base-package rebuild also needs an engine; observed curl 7.88.1/OpenSSL 3.0.22 were not assigned an unverified new advisory.
- Latest published MeshCentral images still embed affected Node versions; a checked rebuild must install Node 24.22.1. Latest stable VPN images still embed Go 1.27.2; a proper fix needs Go 1.27.3 and the vendor's Xray emergency update. Pulling those tags alone would not complete remediation.
- Maincloud's public health endpoint reports SpacetimeDB 2.13.0. No owned Spacetime server was identified; SDK/CLI versions were not changed merely to match a server advisory.
- Exact Vercel-managed Node patch versions were unavailable; project-level 24.x configuration is not proof of the installed patch.
- Fireflies' identified 2022 deployment is a static export. No confirmed browser-reachable critical issue from the scoped advisories was established. Firebase rules and every transitive dependency were not comprehensively audited. Static-only projects were not migrated without evidence of exposure.
- Unfixed development-only dependency findings remain recorded in website checks; no unsafe dependency downgrade or major migration was used to silence them.

## Sources

- https://nodejs.org/en/blog/vulnerability/october-2026-security-releases
- https://nextjs.org/blog/nextjs-security-update-october-14-2026
- https://pkg.go.dev/vuln/GO-2026-6809
- https://github.com/XTLS/Xray-core/releases/tag/v26.10.21

## Ticket and Tuvumā deployment acceptance

Release `20261022T005603Z` activated at 00:57:00 UTC; normal deployment and standard Ticket/Tuvumā validation exited zero by 00:57:10 UTC. Five selected services were recreated; other services retained their existing releases.

- Both Node applications report **26.12.1** on pinned image digest `sha256:28147155d47dc31abe0a46e0d12b59b2fb3d0a2dcc5dc65fce76a074180b16fe`.
- Both selected tunnels report **Cloudflared 2026.10.3** on pinned digest `sha256:faa8e0a1475f137c910be6025f43c8e4092fdd35461b31e19fd1390657a1ff39`.
- Running Ticket executable SHA256 `ab333f402654ed125b896c94c39ec43ba4d793b816d00f57afb83bb5ec3492e8` matches its local artifact with Go **1.26.10** build metadata. Tuvumā still has Sharp **0.35.5** and vips **8.18.7**.
- Actual live state: all 16 containers running, all 11 defined health checks healthy. Four tunnels and Tiny-VLESS have no configured health check. Public Ticket, Dzimumakts, Vilciens, Kontrole and Mesh routes returned HTTPS 200. Generic HTTP subscription-listener root still returned 404.
- Authenticated Brave Ticket viewer reached `LIVE_FRESH`, live Spacetime connection and ready HDR; the picture rendered correctly and sequence advanced 10→23, presented frames 8→10. No registration, code request, ticket selection or phone input was issued. The task viewer was closed afterward. This is current browser/stream proof, not a physical-action test.
- Existing Tuvumā session loaded the map; Places dialog opened and closed. No new agreement, credentials, messages, profile writes or location permission were submitted. The task tab was closed.

## Release-tool correction and verification

Published commit `dcbc3a30af6d67552675225e295a59e5f6d20510` fixes the existing cache-miss path so a retained older runtime triggers a fresh build/full transfer instead of being rejected before determining whether reuse is eligible. Metadata remains validated even on a miss; matching candidates retain full byte/runtime checks. No retained receipt was rewritten and no admission/rollback guard was weakened.

The migration regression failed before the correction and passed afterward. Full infrastructure, logging and documentation checks exited zero: 412 artifact cases, 374 frozen/current validator cases, 1,063 service plans, 219 policy comparisons and 1,500 route cases, including mixed-release rollback/mirror checks. An independent review of the exact five-file committed change found no concrete security or acceptance regression. The offered `install-config-tools` action installed the new validator command before release preparation.

Earlier attempted application deployments stopped before activation. The final successful release passed the strict rollback capture before activation. Postdeployment, the unchanged strict native guard passed all 12 file/image managed services across eight retained/new release origins. Task and default mirrors both passed guarded pulls and clean audits. Default tracked changes are only the manifest and current release snapshot; credential values were not changed by the closeout pull. The manifest records restored-tunnel credential metadata without its value.

After closing the task Ticket viewer, active video clients were zero and the durable viewer list was empty; the relay still reported its warm hold. This was not a quiet-state or physical-action test. All task-created Brave tabs were closed; user tabs were preserved.

## Deployment cleanup and retained rollback

Removed four exact failed task-local release bundles (`20261022T003429Z`, `20261022T003538Z`, `20261022T003727Z`, `20261022T003919Z`) after verifying they were not active. Removed inactive host partial upload `20261022T003727Z.uploading.49124` after checking ownership and current/mount references. Removed both task-private mirror roots after confirming no process references; the regular checkout mirror remains clean and private files retain mode 0600.

Successful release `20261022T005603Z` and required previous releases remain available. Root-only host rollback directory `/var/backups/ops-security-20261022-host` deliberately retains configuration, consistent runtime metadata and six previous runtime packages. Existing local Node/Go rollback installations are listed below. No broad cache, release or image cleanup was run.
## Local security closeout evidence

The following observations cover local tools, running Node processes, and publication preparation. Live deployment and browser acceptance are recorded above.

## Actual versions

- Default command-line Node: **26.12.1**, upgraded from 26.9.0 in the existing Hermes-owned installation. Existing `~/.local/bin/node`, `npm`, and `npx` links were preserved. npm and npx report **11.20.0**.
- Default Go and gofmt: **1.26.10**, installed and activated through Homebrew; the previous default was 1.26.0.
- Separate supported Node 24 tool for website checks: **24.22.1**, with npm **11.19.1**, at `~/.local/share/ops-security-tools/node-v24.22.1-darwin-arm64/bin`.
- Bun: **1.3.14**, unchanged. No running Bun/opencodex process or listener was found during the local check.
- Raycast application: **192.0.2.1**; its running backend uses vendor-managed Node **22.23.3**.
- Inactive Homebrew Node: **25.8.0**, retained. No inspected running process used it.

## Verified checks

- Both official Node archives passed SHA256 verification against their published checksum lists.
- Both patched Node versions launched successfully and passed a Brotli compression/decompression round trip. Their corresponding npm commands launched successfully.
- Go 1.26.10 compiled and executed a fresh temporary program successfully. The program reported the expected version.
- Installed tools remain owned by the regular user. Task-created download, staging, and compiler-check files were removed.
- Raycast's official update command and About-page update check finished without offering a newer application version. Its application bundle and managed runtime were not modified manually.

## Remaining vendor and running-process limits

- A final process snapshot found **17** existing search-tool workers still mapped to the old Node 26.9.0 executable: **13** owned by active ChatGPT/Codex connections and **4** by OpenCode connections. They were Firecrawl and Brave search workers; none had a TCP listening socket.
- **15** newer workers in that snapshot used patched Node 26.12.1. Existing workers need their owning sessions to reconnect or restart before using the replacement runtime. Active sessions were not interrupted.
- ChatGPT computer-use workers use bundled Node **24.21.0**. A ChatGPT-owned artifact-session runtime uses Node **24.19.0**. Raycast uses Node **22.23.3**. These vendor-managed copies remain outstanding; changing the default command-line Node does not update them.
- At the checked Homebrew metadata revision, the available formula versions were Node **26.12.0**, Node 24 **24.22.0**, and Node 22 **22.23.3**, all below the required security releases. Installing those versions would not complete the patch.
- Homebrew reported no installed formula depending on its old generic Node package. Manual consumers were not ruled out, so that installation was not removed.

## Publication preparation

- GitHub authentication had the required repository and workflow permissions. GitHub Manager's **51 tests passed**.
- The latest existing manager report was dated **1 October 2026** and is historical evidence.
- Both website source heads matched their private GitHub `main` branches during verification: `example.invalid` at `f211cdb7e469d1eb628511bebf7bbb28f65543c8` and `links` at `d380cec26ac5b09215ed7efee064ec91ef5cb33f`.
- Live visibility checks confirmed that `ops`, `example.invalid`, and `links` are private, while `public-ops` is public. No visibility changes or new publication occurred.
- The public ops mirror was not refreshed. Current GitHub Manager protects canonical ops from its workflow, and its sanitized-counterpart discovery can expand beyond the requested `--only` selection. That path was not run.
- Canonical sources were not changed by publication preparation. Three pre-existing untracked website screenshots were preserved and not committed by the manager.

## Intentionally retained tools and rollback directories

- Previous Node installation: `~/.hermes/node.rollback-26.9.0-security-20261022`.
- Previous Homebrew Go: `/opt/homebrew/Cellar/go/1.26.0`.
- Supported website-check tool: `~/.local/share/ops-security-tools/node-v24.22.1-darwin-arm64`.

The previous installations are retained for rollback, not marked as security-patched. Some existing processes still map the previous Node executable, so its rollback directory must remain until those owners have finished or restarted.
