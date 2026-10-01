# Rust server migration verification

Verification date: 2026-09-29. Local, native-image and production acceptance
passed as recorded below.

The replacement keeps the existing database module, tables, reducers, browser
client, configuration, cookies, and HTTP/WebSocket routes. It uses the generated
SpacetimeDB Rust client and the same pinned libvips library used by Sharp. Node
remains a build/test dependency. After deployed acceptance, the replaced
`src/index.ts` was removed and routine tests now launch Rust by default. The
baseline remains available in Git and the previous working release for rollback.
Independent Node cryptography and Sharp remain compatibility oracles in tests.

## Sources and environments

- The historical TypeScript baseline is `src/index.ts` from commit
  `0525d9b0be7585ac3b4a3f3bc5b8e508279b08d7`.
- Database WASM SHA-256:
  `3e6b98d5f8e74a28707f948e3cf272df8c84ef1147e8eaf2539b9add48b5e737`.
- Cargo lock SHA-256:
  `65a6c1a5ea3c0da5a4f64c5f3ca10547cab7ed1cefc06066c02c2f0ef29c0a58`.
- Local comparisons: macOS, Node 26.9.0, Rust/Cargo 1.94.0, unoptimized native
  binary, independent SpacetimeDB 2.6.0 on loopback port 9350. Every integration
  run creates and removes its own database and synthetic identities.
- Linux image: `example.invalid/tuvuma:rust-migration-20260929`, built using the workload
  Dockerfile in owned temporary staging on example.invalid. Final server source
  is commit `4b2cf732`; image and binary identities are recorded below.

## Passed local journeys

The same integration suite passed against the retained Node server and Rust
server. Expected and observed results matched:

- Guest/adult entry, profile editing in supported languages, explicit location
  persistence, independent map/chat selections, favorites and gatherings.
- A message commits durably and the recipient reads it. Retrying an identical
  message nonce does not duplicate it. Two sockets sharing a session each
  refresh their own conversation once, without a feedback loop.
- Pending and private media cannot be read without approval/consent. Consent
  revocation, blocking, suspension, and media/account deletion revoke access.
  An ordinary identity cannot read private tables or write image bytes directly.
- Upload through HTTP, native processing, database storage, and authorized
  download matched the previous Sharp output byte-for-byte for both full image
  and thumbnail across nine synthetic inputs: oriented JPEG, large JPEG, large
  oriented JPEG, small alpha PNG, CMYK JPEG, P3 PNG, 16-bit PNG, mirrored JPEG,
  and WebP. All 18 outputs had expected dimensions and no EXIF, ICC, XMP, IPTC,
  or orientation metadata. Malformed, truncated, animated, over-25-megapixel,
  and over-10-MiB uploads were rejected.
- Real HTTP OIDC callbacks used a disposable RS256 issuer: PKCE, state,
  signature, nonce, issuer, audience, and exact-second expiry checks passed.
  Invalid values failed before account claim. A login started on Node completed
  after switching to Rust. Guest identity/profile/location and moderator role
  survived account linking and restart. Node independently decrypted and
  re-encrypted authentication cookies to verify both format directions.
  A valid callback with 4-second discovery, 8-second token exchange, and
  4-second key retrieval also completed after restart. The 15-second receipt
  deadline applies to request headers/body, not completed-request auth work.
- Logout revoked a copied capability at the database boundary. Account recovery
  retained identity and role; deletion prevented recovery. Database loss closed
  the browser socket with retry code 1013. Failed logout during an outage returned
  failure without falsely clearing the retryable session cookie.
- Raw TCP tests showed incomplete request headers and bodies close within the
  15-second budget, the listener remains usable, and SIGTERM with an incomplete
  active request exits within the three-second budget. An aborted browser request
  releases an unfinished database handshake. If identity was already received,
  aborting a pending snapshot subscription emits an unsubscribe for the same
  query set; the wire fixture withholds the subscription acknowledgement.

