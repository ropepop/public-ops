# Native monitoring and activity compatibility

Local process/component evidence, 2026-09-29. No production notification, browser
profile, user database, phone command, or physical action was used.

The working Go source remains the production/rollback implementation. The retained
Go executable used here has SHA-256
`0d6b462bce5a6941fd8e851ac8575974fd4b026df71358f7da002a617698ebce`.
The tested complete Rust executable had SHA-256
`afd98b1f0f3a7f97a2ee0618dd2eb02c56b5b893d9889dff6fd8a67049f686b7`.
It includes the real listener/router/App and the in-progress full-service port.
This is an ordinary debug build, not a production image or performance benchmark.

## Actual listening processes

```sh
cargo build --locked --manifest-path workloads/ticket-remote/rust/Cargo.toml -j1 --bin ticket-remote
python3 workloads/ticket-remote/rust/tests/monitoring_http_journeys.py /tmp/ticket-go-contract-baseline workloads/ticket-remote/rust/target/debug/ticket-remote
python3 workloads/ticket-remote/rust/tests/activity_http_journeys.py /tmp/ticket-go-contract-baseline
python3 workloads/ticket-remote/rust/tests/activity_http_journeys.py workloads/ticket-remote/rust/target/debug/ticket-remote
```

Both processes passed **63 monitoring checks**. These exercise anonymous/member/
admin/owner authorization, owner-only enablement, current membership revocation,
observed state writes, subscription registration/status/removal, unchanged worker
content and HEAD behavior, malformed/oversized inputs, endpoint/key rejection,
closed startup for unsafe key files, and sanitized unavailable/forbidden errors.
No delivery is listed by this fixture, so no notification is sent.

Both processes passed **43 activity checks**. Expected and observed: only valid
same-origin authenticated requests reach the existing activity reducer; the
ticket/email and deduplicated accepted slots match; future/old/out-of-range slots
are explicitly discarded. There is no snapshot, viewer, or phone dependency.
The response waits while the actual HTTP write is blocked, acknowledges after
its successful response, and gives no acknowledgement after an uncertain receipt.
Retry and process restart retain the fixture's persisted slots. Trial guests use
their existing lease ownership and issue no member activity write. The fixture
checks reducer inputs and receipt behavior; its disposable state peer is not a
replacement proof of production database reducer semantics.

The fixtures exposed two native draft differences before repair: Go's JSON fields
accept mixed case and null scalar values, and repeated activity arrays reuse
existing integer slots. The corrected readers preserve ordered duplicate handling
without allowing a later valid field to hide an earlier invalid value. Notification
objects also preserve repeated nested subscription/key fields. Both Go and native
executables then passed the expanded checks.

The existing authentication fixture also passed **78 checks against the complete
native process**, extending the earlier component-listener proof. The separate
AMD64 Go/native auth/config fixture passed **96 comparisons** after the synthetic
crypto helper additions. Those reports remain in `auth-http-verification.md` and
`auth-config-verification.md`.

## Real encrypted transport and durable ownership

```sh
cargo test --locked --manifest-path workloads/ticket-remote/rust/Cargo.toml -j1 --lib
```

The native worker's actual delivery function connects through an actual disposable
HTTP CONNECT/TLS provider. Only the test's client trusts its generated certificate;
production endpoint validation, claims, encryption, transport and outcomes are
unchanged. An independent Go standard-library implementation verifies the VAPID
signature and decrypts AES128GCM payloads. Expected and observed: the existing
title/body/private incident tag, audience, subject, expiry, TTL and urgency match.

The test covers provider statuses 201/204, 404/410, 429/503, 400 and 302; redirects
are not followed. It observes claim-before-read-before-send-before-finish, the
same durable claim ID, revocation before sending, no provider call for invalid
stored keys, and no second send after an uncertain finish receipt. Future due
times are honored. Shutdown cancels the pending event stream and exits within
the bounded check. A separate calendar table proves Riga retention across both
daylight-saving changes and integer extremes. The suite passed all three library
tests (including the existing template safety test).

The worker still receives only database-owned incidents and claimable deliveries;
it does not manufacture alerts, modify thresholds, recover the phone, or bypass
notification suppression. The shared safe operational logger owns the bounded
delivery outcome log. Key files remain private regular files, and delivery errors
do not expose endpoint/key material.

Every fixture removes its generated keys, state directory, sockets and processes.
Non-secret source/reports remain owned by the workspace user. The maintained
`web-push` crate supplies encryption; the full service image must include its
OpenSSL runtime dependency and pass its own image/startup gate.

## Remaining acceptance

Production deployment, existing signed-in Brave continuity, real database writes
and multi-user permissions, and a notification delivered to an explicitly
authorized disposable subscription remain unverified here. No live notification
was attempted. Restart/interruption of the whole deployed service, production
resource/latency measurements, and phone/physical-result/quiet-state evidence are
owned by the complete-service rollout. Do not infer them from these local checks
or remove the working Go implementation before that acceptance.
