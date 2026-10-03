# Ticket phone bridge verification

The deployed bridge now uses src/ticket_phone_bridge.rs at its existing loop
and health command paths. Release `rust-native-phonebridge-20260930-r1`, exact
clean source `1f97a3ec0254bcb7a8ccf65356779564aa3e3307`, passed the scoped
canonical deployment, real browser/device journey and exact old/native image
rollback. Final natural warm-to-idle cleanup is recorded below.
No fixture connects to the Pixel, reads its ADB keys, or changes a live forward.

The candidate keeps the existing two executable names, UID/GID 1002, upstream
ADB/curl/socat adapters, listening and device ports, health protocol, stable
polling and retry settings, reporting schema and forward cleanup. One ELF
dispatches health through ticket-phone-bridge-health; its loop name remains
ticket-phone-bridge-loop. There is no test-only health subcommand.

## Public command and owned Linux proof

The frozen owners come from commit af78e96f, read without Python bytecode
generation. The regular-user-owned build stage is
/tmp/netdata-native-fixture.HVxS2S; the selected Linux bin builds with cached
Rust 1.94-bookworm, one CPU, one GiB, and -j 1. Logs and JSON receipts live
under output/rust-migration/phonebridge-native-* and are user accessible.

tests/phonebridge_health_e2e.py compares public command exit statuses,
stdout/stderr bytes and actual child adapter calls. It covers CLI/environment
precedence, opaque existing JSON prefix semantics, ASCII/non-ASCII whitespace,
transport/status failure, strict ADB diagnostics and exact forward-list bytes.
Review reproduced a CRLF mismatch: the frozen grep -Fx rejected the expected
line with a trailing CR, while the initial native .lines() accepted it. The
negative control failed for that reason before the owner was changed to split
raw bytes only on LF. It also covers bare CR and malformed peer bytes, plus
Unicode and newline-containing invalid health modes.
All 35 cases and locked release builds pass on macOS and actual Linux after
that repair. Local Clippy with warnings denied passes.

tests/phonebridge_loop_e2e.py invokes both full owners against real owned HTTP
servers, /usr/bin/curl and /usr/bin/socat. Only ADB is doubled. Thirteen
journeys passed on actual Linux: seven complete lifecycle/reporting journeys
have exact event parity; the others compare interrupted held TCP connections,
hung ADB and hung custom health commands. They prove existing-ready startup,
disconnected recovery, failed-forward refusal, stable polling, transient health
recovery, threshold restart, and isolation from failed or slow reporting.

The held-connection negative control exposed a frozen-owner worker/socket left
alive after SIGTERM. The native owner closed the socket and left no running
children in 1.07 seconds. The frozen owner still waited after 1.5 seconds when
ADB or a custom health command hung; native shutdown completed in 0.68 and
0.52 seconds. These are isolated process results, not live phone measurements.
Native reporter credentials pass through curl stdin configuration and are
absent from child argv; a synthetic-token frozen comparison proves the check.

tests/phonebridge_container_e2e.py mounts the candidate at both existing public
paths in the actual configured upstream bridge image
sha256:7ae101f4a808c0d22b1cdbd84123369a8c3a50d8643cb91901e7942f71184c2f.
An owned container runs with UID/GID 1002, read-only root, all capabilities
dropped, no-new-privileges, the existing 128-process limit and bounded resources.
It proves actual fast/strict command execution, real forwarded HTTP bytes,
SIGTERM exit0, restart and reconnect, and SIGKILL transport closure. The
container and its owned files are removed, restoring normal-user ownership.
The complete first launch-to-read journey took 0.530 seconds, restart-to-read
0.440 seconds, and graceful container stop 0.416 seconds in the final fixture.
This is upstream-image ABI/lifecycle proof; the final Dockerfile image and
production phone journey remain separate acceptance layers.

## Scoped production rollout and exact rollback

The immutable release source SHA256 is
`7a7805691c640abddb3dcfd41f9e5e28cfc7eaf1d9f114e3da433d9bc6a24408`.
The actual selected native image is
`sha256:8af5423830fbf2f9912f155c487f62169370ad1e1a6683993a31dae6acd8fbae`.
The loop ELF is 655,808 bytes, root-owned 0755, with SHA256
`97d401dd29219b227c57818fffe0154b014d5d37b6845c6a48d01f6d5fab2bf4`.
The health name is its existing symlink; actual fast and strict commands pass.
Upstream ADB remains 1.0.41/29.0.6-debian. The configured user 1002:1002,
read-only root, dropped capabilities, no-new-privileges, 128-process limit and
16 MiB temporary filesystem remain unchanged. This service has no configured
Compose CPU/memory cap; the strict one-CPU/one-GiB build boundary is separate.