Commands (run from `server/`, with the disposable database already running):

```sh
CARGO_BUILD_JOBS=1 cargo build --locked
cargo clippy --locked -- -D warnings
node test/transport.mjs
TUVUMA_MEASURE=1 npm run test:integration
npm run test:auth
npm run check
```

`cargo fmt` and scoped `git diff --check` also passed.

## Bounded local resource comparison

These are sequential runs of the same disposable journey, not production
capacity or peak memory measurements. Ten warm samples each measured message
commit through the recipient's HTTP snapshot; both implementations succeeded
10/10 times. Rust used the debug build, so release behavior needs separate live
observation. RSS is a point sample; CPU is cumulative process CPU time.

| Measure | Node baseline | Rust |
| --- | ---: | ---: |
| Process start through database readiness | 221.06 ms | 110.84 ms |
| First guest request | 14.72 ms | 11.57 ms |
| RSS after readiness | 107,424 KiB | 19,152 KiB |
| RSS after warm requests | 174,800 KiB | 73,680 KiB |
| Process CPU after warm requests | 0.66 s | 0.38 s |
| Warm message/read p50 | 6.14 ms | 6.77 ms |
| Warm message/read p90 | 8.55 ms | 7.29 ms |
| Warm message/read maximum | 11.00 ms | 11.40 ms |

No meaningful latency regression was demonstrated by this small sample. It is
too small to establish production tail latency or long-running memory behavior.

## Linux image and production acceptance

Linux native verification passed using the real workload image on example.invalid:

- Image ID:
  `sha256:8622250ecc9b4b9d4e3256efc5d1210acc23a0d85f494c020176a4de0eed2080`.
  Image size: 114,109,632 bytes. Runtime UID/GID: 1000/1000. No Node executable.
- Server binary SHA-256:
  `aefcfdff8cdf2abd8ef01ff15a12e2e1673f1843e141708a049d3c1bb2e8f65e`.
- All native shared libraries resolved. The runtime libvips and the Sharp
  comparison library had the same SHA-256:
  `536cee19ab906cb5185ad519bf87647693f5d7b55e608c92eb28607f89ca5125`.
- A temporary fixture layer added Node 26.10.0, the existing test dependencies,
  and the SpacetimeDB 2.6.0 CLI to the exact native image. It did not replace the
  server binary or its libraries. The fixture ran as UID 1000 with read-only
  root filesystem, writable temporary storage, and all capabilities dropped.
