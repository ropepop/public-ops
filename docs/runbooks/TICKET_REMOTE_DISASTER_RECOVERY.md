# Ticket Remote disaster recovery

Ticket Remote has three independent recovery domains:

1. SpacetimeDB stores authoritative membership, desired stream state, reports, commands, and bounded operational history.
2. example.invalid runs the public service, the private Spacetime sidecar, the Pixel bridge, and the tunnel. Its local Ticket state contains only the selected phone backend.
3. The Pixel runs the Ticket capture and control runtime. Its source is the `pixel/` subtree of private `ropepop/ops`; device configuration and secrets remain in the local-first Pixel mirror.

The service has no local production database to restore. Never copy runtime logs, browser sessions, screenshots, control codes, or live database files into a recovery bundle.

## Recovery sources

- Clean ops source: private `ropepop/ops`, including release provenance and the active Compose layout.
- Host configuration and secrets: `infra/example.invalid/host-mirror/`, reconciled with example.invalid through `mirror-audit` before use.
- Pixel source: `pixel/` in private `ropepop/ops`.
- Pixel configuration and secrets: `/home/example/Documents/ops/pixel/.artifacts/host-mirror/`, reconciled before deployment.
- Authoritative application state: `ticket-remote-prod-v3` on Maincloud SpacetimeDB.

## Single recovery entrypoint

Use `tools/ticket/bootstrap.sh` for a repeatable Ticket recovery. Its
default `plan` mode is read-only. `server`, `pixel`, and `all` refuse to make
changes without both explicit targets and `--execute`.

Before probing or changing either target, `preflight`, `server`, and `all`
run `tools/example.invalid/deploy.sh check-local-build`. The active machine must have
a working local Docker engine, Buildx, image export with `--platform`, and
engine API 1.48 or newer. Remote builders are refused. This check builds
nothing and does not contact the server or phone.

```bash
./tools/ticket/bootstrap.sh plan \
  --server-host '<new-vps>' \
  --server-user '<sudo-user>' \
  --server-host-key-sha256 '<verified-SHA256-fingerprint>' \
  --ticket-adb-target '<private-pixel-ip>:5555' \
  --pixel-transport adb \
  --pixel-device '<usb-adb-serial>' \
  --pixel-token-file '<restricted-ticket-phone-token-file>' \
  --pixel-platform-bootstrap \
  --pixel-rootfs-tarball '<reviewed-rootfs-tar>' \
  --pixel-dropbear-artifact-dir '<reviewed-dropbear-dir>' \
  --pixel-tailscale-bundle '<reviewed-tailscale-bundle>'

./tools/ticket/bootstrap.sh preflight \
  --server-host '<new-vps>' \
  --server-user '<sudo-user>' \
  --server-host-key-sha256 '<verified-SHA256-fingerprint>' \
  --ticket-adb-target '<private-pixel-ip>:5555' \
  --pixel-transport adb \
  --pixel-device '<usb-adb-serial>' \
  --pixel-token-file '<restricted-ticket-phone-token-file>' \
  --pixel-platform-bootstrap \
  --pixel-rootfs-tarball '<reviewed-rootfs-tar>' \
  --pixel-dropbear-artifact-dir '<reviewed-dropbear-dir>' \
  --pixel-tailscale-bundle '<reviewed-tailscale-bundle>' \
  --install-server-prerequisites \
  --restore-empty-server

./tools/ticket/bootstrap.sh all --execute \
  --server-host '<new-vps>' \
  --server-user '<sudo-user>' \
  --server-host-key-sha256 '<verified-SHA256-fingerprint>' \
  --ticket-adb-target '<private-pixel-ip>:5555' \
  --pixel-transport adb \
  --pixel-device '<usb-adb-serial>' \
  --pixel-token-file '<restricted-ticket-phone-token-file>' \
  --pixel-platform-bootstrap \
  --pixel-rootfs-tarball '<reviewed-rootfs-tar>' \
  --pixel-dropbear-artifact-dir '<reviewed-dropbear-dir>' \
  --pixel-tailscale-bundle '<reviewed-tailscale-bundle>' \
  --install-server-prerequisites \
  --restore-empty-server \
  --authorize-server-adb-key
```

