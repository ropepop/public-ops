# Tailscale deployment route owner

Installed Linux CLI, existing-route deployment/rollback callers and actual
owner-added route removal verified on 2026-09-30 (Europe/Riga).

`arbuzas-tailscale-route` owns qBittorrent/Jellyfin absent/exact/conflict decisions,
preflight race checks, post-publication state, ownership-preserving cleanup,
removal confirmation, and the existing route validation checks. The deployment
caller retains the small Tailscale/curl/SSH adapters and its original immediate
route-ownership recording. Shell/Python route policy was removed from all these
callers. Jellyfin preserves all non-target configuration, including AllowFunnel;
qBittorrent preserves the existing :10000 guard and its original narrower scope.

Proof actually run:

- `python3 tests/tailscale_route_e2e.py`: 1,500 independent executable comparisons
  and CLI cases. Oracle scripts are extracted from pinned Git source
  `7d8d7f8e007696c42d77d2ca70724cc61f4c76c9`, executed independently with synthetic
  documents, and compared with the native process at its public CLI boundary.
- `bash tests/tailscale_route_deploy_e2e.sh`: 12 scenarios, 24 actual deployment/
  rollback function calls. Covers absent/exact/conflicting routes, preserving
  existing ownership, force-managed cleanup, preflight changes, lost receipt
  after successful publication and failures after route ownership is recorded.
  The same fixture passed against the pinned old deployment script. Tailscale
  transport is helper-owned and does not claim actual platform proof.
- Native reads of a real read-only example.invalid Serve snapshot classified both
  live managed routes exact and passed both workload route validators, using
  loopback ports 18080 and 18096. No live route was changed.
- The serialized four-helper installer installed the Linux route executable
  with root:root ownership and mode 0755. The regular user could execute it;
  installed `exact` and `validate` for both configured routes returned success
  with no output. The installer owner also proved complete executable rollback,
  absence and exact restoration. These checks made no Tailscale route changes.
- Actual scoped deployments `rust-native-tools-20260930-r1` and `-r2`, validation
  and canonical rollback executed the native route publication/validation
  callers. Entire Tailscale JSON remained identical, including qBittorrent and
  :10000, and the existing route retained its original ownership. The release
  owner's logs are `output/rust-migration/utilities-jellyfin-r1-deploy.log`,
  `utilities-jellyfin-r2-deploy.log`, corresponding `-validate.log` files and
  `utilities-jellyfin-canonical-rollback.log`. These actual existing-route
  journeys preserved pre-existing routes.
- With the serialized live slot, actual current deployment publication and
  owned-only removal functions added private HTTPS :47197 pointing to a
  helper-owned loopback HTTP fixture on :19197, checked real HTTPS health and
  the existing qBittorrent version, recorded route ownership and removed only
  the owned route. The entire Serve JSON returned byte-for-byte to its original
  SHA256 `411ecc48a96ce9ef87d7cf05b715b810a26af500f34bb8a104e1255a1098e9fa`.
  Independent checks confirmed the temporary route, HTTP process and owned
  stage were absent. Existing services and their routes were unchanged.
  The invocation is retained in ignored `output/rust-migration/
  tailscale-owned-route-acceptance.sh`; it requires an explicitly serialized
  live slot and is not an automatic test.
- Targeted release build, Clippy with warnings denied, full deployment contract,
  shell syntax and whitespace checks passed. Source, test scripts and outputs
  were regular-user owned and readable.

The existing config installer includes the native route binary. Publication,
validation, preservation, rollback and actual owned-route removal are proved.
No new dependency is required; SDK/database migration remains a separate
demonstrated compatibility blocker.