- The [official SpacetimeDB Docker image](https://spacetimedb.com/install), pinned
  to 2.6.0, ran separately on loopback port 19350 with
  disposable temporary state and a 256-MiB page pool. Its digest was
  `sha256:a90934d66a4ac7c75d492ad93e9194ded081fc9aeece177d4a812f80d08f4e60`.
  Remote forwarding was refused by the existing SSH policy, so the tests ran
  entirely on the host instead; no SSH setting was changed.
- `test/integration.ts` passed all user journeys and all 18 byte-exact image
  comparisons through the Linux binary and disposable database.
- `test/auth-integration.ts` passed in its historical cross-runtime mode, including the
  Node-to-Rust cookie handoff, slow valid callback, restart, permissions,
  revocation, outage, and retry behavior.
- `test/transport.mjs` passed actual header/body deadlines, both canceled setup
  paths, and three-second shutdown on Linux as well as macOS.

Tests removed their databases. No established connections remained on the
disposable database port afterward. Owned test containers and temporary state
were stopped and removed. The candidate native image and Cargo build cache stay
available for the scoped rollout. No production container or database was changed
by these checks.

## Deployed acceptance

The rollout coordinator deployed `rust-tuvuma-20260929` from clean source
`cd991354`. Deployment took 75.826 seconds. Production image ID was
`sha256:0ef4b13089462bc8a7eb295205a956c70067645ff30c7e29d2b510ac9c4e4e18`;
its server binary hash matched the isolated native candidate above exactly.
The unchanged database module was not republished.

Expected and observed results matched through the real public origin:

- The existing signed-in Brave moderator account remained linked and authorized.
  It rendered the exact neutral `MIGRATION TEST 1a819607` image, approved its
  matching fixture ID, received the labeled guest conversation, and sent the
  exact requested reply. The guest's API readback found that reply; reloading
  the browser preserved the conversation.
- Two fresh guest identities with no location proved pending-media denial,
  persisted moderation and stripped-metadata retrieval, ordinary-user moderation
  and suspension denial, anonymous-media and wrong-origin denial, private
  consent/revocation, idempotent messages, live notification and reconnect.
  Blocking hid both media types and denied delivery; unblocking restored public
  access without restoring private consent.
- Cleanup at 10:15:02 UTC removed the fixtures' media and both accounts, ended
  their sessions and removed the conversation. In Brave, messages disappeared
  live and the conversation list showed `Vēl nav sarunu`. No browser errors were
  recorded; only the two verification tabs were closed. The private fixture
  directory/file remained user-owned with modes 0700/0600 and no retained guest
  cookies. Sanitized outputs are under the rollout's
  `output/rust-migration/tuvuma-live-*.json` evidence.
- Docker point samples were 27.12 MiB / 0% CPU / 3 processes after native startup
  and 55.77 MiB / 0.01% CPU / 3 after the warm journey, with zero restarts and
  healthy status. The earlier Node point sample was 129.7 MiB / 0.05% / 41.
  These are observations, not controlled capacity or production-tail benchmarks.

A fresh real-provider login was not initiated because the existing session was
preserved; real-provider new-login proof remains separate from the disposable
OIDC callback tests and observed live session continuity. Keep the previous
working release for rollback. Browser code, schemas and stored identities remain
unchanged.

Rollback validation uses the selected release's Docker health check and reads
only `PUBLIC_ORIGIN` through the shell already present in both images. It does
not require the old Node image to contain the Rust executable. On September 29,
the complete current-release validation passed in 2.913 seconds; the same
origin-reading command passed in the retained `tuvuma-journeys-20260926` image
with disposable environment and no network or application process. Deployment
contracts also passed. A live rollback has not been exercised.

After removing the replaced TypeScript server, both default-native HTTP/database
suites passed again on a newly created disposable database, including all 18
byte-exact image comparisons and the independent Node cookie-format checks.
TypeScript checking, Rust formatting/linting and helper syntax checks also passed.

## September30 shared connection and uploader acceptance

Source d4d1a19d's existing native connector/uploader is deployed in
`rust-tuvuma-connector-20260930-r2`, actual image
`sha256:9b4ed06a6fbba6dc042645126650a3b00c2b83fadae6f221396fd2cde978f201`.
Canonical fast rollout105.206s, image build61.830s, subsequent standard
validation1.637s. This deliberately records dirty provenance because the user's
already-live automatic-location interface was preserved; it does not claim a
clean source release. All6 deployed static files exactly match the previous
live files,14 peer containers and private routes/session-secret metadata are
unchanged, and the existing Quick Tunnel origin remains unchanged.

At15:31–15:36Z, fixture9e73034e completed seed, exact neutral image approval in
existing signed-in Brave, persisted public/private media retrieval and metadata
checks, ordinary-user/origin/unauthenticated/suspension denial, consent/revocation,
blocking/unblocking, duplicate message delivery, WebSocket reconnect, owned
moderator invitation, visible browser reply and actual stored readback. Both
location-unset test accounts and their media/sessions were removed; the browser
conversation list is empty. No existing account, role, location permission or
browser capability was modified. The existing browser account remained linked.

The prior working image and private exact Compose rollback receipt are retained.
Uploader CLI's separate93 disposable full-path checks remain supporting evidence;
no production uploader provisioning was repeated. Fresh real-provider login
remains unverified. The six-file comparison intentionally excludes unrelated
retained historical local dist assets; no such assets were removed.
