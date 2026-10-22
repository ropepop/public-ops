# Security patching — 22 October 2026

## Scope and deliberate exclusions

Approved work covered live services and relevant projects under Documents. SSH password/root-login settings, MeshCentral two-factor authentication, the intentional plain-HTTP VPN subscription listener, and firewall policy were excluded. No PHP-owned runtime was found in the inspected deployment inventory.

Final application release `20261022T110805Z`, source `fc500a1a014b16407a582111cfa9b87cfeee378b`, passed deployment and standard validation at 11:10:36 UTC. The earlier local-build blocker is resolved. All 16 containers are running and all 11 configured health checks are healthy. The additional Latvia-only Cloudflare request remains pending; see the access limitation below.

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

## Resolved build work and remaining limits

- The user authorized a standard local build engine. Colima and patched build tools were installed and verified; the selected Train, Satiksme/Kontrole, tunnel, MeshCentral, VPN, Housekeeper and phone-bridge updates are now deployed. Housekeeper and bridge refreshes are hygiene work; their earlier observed paths did not establish exposure to the Go certificate advisory.
- Published MeshCentral 1.3.0 images checked at 09:37 UTC still contained Node 24.18.1 or 24.22.0. The derived image installs checked Node 24.22.1. MeshCentral 1.3.0's own release notes concern agent downloads; the application version alone is not the Node fix. Affected runtime versions were confirmed, but a working MeshCentral-specific exploit or vulnerable-function reachability through its website/agent channels was not established.
- VPN retains panel 3.8.5 and its existing database format. Its panel was rebuilt with Go 1.27.3 and Xray replaced with official 26.10.21/Go 1.27.3. Retained MTG 1.15.0 still embeds Go 1.26.4 and has conditional outbound HTTPS paths. It is inactive: zero enabled local MTProto inbounds and zero MTG processes, checked after deployment. Do not call every executable in this image patched. Karing-compatible profile tests used Xray; Karing's own application/core and physical roaming were not tested.
- MeshCentral's public hostname/port 28443 currently resolves directly to the origin. Cloudflare's ordinary proxy does not support that external port; adding a country rule alone would not protect this path. A hostname-wide restriction could also block agents connecting outside Latvia. Cloudflare and MeshCentral are signed out in retained Brave handoff tabs. Latvia-only access needs authenticated Cloudflare access and an agreed routing arrangement; no ineffective rule, routing change or firewall-policy change was applied. MeshCentral's authenticated dashboard and enrolled-agent connectivity remain unverified.
- Maincloud's public health endpoint reports SpacetimeDB 2.13.0. No owned Spacetime server was identified; SDK/CLI versions were not changed merely to match a server advisory.
- Exact Vercel-managed Node patch versions were unavailable; project-level 24.x configuration is not proof of the installed patch.
- Fireflies' identified 2022 deployment is a static export. No confirmed browser-reachable critical issue from the scoped advisories was established. Firebase rules and every transitive dependency were not comprehensively audited. Static-only projects were not migrated without evidence of exposure.
- Unfixed development-only dependency findings remain recorded in website checks; no unsafe dependency downgrade or major migration was used to silence them.

## Sources

- https://nodejs.org/en/blog/vulnerability/october-2026-security-releases
- https://nextjs.org/blog/nextjs-security-update-october-14-2026
- https://pkg.go.dev/vuln/GO-2026-6809
- https://github.com/XTLS/Xray-core/releases/tag/v26.10.21
- https://github.com/Ylianst/MeshCentral/releases/tag/1.3.0
- https://developers.cloudflare.com/fundamentals/reference/network-ports/

## Ticket and Tuvumā deployment acceptance

Release `20261022T005603Z` activated at 00:57:00 UTC; normal deployment and standard Ticket/Tuvumā validation exited zero by 00:57:10 UTC. Five selected services were recreated; other services retained their existing releases.

- Both Node applications report **26.12.1** on pinned image digest `sha256:28147155d47dc31abe0a46e0d12b59b2fb3d0a2dcc5dc65fce76a074180b16fe`.
- Both selected tunnels report **Cloudflared 2026.10.3** on pinned digest `sha256:faa8e0a1475f137c910be6025f43c8e4092fdd35461b31e19fd1390657a1ff39`.
- Running Ticket executable SHA256 `ab333f402654ed125b896c94c39ec43ba4d793b816d00f57afb83bb5ec3492e8` matches its local artifact with Go **1.26.10** build metadata. Tuvumā still has Sharp **0.35.5** and vips **8.18.7**.
- Actual live state: all 16 containers running, all 11 defined health checks healthy. Four tunnels and Tiny-VLESS have no configured health check. Public Ticket, Dzimumakts, Vilciens, Kontrole and Mesh routes returned HTTPS 200. Generic HTTP subscription-listener root still returned 404.
- Authenticated Brave Ticket viewer reached `LIVE_FRESH`, live Spacetime connection and ready HDR; the picture rendered correctly and sequence advanced 10→23, presented frames 8→10. No registration, code request, ticket selection or phone input was issued. The task viewer was closed afterward. This is browser/stream proof for that deployment, not a physical-action test.
- Existing Tuvumā session loaded the map; Places dialog opened and closed. No new agreement, credentials, messages, profile writes or location permission were submitted. The task tab was closed.

