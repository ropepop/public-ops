# Tiny VLESS / 3X-UI

This directory is the reproducible source for the existing 3X-UI/Xray Compose
project on example.invalid. The project deliberately remains separate from the
main `example.invalid` Compose project so its database, client identities, listeners,
and runtime naming do not change. It is no longer separately operated:
`tools/example.invalid/deploy.sh` owns it through the first-class `tiny_vless` service
selector, the same local-first mirror, and the same validation and rollback
umbrella used by the other services.

## Ownership and paths

- Source: `infra/example.invalid/tiny-vless/`
- Canonical environment: `/etc/example.invalid/env/tiny-vless.env`
- Canonical certificates, keys, and capability:
  `/etc/example.invalid/secrets/tiny-vless/`
- Live SQLite database: `/opt/tiny-vless/db`
- SQLite-safe backups: `/srv/example.invalid/tiny-vless/backups`

The environment and secret paths are covered by the existing local-first host
mirror. The database is persistent application state; never place it in the
plaintext mirror or a release bundle.

Pull, compare, and apply configuration through the existing umbrella:

```bash
./tools/example.invalid/deploy.sh mirror-pull --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh mirror-audit --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh deploy-config --ssh-host example.invalid --ssh-user ropepop
```

Use `mirror-push` only for an intentional reviewed sync that should not restart
anything. `deploy-config` recognizes changes below the tiny-VLESS environment
and secret paths and selects only `tiny_vless`.

Deploy or validate the external project explicitly:

```bash
./tools/example.invalid/deploy.sh deploy --services tiny_vless --validation-profile standard --ssh-host example.invalid --ssh-user ropepop
./tools/example.invalid/deploy.sh validate --services tiny_vless --validation-profile standard --ssh-host example.invalid --ssh-user ropepop
```

An unscoped deploy includes tiny-VLESS health checks, but does not restart the
VPN. A source rollout or recreation requires `--services tiny_vless`, so an
unrelated application release cannot interrupt connected clients.

The native manager and host policy own deployment and recovery. Focused tests
are `tests/manager_e2e.py`, `manager_cache_e2e.py`, `manager_caller_e2e.py`
and `kernel_e2e.sh`; inspect their required arguments before running. The manager
fixture requires a marked disposable Linux container and current Go release artifacts, never
the real host's SQLite or firewall. The policy installs before its launchers;
rollback restores launchers first. Files are closed before atomic publication.
The cache fixture also takes the native preparation helper and full deployment
script, with the public Go producer context staged at `/fixture/go-release`.
The current-source contract builds both native programs into each release's
`generated/native/` directory before a manager action. The managed timer and
firewall launchers share one policy program at
`/usr/local/libexec/tiny-vless-host-policy`; the manager snapshots and restores
that program together with the launchers. Its existing lock and database paths
stay unchanged. Supported rollback targets must contain the current Go source
and its matching native pair, source receipt and binary receipt. The full
rollback command checks that target before changing permissions, the current
release pointer or services. Unsupported historical targets fail before effects;
retained release files and data remain preserved.

## Go development and deployment

