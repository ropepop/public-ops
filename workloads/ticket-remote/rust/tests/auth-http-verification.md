# Native authentication HTTP compatibility

Local component proof, 2026-09-29. This is not production/browser/device acceptance.

`auth_http_journeys.py` drives actual listening processes with real HTTP, cookies,
RS256 signatures, the unchanged Go identity fixture, and disposable issuer/state
peers. No live credential, database, phone, browser profile, or external issuer is
used. The Go baseline is the unchanged service executable built for the migration;
its retained implementation remains the canonical production entrypoint.

The native `auth_http_probe` listener calls the actual `App`, `auth_routes`, auth,
config, invitation limiter, and sidecar adapter. It supplies no replacement
business logic. The same fixture can run against the complete native executable
when that entrypoint is ready.

Validated command:

```sh
cargo build --locked --manifest-path workloads/ticket-remote/rust/Cargo.toml --example auth_http_probe -j1
python3 workloads/ticket-remote/rust/tests/auth_http_journeys.py \
  /tmp/ticket-go-contract-baseline \
  workloads/ticket-remote/rust/target/debug/examples/auth_http_probe
```

Both processes passed 78 HTTP checks:

- PKCE state, challenge and verifier, issuer/client/redirect parameters, private
  flow-cookie attributes, and successful authorization-code exchange.
- Browser session creation, membership and direct database-token responses,
  persisted auth/session cookies after process restart, and logout followed by
  rejected session access. Logout preserves the browser session ID.
- Rejected methods, anonymous access, mismatched state, provider rejection,
  malformed/oversized provider JSON, malformed/oversized auth payload, invalid
  scalar types, invalid identity, missing membership and unavailable state.
- Encoded callback-path rejection, external redirect rejection, invitation query
  removal, stable query ordering, relative/dot-segment/escaped/Unicode paths,
  malformed escapes, fragment preservation and the empty-query contract.
- Valid provider JSON followed by a delayed response tail is consumed immediately,
  preserving the original streaming decoder boundary. The native draft originally
  waited for the tail and failed the fixture; the corrected reader passed.
- Go string-object behavior: case-insensitive field names, null preservation,
  ordered duplicates and rejected wrong scalar types.
- Rejected invitation redemption creates no member cookie; a trial session yields
  a guest-scoped token, then successful registration yields a member cookie and
  clears invitation/trial cookies. Durable redemption inputs are inspected.
- Invitation attempt limits reject the eleventh distinct candidate, preserve
  existing flow cookies on rejection, return Retry-After, and accept a remembered
  valid code. Forged forwarded IPs from an untrusted direct peer cannot bypass it.
- No stream-command, cold-restart, or viewing-reservation side effect is issued.

The path and streaming-decoder differences were observed as failing native runs
before repair. Local build and owned-file formatting pass. Clippy completed with
no diagnostics in the owned auth route/example files after repair; strict crate
Clippy remains part of the full service owner's integration gate because other
modules are being implemented concurrently.

Every fixture closes its processes/listeners and deletes the temporary keys,
private token file and state directory. No source implementation is removed by
this checkpoint. The Go helper and rollback service stay until full native
production acceptance.

Still required: complete native service execution, production deployment,
existing signed-in Brave continuity, real sidecar/database permissions, real
multi-user invitations, phone execution/physical-result/quiet-state proof for
any subsequently changed device journey, and production resource/latency checks.
This fixture has no streaming guest socket, so durable trial-slice cancellation
and socket closure are tested by the separate stream/invitation owner.