## Release-tool correction and verification

Published commit `dcbc3a30af6d67552675225e295a59e5f6d20510` fixes the existing cache-miss path so a retained older runtime triggers a fresh build/full transfer instead of being rejected before determining whether reuse is eligible. Metadata remains validated even on a miss; matching candidates retain full byte/runtime checks. No retained receipt was rewritten and no admission/rollback guard was weakened.

The migration regression failed before the correction and passed afterward. Full infrastructure, logging and documentation checks exited zero: 412 artifact cases, 374 frozen/current validator cases, 1,063 service plans, 219 policy comparisons and 1,500 route cases, including mixed-release rollback/mirror checks. An independent review of the exact five-file committed change found no concrete security or acceptance regression. The offered `install-config-tools` action installed the new validator command before release preparation.

Attempts before release `20261022T005603Z` stopped before activation. That release passed the strict rollback capture before activation. After that deployment, the unchanged strict native guard passed all 12 file/image managed services across eight retained/new release origins. Task and default mirrors both passed guarded pulls and clean audits. That closeout's tracked changes were only the manifest and current release snapshot; credential values were not changed by the pull. The manifest recorded restored-tunnel credential metadata without its value. The later failed and final successful releases are described below.

After closing that deployment's Ticket viewer, active video clients were zero and the durable viewer list was empty; the relay still reported its warm hold. This was not a quiet-state or physical-action test. That deployment's task-created Brave tabs were closed; user tabs were preserved.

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

- The earlier local-audit process snapshot found **17** existing search-tool workers still mapped to the old Node 26.9.0 executable: **13** owned by active ChatGPT/Codex connections and **4** by OpenCode connections. They were Firecrawl and Brave search workers; none had a TCP listening socket. These counts were not refreshed at the final deployment closeout.
- **15** newer workers in that snapshot used patched Node 26.12.1. Existing workers need their owning sessions to reconnect or restart before using the replacement runtime. Active sessions were not interrupted.
- ChatGPT computer-use workers use bundled Node **24.21.0**. A ChatGPT-owned artifact-session runtime uses Node **24.19.0**. Raycast uses Node **22.23.3**. These vendor-managed copies remain outstanding; changing the default command-line Node does not update them.
- At the earlier audit's Homebrew metadata revision, the available formula versions were Node **26.12.0**, Node 24 **24.22.0**, and Node 22 **22.23.3**, all below the required security releases. This is a historical availability snapshot; the verified official Node installations above were used instead.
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

## Final locally built release and live acceptance

Source `cf4fea24897d5212a96e5178994148699cdd6704` adds release-bound derived MeshCentral and VPN images through the existing archive, checksum, source and image admission owners. Unique release tags preserve exact rollback images. MeshCentral uses the official 1.3.0 base plus checked Node 24.22.1; VPN rebuilds the same panel 3.8.5 source with Go 1.27.3 and replaces Xray with official 26.10.21, retaining vendor sidecars and existing data formats.

The first attempt, `20261022T103502Z`, failed a VPN subscription HTTP probe. Automatic rollback restored running services, but early adoption had staged the future Compose image before deployment captured its rollback state. Only that managed file differed; the existing frozen previous owner restored it exactly, and strict previous-release VPN validation passed. Both old and new panel images started successfully in controlled copies; each initially refused HTTP before becoming ready. The original four-second production failure's exact cause remains unconfirmed.

Correction `fc500a1a014b16407a582111cfa9b87cfeee378b` makes native adoption a read-only check of already-canonical state. Incomplete or unsafe migration is rejected before effects and must use the retained migration owner first. All nine prior managed files remain untouched until deployment records them. A bounded private upstream GET wait retries only transient connection errors; malformed responses, permanent invalid statuses and the full subscription body/header/concealment checks still fail. Root ownership, private modes, certificate-tree and symlink safeguards remain enforced.

Both regressions failed against the previous executable for the intended reasons. After correction, seven boundary/permission cases and four readiness cases passed. The unchanged production AMD64 executable then passed the full 72-journey Linux fixture on the native VPS processor, 11:02:17–11:06:33 UTC, exit zero:

```text
manager_process_journeys=72 all_passed=true real_sqlite_files_locks_http=true live_vpn_mutated=false
```

This used a checksum-verified locally built image, no server build, no host mounts or network, bounded resources and only fixture capabilities needed for tracing, private interfaces and synthetic wrong-owner files. Earlier Rosetta tracer stalls were environmental; no such incomplete result was counted as a pass. Full infrastructure checks, 416 artifact cases, 374 validators, 1,063 service plans, Go checks, the root deployment contract and documentation checks passed. Scoped Train and Satiksme checks also passed. Independent reviews found no remaining concrete issue.

