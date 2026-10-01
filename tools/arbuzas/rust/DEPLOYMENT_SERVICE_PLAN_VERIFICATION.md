# Deployment service selection — 2026-09-30

The existing `arbuzas-deployment-validate` executable now owns the pure service
selection policy. One `service-plan PROFILE REQUEST...` invocation computes
ordered unique Compose targets, diagnostics, validation flags, build/pull lists
and tunnels. Bash retains its existing transports, membership checks, formatting,
Tuvuma budget authority and deployment effect ordering. No dependency, extra
executable, per-lookup subprocess, persistent cache or alternate deployment path
was added.

The output is nine ordered tab-separated rows: `targeted`, `compose`,
`diagnostic`, `validation`, `build`, `pull`, `tunnels`, `all`, `all_tunnels`.
Validation flags retain this order: Train, Satiksme, Ticket phone bridge, Ticket
Remote, qBittorrent, Jellyfin, MeshCentral, Tiny-VLESS, Tuvuma. The existing help
ABI, including `bundle-cleanup`, is retained. Invalid profiles/services return
the former stderr and exit 2 with no plan on stdout.

## Actual local proof

- The independent oracle executes the actual frozen shell functions from
  `cb71307f943eaac3250cb4099dd2ebd5a09c6f74`; the complete deploy source SHA256 is
  `6d5fae903b82a650cc99b8d0f8b148493785ee0ab71264ad3513014ae42f2565`.
  It does not reimplement expected service mappings.
- All 1,111 former/native full CLI comparisons passed. They cover all 16 selectors
  and all 3 profiles, every ordered selector pair, 60 ordered triples of the
  sensitive Ticket/Tiny/Tuvuma selectors, ascending/reversed/repeated complete
  registry, per-selector duplicates, empty requests, invalid profiles and
  malformed/unknown selectors. Successful plans have exactly nine rows and are
  less than 2,048 bytes. Failed plans produce no stdout.
- All 58 actual generated build/pull/activation caller journeys matched the
  frozen owners byte-for-byte, including exit/stdout/stderr. Each candidate
  journey invoked the native plan exactly once. The fixture captures generated
  remote commands; it never executes Docker, SSH or production effects.
- 16 missing, failed, partial and malformed helper cases returned before any
  generated deployment effect. The existing Tuvuma budget gate also denied
  deploy and rollback for both Tuvuma selectors in both owners, with identical
  errors and no generated effects (eight owner invocations).
- The native-only policy retains fast Ticket restart scope; explicit-only
  Tiny-VLESS recreation; empty main Compose lists for Tiny-only requests;
  unscoped VPN validation without recreation; and original ordered diagnostics.
  Non-deploy/validate/rollback actions retain their existing resolver behavior.
- The actual caller fixture found and repaired a macOS Bash 3.2 empty-array
  expansion failure for unscoped requests. The complete fixture then passed
  against both the owned candidate and the canonical merged deploy source.
- The retained housekeeper scope contract passed against the canonical merged
  native resolver: all three profiles preserve the qBittorrent/housekeeper build,
  activation and validation boundary; unscoped resolution also passed.
- Cached Mac release build passed in 5.49 s; warning-denying Clippy passed in 0.67 s.
  Rust formatting, Bash syntax and diff whitespace checks passed. Owned sources,
  the activation patch and pinned binary are readable by the regular user.

Native source SHA256:
`1ec46a903014444c836aea0752c7bc0e19b1f8e274c4024a18845ec8e42e260e`.
Pinned local test executable SHA256:
`c6169a39c10e9de74b5f31334e95d41d66ac9930097d8e94de25aa32088d30f8`.

Reproduce the primary fixture after building the existing validator:

```bash
python3 tools/example.invalid/rust/tests/deployment_service_plan_e2e.py \
  --native tools/example.invalid/rust/target/release/arbuzas-deployment-validate
```

## Installed acceptance pending

The release owner will merge the dispatcher and caller activation together with
the upload finalizer, build/install the final shared executable under the
existing 1 CPU/1 GiB constraint, and run the canonical Train and Satiksme rollout
journeys. Those Linux, installed-helper and live rollout layers remain pending
at this source checkpoint. This fixture lane made no Linux build, SSH, browser,
phone or live application changes.
