# DNS Controlplane Sunsetting on example.invalid

Status: **done, completed 2026-06-21**. The `dns_controlplane` service and the `example.invalid` public surface on example.invalid have been retired. Host ports `443` and `853` are free, the private admin on `8097` and the host `nginx` site are gone, and the rest of the host (Portainer, train-bot, satiksme-bot, subscription-bot, ticket-remote, phone-broker, tunnels) is running the new DNS-free release. The archived artifacts, deploy/host_mirror diffs, and re-enable recipe live at `archive/dns-controlplane/`.

## Goal

Permanently retire the self-hosted DNS service on example.invalid while keeping everything else on the host running:

- Stop the `dns_controlplane` Compose service and tear down its image.
- Drop the native `arbuzas-dns` Rust workspace (`tools/arbuzas-rs/`) and the `dns-controlplane.Dockerfile`.
- Remove the `example.invalid` public DoH/DoT listeners on host ports `443` and `853`. The HTTPS port `443` becomes free for future use; `853` becomes free.
- Remove the private DNS admin UI on port `8097`, the Tailscale `serve` forward, the `nginx` host site, and the `example.invalid` admin login.
- Stop tracking DNS in the local host mirror (`/etc/example.invalid/dns/`, `/srv/example.invalid/dns/`).
- Drop every DNS-related line in `tools/example.invalid/deploy.sh`, `tools/example.invalid/host_mirror.py`, `infra/example.invalid/docker/compose.yml`, the env template, the operator docs, and the contract tests.
- Archive every removed artifact (Rust source, Dockerfile, nginx template, env template, runbook, architecture doc, pre-strip test set) under `archive/dns-controlplane/` so re-enable is a documented revert.
- Publish a short sunset notice so anyone who set their device or browser to `example.invalid` knows the resolver is gone.

The host stays. `192.0.2.1` keeps serving Portainer on `9443`, train-bot, satiksme-bot, subscription-bot, ticket-remote, phone-broker, and the four Cloudflare tunnels. The release flow keeps working because DNS becomes one fewer service to deploy.

## Out of scope

- The public `example.invalid` Cloudflare DNS record (the A/AAAA → `192.0.2.1`). The user removes the record in Cloudflare separately; this plan does not have Cloudflare credentials. After the host stops listening on `443/853`, leaving the record in place is harmless (it will hit the Cloudflare proxy and return 522/523), but it is a public-facing signal that should be cleaned up by the user.
- The Let's Encrypt / external CA account that issued the `example.invalid` certificate. The cert material is moved aside on the host with the rest of `/etc/example.invalid/dns/`; revoking the upstream cert is a separate user action.
- The `adguardhome` external module template at `infra/adguardhome/`. That directory is a module description (`module_id: adguardhome`, `runtime: external`) that was already replaced by the native Rust controlplane. We archive it together with the sunset because nothing in the active deploy references it any more, but we do not delete it from the live host (it was never installed there).
- Tailscale itself. The `tailscale serve` forward on port `8097` is the only DNS-related Tailscale state, and we tear it down. The rest of the Tailscale configuration stays.
- The `nginx` host package. We remove only the `arbuzas-dns-admin` site; `nginx` itself stays installed for any future use.
- Subscriber devices and Apple encrypted-DNS profiles. The plan publishes a public sunset notice; revoking or migrating subscriber profiles is the user's call. The archived `docs/APPLE_ENCRYPTED_DNS_PROFILES.md` stays in the repo as historical context but is no longer advertised in operator docs.
- The `infra/adguardhome/debian/` and `infra/adguardhome/debian/systemd/` helper trees. They are part of the legacy AdGuard Home module and were never wired into the active deploy. Archive them with the rest of `archive/dns-controlplane/`.
- The `pixel-phone` repo at `/home/example/Documents/pixel-phone`. Unchanged.

## Research conclusion (what the active deploy actually depends on)

The active DNS service is the native Rust `dns_controlplane` container. It is built from `tools/arbuzas-rs/`, packaged by `infra/example.invalid/docker/images/dns-controlplane.Dockerfile`, exposed through the `dns_controlplane` Compose service in `infra/example.invalid/docker/compose.yml` (lines 478-531), and validated end-to-end from `tools/example.invalid/deploy.sh`. The service is the only thing that owns the public DoH/DoT endpoints, the `/pixel-stack/identity*` legacy surface, the private admin UI on `8097`, and the host:443/853 host bindings. Stripping it cleanly is bounded because the DNS blocks are easy to isolate.

Approximate footprint of the DNS surface before strip:

