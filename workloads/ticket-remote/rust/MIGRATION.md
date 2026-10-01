# Native server migration, September 29

Current deployment and browser/device results are tracked in
[LIVE_VERIFICATION.md](LIVE_VERIFICATION.md). The candidate measurements below
precede deployment; they do not replace that live acceptance record.

The Rust process implements Ticket's active HTTP/authentication/admin routes,
embedded existing browser assets/templates, private sidecar protocol, durable
stream intent, phone/browser WebSockets, trial metering, activity and Web Push.
The browser, Rust database module and Rust signing/state sidecar remain unchanged.
The service keeps the existing binary path, configuration, cookie formats,
network boundaries and release headers. The Dockerfile builds the native server.
Production currently runs the native r7 build; the dedicated clean release and
remaining full-feature acceptance are still pending.

No second live writer or phone registration is part of candidate testing. Keep
the Go source and rollback image until deployment and real browser/phone proof.
Disabled services and retired functionality are outside this migration.

## Executable comparison

`make native-test` runs the native process against disposable peers. The same
fixtures also run against the retained Go binary via `TICKET_REMOTE_TEST_BINARY`
for Rust tests and the executable argument for Python tests. Test boundaries
record actual requests and receipts rather than substituting production logic.

- 96 Go AMD64/native auth/config comparisons: exact signed bytes, legacy cookie
  handling, claims, public key rotation, duration defaults, persisted backend.
- 78 real HTTP sign-in checks: PKCE, callback, cookies, sessions, restart,
  invitation redemption, redirect safety, limits and provider failures.
- 63 monitoring HTTP/keyfile checks, plus real loopback TLS provider delivery
  with independent Go signature verification and payload decryption; provider
  failures, durable claims, revoked work, lost receipt and shutdown.
- 43 activity checks: membership, strict JSON, same-slot retry, lost receipt,
  confirmed storage, Riga calendar bounds and independence from phone state.
- 83 admin/page/settings/private-event checks: all roles, persisted membership,
  backend write/restart/failure, schedules, cold requests, private-field removal,
  bounded event validation and logging failure isolation.
- Five complete service-process streaming journeys passed on Go and native:
  capture/config/frame/receipt, missing ACK, reconnect and epoch fencing; cold
  restart through observable final quiet state; trial ownership, pause/refund,
  same-page replacement, result-only grant and denied first picture; 60-second
  durable idle delay; 10-second header deadline and bounded active-body shutdown;
  a committed start with a delayed/lost acknowledgement during shutdown, without
  replay, a replacement command, or remaining phone ownership.
- Actual source-frame/queue tests cover freshness, configuration replacement,
  early ACK, latest-picture coalescing and late-write rejection.

`python3 rust/tests/database_journey.py <go-binary> <native-binary>` starts a
private loopback SpacetimeDB and the actual unchanged sidecar. Only the pinned
issuer URL in a **temporary module copy** changes to a disposable RSA provider;
real JWT checks, role checks, reducers, views and transactions remain intact.
145 HTTP assertions passed over one populated database through Go → Rust → Go:
member/guest cookies, member changes and removal, final-owner protection,
invitation sharing/start/revocation, confirmed activity and retry deduplication.
All processes, synthetic signing material and temporary database are cleaned.
The private log sink points to an absent local database to also prove failure
isolation; no external logging or notification destination is contacted.

Tested executable SHA256s for the database comparison:

```
Go       0d6b462bce5a6941fd8e851ac8575974fd4b026df71358f7da002a617698ebce
Rust     004835a5976ddfc839b661a3fadebcf46aa80cc9b7ec9fc75af1904734e917b9
Sidecar  5180575c1d0fd09f29bd556163aa4051f748badb516babf9bdb3252a1a57345d
```

## Local measurement

Same disposable DB, sidecar, issuer and 20 sequential session + statistics
journeys per process; Go → debug Rust → Go. Startup includes authenticated first
session, sampled every 50ms. RSS/CPU are process values, not the entire system.