The wrapper installs the Pixel private SSH/VPN platform and Ticket runtime
first, then the four direct Ticket server components plus the Train/OIDC app
and tunnel that issue Ticket's live service identity, so full server validation
can reach a ready phone and OIDC issuer. It can install the base Docker/Compose
packages on a Debian/Ubuntu VPS only when its already-configured apt repositories
expose `docker.io` and either `docker-compose-v2` or `docker-compose-plugin`.
Package and OS support are checked before `apt-get update` or any package
mutation; the wrapper neither runs a convenience installer nor silently adds a
third-party repository. It can restore the local host mirror only when the
target configuration trees are empty. An
existing non-empty host always goes through the ordinary mirror audit and is
never overwritten as a “clean” target.

Server recovery always uses the exact-file `ticket-recovery` mirror profile and
a persistent per-target baseline under `state/ticket-bootstrap/server-mirrors/`.
That profile contains only Ticket, its phone bridge, and the Train/OIDC
dependency. On the first use against a nonempty host, the wrapper audits the
authoritative full mirror before creating the narrow baseline. Later recovery
runs keep using the narrow baseline, so unrelated service drift cannot be
reported or overwritten by Ticket recovery.

Each bootstrap deploy has an explicit unique release ID. If the host had no
current release before the attempt and that first deploy fails, the wrapper
removes only the six selected recovery containers and removes `/etc/example.invalid/current`
only when it still points to that exact failed release. The failed release
directory is retained for diagnosis. If a release already existed, or the
current link points anywhere else, this cleanup does not run.

SSH host identity is strict. The default path requires the host to already be
present in the operator's `known_hosts`. For a genuinely new VPS, obtain its
SHA-256 host-key fingerprint through an independently trusted provider console
and pass `--server-host-key-sha256`; the wrapper accepts the scanned key only
when the fingerprint matches exactly and keeps that key in a temporary file.
It never silently uses trust-on-first-use.

No credentials are stored in the wrapper or passed as command-line values.
The server mirror and Pixel service token remain local, restricted files. A
different token already on a Pixel is rejected unless the operator explicitly
adds `--replace-pixel-token`. ViVi credentials are owned by the private
admin/Spacetime flow and are not read or staged by recovery bootstrap. The
optional ADB-key step adds only the mirrored public key to Android after proving
that it corresponds to the mirrored ADB private key; it does not expose ADB or
configure networking. The server ADB
target must be an RFC1918, CGNAT/Tailscale, or loopback address. Public ADB is
rejected unless the operator uses the prominently unsafe
`--allow-nonprivate-adb-target` override for a separately protected hostname.

A “clean Pixel” here means a reviewed rooted device that is reachable over USB
ADB, has ViVi installed from an approved source, and has either the intended
signed-in ticket or the known existing-account login surface. It also needs a
reviewed private/Tailscale route design and address for the VPS. The script does
not unlock/root Android or install ViVi from a mirror. It
can restore the reviewed private SSH/VPN runtime and use the bounded existing
ViVi login-recovery path, but it does not create a ViVi account or bypass an
account/device-link attention state. The private route itself remains an
external prerequisite: the reviewed Tailscale artifacts and auth input can be
restored, but tailnet policy, device approval, and the final VPS-to-Pixel route
must already be valid. A “clean VPS” means a supported Linux
host with SSH and either root login or passwordless sudo. The Cloudflare,
Spacetime, ADB, and Ticket credentials must already exist in the restored local
mirror. The existing `ticket-remote-prod-v3` database remains the authoritative
application state; this recovery does not create a second production database.
The Ticket service is not fully standalone: `https://vilciens.kontrole.info/oidc`
must remain the configured live issuer. Clean-host recovery therefore includes
`train_bot` and `train_tunnel`, but DNS/Cloudflare routing and the issuer's
authoritative external availability are still required and are checked after
deployment.

## Host recovery

