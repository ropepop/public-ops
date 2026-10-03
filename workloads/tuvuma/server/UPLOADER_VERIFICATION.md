# Native uploader operator, September 30, 2026

The documented `node --import tsx provision-uploader.ts URL DATABASE NEW_FILE`
entrypoint is a six-line cached-build/exec shim. The existing Rust application
owns its `provision-uploader` subcommand, token admission/publication and
identity-only output. It uses the existing generated SpacetimeDB SDK bindings;
there is no new dependency, binary, crate or grant/credential store.

The shared connector retains web callers' existing ten-second callback timeout
and default SDK compression. Uploader provisioning alone requests no compression
and a fifteen-second callback timeout. The command separately bounds the whole
operation, including SDK synchronous connection construction, to fifteen
seconds. Existing connection/session cancellation guards remain in place.

## Actual local proof

```sh
cargo build --locked -j1
node --import tsx test/provision-uploader.ts
npm run check
cargo clippy --locked -j1 -- -D warnings
```

The primary fixture starts its own loopback SpacetimeDB instance with a private
CLI configuration/data directory and bounded 64 MiB page pool, then publishes
the existing optimized Rust module into a fresh disposable database. It never
uses Maincloud, a live grant/token, the host mirror or browser/session state.
The original actual TypeScript operator is reconstructed from immutable
`be01e299bf068e5805064776d05c5a6d93c10269`; SHA-256:
`92656f8d7bcc9c7b7bc523b8466a4c41a6258764530353ec42f06f6ff0d73081`.

The full final run passed **93 checks**, including final cleanup. The real
original → native → original → documented shim sequence produced distinct
initially unprivileged identities. Each saved 0600 token independently
reconnected to the exact printed identity; no token appeared on stdout/stderr.
The original SDK prints INFO lines, so the fixture parses the exact standalone
`{"uploaderIdentity":…}` result and requires that result to contain no other
fields. Those informational lines are not a provisioning failure.

Actual old/native negative controls cover existing targets, symlink targets,
missing or inaccessible parent directories, missing arguments/databases and
malformed URLs. Existing bytes and symlink destinations remain unchanged;
failed native publication leaves no staging token. An ordinary local TCP peer
that stalls connection setup exercises both real SDKs' fifteen-second deadline,
SIGTERM and SIGINT. Interrupted pending connection setup leaves no output token,
and each process is reaped.

The actual saved native credential is supplied to the real Rust HTTP application.
Before the owner grants that exact identity upload authority, its upload fails.
After the scoped grant in this owned database, it uploads a neutral synthetic
private PNG, retrieves the converted WebP and thumbnail, and verifies the
metadata and both byte outputs in the private database tables. Anonymous media
access and direct private-profile SQL remain denied after the upload grant.

The same owned SpacetimeDB instance also runs the existing unchanged
`test/auth-integration.ts`. An owned PATH shim routes its CLI calls through the
private test configuration. Real HTTP/OIDC state, PKCE, signature/nonce/issuer/
audience checks, account claim/recovery, preserved profile/moderator role,
revocation, database-outage retry, WebSocket disconnect and deletion passed.
This is local HTTP/database/provider-fixture proof, not live browser acceptance.

## File-size regression and repair

A real 100-byte `RLIMIT_FSIZE` control explicitly resets Python's inherited
SIGXFSZ disposition to `SIG_DFL` before exec. Without that reset, Python masks
the native process's actual behavior.

The original Node command returned exit 1 with a partial final token. The draft
native command died from SIGXFSZ and left a partial same-directory staging file.
The repaired native command registers a command-scoped Tokio handler for
signal 25 (SIGXFSZ on supported macOS/Linux), allowing the write's EFBIG error to
reach normal atomic-file cleanup. The same real control then returned exit 1
with **zero files** in the output directory and no identity result. Web startup
does not register this handler.

Native publication writes and fsyncs a private exclusive staging file, then
hard-links it to the requested name without replacing anything and removes the
staging name. The final path never exposes partial token bytes. The signal
interruption assertions above apply to pending connection setup; they do not
claim exhaustive interruption at every filesystem instruction.

Final cached build: 2.31 seconds; strict Clippy: 1.20 seconds; TypeScript check
passed. Tested Mac debug native SHA-256:
`2934283260faf663aa82a50971b0b5ee2fcc0a683162bf34a89ab08560a9ffab`.
One recorded sequence took 108.7 ms original, 31.2 ms native, 85.7 ms original,
and 897.2 ms through the documented shim including its cached build. These are
individual local samples, not production latency or percentile measurements.

User-owned private receipts under `output/rust-migration/`:
`tuvuma-uploader-proof.json`, `tuvuma-uploader-file-limit-before.json`,
`tuvuma-uploader-file-limit.json`, and `tuvuma-uploader-auth-regression.log`.
The fixture removed its database, credentials, frozen source and processes;
an independent final census found no local application or auth-test listener.
No production service, grant, token, configuration, session, phone or browser
was changed. This operator needs no server deployment for its local entrypoint.
