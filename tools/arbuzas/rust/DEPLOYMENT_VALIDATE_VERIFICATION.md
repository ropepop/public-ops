# Native operator verification

The Go package supplies all eight installed configuration programs, Docker cleanup,
local release source/rollback commands, host mirror, local release cleanup, Netdata,
MeshCentral renewal, the phone bridge and qBittorrent runtime checks.
The `rust/tests` directory retains the existing process fixtures and historical
comparisons; it contains no active operator Rust package. Tiny-VLESS uses its
separate current Go producer.
Use the shared [deployment runbook](../../../docs/runbooks/KITTY_GRATION_DOCKER.md)
for production operations. This reference describes repeatable checks and their
limits; it is not a claim about the currently installed release.

## Select checks by the changed owner

From the repository root, the normal infrastructure gate is:

```sh
bash tools/cloud/check.sh infra
```

Documentation-only edits need documentation checks. Prepare dependencies only
when the selected checks need them. The following focused fixtures supplement
the infrastructure gate; their source defines required arguments and platform
prerequisites. Frozen comparisons recover their original owner from Git, so
retain history or supply the fixture's documented oracle argument.

Build the local Go operators and their Linux artifacts:

```sh
make -C tools/example.invalid/go build build-linux
```

The active machine cross-compiles with Go1.26.10, CGO disabled and Linux/amd64v1.
The finite source archive, pinned Make/producer recipe and exact executable hashes
own the installed-tool receipt. Its first line is `toolchain go1.26.10`; older
`image` receipts are ordinary cache misses. The remaining 11 lines and eight-tool
order are unchanged. The receiver checks each ELF, root ownership/mode and hash,
then runs all eight help commands before publishing; standalone installation does
not require a compiler image or Docker admission container.

The standalone phone bridge image prepares its Go payload before Docker:

```sh
make -C tools/example.invalid/go image-phone-bridge
```

The ordinary release producer performs the same native compilation from its
staged public source. The phone bridge image copies its ready executable; the
server and image builder do not compile these Go programs. Phone bridge packages,
user 1002, health alias and runtime paths remain unchanged. Its official Bookworm
Slim multiarchitecture base is pinned. qBittorrent uses the verified file package
with its pinned upstream runtime described in the
[qBittorrent runbook](../../../docs/runbooks/QBITTORRENT_TAILSCALE.md).

| Owner | Focused checks under `tools/example.invalid/` |
| --- | --- |
| Deployment platform / admission / selectors | `rust/tests/deployment_validate_e2e.py`, `deployment_platform_e2e.py`, `deployment_pure_policy_e2e.py`, `deployment_service_plan_e2e.py` |
| Upload receipt and finalizer | `rust/tests/deployment_upload_e2e.py` |
| Configuration | `rust/tests/config_e2e.py`, `config_policy_e2e.py`, `config_deploy_e2e.sh` |
| Release environment / source archive | `rust/tests/release_env_e2e.py`, `release_source_e2e.py` |
| Archive / upload owner | `rust/tests/deployment_archive_e2e.py`, `test_deployment_failure_propagation.py`, `rust/tests/release_upload_owner_e2e.py` |
| Bundle publisher / cleanup guard | `rust/tests/public_bundle_runtime_e2e.py`, `public_bundle_lock_e2e.py`, `public_bundle_cleanup_e2e.py` |
| Compose rollback | `test_compose_rollback.py`, `test_compose_rollback_live.py` |
| Docker cleanup | `test_arbuzas_docker_gc.sh`, `rust/tests/docker_gc_e2e.py`, `docker_gc_live.sh`, `docker_gc_retained_bind_live.sh` |
| Host mirror | `test_host_mirror_secret_policy.sh`, `rust/tests/host_mirror_journeys.py`, `rust/tests/host_mirror_ssh.py` |
| Jellyfin | `rust/tests/jellyfin_e2e.py`, `jellyfin_upstream_e2e.sh` |
| MeshCentral | `rust/tests/meshcentral_cert_e2e.py`, `meshcentral_deploy_e2e.py`, `meshcentral_validate_e2e.py` |
| Netdata | `rust/tests/netdata_e2e.py`, `netdata_linux_e2e.py`, `netdata_deploy_e2e.sh` |
| Phone bridge | `rust/tests/phonebridge_health_e2e.py`, `phonebridge_loop_e2e.py`, `phonebridge_container_e2e.py` |
| qBittorrent runtime / storage | `rust/tests/qbittorrent_runtime_e2e.py`, `qbittorrent_entrypoint_e2e.py`, `qbittorrent_storage_e2e.py` |
| Tailscale routes | `rust/tests/tailscale_route_e2e.py`, `tailscale_route_deploy_e2e.sh` |
| Private-log inventory | [Operational logging](../../../workloads/operational-logging/README.md) |

Useful explicit invocations:

