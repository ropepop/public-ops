# Native admin HTTP compatibility

Local complete-process evidence, 2026-09-29. The unchanged Go service and complete
native Rust executable both passed **83 checks** using disposable loopback state
and phone peers. No live state, profile, secret, phone or Telegram action was used.

```sh
python3 workloads/ticket-remote/rust/tests/admin_http_journeys.py \
  /tmp/ticket-go-contract-baseline \
  workloads/ticket-remote/rust/target/debug/ticket-remote
```

The Go executable SHA-256 is
`0d6b462bce5a6941fd8e851ac8575974fd4b026df71358f7da002a617698ebce`.
The verified full native executable SHA-256 is
`f8d27c09a515ab796a09d1de3bf0f8e1c3405184de5772c7592c5f54cc792f9a`.
The native service source is the concurrent full-service implementation; these
tests supplement its integration checkpoint, not a production release.

Expected and observed:

- Anonymous welcome and sign-in redirect; member/admin/owner restrictions;
  all admin tabs produce the existing titles and role-specific navigation.
  Member order, owner role controls, CSP nonce and private caching agree.
- Statistics preserve the existing day/slot/timezone contract. General health
  omits activity and HDR preferences and strips private capture/code details.
  Admin phone-state refresh falls back from unavailable upstream health.
- Membership JSON/forms and removal reach the existing reducer with normalized
  email, role and actor. Successful changes appear in the next state snapshot.
  Wrong role/type, forbidden origin, non-member and protected-owner failures
  preserve the original responses and do not grant authority.
- Phone selection persists to the real disposable file, reaches the existing
  state reducer, and survives full process restart. An obstructed atomic rename
  leaves the active selection unchanged. A failed state receipt still preserves
  the already-written selection, matching the existing Go behavior. The fixture
  probes only synthetic phone health; it issues no stream or physical commands.
- Schedule cancellation preserves the stored ticket/backend identity, rejects
  non-manual schedules and handles reducer failure. Owner-only cold restart
  validates the request and submits the existing durable reducer payload. Its
  actual stream teardown is covered separately by the service owner's fixture.
- Service events require the configured credential, validate typed input, and
  write only sanitized data through the existing shared operational log reducer.
  Sensitive keys/text are removed, numeric counters are retained, nested payloads
  are summarized, and logging failure does not make the product operation fail.

The native draft initially accepted malformed event `count`/`safeState` values
that Go rejects. The fixture observed the failure, the service owner repaired
the typed ordered decoder (including case-insensitive field names), and the
complete native process then passed every check. Unknown event fields remain
accepted because the existing Go decoder accepts them.

The fixture checks real HTTP rendering and protocol effects. It does not execute
browser JavaScript or prove an existing signed-in Brave session, live database
permissions, real phone effects, production cleanup, or release resource use.
Those remain mandatory rollout acceptance layers. Go source/rollback remains
until the complete deployed journey passes. All generated files, listeners and
processes are removed by the fixture; source and this report are user-owned.