The canonical `deploy --services ticket_phone_bridge --validation-profile
standard --ssh-host example.invalid --ssh-user ropepop` completed in 191.458s.
Source bundling completed at 07:19:50 Riga; generic helper preparation took 99.317s
and the selected image build 66.816s. The image build completed at 07:22:47,
before native activation 07:22:49. Canonical validation passed 07:22:53.
Every one of the 15 unselected services retained its exact container/image,
including 14 other main-project services and the separate VPN. All three ADB
identity files retained their inode/size/UID/GID/0600 mode; only metadata was
read. Mounts, full Tailscale routes and security settings were unchanged.

The exact old receipt restored image
`sha256:7ae101f4a808c0d22b1cdbd84123369a8c3a50d8643cb91901e7942f71184c2f`
in 1.86s. The old container was healthy and its sequential canonical validation
passed in 1.560s. Its actual upstream ADB and both health modes passed. The final
native receipt restored the exact image in 11.61s, including the old held proxy's
normal stop grace, then sequential canonical validation passed in 1.792s.
The final native container is
`7843d86c003fed175340ba6b0f01297cac4a29ad20385b9174da520a8ee3396b`,
started at04:40:01.932637145UTC, healthy with zero restarts. All peer, route,
mount, policy and ADB identity assertions passed through both restorations.
One overlapping read-only validation is retained as an overlap receipt and is
not counted as a warmed or sequential restoration measurement.

## Independent real browser, durable state and phone proof

The existing saved Brave profile reloaded successfully under native, exact old
and final native images, retaining the existing unused ticket and connection.
The sole physical-device operator independently saw the same stream epoch
6009842220 after every reconnect. Final native receipt 04:42:57UTC shows sequence
2046, one client,746 ms frame age, one encoder and zero stale/blank/drop/restart
counts. Browser task screenshots are retained privately; no session, cookies,
ADB identity or phone registration was reset.

One parent-authorized inspection-code request completed under the native image:
`control_code_24da5037-80b3-4b5f-8aa6-9bccb1e7ad16`, requested
04:26:24.785088UTC and completed 04:26:44.050008UTC. The real browser showed the
fresh code/QR and unregistered state. Durable and device receipts acknowledge
the exact picture epoch 6009842220/sequence 1076. The request remains succeeded
with zero duplicate results; phone checkpoint cleanup_pending=false and dark
lease inactive/failures 0 were independently read under native, old and restored
native images. No phone command was replayed for rollback verification.

After the parent closed its task viewer, the 04:45:14UTC receipt had zero relay
video clients and normal healthy_warm/warm_no_viewer state, with the preexisting
warm deadline about 05:12UTC. The natural quiet receipt at 05:15:29 UTC shows healthy_idle/no_active_viewer,
zero retained or warm pages, zero relay clients and desiredActive=false after
relay_viewer_removed. The phone stream is inactive/client_disconnected with no
repair. Independent root health at 05:16:25 UTC confirms capture inactive, zero
encoders/stale captures, expectedFrame=false, inactive brightness/dark leases
with zero failures, cleanup_pending=false and the same terminal request with
zero duplicates. No demand, expiry, session or cleanup action was forced.
The later 05:25:25 UTC health remains idle with zero encoders/stale capture.
Transient Android Content and bounded H264 monitoring-probe processes were
classified separately from capture ownership; their PIDs disappeared. A bounded
census ending at 05:35:52 UTC found no matching capture helper. No process kill
or phone mutation was used to establish quiet.

At one active-client sample the native bridge used 4.652 MiB Docker working
memory, 0.59% CPU and 9 tasks. This is a point sample, not a controlled latency,
peak memory or whole-service performance comparison.

## Cleanup and retained provenance

Both owned bounded Docker event observers expired normally; their exact
PID/start identities and process groups were checked, with no remaining event
children. All 1,136 immutable release bundle files were copied to the canonical
local release directory with matching bytes/modes. The private release.env is
0600 and the old/native rollback receipts and helper remain regular-user-owned
under 0700/0600. The temporary clean clone was removed, latest canonical host
mirror pulled and audit passed clean. Private keys remain restricted exceptions;
non-secret source, metadata and logs are regular-user-accessible. The live and
heavy deployment slots were explicitly released after these checks. Actual
receipts live under `output/rust-migration/phonebridge-native-*`.

After these independent final quiet/process receipts, the two replaced current
loop/health shell files were removed. The existing hardening suite reconstructs
its exact `af78e96f` oracle into owned temporary files; both original source
hashes match that commit. All original hardening cases and the 35 native public
health comparisons pass after retirement. Historical immutable working images
and private exact rollback receipts remain available independently of current
source removal.