1. Provision a Linux host with Docker Compose, SSH access, and the `example.invalid` DNS/Tailscale routing expected by the root runbook.
2. Clone the private ops repository at a verified clean commit.
3. Restore the local-first host mirror, then run `mirror-audit`. Resolve any conflict instead of overwriting a newer host copy.
4. Confirm the Android ADB key, Ticket sidecar signing key, sidecar write token, auth settings, and tunnel credentials exist with restricted permissions.
5. Deploy and validate:

```bash
./tools/example.invalid/deploy.sh deploy \
  --services ticket_phone_bridge,ticket_remote_spacetime_sidecar,ticket_remote,ticket_remote_tunnel \
  --validation-profile full \
  --ssh-host example.invalid \
  --ssh-user ropepop
```

6. Verify the public page, protected health boundary, direct bridge health, non-root/read-only containers, release provenance, authenticated stream, and one control-code round trip.

The single recovery entrypoint performs steps 3-5 for the Ticket runtime and
its Train/OIDC dependency and runs the deployer's full server validation. It
also verifies that Android persisted the Ticket service-enable toggle and that
the boot receiver is registered, but it does not reboot the user's phone.

Installation/health completion is not the final product acceptance. Using the
preserved authenticated session under the root browser policy, run two consecutive real control-code
requests. For each request, prove that the browser paints the post-marker frozen
frame, the visible close button returns to the live raw ticket, no request stays
queued, and Pixel cleanup agrees with the Spacetime rows. Then reboot the phone
once and prove the public stream and a final control-code request again. The
current repair task performs this live acceptance separately; the clean-target
script deliberately does not automate or claim browser-authenticated proof.

If a new release fails, use the deployment script's named rollback path. Do not manually rebuild a mixed release in `/etc/example.invalid/current`.

## Pixel recovery

1. Prepare a reviewed rooted Pixel with ViVi installed and the expected Android security settings.
2. Clone `ropepop/ops` at the saved recovery commit and use its `pixel/` subtree.
3. Pull or restore the Pixel local-first mirror and audit it before pushing.
4. Deploy the orchestrator with the standard profile:

```bash
cd /home/example/Documents/ops/pixel
bash pixel/tools/redeploy.sh \
  --device '<reviewed-device-serial>' \
  --scope orchestrator \
  --profile standard \
  --mode auto
```

5. Confirm the installed action result reports the expected clean commit, then verify idle health, H.264 availability, portrait lock, a live stream, and cleanup after the final viewer leaves.
6. Add the reviewed device as a configured Ticket backend before attempting a cutover. Do not reuse the primary device identity for a standby.

APK signing and any signing-key migration are owned by the Pixel repository and Pixel deployment process. A host-side Ticket Remote deploy cannot complete that migration. Before a Pixel signing cutover, preserve a recoverable key backup and prove the intended in-place upgrade or reviewed reinstall path on the device.

For a truly clean device, pass `--pixel-platform-bootstrap` and the reviewed
rootfs, Dropbear, and Tailscale artifacts. The wrapper first uses the canonical
`pixel/redeploy.sh --scope platform --mode force-bootstrap` path with the
restricted platform inputs from the Pixel mirror. It then calls the canonical
Pixel deployer with `redeploy_component ticket_screen`. That second step
installs the current orchestrator APK when missing, restores the restricted
phone service token, syncs the bundled rooted Ticket assets, starts the Ticket
runtime, and runs component health. ViVi credentials come only through the
private owner admin flow; clean-device bootstrap does not stage a login file.
On an already
provisioned device whose private SSH/VPN runtime is present, omit
`--pixel-platform-bootstrap` for the narrower Ticket-only repair.

## Current availability and resilience limit

Only one physical Pixel and one production host are currently available. This is a recovery design, not high availability: source, configuration, and authoritative state are recoverable, but there is no automatic failover without a second reviewed Pixel and a second host. A standby is considered ready only after it independently passes the same deploy, stream, control-code, cleanup, and browser checks as the primary.

Run a read-only recovery inventory review after every signing-key, tunnel, auth, device, or deployment-layout change. Run an actual standby drill only when the additional hardware exists and the user explicitly approves the cutover.
