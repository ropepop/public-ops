# Deployment validation owner — 2026-09-30

`arbuzas-deployment-validate` implements the existing shared public application
state/container boundary, internal release identity, qBittorrent inspect and
preferences/housekeeper/network policy, and Jellyfin inspect/network/password
checks. It uses existing package dependencies only. Docker/Compose, HTTP reads,
root execution, health waits, legacy release identity skip and source-profile
guards remain in their existing callers. This checkpoint replaces 480 lines of
embedded Python checks; it does not claim that all deployment policy is native.

Actual proof:

- Frozen former functions from `af78e96f` and `e51fae56` match byte-for-byte.
  The fixture executes the frozen shell functions to obtain their actual Python
  owners, then compares the full native CLI against those independent owners.
  Frozen deploy source SHA256 at e51fae56 is
  `f93ca92e74049304f66975c3197b01da8c9c0198a1f24a0dccaf4245a1d37e10`.
- Mac passed 285 comparisons; actual Linux passed 299. Linux adds 14 actual
  root/private-mount state-tree comparisons for both workloads: safe populated
  trees, root mode, root/child symlinks, child ownership, missing roots and
  invalid UTF-8 names. All checks retain the actual filesystem metadata and
  ownership policy, with no production path overrides in the helper.
- Populated inputs cover Train, Satiksme and the optional private analyzer,
  exact mounts/networks/tmpfs/limits/logging, public analyzer credential and
  command separation, qBittorrent preferences including numeric/boolean Python
  equality, housekeeper environment and credentials absence, Jellyfin read-only
  media and root policy, private network membership and all identity fields.
  Missing, wrong, malformed and invalid-UTF-8 inputs deny; read-only input bytes
  remain unchanged. A malformed analyzer port map initially admitted by the
  candidate failed the independent former-owner control and was corrected.
- Actual loopback HTTP covers valid/mismatched identity, HTTP401, malformed JSON
  and truncated transfer. HTTP failure prevents validator execution. Both
  owners were interrupted while blocked on an actual partial FIFO read; neither
  produced a successful result or retained a child transport.
- Eight cases execute the actual generated candidate caller command lines,
  including quoted input paths with spaces, network JSON on stdin, inherited
  release identity environment and the retained root password invocation.
  Native source does not alter application settings or user state.
- Targeted release build and warning-denying Clippy passed. Actual Linux build
  used the existing Rust1.94 image at 1CPU/1GiB/no swap and completed in16.22s.
  All owned fixture state was removed; files/logs/stage remain user accessible.

Native source SHA256:
`86976ef60d1ecc61fab3b5388f097d1329c2879ad19b0ed2b8ca250c4c740152`.
The caller activation is now in the canonical source; shell syntax, the285
comparison rerun and the actual installer/storage caller fixture pass. Five
missing/unusable storage-tool cases return before any Docker stop; historical
full-shell releases retain their self-contained storage owner. Installed
helper installation and the affected live callers were subsequently verified by
the release owner, separately from the fixture lane.

## Deployed acceptance

The canonical `install-config-tools` command from immutable source44336f45
installed this exact owner on example.invalid at05:50:23Riga. The existing capped
Linux build completed in1m27s. Installed ELFSHA256 is
`6f555d8b62f9af8b807975a59bafd6832fb3472f78832d3f8a6702c60bb024fd`,
root-owned0755 and readable by the regular operator. A retained copy is at
`/var/backups/arbuzas-deployment-validate-44336f45/native`. All16 Compose
container/image identities and the installed Netdata/config/env helpers remained
unchanged. This was a helper installation, not a service recreation.

- Actual standard validation of Train, Satiksme, qBittorrent/housekeeper and
  Jellyfin passed in42.714s through their real Docker, private filesystem,
  release identity, authenticated local API and public HTTP interfaces.
- Temporarily unpublishing the helper made the first actual Train boundary
  check fail with command-not-found127; aggregate validation failed without
  service activation. The helper was restored immediately after that first
  boundary failure, before the remainder of the17s command completed.
- The retained ab1aab55 working Python callers then passed the same four-service
  standard validation in43.628s. Restoring the exact native executable retained
  a usable rollback and changed no application state.
- The first restored native Train journey reached its public departures read
  and encountered an isolated HTTP502. A separate normal public request then
  returned200 in0.633s with persisted departures. Repeating the complete native
  Train standard journey passed in13.886s at06:04:09Riga, with unchanged
  containers. The502 cause was not established; no retry policy or service
  timeout was changed to conceal it.

The qBittorrent preparation ordering was also repaired before any maintenance
cutover: image/configuration preflight now finishes before stopping its working
containers. Five actual deploy-arm fixture journeys reproduce the frozen443
early-stop failure, prove zero Docker effects for Compose/build/private-config
preflight failures, and prove successful build precedes real preparation and
activation. This is supporting caller proof; the separate native qBittorrent
maintenance replacement still requires its own deployed acceptance.

Live logs under `output/rust-migration/`: `deployment-validate-live-install.log`,
`deployment-validate-live-installed.log`, `deployment-validate-live-standard.log`,
`deployment-validate-live-missing-denial.log`,
`deployment-validate-live-working-prior-callers.log`,
`deployment-validate-live-restored-native.log`,
`deployment-validate-train-502-diagnosis.log`,
`deployment-validate-live-restored-native-recheck.log` and
`root-qbit-ordering-final-caller.log`.

Logs: `output/rust-migration/deployment-validate-mac.log`,
`deployment-validate-linux.log`, `deployment-validate-linux-build.log`.

The substantial Train/Satiksme public hardening and anonymous data-denial owners
remain active first-party migration work. The larger deployment script is not a
blanket platform exception; other active policy is inventoried separately.