- `tools/arbuzas-rs/Cargo.toml` plus two crates: `crates/arbuzas-dns/` (sources: `ingest.rs`, `main.rs`, `native_runtime.rs`, `public_surface.rs`, `querylog_sync.rs`, `whois_cache.rs`, and `identity_assets/`) and `crates/arbuzas-dns-lib/` (`src/`, `Cargo.toml`). Workspace dependencies land in the root `Cargo.lock` (~68 KB).
- `infra/example.invalid/docker/images/dns-controlplane.Dockerfile` (36 lines). Two-stage build: `rust:1.94-bookworm` builder + `debian:bookworm-slim` runtime.
- `infra/example.invalid/docker/compose.yml` `dns_controlplane` service block (lines 478-531). Publishes `443` and `853` host-mode, plus `127.0.0.1:8097` and `${ARBUZAS_DNS_ADMIN_LAN_IP}:8097`.
- `infra/example.invalid/nginx/arbuzas-dns-admin.conf.template` (24 lines). The `nginx` site that fronts the private admin on loopback / Tailnet / LAN.
- `infra/example.invalid/docker/env/example.invalid.example.env` lines 12-15 and 23: `ARBUZAS_DNS_HTTPS_PORT`, `ARBUZAS_DNS_DOT_PORT`, `ARBUZAS_DNS_CONTROLPLANE_PORT`, `ARBUZAS_DNS_ADMIN_LAN_IP`, `ARBUZAS_DNS_HOSTNAME`. Also lines 2-4 (`ARBUZAS_DOH_IDENTITY_WEB_COMPACTION_*`) which only mattered for the `/pixel-stack/identity*` legacy surface that lives on the same service.
- `tools/example.invalid/deploy.sh` is the heaviest touch. The DNS surface there spans roughly 366 lines and includes:
  - Defaults block (lines 77-90): `ARBUZAS_DNS_*` env-var defaults.
  - Service registries (lines 108-125): `dns_controlplane` in `ALL_SERVICES` (line 120) and `DNS_SERVICES` (lines 123-125), plus `VALIDATE_DNS=0` (line 103).
  - Help text (lines 792-793, 816): `compact-dns-db`, `repair-dns-admin`, and the `dns_controlplane` service in the help block.
  - Validation group (lines 894-897): the `dns)` case in `mark_validation_group` flips `VALIDATE_DNS=1` and adds `dns_controlplane` to `DIAGNOSTIC_SERVICES`.
  - `resolve_requested_services` (lines 969-972): the `dns_controlplane)` case in the service-name case statement.
  - Compose target helpers (lines 999-1013, 1028-1044): `compose_target_service_args_without_dns` skips `dns_controlplane` along with the four tunnels; `compose_all_non_dns_service_args` lists the seven non-DNS, non-tunnel services. After sunset, both helpers can collapse: the tunnels stay in the tunnel-skip list, and the all-non-dns list stays as is. The "without DNS" naming becomes a misnomer; rename to `compose_all_service_args` and `compose_target_service_args_without_tunnels`.
  - `requires_dns_release_prepare` (lines 1067-1083) and the `dns_release_prepare_needed` flow inside `remote_compose_up` (lines 2385-2439). Both can go.
  - DNS env-var validation, probe, host preflight, repair, and validate functions: `is_dns_admin_bind_ipv4` (1195-1198), `dns_validation_requested` (1199-1203), `require_dns_private_admin_env` (1206-1215), `dns_https_url` (1217-1223), `dns_probe_query_base64url` (1226-1242), the inline DoH probe (1243-1301), the DoT probe (1303-1337), DDNS IP discovery (1347-1351), `resolve_remote_tailscale_dns_name` (1406-1426), `render_dns_admin_nginx_config` (1450-1483), `publish_remote_dns_admin_tailscale` (1486-1542), `collect_remote_dns_host_diagnostics` (1544-1557), `ensure_remote_dns_host_preflight` (1559-1636), `repair_remote_dns_admin` (1638-1647), `validate_public_dns_access` (1649-1700), `validate_private_dns_admin_access` (1702-1770), `validate_remote_dns_querylog_flow` (2519-2610). All can go.
  - Release-env writer (lines 2222-2225, 2235): `ARBUZAS_DNS_HTTPS_PORT`, `ARBUZAS_DNS_DOT_PORT`, `ARBUZAS_DNS_CONTROLPLANE_PORT`, `ARBUZAS_DNS_ADMIN_LAN_IP`, `ARBUZAS_DNS_HOSTNAME`.
  - Remote host layout prep (lines 2290-2293, 2297-2298): `/srv/example.invalid/dns/{state,runtime,run,logs}` and `/etc/example.invalid/dns/{tls,secrets}`.
  - Defensive `compose stop` lines (2407, 2431, 5008): `stop dns_controlplane frontend adguardhome >/dev/null 2>&1 || true`. After sunset, drop `dns_controlplane` and `adguardhome`; keep `frontend` because that one is unrelated to DNS.
  - App adguardhome descriptor check (line 1872): `or 'app.adguardhome' in descriptor` is part of a broader detection. Audit the surrounding function in the same commit; if the only purpose was DNS-related, drop it; if it has another reason to exist, leave it.
- `tools/example.invalid/host_mirror.py`:
  - `PROFILES["example.invalid"]` (lines 36-40) registers `etc/example.invalid/dns/runtime.env`, `etc/example.invalid/dns/arbuzas-dns.yaml`, `etc/example.invalid/dns/doh-identities.json`, `etc/example.invalid/dns/tls`, `etc/example.invalid/dns/secrets`. Drop all five.
  - `SERVICE_ORDER` (line 67) ends with `dns_controlplane`. Drop it.
  - `affected_services_for_path` (lines 461-462) maps `etc/example.invalid/dns/...` to `dns_controlplane`. Drop.