```sh
python3 tools/example.invalid/rust/tests/deployment_service_plan_e2e.py --native tools/example.invalid/go/bin/arbuzas-deployment-validate-native
python3 tools/example.invalid/rust/tests/deployment_pure_policy_e2e.py tools/example.invalid/go/bin/arbuzas-deployment-validate-native
python3 tools/example.invalid/rust/tests/deployment_upload_e2e.py tools/example.invalid/go/bin/arbuzas-deployment-validate-native --deploy tools/example.invalid/deploy.sh
python3 -B tools/example.invalid/rust/tests/public_validate_e2e.py tools/example.invalid/go/bin/arbuzas-public-validate-native
bash tools/cloud/setup.sh infra
# The real product/database journeys also need their current workload dependencies.
bash tools/cloud/setup.sh train
bash tools/cloud/setup.sh satiksme
source tools/cloud/env.sh
"$CLOUD_PYTHON_ENV/bin/python3" -B tools/example.invalid/test_train_public_transport.py
"$CLOUD_PYTHON_ENV/bin/python3" -B tools/example.invalid/rust/tests/public_validate_product_e2e.py tools/example.invalid/go/bin/arbuzas-public-validate-native train
"$CLOUD_PYTHON_ENV/bin/python3" -B tools/example.invalid/rust/tests/public_validate_product_e2e.py tools/example.invalid/go/bin/arbuzas-public-validate-native satiksme
python3 tools/example.invalid/rust/tests/public_bundle_cleanup_e2e.py tools/example.invalid/go/bin/arbuzas-deployment-validate-native --deploy tools/example.invalid/deploy.sh --locked
```

The Satiksme product and bundle-lock journeys use the current Go runtime and
canonical TypeScript module with disposable state. Historical checker assertions
and the older Go client remain independent references; no Rust compiler is needed.

Live-Docker, real-SSH and Linux root/mount-namespace fixtures require explicitly
owned disposable containers, mounts and state. Never run fixed-path entrypoint,
storage, certificate or bootstrap fixtures against the host's real state.
Jellyfin's pinned-image first-use fixture needs real disk space (at least 2 GiB),
not a small tmpfs. The retained-bind Docker fixture takes a native executable
and an existing external image; it must protect that image and bind source.
Phone bridge fixtures use synthetic peers and do not establish a physical phone
action. A denied sandbox/platform prerequisite is an omitted check, not a pass.

## Contracts to retain

- Save each service's exact image, resolved Compose configuration and source
  before stopping it. Different services can use different releases. A retained
  model may replace a missing original source directory only when the full
  configuration hash matches and fixed binds stay outside the release. Preserve
  immutable image digests; resolve and verify the image before accepting one.
- Cleanup must finish inspection before effects. Protect current and rollback
  releases, every container-owned image/source/bind, the seven-day image grace
  and newest ten image families. Unknown ownership or a stopped-container bind
  fails closed. Fixture success is not authorization for broad production cleanup.
- Uploads validate length and SHA-256 before SSH and preflight the five-argument
  finalizer before writing. Private directories/files stay 0700/0600, with no
  symlink target. Cancellation after rename may have completed the effect:
  read back before retrying. Atomic rename is not a power-loss guarantee.
- Mirror baselines advance only for acknowledged remote writes. After lost
  acknowledgement, compare readback before replay. Pulls stage files and their
  baseline together and use one Linux/macOS directory exchange; interruption
  leaves the old or new complete snapshot. SIGKILL can leave private ignored
  staging. The publication fixtures need both platforms; run permission-denial
  cases as a regular user. Atomic exchange is not a power-loss guarantee.
- Configuration writes preserve valid prior content and publish atomically per
  file. qBittorrent's two files and Netdata's multiple entrypoints are not one
  transaction; interruption may leave completed and unchanged files mixed.
  Retry through the same owner. Preserve restricted snapshots; copy a Netdata
  rollback snapshot before using a restore that consumes it.
- Release environment updates own only the four UID/GID keys and preserve
  permissions/ownership. Final symlinks are rejected. Release hashing uses
  included paths and content, not metadata; fast mode hashes its selected
  overlay, not the whole final tree. Neither path claims power-loss durability.
- MeshCentral certificate updates use paired rollback when the second rename
  fails and act only on the exact owned container. SIGKILL may leave the lock;
  there is no automatic stale-lock recovery. A not-due renewal check does not
  prove fresh certificate issuance or signed-in management.
- Tailscale updates preserve peer Serve configuration and remove only owned
  routes. Never blindly replay an uncertain route operation.
- Public validation never retries a sent POST or OPTIONS. Setup timeout permits
  retry only when no outbound HTTP occurred, including redirects.
  GET/HEAD retain at most two failed wire attempts. The local SpacetimeDB 2.6
  probe's `WHERE 1=0` rejection is distinct from Maincloud behavior.
- Public bundle maintenance uses the publisher's persistent guard and preserves
  the active version and paths outside its admitted root. It runs in full
  validation-only maintenance, not standard/fast/rollback. Ordinary interruption
  and residual retry were checked; exhaustive syscall/race injection was not.
- Fresh-host SSH/mirror bootstrap and all possible signal/power-loss boundaries
  have not been established by the old migration fixtures. Report the actual
  checks performed for a change rather than inheriting historical acceptance.

The qBittorrent fresh-volume limit remains in its
[storage owner](../../../infra/example.invalid/qbittorrent/README.md); VPN client/device
acceptance remains in [Tiny-VLESS](../../../infra/example.invalid/tiny-vless/README.md).
Historical migration receipts are recoverable from Git.

The optional-owner preparation includes a disposable Linux Netdata configured-page,
permission and interrupted-write proof, and Mesh renewal/error/CID cleanup with
an actual second-publication permission refusal followed by successful recovery.
That Mesh refusal is distinct from the original bind-mount EBUSY fixture; no
privileged or host-mounted environment was used. Retained installed Linux Rust
executables are behavior comparisons, not fresh source-bound Rust rebuilds.
Phone's real transport/lifetime preparation passed on native Linux ARM64 with
synthetic peers; AMD64 runtime and physical-device acceptance remain separate.