| Process | Cold ms | Warm median / p95 / max ms | RSS KiB | CPU over warm sample |
| --- | ---: | ---: | ---: | ---: |
| Go baseline | 59.449 | 3.162 / 3.398 / 3.503 | 19056 | 0.02s |
| Debug Rust | 63.782 | 3.709 / 3.987 / 4.213 | 19296 | 0.02s |
| Go rollback | 60.091 | 3.235 / 3.798 / 4.086 | 19456 | 0.01s |

Success was 20/20 for each. CPU precision is 10ms and local development load may
affect these small samples. The debug candidate's sub-millisecond overhead is
not evidence of optimized Linux performance; optimized image measurement remains
required before acceptance.

## Optimized Linux candidate

Source `4e967eb6` built successfully using the existing example.invalid Docker
workflow. The owned staging archive SHA256 was
`910140621b995d7a8f944290f48cb0388bea886a23ac0726a29be20758bc7bcf`.
The candidate keeps UID/GID `1001:1001`; every dynamic library resolved in the
actual runtime image, including OpenSSL 3. It has not replaced production.

```
Candidate tag    example.invalid/ticket-remote:rust-candidate-4e967eb6
Image SHA256     dc6977ab6b815aad727daadf3009affceacd912fda14b4034a4d705661c7cd4f
Binary SHA256    ff99c0ab4063f4c89d57d512936a8b876244e5f07114440aa97db92d60c3ed2e
Go image SHA256  cc152883a41b932557bd7c75b1bdcb2429fe73284d0913f1212c9113bd13187f
```

Both the current Go image and this exact native image passed the same 267 HTTP
checks (78 authentication, 63 monitoring, 43 activity, 83 administration), using
only disposable loopback peers and private synthetic credentials. Each image
ran with a read-only filesystem, dropped capabilities and the normal service
UID. All fixture containers, state and listeners were removed afterward.

The five service-process streaming journeys also passed against the optimized
candidate binary on Linux in 60.11 seconds. The derivative test image adds only
the test driver and the `kill` utility; the candidate service executable is
unchanged. Its network was disabled, with all peers inside its loopback network.
The test driver includes the additional shutdown regression from `90bd0f73`.
Output: `output/rust-migration/ticket-native-linux-stream-final.txt`.

The actual final image repeated all 267 HTTP checks after the accepted TCP
socket behavior was aligned with Go (`TCP_NODELAY`). Output:
`output/rust-migration/ticket-native-linux-http-final.txt`.

With no compiler running, the same synthetic HTTP/1.1 sidecar and signed session
were used for sequential Go → Rust → Go, 100 session + statistics journeys each:

| Image | Cold Docker + session ms | Median / p95 / p99 ms | Warm RSS KiB | Process CPU s |
| --- | ---: | ---: | ---: | ---: |
| Go | 347.390 | 3.174 / 7.636 / 11.497 | 18320 | 0.14 |
| Rust | 321.580 | 2.702 / 5.112 / 6.177 | 13656 | 0.12 |
| Go | 322.586 | 2.709 / 4.599 / 9.540 | 18792 | 0.13 |

All three achieved 100/100 success. Cold values include Docker lifecycle work;
CPU precision is 10ms. These small shared-host samples support no observed
material regression, rather than a general speed claim. A first fixture forced
HTTP/1.0 sidecar reconnects and showed a ~0.6ms native median overhead; that
transport did not match the actual persistent sidecar. Both original samples
and the persistent-connection investigation remain in
`output/rust-migration/ticket-native-linux-measurements*.json`, including the
final file with actual response provenance and binary hashes. The independent
populated-database proof above used the real sidecar, not this timing peer.

## Remaining acceptance

Live deployment/provenance,
existing signed-in Brave rendering and sessions,
actual durable command → Pixel → result → browser, reconnect, and final physical
quiet state are pending. A real registration is not a required repeat action;
use the separately authorized safe journey selected by the deployment owner.
Local synthetic frames cannot prove video decoding, visual correctness, emitted
brightness, physical gestures, or production cleanup.