- DNS-specific tests under `test_arbuzas_dns_*.sh` (10 files: `deploy_preflight`, `frontctl_render`, `live_querylog_sync`, `native_admin_surface`, `native_identity_surface`, `note_cleanup_contract`, `policy_contract`, `querylog_prefetch_buffer`, `repair_dns_admin_flow`, plus the `test_prepare_arbuzas_adguardhome_config.sh` legacy module prep test).
- DNS contract expectations inside general tests: `test_arbuzas_deploy_contract.sh` (lines 24, 368-371, 529-546) and `test_arbuzas_host_mirror.sh` (lines 31, 33, 56, 104). These stay in the repo but their DNS-related assertions are removed.
- Operator docs: `docs/runbooks/MODULE_ADGUARDHOME.md` (active DNS runbook, 30 lines), and the DNS paragraphs in `docs/runbooks/ROOT_OPERATIONS.md`, `docs/runbooks/KITTY_GRATION_DOCKER_PORTAINER.md`, `docs/architecture/INDEX.md`, `infra/example.invalid/docker/README.md`, `README.md`, `AGENTS.md`, and `docs/APPLE_ENCRYPTED_DNS_PROFILES.md` (the Apple profile doc stops being a real reference once `example.invalid` stops answering).
- The external AdGuard Home module template at `infra/adguardhome/` (module.yaml + `debian/` helper tree). The active deploy never used this; archive it with the rest.

The strip is bounded. DNS lives in identifiable blocks: one Compose service, one Dockerfile, one Rust workspace, one nginx template, one env group, one host-mirror profile slice, one operator runbook, a known set of deploy.sh helpers, and ten test scripts.

## Archive layout (`archive/dns-controlplane/`)

The archive lives at `archive/dns-controlplane/`. It is tracked, included in `.gitignore` only for build cache, and contains:

```
archive/dns-controlplane/
  README.md                                  # re-enable index
  tools/
    arbuzas-rs/                              # full Rust workspace (Cargo.toml, Cargo.lock, crates/*)
  docker/
    dns-controlplane.Dockerfile              # archived image recipe
  compose-snippet/
    dns_controlplane.compose.fragment.yml    # the deleted service block, for re-add reference
  nginx/
    arbuzas-dns-admin.conf.template          # archived nginx admin site
  env/
    example.invalid.example.env.dns-section.txt      # the five removed env vars + identity-compaction trio
  infra/
    adguardhome/                             # archived module template (module.yaml + debian/)
  docs/
    MODULE_ADGUARDHOME.md                    # archived active runbook
    APPLE_ENCRYPTED_DNS_PROFILES.md          # archived subscriber reference
    KITTY_GRATION_DOCKER_PORTAINER.dns-section.md  # the DNS paragraphs of the live runbook, for revert
    ROOT_OPERATIONS.dns-section.md           # the DNS paragraphs of root operations, for revert
  tests/
    test_arbuzas_dns_*.sh                    # all nine DNS-specific tests
    test_prepare_arbuzas_adguardhome_config.sh  # legacy module prep test
  deploy/
    deploy.sh.dns-stripped.patch             # git diff of the deploy.sh strip; re-enable applies the reverse
    host_mirror.py.dns-stripped.patch        # git diff of the host_mirror.py strip
```

`archive/dns-controlplane/README.md` documents:

- What each artifact is, with the original path and the last commit before removal.
- The re-enable recipe:
  1. Restore `tools/arbuzas-rs/` from `archive/dns-controlplane/tools/`.
  2. Reverse `deploy.sh.dns-stripped.patch` and `host_mirror.py.dns-stripped.patch` to bring back the DNS deploy hooks.
  3. Copy `docker/dns-controlplane.Dockerfile` back to `infra/example.invalid/docker/images/`.
  4. Copy `compose-snippet/dns_controlplane.compose.fragment.yml` back into `infra/example.invalid/docker/compose.yml`.
  5. Copy `nginx/arbuzas-dns-admin.conf.template` back to `infra/example.invalid/nginx/`.
  6. Re-apply the env vars from `env/example.invalid.example.env.dns-section.txt` to `infra/example.invalid/docker/env/example.invalid.example.env`.
  7. Restore the DNS files under `infra/example.invalid/host-mirror/etc/example.invalid/dns/` from a host backup (the mirror tarball on the operator Mac, or from `/etc/example.invalid/dns.retired-<timestamp>/` on the live host).
  8. Restore `/srv/example.invalid/dns/` from `/srv/example.invalid/dns.retired-<timestamp>/` on the live host.
  9. Re-create the Cloudflare `example.invalid` A/AAAA record (user action in Cloudflare).
  10. Re-deploy with `./tools/example.invalid/deploy.sh deploy --ssh-host example.invalid --ssh-user ropepop`. The DNS release-prepare path will rebuild the Rust controlplane, run the migrations, sync the policy, recreate the nginx site, and re-publish the Tailscale forward.
  11. Re-run `./tools/example.invalid/deploy.sh validate --services dns_controlplane --ssh-host example.invalid --ssh-user ropepop` to confirm the public DoH/DoT listeners come back up.