The manager and policy source is in `tools/example.invalid/go/cmd/tiny-vless-manager`
and `tiny-vless-host-policy`, using the existing ops Go module and pinned pure-Go
SQLite backup driver. The existing Go Makefile builds native development programs
and static Linux AMD64 release programs on the active Mac or cloud machine.
The server validates the existing source/binary receipts, installs and runs them;
it does not compile. The existing six manager actions, timer/firewall launchers,
pending rollback record and separate VPN project remain unchanged. Native AMD64
process/publication and fresh-namespace tc/firewall checks are covered by the
current manager and kernel fixtures under `tests/`. Current Go restore, database
and firewall recovery must pass in isolation before deployment. Source and
receipts on the chosen recovery release must be verified before live rollout.
Historical build inputs remain preserved as evidence in [the pre-retirement source](https://github.com/ropepop/ops/tree/ce958b2b72aadb4148ac699b3076d40db7b95d05/infra/example.invalid/tiny-vless/rust)
; ordinary checks and supported rollback do not execute those retired inputs.

## Security image builds

The normal local image producer derives the exact deployed 3X-UI 3.8.5 image,
rebuilds that same panel source with Go 1.27.3, and replaces Xray with the
checksum-verified official 26.10.21 executable. Its locked frontend builds with
patched Node 26.12.1. The vendor startup script, sidecars, geodata, database
format and persistent paths remain in the pinned base; `DockerInit.sh` is not
rerun. Each completed image has its own release tag under
`example.invalid/tiny-vless-3.8.5-go1.27.3-xray26.10.21`, with the normal source,
archive and image-ID checks. Only an explicit `tiny_vless` selection builds or
recreates it. The manager renders that one image tag while staging its existing
Compose file; the public source fingerprint remains independent of release IDs.

Before activation, test the running configuration with the patched Xray, then
complete the existing database/profile and tunnel checks. Subsequent unrelated
full deployments validate the VPN through its retained release owner. Explicit
rollback uses an admitted current Go recovery target and its exact image. After rolling
back to a legacy vendor image, run the targeted `tiny_vless` security deployment
again before a new-source unscoped deployment; an early read-only check rejects
that case before host changes and prints the repair command.

New native image releases require the canonical environment, secrets and legacy
links to exist already. Their `adopt` action only checks that state and preserves
all current managed files until `deploy` captures its rollback snapshot. First
or partial migrations stop before configuration changes; run the retained
release's admitted `adopt` owner first. That migration remains separate until it
can share the deployment transaction.

After recreation, deployment waits briefly for the private subscription GET to
become available. It retries only connection, timeout, empty-reply and receive
failures, then runs every existing status, body, header and concealment check.
Invalid responses and permanent failures still stop deployment and use rollback.

## Host integrations

A clean target needs Docker with the Compose plugin, Python 3, SQLite tooling,
Nginx, Tailscale, the host firewall tooling, `iproute2` traffic control, SSH,
and passwordless operator `sudo`. The required public TCP and UDP listeners
must be available.

The targeted deployment manages the project and its host dependencies as one
unit:

- the private Tailscale panel route and HTTPS subscription publication;
- the public Nginx subscription gateway on TCP port 18081;
- the boot-persistent VPN abuse firewall policy; and
- the recurring 100 Mbps bandwidth limiter, which must reattach to the
  container's current host interface after every recreation. Both directions
  use a 2 MiB token bucket with the existing 50 ms queue ceiling so QUIC/GSO
  microbursts are absorbed without raising the sustained cap. The two-minute
  repair run is a no-op while both live attachments already match, so it does
  not flush queues or interrupt a healthy tunnel.

Tailscale changes are made against the complete Serve/Funnel configuration and
must preserve every unrelated route. The public Nginx listener is plain HTTP
and has no TLS. Its random capability prevents practical blind guessing, but
does not provide confidentiality, integrity, or server authentication against
an on-path observer.

## Mobility profiles

The mobility expansion keeps the original VLESS/REALITY/TCP inbound and client
unchanged. Three independent mobility clients reuse the original
subscription identifier through 3X-UI's inbound-add path:

- Hysteria2 with conservative QUIC timing on dedicated public UDP port
  `8447`;
- WireGuard with endpoint roaming;
- VLESS XHTTP over HTTP/2/REALITY as a fast-recovery control on dedicated TCP
  port `18448`.

A fifth, distinctly named profile provides Karing/sing-box compatibility.
It is a separate VLESS/TCP/REALITY/Vision inbound on TCP 8446 with an explicit
REALITY minimum-client version of 1.8.1. It reuses the same subscription but
has independent client and REALITY credentials, so the original profile stays
unchanged and retains Xray's newer default compatibility floor.

The Compose resource ceiling is 1.5 CPUs across both host CPUs, which is 75%
of this two-CPU VPS. Memory and PID limits remain unchanged.

## Plain-HTTP clearnet subscription endpoint

`clearnet-sub/` defines a separate, capability-addressed HTTP gateway for
3X-UI subscriptions. It uses the host's otherwise-idle Nginx,
binds only to the VPS public IPv4 address on TCP port 18081, and adds no TLS,
container or daemon. The external namespace contains an independent 256-bit
random value and deliberately does not expose 3X-UI's native route. Unknown
paths, query strings, encoded paths, weak/custom subscription identifiers, and
unsupported methods all receive a generic `404` response. Access logging is
disabled, secret-bearing upstream headers are removed, buffering and caching
are disabled, and small per-address/global request limits protect the listener
from blind enumeration.

The gateway is paired with 3X-UI's three publication URI settings. 3X-UI
appends each generated subscription identifier to the managed raw, JSON, or
Clash base. New normal 16-character IDs and backend-generated UUIDv4 IDs work
without another Nginx edit. Adding, removing, or changing profiles under an
existing ID appears on the next refresh because every request is generated
live by 3X-UI. JSON and Clash routes are pre-wired but stay unavailable until
their existing 3X-UI enable switches are deliberately turned on and the panel
is restarted. The original exact HTTP address remains a permanent alias for
the subscription that existed when pairing was installed.

3X-UI supports only one advertised URI per format, so its copy and QR actions
show the clearnet gateway after pairing. The older Tailscale Funnel HTTPS route
continues to work, but 3X-UI cannot advertise both raw addresses at once. The
native `subPath`, `subJsonPath`, and `subClashPath` remain unchanged so the
existing HTTPS route and the gateway share the same live generators.

The rendered Nginx configuration and capability stay root-only on the host.
Repository files contain placeholders only. The installer preserves an existing
capability unless `--rotate` is explicitly supplied, verifies that all enabled
profiles in the legacy subscription are present, compares both public routes
to the loopback feed, and rolls back Nginx plus the three publication settings
if validation fails. Before the first settings update it makes a consistent,
integrity-checked, root-only SQLite backup. Nginx is capped at 10% of one CPU,
64 MiB RAM, and 32 tasks; its observed idle footprint is much lower.

This endpoint intentionally has **no transport encryption or server
authentication**. The random path prevents practical blind guessing, but it
does not protect against a train Wi-Fi provider, ISP, or other on-path observer:
they can read and replay the path, read every profile, and modify the response.
Use the existing Tailscale Funnel HTTPS subscription whenever confidentiality
or integrity matters.

Install by copying the two safe template files to a temporary host location,
then run `tools/example.invalid/configure_tiny_vless_clearnet_sub.py` as root with
`--template` and `--limits`. The helper emits only fixed validation fields; it
never prints either subscription address, either token, or profile content.

The Hysteria2 profile uses a locally generated, certificate-pinned self-signed
certificate. A client must honor the pin carried by the share
profile; do not disable certificate verification as a workaround.

Hysteria2 is published only on dedicated UDP `8447`, and the separate HTTP/2
recovery profile is published on dedicated TCP `18448`. The VPN project does
not publish TCP or UDP `443`; unrelated Tailscale HTTPS publication remains
unchanged. Do not add port hopping. Treat each database inbound and its matching
Docker publication as one recovery unit.

Run the guarded server-side mutation from this checkout by streaming
`tools/example.invalid/configure_tiny_vless_mobility.py` to root on example.invalid. The
script prints only sanitized counts and preservation hashes; it never prints
profile links or credentials.

`tools/example.invalid/configure_tiny_vless_karing_compat.py` stages the Karing profile
disabled, verifies the dedicated Docker port, then enables it only after the
runtime configuration contains the explicit compatibility floor. It applies
the same original-profile fingerprint guards and secret-free output policy.

`tools/example.invalid/test_tiny_vless_mobility.py` performs secret-safe client-side
checks with an Xray binary matching the server. The five-profile suite checks
the original profile, the three mobility profiles, and the Karing compatibility
profile through real tunnels. Passing `--karing-core` adds the decisive check
through Karing's modified sing-box core, which must pass both configuration
validation and a live tunnel without a REALITY verification failure.

Supply private links only through stdin or a file with mode `0600`; never put a
subscription URL or share link on the command line. A complete acceptance run
requires every Xray configuration and tunnel check, the Karing configuration
and tunnel check, and the final suite result to pass. The script writes only
fixed profile labels and pass/fail results. It can also simulate a changed UDP
source port during a live stream. Treat that simulation as a laboratory check;
the final mobility acceptance test is still the real iPhone on train Wi-Fi
while the train changes providers.

The September 30 migration proved all five Xray tunnels and a live manager
rollback. Its Karing-core tunnel failed before the migration; passing its
configuration check did not close that failure. A successful Karing tunnel and
the real iPhone train-Wi-Fi journey remain separate acceptance gaps until
freshly verified. Historical receipts are recoverable from Git.

## iPhone mobility checks

The wired Mac acceptance does not prove cellular or train-Wi-Fi reachability.
Select the Hysteria UDP `8447` profile manually, then use the HTTP/2 TCP `18448`
profile as the recovery control. Never use an automatic selector. Test these
underlays in order:

1. known-good Wi-Fi;
2. direct cellular with Wi-Fi disabled; and
3. train Wi-Fi after completing its captive portal, then enabling Airplane
   Mode and re-enabling Wi-Fi so iOS cannot silently fall back to cellular.

For each network/profile cell, connect at T+0, open an IP-literal HTTPS target
at T+20, open the matching hostname HTTPS target at T+30, transfer an exact
1 MiB from the same test destination at T+40, refresh the affected app at T+50,
and disconnect at T+70. Interpret each cell consistently:

- Hysteria fails while the TCP recovery profile works: the underlay likely
  filters or degrades UDP `8447`;
- both profiles fail: check the underlay, client VPN engine, and server
  reachability separately;
- handshake advances but IP-literal and hostname HTTPS differ: client DNS or
  routing;
- small HTTPS succeeds but the 1 MiB transfer stalls: loss, MTU, or shaping;
- the tunnel tests pass but the app fails: iOS TUN, Network Extension, or
  app-specific routing.

If Hysteria fails, immediately test the TCP `18448` recovery profile on the same
underlay, retry Hysteria once, and repeat in a second client where supported.
The iPhone result remains pending until these cells are run on the actual
networks.

## Manual read-only inspection

Use the umbrella for routine work. For emergency read-only inspection of the
separate project, keep its existing project name and canonical environment:

```bash
ssh example.invalid 'cd /opt/tiny-vless && docker compose --project-name tiny-vless --env-file /etc/example.invalid/env/tiny-vless.env -f docker-compose.yml ps'
```

Do not run a manual `up`, create a second project name, or substitute a new
database. Use the targeted deploy command for a managed recreation.

## Recovery and rollback

Identity preservation is the default recovery policy. Before a
state-sensitive targeted rollout, create a consistent SQLite backup and retain
the matched mirrored environment and secret set. If the rollout fails, restore
that matched set together with the previous project and host-integration
state, then validate before returning the VPN to use.

For Hysteria recovery, its database inbound and Compose UDP publication are one
matched state. Never restore only one side. The current matched state is UDP
`8447`. The HTTP/2 recovery inbound and its TCP `18448` publication must
likewise be restored together before reconnect testing.

For a move to another VPS, restore the same database, environment,
certificate/key material, and capability before the targeted deployment
recreates the external project. The deployment must then restore the Nginx
publication, Tailscale routes, firewall, and limiter without disturbing other
host routes or services. This keeps existing subscriptions, clients, profile
credentials, and certificate pins intact.

A fresh reroll is not a restore. It is appropriate only when deliberately
abandoning the previous VPN identity, and requires explicit approval plus a
client migration plan.

## Verification checklist

Do not report a deployment or restore as complete until all of these checks
pass with secret-free output:

- the separate Compose project is healthy and stable, with its expected
  resource limits;
- the SQLite database passes integrity checks and contains the expected
  enabled protocol classes and counts;
- the original profile remains present and a real tunnel check still passes;
- each intended additional profile appears once and its supported tunnel check
  passes;
- the private subscription generator and public port-18081 alias return matching
  content for the private capability;
- unknown public paths, query strings, and unsupported methods remain generic
  failures;
- the private panel and intended TCP/UDP listeners are reachable only in their
  documented scopes;
- unrelated Tailscale Serve/Funnel routes are byte-for-byte unchanged;
- the firewall rules are active and will return after reboot;
- the traffic limiter is attached to the current container interface, not a
  stale interface from an earlier container; and
- the local mirror audits clean after the host has been reconciled.

Never print subscription addresses, profile links, UUIDs, keys, capabilities,
database rows, or private configuration values while running these checks.