Final release `20261022T110805Z` activated at 11:09:31 UTC and completed normal standard validation at 11:10:36 UTC. Eight main-project containers and the separate VPN were selected. Actual deployed checks confirmed:

| Component | Verified running version |
| --- | --- |
| MeshCentral | 1.3.0, Node 24.22.1 |
| Train, Housekeeper, phone bridge | Go 1.26.10; running executable hashes match local artifacts |
| Satiksme public app and private analyzer | Go 1.27.3; running executable hashes match local artifacts |
| Train and Satiksme tunnels | Cloudflared 2026.10.3 |
| VPN panel | 3.8.5, Go 1.27.3 |
| Xray | 26.10.21, Go 1.27.3 |

Ticket/Tuvumā keep their earlier patched runtimes. Unselected services were not restarted. All 16 containers run and all 11 defined health checks are healthy. The Housekeeper application's health was good after rollback, but its actual no-swap setting had drifted; the corrected release reapplied it. Actual `memory.swap.max=0` remained correct after VPN policy reload and again several minutes later; a proposed reload-order cause was not reproduced. No resource guard was bypassed.

The existing VPN owner passed database integrity, five-profile preservation, subscription delivery/body equality/concealment, Nginx, listener, firewall and rate checks; pending rollback was cleared. Authenticated panel API returned five enabled inbounds. All five existing profiles passed real Xray tunnel tests with the verified matching official client: REALITY, Hysteria2, WireGuard, XHTTP-H2 and Karing-compatible. SSH settings, optional MeshCentral 2FA, HTTP subscription exposure and firewall policy retain the approved exclusions.

Existing Brave verification passed Kontrole's Arrow map (15 loaded tiles, 309 vehicle buttons), advancing live pointer, incident feed/detail and return to map, with no browser errors. Train's Arrow public view passed Rīga station search, actual departures and a Rīga–Carnikava itinerary, with no browser errors. MeshCentral's login page loaded; authenticated agent/dashboard proof remains unavailable. Ticket's authenticated viewer reached `LIVE_FRESH`, live Spacetime, ready HDR and visible presentation canvases, with sequence 47→63 and no browser errors. No registration, code request, ticket selection or phone input was issued. After closing it, durable viewers were zero; relay warm hold remained. This was not a quiet-state or physical-action test.

Strict native rollback capture passed all 15 main-project services using retained models; the separate VPN passed its own strict validation. Identical model selection is not restart proof; actual container uptimes confirmed unselected services were retained. Guarded host-mirror pull and clean audit passed. Exact tracked mirror changes are only the manifest and current release snapshot: release ID, source commit/hash and Mesh image reference. No credential value changed.

## Installed local build engine and final cleanup

The authorized local engine is Colima 0.10.3/Lima 2.2.1, Docker client/engine 29.9.2 and Buildx 0.38.1. Colima/Lima were rebuilt through standard Homebrew recipes with Go 1.27.3; the client and Buildx also report Go 1.27.3. The guest daemon uses Go 1.26.10, and containerd/runc use Go 1.27.3. Default local Node remains 26.12.1 and default Go 1.26.10. Unlinked Homebrew Go 1.27.3 is retained as a build dependency.

The `ops-security` profile uses native virtualization/Rosetta, two CPUs, 4 GiB RAM and a 30 GiB sparse disk. Linux AMD64 build, execution, image archive and reload were verified. Its user-owned private Docker socket uses mode 0600; global Docker context, host DNS, SSH-agent forwarding, login startup and firewall settings were not changed. A supported Lima override disables automatic TCP/UDP forwarding because ordinary Colima settings initially exposed guest DNS. Final port-53 checks refused IPv4/IPv6 loopback and non-loopback connections. Future development containers will not automatically publish ports to the Mac under this build-only policy.

The engine was stopped after all builds and tests. Installed tools, profile/configuration and current release artifacts/images are deliberately retained. To resume the same build-only engine:

```sh
colima start ops-security --runtime docker --vm-type vz --vz-rosetta --cpus 2 --memory 4 --disk 30 --activate=false --ssh-config=false --ssh-agent=false --mount none --port-forwarder none --dns 192.0.2.1 --dns 192.0.2.1
export DOCKER_HOST=unix:///home/example/.colima/ops-security/docker.sock
```

Removed all disposable local/remote fixture containers, copied private diagnostic databases, test images, archives and staging directories; matching Xray client and its temporary files; exact failed release `20261022T103502Z` locally and remotely; and unused failed/verification tags. Pruned only unused build cache in this task's dedicated local engine: Docker reported 6.164 GB reclaimed and zero build cache afterward. Three current-release images remain (1.79 GB), zero containers and the pre-existing empty volume. No pre-existing general cache or unrelated Docker engine was pruned.

Current `110805Z`, previous `005603Z`, required older releases, host backup and Mesh certificate rollback material remain. Task verification tabs were closed; only the two signed-out MeshCentral/Cloudflare handoff tabs remain, with user tabs preserved. Small staging receipts were integrated into this report and removed. Preexisting untracked `error.log` remains untouched.