- A note that `infra/adguardhome/` was the original external AdGuard Home module template, already replaced by the Rust controlplane; bringing it back means re-installing AdGuard Home manually on the host and pointing the module at it, which is **out of scope** for the active cutover and not necessary for the Rust controlplane to come back up.
- A note that the `docs/APPLE_ENCRYPTED_DNS_PROFILES.md` is kept as historical context; the profiles it describes stop working after sunset and should not be re-distributed on re-enable without updating the public hostname.

## Active code changes

### Compose and deploy

- `infra/example.invalid/docker/compose.yml`: delete the `dns_controlplane` service block (lines 478-531).
- `tools/example.invalid/deploy.sh`:
  - Drop the `DNS_ADMIN_NGINX_*` constants (lines 51-54).
  - Drop the `ARBUZAS_DNS_*` defaults (lines 77-80) and `ARBUZAS_DNS_HOSTNAME` default (line 90).
  - Drop `ARBUZAS_DOH_IDENTITY_WEB_COMPACTION_*` env-var expectations from the release-env writer.
  - Drop `VALIDATE_DNS=0` and `DNS_SERVICES=(dns_controlplane)` (lines 103, 123-125); keep `dns_controlplane` out of `ALL_SERVICES` (line 120) too.
  - Drop `compact_remote_dns_db` (lines 432-455). With it goes the `compact-dns-db` help line (792).
  - Drop `repair-dns-admin` help line (793).
  - Drop `dns_controlplane` from the help text (line 816).
  - Drop the `dns)` case in `mark_validation_group` (lines 894-897).
  - Drop the `dns_controlplane)` case in `resolve_requested_services` (lines 969-972).
  - Rename `compose_target_service_args_without_dns` to `compose_target_service_args_without_tunnels`; drop `dns_controlplane` from the case statement (line 1004) so only the four tunnels are skipped.
  - Drop `compose_all_non_dns_service_args`; replace with a `compose_all_service_args` helper that emits the seven non-tunnel services (portainer, train_bot, satiksme_bot, subscription_bot, ticket_phone_bridge, phone_broker, ticket_remote). Update the call sites at lines 2387 and 2435.
  - Drop `requires_dns_release_prepare` (lines 1067-1083) and the matching `dns_release_prepare_needed` block in `remote_compose_up` (lines 2385-2397, 2402-2409, 2412-2414, 2427-2431, 2439).
  - Drop every `dns_*` helper function: `is_dns_admin_bind_ipv4`, `dns_validation_requested`, `require_dns_private_admin_env`, `dns_https_url`, `dns_probe_query_base64url`, the inline DoH probe (1243-1301), the inline DoT probe (1303-1337), the DDNS IP discovery block (1347-1351), `resolve_remote_tailscale_dns_name`, `render_dns_admin_nginx_config`, `publish_remote_dns_admin_tailscale`, `collect_remote_dns_host_diagnostics`, `ensure_remote_dns_host_preflight`, `repair_remote_dns_admin`, `validate_public_dns_access`, `validate_private_dns_admin_access`, `validate_remote_dns_querylog_flow`.
  - Drop the `ARBUZAS_DNS_*` writes in the release-env writer (lines 2222-2225, 2235).
  - Drop the `/srv/example.invalid/dns/{state,runtime,run,logs}` and `/etc/example.invalid/dns/{tls,secrets}` mkdir lines (2290-2293, 2297-2298).
  - In the defensive `stop` lines (2407, 2431, 5008), change `stop dns_controlplane frontend adguardhome` to `stop frontend`.
  - Audit line 1872 (`'app.adguardhome' in descriptor`) in context. If the descriptor check has another reason to exist, leave it; if it is DNS-only, drop it.
  - Generate `archive/dns-controlplane/deploy/deploy.sh.dns-stripped.patch` with `git diff -- tools/example.invalid/deploy.sh` after the strip.
- `tools/example.invalid/host_mirror.py`:
  - Drop the five `etc/example.invalid/dns/...` entries from `PROFILES["example.invalid"]` (lines 36-40).
  - Drop `dns_controlplane` from `SERVICE_ORDER` (line 67).
  - Drop the `elif rel.startswith("etc/example.invalid/dns/"):` branch in `affected_services_for_path` (lines 461-462).
  - Generate `archive/dns-controlplane/deploy/host_mirror.py.dns-stripped.patch`.
- `infra/example.invalid/docker/env/example.invalid.example.env`:
  - Drop lines 2-4 (`ARBUZAS_DOH_IDENTITY_WEB_COMPACTION_*`), 12-15 (`ARBUZAS_DNS_HTTPS_PORT`, `ARBUZAS_DNS_DOT_PORT`, `ARBUZAS_DNS_CONTROLPLANE_PORT`, `ARBUZAS_DNS_ADMIN_LAN_IP`), and 23 (`ARBUZAS_DNS_HOSTNAME`).
  - Keep the saved block under `archive/dns-controlplane/env/example.invalid.example.env.dns-section.txt` for re-enable.

### Docker image and nginx template

- `infra/example.invalid/docker/images/dns-controlplane.Dockerfile`: deleted (also archived in `archive/dns-controlplane/docker/`).
- `infra/example.invalid/nginx/arbuzas-dns-admin.conf.template`: deleted (also archived in `archive/dns-controlplane/nginx/`). The empty `infra/example.invalid/nginx/` directory is removed too; if anything else lives there, leave the directory in place and only delete the template.

### Active docs to edit

- `README.md`: drop the DNS line in the operator quickstart that lists the DNS ports (line 47). Drop the "DNS public surface" references in any other section that mentions them. Drop the "Active DNS service and policy tooling" reference if it appears.
- `AGENTS.md`: drop the implicit DNS framing from the shared example.invalid deploy rule (the rule itself stays; the "DNS public surface" lines are not in this file but if any DNS-related sentence is here, remove it).
- `docs/CONTEXT.md`: no DNS reference to drop, but if the next agent reads this file, the DNS line is gone — confirm no stale pointer.
- `docs/runbooks/MODULE_ADGUARDHOME.md`: archived to `archive/dns-controlplane/docs/MODULE_ADGUARDHOME.md`. The active runbook slot is removed from `docs/runbooks/`. If a stub runbook is preferred for the post-sunset state, leave a one-paragraph note in `docs/runbooks/INDEX.md` (or a new `docs/runbooks/MODULE_DNS_SUNSET.md`) that points to the archive.
- `docs/runbooks/ROOT_OPERATIONS.md`: drop lines 12-13 (DNS public surface, DNS admin surface), 22 (DNS config and TLS), 39 (the `/etc/example.invalid/dns` reference in the mirror description), 101-103 (the private DNS admin UI usage block), 185 (the `dns_controlplane` service-inventory line), and 192 (the DNS validation expectation).
- `docs/runbooks/KITTY_GRATION_DOCKER_PORTAINER.md`: drop line 10 (Active DNS Rust workspace), line 22 (the `nginx` requirement for the private DNS admin URL), lines 27-30 (the four DNS host files), line 35 (the `443/853` binding note), lines 48 and 64 (the `dns_controlplane` service-sliced deploy and validate examples), lines 91-95 (the `compact-dns-db` section), line 140 (the "DNS" word in the deploy summary), line 146 (the `443/853` confirmation in the deploy summary), line 194 (the "DNS state" line in the cleanup "what it does not touch" list), lines 247-276 (the entire `## DNS DB Compaction` section), and line 355 (the "keeps the native DNS controlplane directly on `443/853`" line in the notes).
- `docs/architecture/INDEX.md`: drop line 6 (the "Active DNS service and policy tooling" row). If the post-sunset runtime no longer has any "DNS" mention in the index, leave a one-line note that DNS was retired; otherwise no replacement row.
- `infra/example.invalid/docker/README.md`: drop line 7 ("Compose, tunnels, DNS, and the physical Pixel ticket bridge" → "Compose, tunnels, and the physical Pixel ticket bridge") and line 24 (the DNS paragraph about publishing on `443/853`).
- `docs/APPLE_ENCRYPTED_DNS_PROFILES.md`: archived to `archive/dns-controlplane/docs/`. The active docs tree loses this file. Re-enable is a reverse copy.

### Active tests to edit

- `test_arbuzas_deploy_contract.sh`: drop the DNS contract expectations (the `DNS_ADMIN_NGINX_TEMPLATE_PATH` setup at line 24, the DNS compose snippets at lines 368-371, the DNS env-var expectations at lines 529-546). Audit the rest of the file for any other DNS reference and remove it.
- `test_arbuzas_host_mirror.sh`: drop the DNS env-file fixtures (line 31, 33), the `dns.yaml` mirror-existence check (line 56), and the `dns_controlplane` affected-service expectation (line 104).
- The nine `test_arbuzas_dns_*.sh` files plus `test_prepare_arbuzas_adguardhome_config.sh`: archived to `archive/dns-controlplane/tests/`. The active test tree loses them. Re-enable is a reverse copy.

### Active archives and standards

- `archive/` already exists for the `rs-bot` wind-down. This plan adds a new sibling at `archive/dns-controlplane/`. No `gitignore` change is needed because the archive is tracked.
- `standards/schemas/`: no DNS-related schema exists. Nothing to move.

## Host-side cleanup on example.invalid

Run these steps in order, **after** the repo-side strip has been committed and the last DNS-bearing release has been deployed and validated:

1. Stop the DNS container without removing the image yet:
   `docker compose -p example.invalid --env-file /etc/example.invalid/releases/<last-dns-release>/release.env -f /etc/example.invalid/releases/<last-dns-release>/infra/example.invalid/docker/compose.yml stop dns_controlplane`.
2. Confirm the listeners are gone:
   `ss -H -ltnp | awk '$4 ~ /:443$|:853$|:8097$/'` should return empty once the container is stopped.
3. Disable the bare private DNS admin URL on the host `nginx`:
   `sudo -n rm -f /etc/nginx/sites-enabled/arbuzas-dns-admin /etc/nginx/sites-available/arbuzas-dns-admin && sudo -n nginx -t && sudo -n systemctl reload nginx`.
4. Tear down the Tailscale `serve` forward for the admin UI:
   `sudo -n tailscale serve --bg --https=443 off >/dev/null 2>&1 || true; sudo -n tailscale serve --bg --tcp 8097 off || true`. The first line is the existing defensive HTTPS-off; the second clears the TCP forward on `8097`.
5. Move DNS state aside on the host so re-enable can pull it back:
   `sudo -n mv /etc/example.invalid/dns /etc/example.invalid/dns.retired-<UTC-timestamp>` and `sudo -n mv /srv/example.invalid/dns /srv/example.invalid/dns.retired-<UTC-timestamp>`. Use the same timestamp for both so the pair is easy to find. Do not delete; the plan keeps the files for re-enable.
6. Refresh the local host mirror so the manifest drops the now-missing DNS files: `./tools/example.invalid/deploy.sh mirror-pull --ssh-host example.invalid --ssh-user ropepop`. The pull will print a clean manifest without any `etc/example.invalid/dns/...` entry. Run `./tools/example.invalid/deploy.sh mirror-audit --ssh-host example.invalid --ssh-user ropepop` to confirm no remaining DNS-related path.
7. Remove the `dns_controlplane` image after the next deploy lands without it:
   `docker image rm example.invalid/dns-controlplane:<last-dns-release> || true`. The seven-day Docker GC pass in `cleanup-docker` will also pick it up after the unprotected window.
8. Optionally prune the Rust build cache: `docker builder prune --filter 'until=168h'`. Not strictly necessary; the host-native Docker GC does this automatically.
9. The user removes the public Cloudflare `example.invalid` A/AAAA record pointing at `192.0.2.1` from Cloudflare. This plan does not have Cloudflare credentials.
10. The user decides whether to revoke the Let's Encrypt / external CA cert for `example.invalid`. The cert material is on disk under `/etc/example.invalid/dns.retired-<ts>/tls/`; revoking upstream is a separate account action.

The Cloudflare record and the upstream cert revocation are **not** required for the host to stop answering; they are public-facing cleanups the user owns.

## Order of operations

To avoid a broken intermediate deploy, execute in this order:

1. **Snapshot.** Copy `tools/arbuzas-rs/`, `infra/example.invalid/docker/images/dns-controlplane.Dockerfile`, `infra/example.invalid/nginx/arbuzas-dns-admin.conf.template`, the ten DNS test scripts, `infra/adguardhome/`, and the DNS sections of the active runbooks into `archive/dns-controlplane/`. Commit.
2. **Capture diffs.** Create the empty target tree in a working copy (delete the files in-place). Run `git diff -- tools/example.invalid/deploy.sh > archive/dns-controlplane/deploy/deploy.sh.dns-stripped.patch` and `git diff -- tools/example.invalid/host_mirror.py > archive/dns-controlplane/deploy/host_mirror.py.dns-stripped.patch`. Commit.
3. **Stop the container on the live host.** SSH to example.invalid, `docker compose -p example.invalid stop dns_controlplane`. The DNS service is now silent but the rest of the stack stays up. Do this **before** the code strip lands so the live host has no DNS caller waiting for the strip.
4. **Land archive + non-deploy.sh deletions.** Apply the source moves to `archive/dns-controlplane/`. Delete `tools/arbuzas-rs/`, `infra/example.invalid/docker/images/dns-controlplane.Dockerfile`, `infra/example.invalid/nginx/`, `infra/adguardhome/`, the ten DNS test scripts, the Apple profile doc, the active DNS runbook, the DNS paragraphs in `ROOT_OPERATIONS.md` and `KITTY_GRATION_DOCKER_PORTAINER.md`, the DNS row in `architecture/INDEX.md`, the DNS paragraph in `infra/example.invalid/docker/README.md`, the `example.invalid` line in `README.md`, and the DNS env vars in `example.invalid.example.env`. Commit.
5. **Land deploy.sh strip.** Apply the in-place edit to `tools/example.invalid/deploy.sh`. Run `bash -n tools/example.invalid/deploy.sh` to confirm the syntax survives, then run the active deploy contract test (`./test_arbuzas_deploy_contract.sh` if present in the operator flow) to confirm the public deploy script no longer mentions `dns_controlplane` in the help text or anywhere it shouldn't. Commit.
6. **Land host_mirror.py strip.** Apply the in-place edit to `tools/example.invalid/host_mirror.py`. Run `python3 -c "import ast; ast.parse(open('tools/example.invalid/host_mirror.py').read())"` to confirm syntax. Run the host-mirror test (`./test_arbuzas_host_mirror.sh`) to confirm the DNS expectations are gone and the rest still passes. Commit.
7. **Land compose.yml strip.** Delete the `dns_controlplane` service block. Run `docker compose -f infra/example.invalid/docker/compose.yml --env-file infra/example.invalid/docker/env/example.invalid.example.env config` to confirm the project still parses. Commit.
8. **Land general-test edits.** Update `test_arbuzas_deploy_contract.sh` and `test_arbuzas_host_mirror.sh` to drop the DNS expectations. Run both tests. Commit.
9. **Deploy the strip.** `./tools/example.invalid/deploy.sh deploy --ssh-host example.invalid --ssh-user ropepop`. This pushes a release that does not build or start `dns_controlplane`. The `dns_release_prepare_needed` block in the deploy script is gone, so the deploy skips the DNS prepare path entirely.
10. **Validate.** `./tools/example.invalid/deploy.sh validate --ssh-host example.invalid --ssh-user ropepop`. The `dns` validation group is gone, so the public DoH/DoT probes are not run. The remaining validations cover Portainer, the four apps, the four tunnels, the phone broker, and the ticket remote. Then `./tools/example.invalid/deploy.sh validate --services train_bot,satiksme_bot,subscription_bot,ticket_remote --ssh-host example.invalid --ssh-user ropepop` to exercise the apps explicitly.
11. **Host teardown.** Run steps 1-8 of the host-side cleanup above. This removes the nginx site, the Tailscale forward, the on-disk state, and refreshes the mirror.
12. **Mirror audit.** `./tools/example.invalid/deploy.sh mirror-audit --ssh-host example.invalid --ssh-user ropepop` to confirm the manifest no longer references any DNS path.
13. **Image prune.** `docker image rm example.invalid/dns-controlplane:<last-dns-release> || true` for a clean teardown. The seven-day Docker GC will also clean up the rest.
14. **Public notice.** Publish the short sunset notice at the user-chosen surface (Telegram, repo root, or a Cloudflare Worker). Suggested content lives in `archive/dns-controlplane/SUNSET_NOTICE.md` (drafted as part of this plan; see "Active docs to add" below).
15. **Optional Cloudflare / cert steps.** The user removes the public `example.invalid` A/AAAA record and (optionally) revokes the upstream cert.

## Active docs to add

- `archive/dns-controlplane/README.md`: the re-enable index described in the archive layout section.
- `archive/dns-controlplane/SUNSET_NOTICE.md`: a 4-6 line public-facing note. Draft text:
  > `example.invalid` was retired on 2026-06-21. Encrypted DNS over HTTPS (`/dns-query`) and DNS over TLS (`:853`) on that hostname no longer answer. If your device or browser is configured to use it, point it at a public resolver (Cloudflare `192.0.2.1` DoH `https://cloudflare-dns.com/dns-query`, Quad9 `192.0.2.1` DoT, or your operator's resolver). The example.invalid production stack and the other Jolkins ID public services are unaffected.
- `archive/dns-controlplane/compose-snippet/dns_controlplane.compose.fragment.yml`: the deleted service block, lightly commented so a future re-add is mechanical.
- `archive/dns-controlplane/env/example.invalid.example.env.dns-section.txt`: the deleted env block (lines 2-4, 12-15, 23 of `example.invalid.example.env`).
- `archive/dns-controlplane/docs/KITTY_GRATION_DOCKER_PORTAINER.dns-section.md` and `archive/dns-controlplane/docs/ROOT_OPERATIONS.dns-section.md`: the deleted DNS paragraphs, so a future re-add is a copy-paste.

## Verification (what "done" looks like)

- `git grep -nE "dns_controlplane|ARBUZAS_DNS_|arbuzas-dns|dns\.jolkins\.id\.lv|/pixel-stack/identity|/dns-query|compact-dns-db|repair-dns-admin|/etc/example.invalid/dns|/srv/example.invalid/dns|infra/example.invalid/nginx|infra/adguardhome|tools/arbuzas-rs"` returns **no matches** outside `archive/dns-controlplane/`, `docs/plans/active/` (this plan and any other plans that referenced it historically), and the `pixel-phone` repo (which is not in this tree).
- `git grep -nE "test_arbuzas_dns_|test_prepare_arbuzas_adguardhome_config"` returns **no matches** outside `archive/dns-controlplane/`.
- `docker compose -p example.invalid --env-file /etc/example.invalid/current/release.env -f /etc/example.invalid/current/infra/example.invalid/docker/compose.yml ps --services` on example.invalid no longer includes `dns_controlplane`.
- `ss -H -ltnp | awk '$4 ~ /:443$|:853$|:8097$/'` on example.invalid returns empty after the host-side cleanup.
- `curl -fsS -o /dev/null -w "%{http_code}\n" https://example.invalid/dns-query` returns `000` (connection refused) from outside the LAN. (Run from the operator Mac over a non-LAN path; do not run this from example.invalid itself because the ZTE router may answer the public IP path.)
- `curl -fsS -o /dev/null -w "%{http_code}\n" https://example.invalid/` (or the equivalent public surface for any of the surviving apps) returns `200` or `302` and the page still renders.
- `./tools/example.invalid/deploy.sh --help` does not list `dns_controlplane`, `compact-dns-db`, or `repair-dns-admin`.
- `./tools/example.invalid/deploy.sh mirror-audit --ssh-host example.invalid --ssh-user ropepop` reports a clean mirror with no DNS-related path.
- `bash -n tools/example.invalid/deploy.sh` succeeds. `python3 -c "import ast; ast.parse(open('tools/example.invalid/host_mirror.py').read())"` succeeds. `docker compose -f infra/example.invalid/docker/compose.yml --env-file infra/example.invalid/docker/env/example.invalid.example.env config` succeeds.
- `./test_arbuzas_deploy_contract.sh` and `./test_arbuzas_host_mirror.sh` pass with the DNS expectations removed.
- `archive/dns-controlplane/README.md` is present and contains the re-enable recipe.
- The public `example.invalid` Cloudflare record has been removed by the user (optional but expected).

## Risks and mitigations

- **A stray DNS reference keeps the deploy script from working.** Mitigation: the `git grep` verification catches the obvious cases; the `bash -n` and `ast.parse` checks catch the syntactic ones; running `./tools/example.invalid/deploy.sh --help` confirms the help text is clean; the active deploy step is the real end-to-end check.
- **The strip leaves a `dns_release_prepare_needed` reference somewhere in deploy.sh.** Mitigation: keep the patch file at `archive/dns-controlplane/deploy/deploy.sh.dns-stripped.patch`; if the strip is wrong, restore from patch and iterate.
- **The host-side cleanup removes `/etc/example.invalid/dns` before the DNS state has been confirmed backed up.** Mitigation: the order-of-operations step 11 runs after a successful strip-and-deploy, so re-enable is a `mv` back. The files are also on the local-first mirror under `infra/example.invalid/host-mirror/etc/example.invalid/dns/` until step 12 runs, so there is a second copy.
- **A subscriber or Apple profile keeps hitting `example.invalid` after the host stops listening.** Mitigation: the public sunset notice is published; the Cloudflare record removal (when the user does it) takes the hostname to NXDOMAIN; the cert revocation (when the user does it) stops the cert from being trusted. None of these are required for the host to be clean, but they are the public-facing signal.
- **The Tailscale `serve` forward on `443` is cleared by another process before step 4 runs.** Mitigation: step 4 explicitly turns the HTTPS off and removes the TCP forward; if `tailscaled` re-asserts it, the Tailscale admin console is the place to clear it. The plan does not depend on Tailscale for the rest of the host.
- **The active operator forgets to refresh the mirror after the host-side cleanup.** Mitigation: step 12 runs `mirror-audit` immediately after the cleanup, and the manifest is regenerated on the next `mirror-pull`. The `mirror-audit` exit code is the readiness signal.
- **A future change reintroduces the DNS service without re-enabling the test coverage.** Mitigation: `archive/dns-controlplane/README.md` documents the path back in; the archived tests, the archived Rust workspace, the archived Dockerfile, the archived nginx template, the archived compose fragment, and the archived env block together are the first thing re-imported. The `git grep` in the verification step is the canary for the next time someone tries to add DNS code without re-enabling the test set.
- **The `infra/adguardhome/` module template was already orphaned before this plan.** Mitigation: it is archived with the rest, with a note in `archive/dns-controlplane/README.md` that re-enabling it is a separate user action (it is not required for the Rust controlplane to come back up; the active cutover never used the module template).
- **The Cloudflare record and the upstream cert stay live after the host stops listening.** Mitigation: harmless from the host's perspective; the user owns the public-facing cleanup. The verification list calls them out as expected-but-optional steps.

## Notes

- This plan does not commit secrets. The archived `doh-identities.json`, `secrets/admin-password`, `secrets/cloudflare-token`, `secrets/github-policy-repo*`, and `secrets/ipinfo-lite-token` are **not** copied into the archive; they stay in the local host mirror and on the live host under their retired names. Re-enable restores them from the host or the mirror, not from the repo archive.
- This plan does not touch the SpacetimeDB account, the Telegram bots, the Cloudflare tunnel credentials, the Portainer database, or the ADB keys. None of those depend on `dns_controlplane`.
- The `tools/example.invalid/host_mirror.py` "DNS path maps to `dns_controlplane`" branch is removed; the remaining service-to-path mapping keeps the rest of the mirror behavior intact.
- The post-sunset Compose project still has the `example.invalid` name. The DNS service was the only one that bound host ports `443` and `853`; both ports become free.
- The order of operations deliberately keeps a successful DNS-bearing deploy reachable right up until step 9. If the strip breaks step 9, the rollback is `./tools/example.invalid/deploy.sh rollback --release-id <last-dns-release> --ssh-host example.invalid --ssh-user ropepop`, which restores the `dns_controlplane` service from the previous release bundle without needing the archive.
